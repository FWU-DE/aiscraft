//! Finding local programs (the Claude CLI) the way a terminal would. A desktop app started from
//! the Dock, the Finder or a launcher does not get the shell's `PATH` (on macOS only
//! `/usr/bin:/bin:/usr/sbin:/sbin`), so a bare program name like `claude` is also looked up where
//! installers put programs, and the program gets that longer `PATH` too (an npm-installed CLI
//! starts with `#!/usr/bin/env node`).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// `PATH`, then where the Claude installer, npm and Homebrew put programs.
pub fn search_dirs() -> Vec<PathBuf> {
    let path: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    with_install_dirs(path, home.as_deref())
}

/// `path` followed by the usual install folders under `home` and the system's, each once.
fn with_install_dirs(path: Vec<PathBuf>, home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = path;
    if let Some(home) = home {
        dirs.push(home.join(".local").join("bin"));
        dirs.push(home.join(".claude").join("local"));
        dirs.push(home.join(".npm-global").join("bin"));
        dirs.push(home.join(".volta").join("bin"));
        dirs.push(home.join(".bun").join("bin"));
        if cfg!(windows) {
            dirs.push(home.join("AppData").join("Roaming").join("npm"));
        }
    }
    if !cfg!(windows) {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    }
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| !d.as_os_str().is_empty() && seen.insert(d.clone()));
    dirs
}

/// The first file called `name` (on Windows also `name.exe` or `name.cmd`) in `dirs`.
pub fn find_program(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) { vec![format!("{name}.exe"), format!("{name}.cmd"), name.to_string()] } else { vec![name.to_string()] };
    dirs.iter().filter(|d| !d.as_os_str().is_empty()).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| is_file(p))
}

/// What to start for `program`: a path (with a folder in it) as given, a bare name the first
/// match in `dirs`, else the name itself (the system then says it is missing).
pub fn resolve_in(program: &str, dirs: &[PathBuf]) -> PathBuf {
    let has_dir = program.contains('/') || (cfg!(windows) && program.contains('\\'));
    if has_dir {
        return PathBuf::from(program);
    }
    find_program(program, dirs).unwrap_or_else(|| PathBuf::from(program))
}

/// `dirs` as a `PATH` value for a started program; `None` when they can't be joined (a folder
/// with the separator in its name), then the program keeps the app's own `PATH`.
pub fn path_value(dirs: &[PathBuf]) -> Option<OsString> {
    std::env::join_paths(dirs).ok()
}

/// A command for `program` that finds it like a terminal would: resolved through
/// [`search_dirs`], with them as its `PATH`.
pub fn command(program: &str) -> tokio::process::Command {
    let dirs = search_dirs();
    let mut c = tokio::process::Command::new(resolve_in(program, &dirs));
    if let Some(path) = path_value(&dirs) {
        c.env("PATH", path);
    }
    c
}

/// The folders [`search_dirs`] adds to `PATH`, shortened for a message (`~` for the home
/// folder). `PATH` itself can be long and says little, so a message names it only as „PATH“.
pub fn searched_for_message() -> String {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from);
    let shown: Vec<String> = with_install_dirs(Vec::new(), home.as_deref())
        .iter()
        .map(|d| match home.as_deref().and_then(|h| d.strip_prefix(h).ok()) {
            Some(rest) => format!("~/{}", rest.display()),
            None => d.display().to_string(),
        })
        .collect();
    format!("PATH, {}", shown.join(", "))
}

fn is_file(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aiscraft-programs-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The program is found in the first directory that has it; directories without it, empty
    /// entries and a directory of that name do not count.
    #[test]
    fn finds_the_program_file() {
        let base = temp("find");
        let (a, b, c) = (base.join("a"), base.join("b"), base.join("c"));
        for d in [&a, &b, &c] {
            std::fs::create_dir_all(d).unwrap();
        }
        // A directory called like the program is no program.
        std::fs::create_dir_all(a.join("claude")).unwrap();
        let file = if cfg!(windows) { "claude.exe" } else { "claude" };
        std::fs::write(c.join(file), b"#!/bin/sh\n").unwrap();
        let dirs = vec![PathBuf::new(), a.clone(), b.clone(), c.clone()];
        assert_eq!(find_program("claude", &dirs), Some(c.join(file)));
        assert_eq!(find_program("claude", &[a, b]), None);
        assert_eq!(find_program("gibtsnicht", &dirs), None);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A Dock-started app has only the system folders in `PATH`: the Claude installer's
    /// `~/.local/bin` still comes after them, before Homebrew, and nothing twice.
    #[test]
    fn install_folders_follow_the_path() {
        let home = PathBuf::from("/home/lehrkraft");
        let dirs = with_install_dirs(vec![PathBuf::from("/usr/bin"), PathBuf::new(), PathBuf::from("/usr/bin")], Some(&home));
        assert_eq!(dirs.first(), Some(&PathBuf::from("/usr/bin")));
        assert_eq!(dirs.get(1), Some(&home.join(".local").join("bin")));
        assert!(dirs.contains(&home.join(".claude").join("local")));
        assert_eq!(dirs.iter().filter(|d| *d == &PathBuf::from("/usr/bin")).count(), 1);
        assert!(!dirs.iter().any(|d| d.as_os_str().is_empty()));
        if !cfg!(windows) {
            assert!(dirs.contains(&PathBuf::from("/opt/homebrew/bin")));
        }
        // Without a home folder only the system's folders are added.
        assert!(with_install_dirs(vec![], None).iter().all(|d| !d.starts_with(&home)));
    }

    /// A bare name is resolved through the folders; a path is kept; an unknown name stays as it
    /// is, so the system's "not found" names it.
    #[test]
    fn resolves_names_not_paths() {
        let dir = temp("resolve");
        let file = if cfg!(windows) { "claude.exe" } else { "claude" };
        std::fs::write(dir.join(file), b"#!/bin/sh\n").unwrap();
        let dirs = vec![dir.clone()];
        assert_eq!(resolve_in("claude", &dirs), dir.join(file));
        assert_eq!(resolve_in("/opt/eigen/claude", &dirs), PathBuf::from("/opt/eigen/claude"));
        assert_eq!(resolve_in("gibtsnicht", &dirs), PathBuf::from("gibtsnicht"));
        let joined = path_value(&dirs).unwrap();
        assert_eq!(std::env::split_paths(&joined).collect::<Vec<_>>(), dirs);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
