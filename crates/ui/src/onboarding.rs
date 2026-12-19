//! The onboarding assistant: after the look (the welcome's first step) it asks which services
//! AIS.ChatCraft should talk to, sets up each chosen one in turn and ends with a summary where
//! the first service for new chats is picked. What runs on this computer already (the Claude
//! CLI, Ollama, LM Studio; `backend.detect`) and AIS.chat are ticked from the start. Every step
//! can be skipped, and the assistant starts again from Einstellungen › Dienste or with
//! `ui.show` `onboarding`. The engine does the work; this only shows and dispatches commands.

use aiscraft_core::BackendKind;
use aiscraft_engine::{BackendStatus, BackendView};
use egui::{RichText, Ui};
use serde_json::{Value, json};

use crate::app::AisCraftApp;
use crate::dialogs::{Dialog, file_name, kind_str, pick_key_file};
/// The CollabHub instance the assistant suggests.
const COLLABHUB_DEFAULT: &str = "https://collabhub.pansophia.de";

use crate::widgets::{accent_button, card, link_button, muted, small_muted, status_dot};

/// A service the assistant offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    AisChat,
    ClaudeAbo,
    ClaudeApi,
    OpenAi,
    Vertex,
    Ollama,
    LmStudio,
    /// Not a chat service: the CollabHub connector (documents, slides, whiteboards as apps).
    CollabHub,
}

/// What the assistant needs to know of a service.
struct Info {
    title: &'static str,
    about: &'static str,
    kind: BackendKind,
    base_url: &'static str,
    /// What is typed or picked to sign in.
    key: SignIn,
}

#[derive(PartialEq, Eq)]
enum SignIn {
    Nothing,
    ApiKey(&'static str),
    KeyFile,
    Browser,
    /// The address of an instance (CollabHub).
    Address,
}

impl Service {
    pub const ALL: [Service; 8] =
        [Service::AisChat, Service::ClaudeAbo, Service::ClaudeApi, Service::OpenAi, Service::Vertex, Service::Ollama, Service::LmStudio, Service::CollabHub];

    fn info(self) -> Info {
        match self {
            Service::AisChat => Info {
                title: "AIS.chat",
                about: "Mit dem Schulkonto (VIDIS, Schulkonto oder Microsoft 365): Assistenten, Charaktere, Lernszenarien und Bilder.",
                kind: BackendKind::AisChat,
                base_url: "https://app.ais-chat.schule",
                key: SignIn::Browser,
            },
            Service::ClaudeAbo => Info {
                title: "Claude (Abo)",
                about: "Dein claude.ai-Abo über die Claude CLI auf diesem Rechner. Nur Chat, ohne Werkzeuge.",
                kind: BackendKind::ClaudeCli,
                base_url: "claude",
                key: SignIn::Nothing,
            },
            Service::ClaudeApi => Info {
                title: "Claude (API)",
                about: "API-Schlüssel von console.anthropic.com, Abrechnung nach Verbrauch.",
                kind: BackendKind::Anthropic,
                base_url: "https://api.anthropic.com",
                key: SignIn::ApiKey("API-Schlüssel von console.anthropic.com"),
            },
            Service::OpenAi => Info {
                title: "OpenAI",
                about: "GPT-Modelle mit einem API-Schlüssel von platform.openai.com.",
                kind: BackendKind::OpenAi,
                base_url: "https://api.openai.com/v1",
                key: SignIn::ApiKey("API-Schlüssel von platform.openai.com"),
            },
            Service::Vertex => Info {
                title: "Google Vertex AI",
                about: "Claude und Gemini über ein Google-Cloud-Projekt, mit dem JSON-Schlüssel eines Dienstkontos.",
                kind: BackendKind::Vertex,
                base_url: "global",
                key: SignIn::KeyFile,
            },
            Service::Ollama => Info {
                title: "Ollama (lokal)",
                about: "Offene Modelle auf diesem Rechner. Nichts verlässt das Gerät, kein Schlüssel nötig.",
                kind: BackendKind::OpenAi,
                base_url: "http://127.0.0.1:11434/v1",
                key: SignIn::Nothing,
            },
            Service::LmStudio => Info {
                title: "LM Studio (lokal)",
                about: "Offene Modelle auf diesem Rechner. Nichts verlässt das Gerät, kein Schlüssel nötig.",
                kind: BackendKind::OpenAi,
                base_url: "http://127.0.0.1:1234/v1",
                key: SignIn::Nothing,
            },
            Service::CollabHub => Info {
                title: "CollabHub",
                about: "Gemeinsame Dokumente, Folien und Whiteboards aus CollabHub als Apps im Chat (ein Konnektor, kein Chat-Dienst).",
                kind: BackendKind::OpenAi,
                base_url: COLLABHUB_DEFAULT,
                key: SignIn::Address,
            },
        }
    }

