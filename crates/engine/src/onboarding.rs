//! The onboarding assistant's look around (`backend.detect`): which services can work on this
//! computer without asking anything. The Claude CLI is found by its program file (on `PATH` and
//! where its installer puts it; nothing is started), Ollama and LM Studio by a short TCP connect
//! to their usual local ports. Nothing leaves the computer; the UI uses the answer to tick the
//! services that are there already.

use std::path::{Path, PathBuf};
use std::time::Duration;

use aiscraft_core::Result;
use serde_json::{Value, json};

use crate::Ctx;
use crate::commands::CommandSpec;

/// Local servers get this long to accept a connection; they are on this computer or not at all.
const PROBE: Duration = Duration::from_millis(300);
/// Ollama's and LM Studio's usual ports (the addresses of their presets).
const OLLAMA_PORT: u16 = 11434;
const LM_STUDIO_PORT: u16 = 1234;

pub(crate) static COMMANDS: &[CommandSpec] = &[CommandSpec {
    id: "backend.detect",
    label: "Dienste auf diesem Rechner suchen",
    group: "Backends",
    shortcut: None,
    params: "keine. Antwort: claude_cli, ollama, lm_studio (jeweils true, wenn gefunden), claude_cli_path (Pfad der Claude CLI oder null)",
    palette: false,
    run: |c, p| Box::pin(detect(c, p)),
}];

async fn detect(_c: Ctx, _p: Value) -> Result<Value> {
    let (ollama, lm_studio) = tokio::join!(listening(OLLAMA_PORT), listening(LM_STUDIO_PORT));
    let claude = find_program("claude", &search_dirs());
    Ok(json!({
        "claude_cli": claude.is_some(),
        "claude_cli_path": claude.map(|p| p.to_string_lossy().into_owned()),
        "ollama": ollama,
        "lm_studio": lm_studio,
    }))
}

/// Whether something on this computer accepts connections on `port`.
async fn listening(port: u16) -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    matches!(tokio::time::timeout(PROBE, tokio::net::TcpStream::connect(addr)).await, Ok(Ok(_)))
}

/// `PATH`, then where the Claude installer and Homebrew put programs (a desktop app started from
/// the Dock does not see the shell's `PATH`).
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from) {
        dirs.push(home.join(".local").join("bin"));
        dirs.push(home.join(".claude").join("local"));
        dirs.push(home.join(".npm-global").join("bin"));
    }
    dirs.push(PathBuf::from("/opt/homebrew/bin"));
    dirs.push(PathBuf::from("/usr/local/bin"));
    dirs
}

/// The first file called `name` (on Windows also `name.exe` or `name.cmd`) in `dirs`.
pub(crate) fn find_program(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) { vec![format!("{name}.exe"), format!("{name}.cmd"), name.to_string()] } else { vec![name.to_string()] };
    dirs.iter().filter(|d| !d.as_os_str().is_empty()).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| is_file(p))
}

fn is_file(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The program is found in the first directory that has it; directories without it, empty
    /// entries and a directory of that name do not count.
    #[test]
    fn finds_the_program_file() {
        let base = std::env::temp_dir().join(format!("aiscraft-detect-{}", std::process::id()));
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
}
