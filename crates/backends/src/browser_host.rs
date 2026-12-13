//! The browser sign-in from inside the Flatpak (#174).
//!
//! The Flatpak sandbox sees neither the system's browsers nor its processes, nor the folders of a
//! snap or a browser Flatpak. With the permission `--talk-name=org.freedesktop.Flatpak` the app
//! may run programs on the host through `flatpak-spawn --host`: this module finds, starts and ends
//! the browser there and reads and writes the sign-in profile there, when the sandbox cannot. Out
//! of the Flatpak every function works on the local system as before.
//!
//! Only small, fixed commands run on the host (`sh` with a fixed script, `head`, `readlink`,
//! `mkdir`, `rm`, `ps`, `kill`); paths and names always go as their own arguments, never into a
//! script's text.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Whether the app runs in the Flatpak sandbox.
pub(crate) fn sandboxed() -> bool {
    std::env::var_os("FLATPAK_ID").is_some()
}

/// The program and arguments that start `program args…` on the host: unchanged out of the
/// sandbox, through `flatpak-spawn --host` in it. `--watch-bus` ends the host program when the app
/// ends, so no sign-in browser outlives it.
pub(crate) fn wrap(sandboxed: bool, program: &OsStr, args: Vec<OsString>) -> (OsString, Vec<OsString>) {
    if !sandboxed {
        return (program.to_os_string(), args);
    }
    let mut all: Vec<OsString> = vec!["--host".into(), "--watch-bus".into(), program.to_os_string()];
    all.extend(args);
    ("flatpak-spawn".into(), all)
}

/// Runs a short program on the host and returns its standard output when it succeeded.
fn host_output(program: &str, args: &[&OsStr], stdin: Option<&[u8]>) -> Option<Vec<u8>> {
    let (prog, args) = wrap(true, OsStr::new(program), args.iter().map(|a| a.to_os_string()).collect());
    let mut cmd = Command::new(prog);
    cmd.args(args).stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = cmd.spawn().ok()?;
    if let Some(bytes) = stdin
        && let Some(mut pipe) = child.stdin.take()
    {
        pipe.write_all(bytes).ok()?;
    }
    let out = child.wait_with_output().ok()?;
    out.status.success().then_some(out.stdout)
}

/// Prints, for each argument, the program it names: a path when it is a file, a name when
/// `command -v` finds it in the host's PATH. One line per found program, in the given order.
const FIND_SCRIPT: &str = r#"for a in "$@"; do case "$a" in */*) [ -f "$a" ] && printf '%s\n' "$a";; *) p=$(command -v -- "$a" 2>/dev/null) && [ -f "$p" ] && printf '%s\n' "$p";; esac; done; exit 0"#;

/// A program to look for: a name in PATH or a fixed path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Probe {
    Name(&'static str),
    Path(PathBuf),
}

/// The programs among `probes` that exist, in order: locally, or on the host from the sandbox.
pub(crate) fn find(probes: &[Probe]) -> Vec<PathBuf> {
    if sandboxed() {
        let args: Vec<OsString> = std::iter::once(OsString::from("-c"))
            .chain(std::iter::once(OsString::from(FIND_SCRIPT)))
            .chain(std::iter::once(OsString::from("sh")))
            .chain(probes.iter().map(|p| match p {
                Probe::Name(n) => OsString::from(n),
                Probe::Path(p) => p.as_os_str().to_os_string(),
            }))
            .collect();
        let refs: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
        return host_output("sh", &refs, None).map(|out| found_lines(&out)).unwrap_or_default();
    }
    probes
        .iter()
        .filter_map(|p| match p {
            Probe::Name(n) => which(n),
            Probe::Path(p) => p.is_file().then(|| p.clone()),
        })
        .collect()
}

/// The absolute paths in the output of [`FIND_SCRIPT`].
fn found_lines(out: &[u8]) -> Vec<PathBuf> {
    String::from_utf8_lossy(out).lines().map(str::trim).filter(|l| l.starts_with('/')).map(PathBuf::from).collect()
}

fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(name)).find(|p| p.is_file()))
}

/// At most `max` bytes of a file: locally, or on the host when the sandbox cannot read it.
pub(crate) fn read_small(path: &Path, max: u64) -> Option<Vec<u8>> {
    let local = std::fs::metadata(path).ok().filter(|m| m.len() <= max).and_then(|_| std::fs::read(path).ok());
    if local.is_some() || !sandboxed() {
        return local;
    }
    let max = OsString::from(max.to_string());
    host_output("head", &[OsStr::new("-c"), &max, OsStr::new("--"), path.as_os_str()], None)
}

/// The file's real path, symbolic links resolved: locally, or on the host from the sandbox.
pub(crate) fn canonicalize(path: &Path) -> Option<PathBuf> {
    if !sandboxed() {
        return std::fs::canonicalize(path).ok();
    }
    let out = host_output("readlink", &[OsStr::new("-f"), OsStr::new("--"), path.as_os_str()], None)?;
    found_lines(&out).into_iter().next()
}