    /// The backend that is this service already, if there is one (AIS.chat and the Claude CLI: any
    /// of their kind).
    fn existing(self, backends: &[BackendView]) -> Option<&BackendView> {
        if self == Service::CollabHub {
            return None;
        }
        let i = self.info();
        backends.iter().find(|b| {
            b.config.kind == i.kind
                && (matches!(i.kind, BackendKind::AisChat | BackendKind::ClaudeCli) || b.config.base_url.trim_end_matches('/') == i.base_url)
        })
    }
}

/// What `backend.detect` found on this computer.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub claude_cli: bool,
    /// Where the Claude CLI is; the app started from the Dock may not see the shell's `PATH`.
    pub claude_path: Option<String>,
    pub ollama: bool,
    pub lm_studio: bool,
}

impl Found {
    fn has(&self, s: Service) -> bool {
        match s {
            Service::ClaudeAbo => self.claude_cli,
            Service::Ollama => self.ollama,
            Service::LmStudio => self.lm_studio,
            _ => false,
        }
    }
}

/// Where the assistant stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Choose,
    /// Setting up `picked[n]`.
    Setup(usize),
    Summary,
}

#[derive(Debug, Clone)]
pub struct Onboarding {
    pub step: Step,
    /// The ticked services, in the order of [`Service::ALL`].
    pub picked: Vec<Service>,
    pub found: Found,
    /// The key typed in the current setup step; cleared when the step changes.
    pub secret: String,
    /// The AIS.chat sign-in of the current step was started.
    sent: bool,
    /// The CollabHub address; kept across steps.
    pub address: String,
}

impl AisCraftApp {
    /// The CollabHub connector, if one is set up (by name or address).
    fn collabhub(&self) -> Option<aiscraft_engine::ConnectorView> {
        self.state.connectors.iter().find(|c| c.name.eq_ignore_ascii_case("collabhub") || c.target.to_lowercase().contains("collabhub")).cloned()
    }

    /// Whether the service is set up already (AIS.chat: signed in once).
    fn set_up(&self, s: Service) -> bool {
        if s == Service::CollabHub {
            return self.collabhub().is_some();
        }
        s.existing(&self.state.backends).is_some_and(|b| b.has_secret || s != Service::AisChat)
    }

    /// The assistant at its first step, with what is here already ticked.
    pub(crate) fn onboarding(&self) -> Dialog {
        let found = match self.engine.call("backend.detect", json!({})) {
            Ok(v) => {
                let yes = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
                Found {
                    claude_cli: yes("claude_cli"),
                    claude_path: v.get("claude_cli_path").and_then(Value::as_str).map(str::to_string),
                    ollama: yes("ollama"),
                    lm_studio: yes("lm_studio"),
                }
            }
            Err(e) => {
                log::warn!("Dienste suchen: {}", e.message);
                Found::default()
            }
        };
        let picked = Service::ALL.into_iter().filter(|s| *s == Service::AisChat || found.has(*s) || self.set_up(*s)).collect();
        Dialog::Onboarding(Box::new(Onboarding {
            step: Step::Choose,
            picked,
            found,
            secret: String::new(),
            sent: false,
            address: COLLABHUB_DEFAULT.to_string(),
        }))
    }

