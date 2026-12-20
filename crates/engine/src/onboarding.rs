//! The onboarding assistant's look around (`backend.detect`): which services can work on this
//! computer without asking anything. The Claude CLI is found by its program file (on `PATH` and
//! where its installer puts it; nothing is started), Ollama and LM Studio by a short TCP connect
//! to their usual local ports. Nothing leaves the computer; the UI uses the answer to tick the
//! services that are there already.

use aiscraft_backends::programs::{find_program, search_dirs};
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