/// Creates the profile folder, only for the person (0700).
pub(crate) fn create_private_dir(path: &Path) -> std::io::Result<()> {
    let local = std::fs::create_dir_all(path);
    if local.is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
        }
        return Ok(());
    }
    if sandboxed() && host_output("mkdir", &[OsStr::new("-p"), OsStr::new("-m"), OsStr::new("700"), OsStr::new("--"), path.as_os_str()], None).is_some() {
        return Ok(());
    }
    local
}

/// Writes a small file (the Firefox prefs): locally and atomically, or on the host.
pub(crate) fn write(path: &Path, bytes: &[u8]) {
    if craft_atomic::WriteOptions::default().atomic_write(path, bytes).is_ok() || !sandboxed() {
        return;
    }
    let _ = host_output("sh", &[OsStr::new("-c"), OsStr::new(r#"cat > "$1""#), OsStr::new("sh"), path.as_os_str()], Some(bytes));
}

/// Removes a file (an old port file); on the host too when the sandbox does not see its folder.
pub(crate) fn remove(path: &Path) {
    let _ = std::fs::remove_file(path);
    if sandboxed() && path.parent().is_some_and(|d| !d.is_dir()) {
        let _ = host_output("rm", &[OsStr::new("-f"), OsStr::new("--"), path.as_os_str()], None);
    }
}

/// The host's processes as `(pid, arguments)`, from `ps -eo pid=,args=`. Arguments are split at
/// white space, which is enough to find a profile folder without spaces in its path.
fn parse_ps(out: &str) -> Vec<(u32, Vec<OsString>)> {
    out.lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let pid = words.next()?.parse().ok()?;
            Some((pid, words.map(OsString::from).collect()))
        })
        .collect()
}

/// The host processes whose command line `matches`; with `kill`, ends them (SIGTERM) and counts
/// the ended ones. Only for the sandbox, which cannot see the host's processes itself.
pub(crate) fn host_processes(matches: impl Fn(&[OsString]) -> bool, kill: bool) -> usize {
    let Some(out) = host_output("ps", &[OsStr::new("-eo"), OsStr::new("pid=,args=")], None) else { return 0 };
    parse_ps(&String::from_utf8_lossy(&out))
        .into_iter()
        .filter(|(_, args)| matches(args))
        .filter(|(pid, _)| !kill || host_output("kill", &[OsStr::new("-TERM"), OsStr::new("--"), OsStr::new(&pid.to_string())], None).is_some())
        .count()
}

/// Asks a started `flatpak-spawn` to end politely: it passes SIGTERM on to the browser on the
/// host, which a hard kill of `flatpak-spawn` would not.
pub(crate) fn terminate(pid: u32) {
    let _ = Command::new("kill").args(["-TERM", "--", &pid.to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_the_sandbox_the_browser_starts_on_the_host() {
        let args = vec![OsString::from("--user-data-dir=/home/l/p"), OsString::from("--app=https://x/login")];
        let (prog, out) = wrap(false, OsStr::new("/usr/bin/chromium"), args.clone());
        assert_eq!((prog.as_os_str(), out.as_slice()), (OsStr::new("/usr/bin/chromium"), args.as_slice()));
        let (prog, out) = wrap(true, OsStr::new("/usr/bin/chromium"), args);
        assert_eq!(prog, "flatpak-spawn");
        assert_eq!(out, ["--host", "--watch-bus", "/usr/bin/chromium", "--user-data-dir=/home/l/p", "--app=https://x/login"]);
    }

    #[test]
    fn only_absolute_paths_count_as_found() {
        assert_eq!(
            found_lines(b"/usr/bin/chromium\n\nrelative\n /snap/bin/firefox \n"),
            [PathBuf::from("/usr/bin/chromium"), PathBuf::from("/snap/bin/firefox")]
        );
        assert!(found_lines(b"").is_empty());
    }

    /// The finder script resolves names and checks paths, and never runs what it is given.
    #[cfg(unix)]
    #[test]
    fn the_find_script_names_existing_programs_in_order() {
        let dir = std::env::temp_dir().join(format!("aiscraft-find-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let prog = dir.join("fake-browser");
        std::fs::write(&prog, "#!/bin/sh\ntouch \"$0.ran\"\n").unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let out = Command::new("/bin/sh")
            .args(["-c", FIND_SCRIPT, "sh", "fake-browser", "/does/not/exist", prog.to_str().unwrap(), "$(touch /tmp/x)", "nope-browser"])
            .env("PATH", &dir)
            .output()
            .unwrap();
        assert!(out.status.success());
        assert_eq!(found_lines(&out.stdout), [prog.clone(), prog.clone()]);
        assert!(!dir.join("fake-browser.ran").exists(), "nothing was started");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn host_processes_are_read_from_ps() {
        let out = "    1 /sbin/init splash\n 4242 /opt/google/chrome/chrome --user-data-dir=/home/l/snap/chromium/common/aiscraft-browser-1 --headless=new\nbad line\n";
        let procs = parse_ps(out);
        assert_eq!(procs.len(), 2);
        assert_eq!(procs[1].0, 4242);
        assert_eq!(procs[1].1[1], "--user-data-dir=/home/l/snap/chromium/common/aiscraft-browser-1");
    }
}