    /// The dialog's body; returns whether it stays open.
    pub(crate) fn onboarding_body(&mut self, ui: &mut Ui, o: &mut Onboarding) -> bool {
        let t = self.tokens.clone();
        let mut keep = true;
        let mut go: Option<Step> = None;
        match o.step.clone() {
            Step::Choose => {
                ui.label(crate::theme::bold("Welche Dienste möchtest du nutzen?").size(24.0));
                ui.add_space(4.0);
                ui.label(muted(
                    &t,
                    "Wähle aus, womit AIS.ChatCraft chatten soll. Du kannst mehrere nehmen und später unter Einstellungen → Dienste weitere hinzufügen.",
                ));
                ui.add_space(12.0);
                // Compact rows, in a scroll area so small windows still reach „Weiter“.
                let max = (ui.ctx().content_rect().height() - 300.0).max(160.0);
                egui::ScrollArea::vertical().max_height(max).auto_shrink([false, true]).show(ui, |ui| {
                    for s in Service::ALL {
                        let info = s.info();
                        let mut on = o.picked.contains(&s);
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut on, RichText::new(info.title).strong()).changed() {
                                if on {
                                    o.picked.push(s);
                                    o.picked.sort_by_key(|p| Service::ALL.iter().position(|a| a == p));
                                } else {
                                    o.picked.retain(|p| *p != s);
                                }
                            }
                            if o.found.has(s) {
                                ui.label(RichText::new("auf diesem Rechner gefunden").small().color(t.success));
                            } else if self.set_up(s) {
                                ui.label(RichText::new("schon eingerichtet").small().color(t.success));
                            }
                        });
                        egui::Frame::new().inner_margin(egui::Margin { left: 28, ..Default::default() }).show(ui, |ui| {
                            ui.add(egui::Label::new(small_muted(&t, info.about)).wrap());
                        });
                        ui.add_space(6.0);
                    }
                });
                ui.label(small_muted(&t, "OpenRouter, die AIS.chat API und eigene Server findest du unter Einstellungen → Dienste."));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    let label = if o.picked.is_empty() { "Ohne Dienst weiter" } else { "Weiter" };
                    if accent_button(ui, &t, label).clicked() {
                        go = Some(if o.picked.is_empty() { Step::Summary } else { Step::Setup(0) });
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if link_button(ui, &t, "Später").clicked() {
                            keep = false;
                        }
                    });
                });
            }
            Step::Setup(n) => {
                let Some(&s) = o.picked.get(n) else {
                    o.step = Step::Summary;
                    return true;
                };
                let next = if n + 1 < o.picked.len() { Step::Setup(n + 1) } else { Step::Summary };
                let info = s.info();
                ui.label(small_muted(&t, format!("Dienst {} von {}", n + 1, o.picked.len())));
                ui.label(crate::theme::bold(info.title).size(24.0));
                ui.add_space(4.0);
                ui.add(egui::Label::new(muted(&t, info.about)).wrap());
                ui.add_space(12.0);
                let existing = s.existing(&self.state.backends).cloned();
                let hub = if s == Service::CollabHub { self.collabhub() } else { None };
                if let Some(c) = hub {
                    ui.label(RichText::new(format!("Schon eingerichtet: {}", c.target)).color(t.success));
                } else {
                    match (info.key, existing) {
                        (SignIn::Browser, Some(b)) => {
                            if matches!(b.status, BackendStatus::Ready { .. }) {
                                ui.label(RichText::new("Du bist bei AIS.chat angemeldet.").color(t.success));
                            } else {
                                let (mut id, mut sent) = (b.config.id.clone(), o.sent);
                                // „Abbrechen“ there skips the step; a finished sign-in goes on.
                                if !self.login_body(ui, &mut id, &mut o.secret, &mut sent) {
                                    go = Some(next.clone());
                                }
                                o.sent = sent;
                            }
                        }
                        (_, Some(_)) => {
                            ui.label(RichText::new("Schon eingerichtet.").color(t.success));
                        }
                        (SignIn::Browser, None) => {
                            if accent_button(ui, &t, "AIS.chat hinzufügen").clicked() {
                                self.run("backend.add", json!({"kind": kind_str(info.kind), "base_url": info.base_url}));
                            }
                        }
                        (key, None) => {
                            if s == Service::ClaudeAbo && !o.found.claude_cli {
                                ui.add(
                                egui::Label::new(RichText::new(
                                    "Die Claude CLI wurde auf diesem Rechner nicht gefunden. Installiere sie (claude.ai/download) und melde dich im Terminal mit „claude auth login“ an; danach klappt es hier.",
                                ).color(t.warning))
                                .wrap(),
                            );
                                ui.add_space(6.0);
                            } else if s == Service::ClaudeAbo {
                                ui.label(small_muted(&t, "Gefunden. Falls noch nicht geschehen: im Terminal einmal „claude auth login“."));
                                ui.add_space(6.0);
                            }
                            let mut add = None;
                            match key {
                                SignIn::ApiKey(hint) => {
                                    let label = ui.label("API-Schlüssel");
                                    ui.add(egui::TextEdit::singleline(&mut o.secret).password(true).hint_text(hint).desired_width(f32::INFINITY))
                                        .labelled_by(label.id);
                                    ui.label(small_muted(&t, "Der Schlüssel liegt danach im Schlüsselbund des Systems."));
                                    ui.add_space(8.0);
                                    let ok = !o.secret.trim().is_empty();
                                    if ui.add_enabled(ok, egui::Button::new(RichText::new("Hinzufügen").color(t.on_accent).strong()).fill(t.accent)).clicked()
                                    {
                                        add = Some(json!({"kind": kind_str(info.kind), "base_url": info.base_url, "secret": o.secret.trim()}));
                                    }
                                }
                                SignIn::Address => {
                                    let label = ui.label("Adresse deiner CollabHub-Instanz");
                                    ui.add(egui::TextEdit::singleline(&mut o.address).desired_width(f32::INFINITY)).labelled_by(label.id);
                                    ui.label(small_muted(
                                        &t,
                                        "Du meldest dich im Browser bei CollabHub an und erlaubst AIS.ChatCraft den Zugriff (#231); die Anmeldung liegt im Schlüsselbund.",
                                    ));
                                    ui.add_space(8.0);
                                    let url = o.address.trim().trim_end_matches('/');
                                    let ok = url.starts_with("https://") || url.starts_with("http://");
                                    if ui
                                        .add_enabled(ok, egui::Button::new(RichText::new("Im Browser anmelden").color(t.on_accent).strong()).fill(t.accent))
                                        .clicked()
                                    {
                                        self.run("connector.connect", json!({"entry": "collabhub", "url": url, "name": "CollabHub"}));
                                        go = Some(next.clone());
                                    }
                                }
                                SignIn::KeyFile => {
                                    ui.label(small_muted(&t, "Google Cloud Console › IAM › Dienstkonten › Schlüssel › JSON (Rolle „Vertex AI User“)."));
                                    ui.add_space(8.0);
                                    if accent_button(ui, &t, "JSON-Datei wählen …").clicked()
                                        && let Some(path) = pick_key_file()
                                    {
                                        o.secret = file_name(&path);
                                        add = Some(json!({"kind": kind_str(info.kind), "base_url": info.base_url, "key_file": path}));
                                    }
                                }
                                SignIn::Nothing | SignIn::Browser => {
                                    if accent_button(ui, &t, "Hinzufügen").clicked() {
                                        let base_url =
                                            if s == Service::ClaudeAbo { o.found.claude_path.as_deref().unwrap_or(info.base_url) } else { info.base_url };
                                        add = Some(json!({"kind": kind_str(info.kind), "base_url": base_url}));
                                    }
                                }
                            }
                            if let Some(params) = add {
                                self.run("backend.add", params);
                                go = Some(next.clone());
                            }
                        }
                    }
                }
                ui.add_space(18.0);
                ui.horizontal(|ui| {
                    let done = self.collabhub().is_some() && s == Service::CollabHub
                        || s.existing(&self.state.backends).is_some_and(|b| s != Service::AisChat || matches!(b.status, BackendStatus::Ready { .. }));
                    if done {
                        if accent_button(ui, &t, "Weiter").clicked() {
                            go = Some(next.clone());
                        }
                    } else if ui.button("Überspringen").clicked() {
                        go = Some(next.clone());
                    }
                    if link_button(ui, &t, "Zurück").clicked() {
                        go = Some(if n == 0 { Step::Choose } else { Step::Setup(n - 1) });
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if link_button(ui, &t, "Später").clicked() {
                            keep = false;
                        }
                    });
                });
            }
            Step::Summary => {
                ui.label(crate::theme::bold("Alles bereit").size(24.0));
                ui.add_space(4.0);
                ui.label(muted(
                    &t,
                    "Diese Dienste kennt AIS.ChatCraft jetzt. Neue Chats starten mit dem gewählten; im Chat lässt sich das Modell jederzeit wechseln.",
                ));
                ui.add_space(12.0);
                let chosen = self.state.selection.backend_id.clone();
                for b in self.state.backends.clone() {
                    card(&t).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (color, text) = match &b.status {
                                BackendStatus::Ready { .. } => (t.success, "bereit".to_string()),
                                BackendStatus::Checking | BackendStatus::Unknown => (t.warning, "wird geprüft …".to_string()),
                                BackendStatus::Failed { message } | BackendStatus::SignedOut { message } => (t.danger, message.clone()),
                            };
                            status_dot(ui, color);
                            let model = b
                                .config
                                .default_model
                                .clone()
                                .filter(|m| b.models.iter().any(|x| &x.id == m))
                                .or_else(|| b.models.first().map(|m| m.id.clone()));
                            let usable = matches!(b.status, BackendStatus::Ready { .. }) && model.is_some();
                            let selected = b.config.id == chosen;
                            let label = RichText::new(&b.config.name).strong();
                            if usable {
                                if ui.radio(selected, label).clicked()
                                    && let Some(model) = model
                                {
                                    self.run("chat.select_model", json!({"backend": b.config.id, "model": model}));
                                }
                            } else {
                                ui.label(label);
                            }
                            ui.add(egui::Label::new(small_muted(&t, text)).truncate());
                        });
                    });
                    ui.add_space(4.0);
                }
                if let Some(c) = self.collabhub() {
                    card(&t).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let (color, text) = match c.status.as_str() {
                                "connected" => (t.success, "verbunden".to_string()),
                                "connecting" => (t.warning, "verbindet …".to_string()),
                                _ => (t.danger, c.error.clone().unwrap_or_else(|| "nicht verbunden".into())),
                            };
                            status_dot(ui, color);
                            ui.label(RichText::new("CollabHub (Konnektor)").strong());
                            ui.add(egui::Label::new(small_muted(&t, text)).truncate());
                        });
                    });
                }
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    if accent_button(ui, &t, "Los geht’s").clicked() {
                        keep = false;
                    }
                    if link_button(ui, &t, "Zurück").clicked() {
                        go = Some(if o.picked.is_empty() { Step::Choose } else { Step::Setup(o.picked.len() - 1) });
                    }
                });
            }
        }
        if let Some(step) = go {
            o.step = step;
            o.secret.clear();
            o.sent = false;
        }
        keep
    }
}
