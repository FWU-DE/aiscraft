use aiscraft_core::{BackendKind, MemoryArea, Project};
use aiscraft_engine::BackendStatus;
use egui::{Id, RichText, Ui};
use serde_json::{Value, json};

use crate::app::AisCraftApp;
use crate::widgets::{accent_button, card, dialog_frame, link_button, muted, small_muted, status_dot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Backends,
    Connectors,
    Schedules,
    Skills,
    Vault,
    Privacy,
    Usage,
    Memory,
    Appearance,
    About,
}

impl SettingsTab {
    /// The part `app.settings` names (`aiscraft_engine::SETTINGS_TABS`).
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "backends" => SettingsTab::Backends,
            "connectors" => SettingsTab::Connectors,
            "schedules" => SettingsTab::Schedules,
            "skills" => SettingsTab::Skills,
            "vault" => SettingsTab::Vault,
            "privacy" => SettingsTab::Privacy,
            "usage" => SettingsTab::Usage,
            "memory" => SettingsTab::Memory,
            "appearance" => SettingsTab::Appearance,
            "about" => SettingsTab::About,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone)]
pub enum Dialog {
    /// First the look; `look_only` for people who are set up already (shown once after the
    /// update that brought the new looks), else the sign-in follows.
    Welcome {
        look_only: bool,
    },
    /// The welcome's second part: the onboarding assistant (which services, each set up, summary).
    Onboarding(Box<crate::onboarding::Onboarding>),
    Login {
        backend_id: String,
        secret: String,
        sent: bool,
    },
    AddBackend {
        preset: usize,
        name: String,
        base_url: String,
        secret: String,
    },
    Settings {
        tab: SettingsTab,
        new_note: String,
    },
    AddSchedule {
        title: String,
        prompt: String,
        when: String,
        recurring: bool,
        watch: bool,
    },
    /// A paused schedule's instructions to check and save (#227).
    CheckSchedule {
        id: String,
        title: String,
        prompt: String,
    },
    EditSkill {
        id: Option<String>,
        title: String,
        when: String,
        steps: String,
    },
    /// „Vorgehen einfügen“ (#193): pasted text, then how it will be kept before saving.
    PasteSkill {
        text: String,
        /// Title, „when“ and steps as `skill.parse` read them.
        preview: Option<(String, String, String)>,
        error: Option<String>,
    },
    /// „Frühere Fassungen“ of one learned skill (#148), each with „Wiederherstellen“.
    SkillHistory {
        id: String,
    },
    AddVault {
        name: String,
        username: String,
        password: String,
        totp: String,
        url: String,
    },
    /// An app of the catalog being set up (#26): its fields as typed, and whether it may write.
    ConnectApp {
        entry: String,
        values: std::collections::BTreeMap<String, String>,
        write: bool,
    },
    AddConnector {
        name: String,
        command: String,
        env: String,
        url: String,
        headers: String,
        http: bool,
    },
    Project {
        id: Option<String>,
        name: String,
        instructions: String,
        /// The class lists the project names (#146), as chosen in the dialog.
        class_lists: Vec<String>,
    },
    /// A bot to create or edit (#199).
    Bot {
        id: Option<String>,
        name: String,
        instructions: String,
        color: String,
        backend: String,
        model: String,
    },
    Rename {
        id: String,
        title: String,
    },
    RenameArtifact {
        id: String,
        title: String,
    },
    Confirm {
        text: String,
        command: String,
        params: Value,
    },
    /// Templates, connector results, research (#37, #53, #54).
    Know(crate::know::KnowDialog),
    /// A connector package or plug-in before it is installed (#43, #28): its settings as typed.
    Install {
        id: String,
        values: std::collections::BTreeMap<String, String>,
    },
    /// Chats from claude.ai or ChatGPT (#42).
    ImportChats,
    /// „Teilen“ (#60): the two ways, live together or a copy as a file.
    Share {
        id: String,
        way: Option<crate::share::ShareWay>,
    },
    /// „Mit Code beitreten“ (#60), outside the share dialog.
    Join {
        code: String,
    },
    /// Chats into the trash (#77): what stays in AIS.chat, and its yes to delete there too.
    DeleteChats(crate::archive_view::DeleteChats),
    /// Chats out of the trash for good, or the whole trash (#77).
    PurgeChats(crate::archive_view::PurgeChats),
    /// The optional H5P player (#62): what it is, size, source and licence, load or remove it.
    /// `artifact` is the H5P content to show once it is there.
    H5pPlayer {
        artifact: String,
    },
    /// Quitting while something would stop (#149): what stops, then the person decides.
    Quit {
        stops: Vec<String>,
    },
    /// The setup of „Namen schützen“ (#73), step by step.
    PrivacySetup(Box<crate::privacy_setup::PrivacySetup>),
    /// „Neu in Version X“ (#153): the notes in the state's `whats_new`.
    WhatsNew,
}

/// Ready-made backends: (label, kind, base URL, needs a key, hint).
pub const PRESETS: &[(&str, BackendKind, &str, bool, &str)] = &[
    (
        "Claude (Abo)",
        BackendKind::ClaudeCli,
        "claude",
        false,
        "Nutzt dein claude.ai-Abo über die lokale Claude-CLI (vorher `claude auth login`). Ohne Werkzeuge, nur Chat.",
    ),
    ("Claude (API)", BackendKind::Anthropic, "https://api.anthropic.com", true, "API-Schlüssel von console.anthropic.com, Abrechnung nach Verbrauch"),
    (
        "Google Vertex AI",
        BackendKind::Vertex,
        "global",
        true,
        "Claude und Gemini über dein Google-Cloud-Projekt. Anmeldung mit dem JSON-Schlüssel eines Dienstkontos (Rolle „Vertex AI User“); welche Modelle freigeschaltet sind, prüft AIS.ChatCraft selbst.",
    ),
    ("OpenAI", BackendKind::OpenAi, "https://api.openai.com/v1", true, "API-Schlüssel von platform.openai.com"),
    (
        "AIS.chat API",
        BackendKind::OpenAi,
        "https://api.ais-chat.schule/v1",
        true,
        "API-Schlüssel aus dem AIS.chat-Admin; eigener Verlauf, getrennt von der Web-App",
    ),
    ("Ollama (lokal)", BackendKind::OpenAi, "http://127.0.0.1:11434/v1", false, "Läuft auf diesem Rechner, kein Schlüssel nötig"),
    ("LM Studio (lokal)", BackendKind::OpenAi, "http://127.0.0.1:1234/v1", false, "Läuft auf diesem Rechner, kein Schlüssel nötig"),
    ("OpenRouter", BackendKind::OpenAi, "https://openrouter.ai/api/v1", true, "Ein Schlüssel für viele Modelle"),
    ("AIS.chat (weitere Instanz)", BackendKind::AisChat, "https://app.ais-chat.schule", true, "Anmeldung über die Web-Sitzung"),
    ("Eigener OpenAI-kompatibler Server", BackendKind::OpenAi, "https://", false, "vLLM, LiteLLM, LocalAI …"),
    (
        "AG-UI-Agent",
        BackendKind::AgUi,
        "http://127.0.0.1:8000/",
        false,
        "Ein Agent mit AG-UI-Schnittstelle (LangGraph, CrewAI, Mastra, Pydantic AI, Google ADK, Claude Agent SDK …). Adresse = Endpunkt des Agenten. Er bekommt dieselben Werkzeuge und Rückfragen wie ein Modell.",
    ),
];

pub(crate) fn kind_str(k: BackendKind) -> &'static str {
    match k {
        BackendKind::AisChat => "ais_chat",
        BackendKind::OpenAi => "openai",
        BackendKind::Anthropic => "anthropic",
        BackendKind::ClaudeCli => "claude_cli",
        BackendKind::Vertex => "vertex",
        BackendKind::AgUi => "ag_ui",
    }
}

/// Ask for the service account key of Vertex AI (a JSON file). The engine reads it.
pub(crate) fn pick_key_file() -> Option<String> {
    rfd::FileDialog::new().set_title("Dienstkonto-Schlüssel (JSON) wählen").add_filter("JSON-Schlüssel", &["json"]).pick_file().map(|p| p.display().to_string())
}

/// The file name of a chosen key, for the dialog.
pub(crate) fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
}

impl Dialog {
    pub fn settings() -> Self {
        Dialog::Settings { tab: SettingsTab::Backends, new_note: String::new() }
    }
    pub fn login(id: &str) -> Self {
        Dialog::Login { backend_id: id.to_string(), secret: String::new(), sent: false }
    }
    pub fn add_backend() -> Self {
        let (label, url) = PRESETS.first().map(|p| (p.0, p.2)).unwrap_or(("", "https://"));
        Dialog::AddBackend { preset: 0, name: label.into(), base_url: url.into(), secret: String::new() }
    }
    pub fn project(p: Option<&Project>) -> Self {
        Dialog::Project {
            id: p.map(|p| p.id.clone()),
            name: p.map(|p| p.name.clone()).unwrap_or_default(),
            instructions: p.map(|p| p.instructions.clone()).unwrap_or_default(),
            class_lists: p.map(|p| p.class_lists.clone()).unwrap_or_default(),
        }
    }
}

/// How to contribute (bug reports, ideas, code), linked from the About tab and the manual.
const CONTRIBUTING_URL: &str = "https://github.com/FWU-DE/aiscraft/blob/main/CONTRIBUTING.md";
const ISSUES_URL: &str = "https://github.com/FWU-DE/aiscraft/issues/new";

/// AIS.ChatCraft is not made by the AIS.chat team: said in the welcome, under "Über" and in the
/// handbook.
pub(crate) const COMMUNITY_NOTICE: &str = "AIS.ChatCraft ist kein offizielles Werkzeug des AIS.chat-Teams, sondern ein Community-Experiment. Es nutzt AIS.chat über die Web-App; Funktionen können sich ändern oder ausfallen.";

/// The notice as a calm info box with the link for feedback.
pub(crate) fn community_notice(ui: &mut Ui, t: &crate::theme::Tokens) {
    egui::Frame::new()
        .fill(t.opaque(t.accent_soft))
        .corner_radius(egui::CornerRadius::same(t.control_radius()))
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(crate::icons::Icon::Info.text(17.0).color(t.accent_ink));
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(RichText::new(COMMUNITY_NOTICE).color(t.accent_ink)).wrap());
                    ui.hyperlink_to(RichText::new("Rückmeldung und Ideen auf GitHub").color(t.link), ISSUES_URL).on_hover_text(ISSUES_URL);
                });
            });
        });
}

/// Space kept free between a dialog and the window edge, above and below.
const DIALOG_SCREEN_GAP: f32 = 24.0;

impl AisCraftApp {
    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        self.sync_install_dialog();
        let Some(mut dialog) = self.dialog.take() else { return };
        let mut keep = true;
        let mut x_clicked = false;
        let settings = matches!(dialog, Dialog::Settings { .. });
        let frame = if settings { dialog_frame(ctx, &self.tokens).inner_margin(egui::Margin::ZERO) } else { dialog_frame(ctx, &self.tokens) };
        let modal = egui::Modal::new(Id::unique("dialog")).frame(frame).backdrop_color(self.tokens.overlay).show(ctx, |ui| {
            ui.set_width(match dialog {
                Dialog::Settings { .. } => (ctx.content_rect().width() - 48.0).clamp(600.0, 940.0),
                Dialog::Welcome { .. } | Dialog::PrivacySetup(_) => 640.0,
                Dialog::Login { .. } => 520.0,
                Dialog::Onboarding(_) => 600.0,
                Dialog::Install { .. } | Dialog::Share { .. } | Dialog::SkillHistory { .. } | Dialog::PasteSkill { .. } | Dialog::WhatsNew => 600.0,
                _ => 460.0,
            });
            let content = ui.max_rect();
            keep = self.dialog_body(ui, &mut dialog);
            // Every dialog closes with an X in its corner (Settings draws its own in the header),
            // as with Esc or a click beside it.
            if !settings {
                x_clicked = crate::widgets::corner_close(ui, &self.tokens, content);
            }
        });
        if modal.should_close() || x_clicked {
            // Esc or a click beside the setup of „Namen schützen“ is „Einrichtung abbrechen“.
            if let (true, Dialog::PrivacySetup(s)) = (keep, &dialog) {
                self.privacy_setup_cancel(s);
            }
            keep = false;
        }
        // The look question shows once: picking, going on or closing all count.
        if matches!(dialog, Dialog::Onboarding(_) | Dialog::Login { .. }) || (!keep && matches!(dialog, Dialog::Welcome { .. })) {
            self.mark_look_chosen();
        }
        // „Neu in Version X“ closed in any way: seen, it does not come again.
        if !keep && matches!(dialog, Dialog::WhatsNew) {
            self.whats_new_closed();
        }
        if keep && self.dialog.is_none() {
            self.dialog = Some(dialog);
        }
    }

    /// Remember that the look was chosen, so the question does not come again.
    pub(crate) fn mark_look_chosen(&self) {
        if !self.state.settings.look_chosen {
            self.run("settings.set", json!({"key": "look_chosen", "value": true}));
        }
    }

    /// Returns whether the dialog stays open.
    fn dialog_body(&mut self, ui: &mut Ui, dialog: &mut Dialog) -> bool {
        let t = self.tokens.clone();
        match dialog {
            Dialog::Welcome { look_only } => {
                let look_only = *look_only;
                ui.label(crate::theme::bold(if look_only { "AIS.ChatCraft sieht jetzt neu aus" } else { "Willkommen bei AIS.ChatCraft" }).size(26.0));
                ui.add_space(4.0);
                ui.label(muted(
                    &t,
                    if look_only {
                        "Such dir aus, wie es aussehen soll. Du kannst es jederzeit unter Einstellungen → Darstellung ändern."
                    } else {
                        "Chatten mit AIS.chat und anderen KI-Diensten. Zuerst: Wie soll AIS.ChatCraft aussehen? Das lässt sich später unter Einstellungen → Darstellung ändern."
                    },
                ));
                ui.add_space(12.0);
                community_notice(ui, &t);
                ui.add_space(16.0);
                self.look_cards(ui, true);
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label(crate::theme::semibold("Farbschema"));
                    ui.add_space(8.0);
                    self.mode_picker(ui);
                });
                ui.add_space(20.0);
                let mut keep = true;
                let mut next = None;
                ui.horizontal(|ui| {
                    if look_only {
                        if accent_button(ui, &t, "Fertig").clicked() {
                            keep = false;
                        }
                    } else {
                        if accent_button(ui, &t, "Weiter").clicked() {
                            next = Some(self.onboarding());
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if link_button(ui, &t, "Später").clicked() {
                                keep = false;
                            }
                        });
                    }
                });
                if let Some(n) = next {
                    *dialog = n;
                }
                keep
            }
            Dialog::Onboarding(o) => self.onboarding_body(ui, o),
            Dialog::Login { backend_id, secret, sent } => self.login_body(ui, backend_id, secret, sent),
            Dialog::AddBackend { preset, name, base_url, secret } => {
                ui.heading("Dienst hinzufügen");
                ui.add_space(6.0);
                egui::ComboBox::from_id_salt("preset").width(ui.available_width()).selected_text(PRESETS.get(*preset).map(|p| p.0).unwrap_or("")).show_ui(
                    ui,
                    |ui| {
                        for (i, p) in PRESETS.iter().enumerate() {
                            if ui.selectable_label(*preset == i, p.0).clicked() {
                                *preset = i;
                                *name = p.0.trim_end_matches(" (lokal)").to_string();
                                *base_url = p.2.to_string();
                                // A key typed for one service never goes to another.
                                secret.clear();
                            }
                        }
                    },
                );
                let Some(&(_, kind, _, needs_key, hint)) = PRESETS.get(*preset) else { return false };
                ui.label(small_muted(&t, hint));
                ui.add_space(6.0);
                egui::Grid::new("add-backend").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(name).desired_width(300.0));
                    ui.end_row();
                    ui.label(match kind {
                        BackendKind::ClaudeCli => "Programm",
                        BackendKind::Vertex => "Region",
                        _ => "Adresse",
                    });
                    ui.add(egui::TextEdit::singleline(base_url).hint_text("global").desired_width(300.0));
                    ui.end_row();
                    if kind == BackendKind::Vertex {
                        // The path of the key file; the engine reads and checks it.
                        ui.label("Schlüsseldatei");
                        ui.horizontal(|ui| {
                            if ui.button("JSON-Datei wählen …").clicked()
                                && let Some(path) = pick_key_file()
                            {
                                *secret = path;
                            }
                            ui.label(small_muted(&t, if secret.is_empty() { "keine gewählt".to_string() } else { file_name(secret) }));
                        });
                        ui.end_row();
                    } else if !matches!(kind, BackendKind::AisChat | BackendKind::ClaudeCli) {
                        ui.label(if needs_key { "API-Schlüssel" } else { "Schlüssel (optional)" });
                        ui.add(egui::TextEdit::singleline(secret).password(true).desired_width(300.0));
                        ui.end_row();
                    }
                });
                ui.add_space(10.0);
                let mut keep = true;
                ui.horizontal(|ui| {
                    let ok = !base_url.trim().is_empty() && (!needs_key || !secret.trim().is_empty() || kind == BackendKind::AisChat);
                    if ui.add_enabled(ok, egui::Button::new("Hinzufügen")).clicked() {
                        let key = if kind == BackendKind::Vertex { "key_file" } else { "secret" };
                        self.run("backend.add", json!({"kind": kind_str(kind), "name": name, "base_url": base_url, key: secret}));
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                ui.label(small_muted(&t, "Schlüssel liegen im Schlüsselbund des Systems, nie in der Datenbank."));
                keep
            }
            Dialog::Settings { tab, new_note } => self.settings_body(ui, tab, new_note),
            Dialog::Project { id, name, instructions, class_lists } => {
                ui.heading(if id.is_some() { "Projekt bearbeiten" } else { "Neues Projekt" });
                ui.add_space(6.0);
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(name).hint_text("z. B. Biologie 7b").desired_width(f32::INFINITY));
                ui.add_space(6.0);
                ui.label("Anweisungen für jeden Chat im Projekt");
                ui.add(
                    egui::TextEdit::multiline(instructions)
                        .hint_text("z. B. Antworte für Siebtklässler, kurz und mit Beispielen aus dem Alltag.")
                        .desired_rows(6)
                        .desired_width(f32::INFINITY),
                );
                ui.label(small_muted(
                    &t,
                    "Gehen als Systemanweisung mit. An AIS.chat (auch mit Assistenten oder Lernszenarien) nur, wenn du unter „Quellen“ zustimmst: dann oben in der ersten Nachricht.",
                ));
                if let Some(pid) = id.clone() {
                    self.project_knowledge(ui, &pid);
                    self.project_class_lists(ui, &pid, class_lists);
                    self.project_hub_link(ui, &pid);
                } else {
                    ui.add_space(6.0);
                    ui.label(small_muted(&t, "Dateien und Klassenlisten fügst du nach dem Speichern hinzu (Rechtsklick auf das Projekt › Bearbeiten)."));
                }
                ui.add_space(8.0);
                let mut keep = true;
                ui.horizontal(|ui| {
                    if ui.add_enabled(!name.trim().is_empty(), egui::Button::new("Speichern")).clicked() {
                        match id {
                            Some(id) => {
                                self.run("project.update", json!({"id": id, "name": name, "instructions": instructions}));
                                let before = self.state.projects.iter().find(|p| &p.id == id).map(|p| p.class_lists.clone()).unwrap_or_default();
                                if before != *class_lists {
                                    self.run("privacy.project_lists", json!({"project": id, "lists": class_lists}));
                                }
                            }
                            None => self.run("project.create", json!({"name": name, "instructions": instructions})),
                        }
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::Bot { id, name, instructions, color, backend, model } => {
                let id = id.clone();
                self.bot_dialog_body(ui, &id, name, instructions, color, backend, model)
            }
            Dialog::CheckSchedule { id, title, prompt } => {
                ui.heading(format!("Auftrag prüfen: {title}"));
                ui.add_space(4.0);
                let why = aiscraft_engine::schedule_incomplete(prompt);
                ui.add(egui::Label::new(small_muted(&t, why.unwrap_or("Der Auftrag sieht vollständig aus. Speichern setzt den Zeitplan fort."))).wrap());
                ui.add_space(4.0);
                ui.add(egui::TextEdit::multiline(prompt).desired_rows(6).desired_width(f32::INFINITY));
                ui.add_space(8.0);
                let mut keep = true;
                ui.horizontal(|ui| {
                    if ui.add_enabled(why.is_none(), egui::Button::new("Speichern und fortsetzen")).clicked() {
                        self.run("schedule.update", json!({"id": id, "prompt": prompt}));
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::Rename { id, title } => {
                ui.heading("Chat umbenennen");
                let r = ui.add(egui::TextEdit::singleline(title).desired_width(f32::INFINITY));
                r.request_focus();
                let mut keep = true;
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    if (ui.button("Speichern").clicked() || enter) && !title.trim().is_empty() {
                        self.run("chat.rename", json!({"id": id, "title": title}));
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::Install { id, values } => {
                let id = id.clone();
                self.install_body(ui, &id, values)
            }
            Dialog::ConnectApp { entry, values, write } => {
                let entry = entry.clone();
                self.connect_app_body(ui, &entry, values, write)
            }
            Dialog::H5pPlayer { artifact } => {
                let artifact = artifact.clone();
                self.h5p_player_body(ui, &artifact)
            }
            Dialog::AddConnector { name, command, env, url, headers, http } => {
                ui.heading("Konnektor hinzufügen");
                ui.add_space(4.0);
                let presets = aiscraft_engine::connector_presets();
                if !presets.is_empty() {
                    ui.label(small_muted(&t, "Vorlagen"));
                    ui.horizontal_wrapped(|ui| {
                        for (label, pname, cmdline) in &presets {
                            if ui.button(label).on_hover_text(cmdline).clicked() {
                                *http = false;
                                *name = pname.clone();
                                *command = cmdline.clone();
                            }
                        }
                    });
                    ui.add_space(6.0);
                }
                ui.horizontal(|ui| {
                    ui.selectable_value(http, false, "Programm (lokal)");
                    ui.selectable_value(http, true, "Adresse (entfernt)");
                });
                egui::Grid::new("add-conn").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(name).hint_text("z. B. Dateien").desired_width(320.0));
                    ui.end_row();
                    if *http {
                        ui.label("URL");
                        ui.add(egui::TextEdit::singleline(url).hint_text("https://…/mcp").desired_width(320.0));
                        ui.end_row();
                        ui.label("Header");
                        ui.add(egui::TextEdit::multiline(headers).hint_text("Authorization: Bearer …").desired_rows(2).desired_width(320.0));
                        ui.end_row();
                    } else {
                        ui.label("Befehl");
                        ui.add(
                            egui::TextEdit::singleline(command).hint_text("npx -y @modelcontextprotocol/server-filesystem ~/Dokumente").desired_width(320.0),
                        );
                        ui.end_row();
                        ui.label("Umgebung");
                        ui.add(egui::TextEdit::multiline(env).hint_text("SCHLÜSSEL=Wert (eine pro Zeile)").desired_rows(2).desired_width(320.0));
                        ui.end_row();
                    }
                });
                ui.label(small_muted(&t, "Lesende Werkzeuge laufen direkt, alles andere fragt vorher. Die Vorlagen brauchen Node (npx) bzw. uv (uvx). Zugangsdaten liegen im Schlüsselbund."));
                ui.add_space(8.0);
                let mut keep = true;
                ui.horizontal(|ui| {
                    let ok = !name.trim().is_empty() && if *http { !url.trim().is_empty() } else { !command.trim().is_empty() };
                    if ui.add_enabled(ok, egui::Button::new("Verbinden")).clicked() {
                        if *http {
                            self.run("connector.add", json!({"name": name, "url": url, "headers": headers}));
                        } else {
                            self.run("connector.add", json!({"name": name, "command": command, "env": env}));
                        }
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::AddSchedule { title, prompt, when, recurring, watch } => {
                ui.heading("Zeitplan anlegen");
                ui.horizontal(|ui| {
                    if ui.selectable_label(*recurring, "Wiederkehrend").clicked() && !*recurring {
                        *recurring = true;
                        *when = "0 7 * * 1-5".into();
                    }
                    if ui.selectable_label(!*recurring, "Einmalig").clicked() && *recurring {
                        *recurring = false;
                        *when = "morgen 7:30".into();
                    }
                });
                egui::Grid::new("add-sched").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                    ui.label("Titel");
                    ui.add(egui::TextEdit::singleline(title).hint_text("z. B. Morgenüberblick").desired_width(320.0));
                    ui.end_row();
                    ui.label("Auftrag");
                    ui.add(egui::TextEdit::multiline(prompt).hint_text("Was soll dann passieren?").desired_rows(3).desired_width(320.0));
                    ui.end_row();
                    ui.label(if *recurring { "Regel (cron)" } else { "Wann" });
                    ui.add(egui::TextEdit::singleline(when).desired_width(320.0));
                    ui.end_row();
                });
                // The rule in plain words while it is typed (#197).
                if *recurring {
                    ui.label(RichText::new(format!("= {}", aiscraft_engine::schedule_rule_text(when))).small().color(t.text));
                }
                ui.label(small_muted(
                    &t,
                    if *recurring {
                        "Minute Stunde Tag Monat Wochentag, Ortszeit. „0 7 * * 1-5“ = werktags 7:00, „*/30 * * * *“ = alle 30 Minuten."
                    } else {
                        "„in 30 min“, „in 2 Tagen“, „morgen 7:30“ oder „2026-12-04 08:00“."
                    },
                ));
                ui.checkbox(watch, "Beobachten: nur melden, wenn sich etwas geändert hat");
                ui.add_space(8.0);
                let mut keep = true;
                ui.horizontal(|ui| {
                    if ui.add_enabled(!title.trim().is_empty() && !prompt.trim().is_empty(), egui::Button::new("Anlegen")).clicked() {
                        let p = if *recurring {
                            json!({"title": title, "prompt": prompt, "cron": when, "watch": watch})
                        } else {
                            json!({"title": title, "prompt": prompt, "at": when, "watch": watch})
                        };
                        self.run("schedule.create", p);
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::AddVault { name, username, password, totp, url } => {
                ui.heading("Tresor-Eintrag");
                egui::Grid::new("vault").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(name).hint_text("z. B. schulportal").desired_width(300.0));
                    ui.end_row();
                    ui.label("Benutzer");
                    ui.add(egui::TextEdit::singleline(username).desired_width(300.0));
                    ui.end_row();
                    ui.label("Passwort");
                    ui.add(egui::TextEdit::singleline(password).password(true).desired_width(300.0));
                    ui.end_row();
                    ui.label("TOTP-Geheimnis");
                    ui.add(egui::TextEdit::singleline(totp).password(true).hint_text("Base32, optional").desired_width(300.0));
                    ui.end_row();
                    ui.label("Adresse");
                    ui.add(egui::TextEdit::singleline(url).hint_text("optional").desired_width(300.0));
                    ui.end_row();
                });
                let mut keep = true;
                ui.horizontal(|ui| {
                    if ui.add_enabled(!name.trim().is_empty(), egui::Button::new("Speichern")).clicked() {
                        self.run("vault.add", json!({"name": name, "username": username, "password": password, "totp": totp, "url": url}));
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::EditSkill { id, title, when, steps } => {
                ui.heading(if id.is_some() { "Vorgehen bearbeiten" } else { "Neues Vorgehen" });
                ui.label("Titel");
                ui.add(egui::TextEdit::singleline(title).desired_width(f32::INFINITY));
                ui.label("Wann es passt");
                ui.add(egui::TextEdit::singleline(when).hint_text("z. B. Wenn ein Elternbrief gebraucht wird").desired_width(f32::INFINITY));
                ui.label("Schritte");
                ui.add(egui::TextEdit::multiline(steps).hint_text("1. …\n2. …").desired_rows(6).desired_width(f32::INFINITY));
                let mut keep = true;
                ui.horizontal(|ui| {
                    if ui.add_enabled(!title.trim().is_empty() && !steps.trim().is_empty(), egui::Button::new("Speichern")).clicked() {
                        match id {
                            Some(id) => self.run("skill.update", json!({"id": id, "title": title, "when": when, "steps": steps})),
                            None => self.run("skill.create", json!({"title": title, "when": when, "steps": steps})),
                        }
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::PasteSkill { text, preview, error } => {
                let mut keep = true;
                match preview.clone() {
                    None => {
                        ui.heading("Vorgehen einfügen");
                        ui.label(small_muted(&t, "Füge ein Vorgehen ein, auch eines, das für einen anderen Assistenten geschrieben wurde (z. B. eine SKILL.md). Vor dem Speichern siehst du, wie AIS.ChatCraft es übernimmt."));
                        ui.add(egui::TextEdit::multiline(text).hint_text("# Titel\n1. …\n2. …").desired_rows(10).desired_width(f32::INFINITY));
                        if let Some(e) = error.as_deref() {
                            ui.label(RichText::new(e).color(t.danger));
                        }
                        ui.horizontal(|ui| {
                            if ui.add_enabled(!text.trim().is_empty(), egui::Button::new("Vorschau")).clicked() {
                                match self.engine.call("skill.parse", json!({"text": text})) {
                                    Ok(v) => {
                                        let f = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
                                        *preview = Some((f("title"), f("when"), f("steps")));
                                        *error = None;
                                    }
                                    Err(e) => *error = Some(e.message),
                                }
                            }
                            if ui.button("Abbrechen").clicked() {
                                keep = false;
                            }
                        });
                    }
                    Some((title, when, steps)) => {
                        ui.heading("So wird das Vorgehen gespeichert");
                        card(&t).show(ui, |ui| {
                            ui.label(RichText::new(&title).strong());
                            if !when.is_empty() {
                                ui.label(small_muted(&t, format!("Wann: {when}")));
                            }
                            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                ui.label(steps.as_str());
                            });
                        });
                        ui.label(small_muted(&t, "Selbst eingefügte Vorgehen ändert das Modell nicht, und sie werden nie zurückgelegt."));
                        ui.horizontal(|ui| {
                            if ui.button("Speichern").clicked() {
                                self.run("skill.create", json!({"title": title, "when": when, "steps": steps}));
                                keep = false;
                            }
                            if ui.button("Bearbeiten").clicked() {
                                self.dialog = Some(Dialog::EditSkill { id: None, title: title.clone(), when: when.clone(), steps: steps.clone() });
                                keep = false;
                            }
                            if ui.button("Zurück").clicked() {
                                *preview = None;
                            }
                        });
                    }
                }
                keep
            }
            Dialog::SkillHistory { id } => {
                let id = id.clone();
                self.skill_history_body(ui, &id)
            }
            Dialog::RenameArtifact { id, title } => {
                ui.heading("Umbenennen");
                let r = ui.add(egui::TextEdit::singleline(title).desired_width(f32::INFINITY));
                r.request_focus();
                let mut keep = true;
                let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                ui.horizontal(|ui| {
                    if (ui.button("Speichern").clicked() || enter) && !title.trim().is_empty() {
                        self.run("artifact.rename", json!({"id": id, "title": title}));
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::Know(d) => self.know_dialog(ui, d),
            Dialog::ImportChats => self.import_chats_dialog(ui),
            Dialog::Share { id, way } => {
                let id = id.clone();
                self.share_body(ui, &id, way)
            }
            Dialog::Join { code } => self.join_body(ui, code),
            Dialog::DeleteChats(d) => self.delete_chats_dialog(ui, d),
            Dialog::PurgeChats(d) => self.purge_chats_dialog(ui, d),
            Dialog::PrivacySetup(s) => self.privacy_setup_body(ui, s),
            Dialog::Quit { stops } => {
                ui.heading("AIS.ChatCraft beenden?");
                ui.label(muted(&t, "Dann bleibt stehen:"));
                ui.add_space(4.0);
                for line in stops.iter() {
                    ui.label(format!("• {line}"));
                }
                ui.add_space(4.0);
                ui.label(small_muted(
                    &t,
                    "Zeitpläne, Beobachtungen und Nachfragen laufen nur, solange AIS.ChatCraft läuft; verpasste Läufe werden nicht nachgeholt.",
                ));
                ui.add_space(8.0);
                let mut keep = true;
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Trotzdem beenden").color(t.on_accent)).fill(t.danger)).clicked() {
                        self.run("app.quit", json!({"confirm": true}));
                        keep = false;
                    }
                    if ui.button("Weiterlaufen lassen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
            Dialog::WhatsNew => self.whats_new_body(ui),
            Dialog::Confirm { text, command, params } => {
                ui.label(RichText::new(text.as_str()).strong());
                ui.add_space(8.0);
                let mut keep = true;
                ui.horizontal(|ui| {
                    let label = if command == "bot.delete" { "Entfernen" } else { "Löschen" };
                    if ui.add(egui::Button::new(RichText::new(label).color(t.on_accent)).fill(t.danger)).clicked() {
                        self.run(command, params.clone());
                        keep = false;
                    }
                    if ui.button("Abbrechen").clicked() {
                        keep = false;
                    }
                });
                keep
            }
        }
    }

    pub(crate) fn login_body(&mut self, ui: &mut Ui, backend_id: &mut String, secret: &mut String, sent: &mut bool) -> bool {
        let t = self.tokens.clone();
        let Some(view) = self.state.backend(backend_id).cloned() else { return false };
        if *sent && matches!(view.status, BackendStatus::Ready { .. }) {
            return false;
        }
        ui.heading(format!("Bei {} anmelden", view.config.name));
        ui.add_space(4.0);
        let mut keep = true;
        if view.config.kind == BackendKind::Vertex {
            ui.label(muted(
                &t,
                "Den JSON-Schlüssel eines Dienstkontos wählen (Google Cloud Console › IAM › Dienstkonten › Schlüssel › JSON). Er liegt danach im Schlüsselbund des Systems; AIS.ChatCraft prüft, welche Modelle im Projekt freigeschaltet sind.",
            ));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if accent_button(ui, &t, "JSON-Datei wählen …").clicked()
                    && let Some(path) = pick_key_file()
                {
                    self.run("backend.login", json!({"id": backend_id, "key_file": path}));
                    *secret = file_name(&path);
                    *sent = true;
                }
                if matches!(view.status, BackendStatus::Checking) {
                    ui.add(egui::Spinner::new());
                    ui.label(small_muted(&t, "Prüfe Schlüssel und Modelle …"));
                } else if !secret.is_empty() {
                    ui.label(small_muted(&t, secret.as_str()));
                }
                if ui.button("Abbrechen").clicked() {
                    keep = false;
                }
            });
            if let BackendStatus::SignedOut { message } | BackendStatus::Failed { message } = &view.status
                && *sent
            {
                ui.label(RichText::new(message).color(t.danger));
            }
            return keep;
        }
        let mut manual = view.config.kind != BackendKind::AisChat;
        if view.config.kind == BackendKind::AisChat {
            ui.label(muted(&t, "Die Anmeldung (VIDIS, Schulkonto oder Microsoft 365) läuft in einem eigenen Browserfenster. AIS.ChatCraft übernimmt danach die Sitzung und schließt das Fenster."));
            ui.add_space(8.0);
            let checking = matches!(view.status, BackendStatus::Checking);
            ui.horizontal(|ui| {
                if ui.add_enabled(!checking, egui::Button::new(RichText::new("Im Browser anmelden").color(t.on_accent).strong()).fill(t.accent)).clicked() {
                    self.run("backend.browser_login", json!({"id": backend_id}));
                    *sent = true;
                }
                if checking {
                    ui.add(egui::Spinner::new());
                    ui.label(small_muted(&t, "Warte auf die Anmeldung im Browserfenster …"));
                }
            });
            ui.label(small_muted(
                &t,
                "Braucht Chrome, Chromium, Edge, Brave oder Vivaldi. Das Profil bleibt, damit die nächste Anmeldung meist ohne Fenster klappt.",
            ));
            ui.add_space(6.0);
            let open = egui::CollapsingHeader::new(small_muted(&t, "Oder den Sitzungs-Cookie von Hand einfügen")).id_salt("manual-cookie").show(ui, |ui| {
                card(&t).show(ui, |ui| {
                    ui.label(RichText::new("1.  AIS.chat im Browser öffnen und anmelden").strong());
                    if ui.button("AIS.chat öffnen ↗").clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&view.config.base_url));
                    }
                    ui.label(RichText::new("2.  F12 › Anwendung/Web-Speicher › Cookies, diesen Wert kopieren:").strong());
                    ui.horizontal(|ui| {
                        ui.code(aiscraft_backends_cookie_name());
                        if ui.small_button("Kopieren").on_hover_text("Namen kopieren").clicked() {
                            ui.ctx().copy_text(aiscraft_backends_cookie_name().to_string());
                        }
                    });
                });
            });
            manual = open.fully_open() || !secret.is_empty();
        } else {
            ui.label(muted(&t, "API-Schlüssel eingeben. Er liegt danach im Schlüsselbund des Systems."));
        }
        if !manual {
            match &view.status {
                BackendStatus::SignedOut { message } | BackendStatus::Failed { message } if *sent => {
                    ui.label(RichText::new(message).color(t.danger));
                }
                _ => {}
            }
            ui.add_space(6.0);
            if ui.button("Abbrechen").clicked() {
                keep = false;
            }
            return keep;
        }
        let r = ui.add(egui::TextEdit::singleline(secret).password(true).hint_text("Wert einfügen").desired_width(f32::INFINITY));
        if !*sent {
            r.request_focus();
        }
        match &view.status {
            BackendStatus::Checking => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new());
                    ui.label("Prüfe …");
                });
            }
            BackendStatus::SignedOut { message } | BackendStatus::Failed { message } if *sent => {
                ui.label(RichText::new(message).color(t.danger));
            }
            _ => {}
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if accent_button(ui, &t, "Anmelden").clicked() && !secret.trim().is_empty() {
                self.run("backend.login", json!({"id": backend_id, "secret": secret.trim()}));
                *sent = true;
            }
            if ui.button("Abbrechen").clicked() {
                keep = false;
            }
        });
        if view.config.kind == BackendKind::AisChat {
            ui.label(small_muted(
                &t,
                "Die Sitzung gilt 8 Stunden und verlängert sich, solange du AIS.ChatCraft nutzt. Gespeichert im Schlüsselbund des Systems.",
            ));
        }
        keep
    }

    /// A rail with icons on a recessed surface, the section's title in Bold with
    /// a line under it, and a round close button.
    fn settings_body(&mut self, ui: &mut Ui, tab: &mut SettingsTab, new_note: &mut String) -> bool {
        use crate::icons::Icon;
        let t = self.tokens.clone();
        let screen_h = ui.ctx().content_rect().height();
        let h = (screen_h - 2.0 * DIALOG_SCREEN_GAP).clamp(300.0, 640.0);
        ui.set_max_height(h);
        ui.set_min_height(h);
        let mut keep = true;
        let (chapter, title, sub) = match tab {
            SettingsTab::Backends => ("Anmelden", "Dienste", "AIS.chat und andere KI-Dienste, mit denen AIS.ChatCraft spricht."),
            SettingsTab::Connectors => ("Konnektoren und Freigaben", "Konnektoren", "Werkzeuge, die Modelle aufrufen dürfen, und was sie dafür fragen."),
            SettingsTab::Schedules => ("Zeitpläne und Aufgaben", "Zeitpläne", "Aufträge, die regelmäßig oder einmal zu einer Zeit laufen."),
            SettingsTab::Skills => ("Fähigkeiten und Hinweise", "Fähigkeiten", "Eigener Rechner, gelernte Vorgehen und Hinweise zur rechten Zeit."),
            SettingsTab::Vault => ("Tresor", "Tresor", "Zugangsdaten, die Werkzeuge nutzen dürfen, ohne sie zu sehen."),
            SettingsTab::Privacy => ("Namen schützen", "Namen schützen", "Klassenlisten: diese Namen gehen nur als Platzhalter raus."),
            SettingsTab::Usage => ("Nutzung", "Nutzung", "Verbrauch je Dienst und eine Monatsgrenze."),
            SettingsTab::Memory => ("Gedächtnis", "Gedächtnis", "Was AIS.ChatCraft sich von dir gemerkt hat."),
            SettingsTab::Appearance => ("Erscheinungsbild", "Darstellung", "So sieht AIS.ChatCraft auf diesem Gerät aus."),
            SettingsTab::About => ("Mitmachen", "Über", "Version, Aktualisierungen und wie du mitmachen kannst."),
        };
        let rail_fill =
            if t.glass.is_some() { if t.dark { egui::Color32::from_white_alpha(8) } else { egui::Color32::from_white_alpha(102) } } else { t.sunken };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let rail = egui::Frame::new()
                .fill(rail_fill)
                .corner_radius(egui::CornerRadius { nw: 24, sw: 24, ne: 0, se: 0 })
                .inner_margin(egui::Margin { left: 14, right: 12, top: 22, bottom: 16 })
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(206.0);
                        ui.set_min_height(h - 38.0);
                        ui.label(crate::theme::bold("Einstellungen").size(22.0).color(t.text));
                        ui.add_space(14.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let attention = self.state.backends_need_attention();
                        for (k, icon, label) in [
                            (SettingsTab::Backends, Icon::Cloud, "Dienste"),
                            (SettingsTab::Connectors, Icon::Plug, "Konnektoren"),
                            (SettingsTab::Schedules, Icon::Calendar, "Zeitpläne"),
                            (SettingsTab::Skills, Icon::Bulb, "Fähigkeiten"),
                            (SettingsTab::Vault, Icon::Lock, "Tresor"),
                            (SettingsTab::Privacy, Icon::Users, "Namen schützen"),
                            (SettingsTab::Usage, Icon::Chart, "Nutzung"),
                            (SettingsTab::Memory, Icon::Memory, "Gedächtnis"),
                            (SettingsTab::Appearance, Icon::Palette, "Darstellung"),
                            (SettingsTab::About, Icon::Info, "Über"),
                        ] {
                            let on = *tab == k;
                            let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::click());
                            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, label));
                            let p = ui.painter();
                            if on {
                                crate::kit::accent_fill(p, rect, egui::CornerRadius::same(12), &t);
                            } else if r.hovered() {
                                p.rect_filled(rect, egui::CornerRadius::same(12), t.text.gamma_multiply(0.06));
                            }
                            let fg = if on { t.on_accent } else { t.text2 };
                            icon.paint(p, egui::pos2(rect.left() + 21.0, rect.center().y), 18.0, fg);
                            let g = crate::kit::line(ui, label, crate::kit::font(15.0, if on { crate::theme::SEMIBOLD } else { "" }), fg, 160.0);
                            let text_end = rect.left() + 41.0 + g.size().x;
                            p.galley(egui::pos2(rect.left() + 41.0, rect.center().y - g.size().y / 2.0), g, fg);
                            // #195: a dot at „Dienste“ while a connection needs attention.
                            if k == SettingsTab::Backends && attention {
                                p.circle_filled(egui::pos2(text_end + 9.0, rect.center().y), 4.0, t.danger);
                            }
                            if r.clicked() {
                                *tab = k;
                            }
                        }
                        ui.add_space((ui.available_height() - 30.0).max(8.0));
                        if crate::kit::pill(ui, &t, crate::kit::Pill::Link, Some(Icon::Help), &format!("Handbuch: {title}"), 13.5, None)
                            .on_hover_text("Das passende Kapitel im Handbuch (F1)")
                            .clicked()
                        {
                            self.open_manual(chapter);
                        }
                    })
                });
            let line_x = rail.response.rect.right();
            ui.painter().line_segment(
                [egui::pos2(line_x, rail.response.rect.top()), egui::pos2(line_x, rail.response.rect.bottom())],
                egui::Stroke::new(1.0, t.border),
            );
            egui::Frame::new().inner_margin(egui::Margin { left: 32, right: 22, top: 20, bottom: 18 }).show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(crate::theme::bold(title).size(28.0).color(t.text));
                            ui.label(RichText::new(sub).size(14.5).color(t.muted));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            let (rect, r) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Schließen"));
                            ui.painter().circle_filled(
                                rect.center(),
                                18.0,
                                if r.hovered() { crate::theme::mix(t.opaque(t.chip), t.text, 0.08) } else { t.opaque(t.chip) },
                            );
                            Icon::X.paint(ui.painter(), rect.center(), 20.0, t.text2);
                            if r.on_hover_text("Schließen (Esc)").clicked() {
                                keep = false;
                            }
                        });
                    });
                    ui.add_space(14.0);
                    let max_h = (ui.available_height() - 8.0).max(160.0);
                    self.settings_tab(ui, tab, new_note, max_h);
                });
            });
        });
        keep
    }

    /// The content of one settings section.
    fn settings_tab(&mut self, ui: &mut Ui, tab: &mut SettingsTab, new_note: &mut String, max_h: f32) {
        let t = self.tokens.clone();
        // The rail beside it sets no gap between items; the tabs need the usual one, or dots,
        // names and buttons touch.
        ui.spacing_mut().item_spacing.x = 8.0;
        egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| match tab {
            SettingsTab::Backends => {
                for b in self.state.backends.clone() {
                    card(&t).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let color = match b.status {
                                BackendStatus::Ready { .. } => t.success,
                                BackendStatus::Checking => t.warning,
                                BackendStatus::Failed { .. } => t.danger,
                                _ => t.muted,
                            };
                            status_dot(ui, color);
                            ui.label(RichText::new(&b.config.name).strong());
                            if b.config.name != b.config.kind.label() {
                                ui.label(small_muted(&t, b.config.kind.label()));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                // One width for all three, so the row does not shift between states.
                                let action = |ui: &mut Ui, text: &str| ui.add(egui::Button::new(RichText::new(text).small()).min_size(egui::vec2(124.0, 0.0)));
                                if action(ui, "Entfernen").clicked() {
                                    self.dialog = Some(Dialog::Confirm { text: format!("{} entfernen?", b.config.name), command: "backend.remove".into(), params: json!({"id": b.config.id}) });
                                }
                                let is_ais = b.config.kind == BackendKind::AisChat;
                                if b.config.kind == BackendKind::ClaudeCli {
                                    // Signed in through `claude auth login`; nothing to store here.
                                } else if is_ais && b.has_secret && matches!(b.status, BackendStatus::SignedOut { .. } | BackendStatus::Failed { .. }) {
                                    // The session ran out: signing in again is what's needed, not signing out.
                                    if action(ui, "Neu anmelden").clicked() {
                                        self.dialog = Some(Dialog::login(&b.config.id));
                                    }
                                } else if b.has_secret {
                                    if action(ui, if is_ais { "Abmelden" } else { "Schlüssel entfernen" }).clicked() {
                                        self.run("backend.logout", json!({"id": b.config.id}));
                                    }
                                } else if action(
                                    ui,
                                    match b.config.kind {
                                        BackendKind::AisChat => "Anmelden",
                                        BackendKind::Vertex => "Schlüsseldatei wählen",
                                        _ => "Schlüssel eingeben",
                                    },
                                )
                                .clicked()
                                {
                                    self.dialog = Some(Dialog::login(&b.config.id));
                                }
                                if action(ui, "Prüfen").clicked() {
                                    self.run("backend.check", json!({"id": b.config.id}));
                                }
                            });
                        });
                        if b.config.kind == BackendKind::Vertex {
                            // When signed in, the account line names project and region.
                            if !matches!(b.status, BackendStatus::Ready { .. }) {
                                ui.label(small_muted(&t, format!("Region {}", b.config.base_url)));
                            }
                        } else {
                            ui.label(small_muted(&t, &b.config.base_url));
                        }
                        match &b.status {
                            BackendStatus::Ready { account } => {
                                let who = [account.display_name.clone(), account.detail.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · ");
                                ui.label(small_muted(&t, if who.is_empty() { format!("{} Modelle", b.models.len()) } else { who }));
                            }
                            BackendStatus::Failed { message } | BackendStatus::SignedOut { message } => {
                                // #195: a connection with a problem says so at a glance.
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                                    crate::icons::Icon::Info.paint(ui.painter(), r.center(), 15.0, t.danger);
                                    ui.label(RichText::new("Braucht Aufmerksamkeit").small().strong().color(t.danger));
                                });
                                ui.label(RichText::new(message).small().color(t.danger));
                            }
                            // Never signed in: say so instead of a grey dot alone.
                            _ if !b.has_secret && b.config.kind != BackendKind::ClaudeCli => {
                                ui.label(small_muted(&t, if b.config.kind == BackendKind::AisChat { "Nicht angemeldet" } else { "Noch kein Schlüssel" }));
                            }
                            _ => {}
                        }
                        if b.config.kind == BackendKind::Vertex && b.has_secret {
                            self.model_checks(ui, &b);
                        }
                        let mut ctx_on = b.config.send_context;
                        if b.capabilities.system_prompt && ui.checkbox(&mut ctx_on, "Projektanweisungen und Notizen mitsenden").changed() {
                            self.run("backend.update", json!({"id": b.config.id, "send_context": ctx_on}));
                        }
                    });
                    ui.add_space(6.0);
                }
                // One row (wrapping when narrow): the first is what most people want.
                ui.horizontal_wrapped(|ui| {
                    if accent_button(ui, &t, "+ Dienst hinzufügen").clicked() {
                        self.dialog = Some(Dialog::add_backend());
                    }
                    if ui.button("Einrichtungsassistent starten …").clicked() {
                        self.dialog = Some(self.onboarding());
                    }
                    if ui.button("Chats aus claude.ai oder ChatGPT übernehmen …").clicked() {
                        self.dialog = Some(Dialog::ImportChats);
                    }
                });
                ui.add_space(10.0);
                self.speech_section(ui);
                ui.add_space(10.0);
                self.background_model_section(ui);
                ui.add_space(10.0);
                self.fallback_section(ui);
                self.collab_settings(ui);
            }
            SettingsTab::Connectors => {
                // What people come here for first: their connectors and how to add one. The
                // permissions below apply to all of them.
                ui.label(muted(&t, "Konnektoren sind MCP-Server und verbundene Apps. Ihre Werkzeuge rufen Modelle mit Werkzeugen auf: OpenAI-kompatible Dienste, Claude über API und das Claude-Abo. AIS.chat über die Anmeldung nutzt keine eigenen Werkzeuge."));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Deine Konnektoren").strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if accent_button(ui, &t, "+ Konnektor hinzufügen").clicked() {
                            self.dialog = Some(Dialog::AddConnector { name: String::new(), command: String::new(), env: String::new(), url: String::new(), headers: String::new(), http: false });
                        }
                    });
                });
                if self.state.connectors.is_empty() {
                    ui.label(small_muted(&t, "Noch keine. Verbinde unten eine App mit einer Anmeldung oder füge einen MCP-Server hinzu."));
                }
                ui.add_space(4.0);
                for k in self.state.connectors.clone() {
                    card(&t).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let color = match k.status.as_str() {
                                "connected" => t.success,
                                "connecting" => t.warning,
                                "error" => t.danger,
                                _ => t.muted,
                            };
                            status_dot(ui, color);
                            ui.label(RichText::new(&k.name).strong());
                            ui.label(small_muted(&t, format!("{} Werkzeuge", k.tools.len())));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                // A package's connector is switched and removed with its package.
                                if k.extension.is_some() {
                                    ui.label(small_muted(&t, "aus einem Paket"));
                                    return;
                                }
                                if ui.small_button("Entfernen").clicked() {
                                    self.dialog = Some(Dialog::Confirm { text: format!("Konnektor {} entfernen?", k.name), command: "connector.remove".into(), params: json!({"id": k.id}) });
                                }
                                if ui.small_button("Neu verbinden").clicked() {
                                    self.run("connector.refresh", json!({"id": k.id}));
                                }
                                // A connected app (#26) or a remote MCP server (#231) whose sign-in ran out
                                // signs in again in the browser.
                                let signs_in = k.id.starts_with("app-") || k.target.starts_with("https://") || k.target.starts_with("http://");
                                if signs_in && k.status == "error" && ui.small_button("Neu anmelden").clicked() {
                                    self.run("connector.connect", json!({"id": k.id}));
                                }
                                let mut en = k.enabled;
                                if ui.checkbox(&mut en, "aktiv").changed() {
                                    self.run("connector.toggle", json!({"id": k.id, "enabled": en}));
                                }
                            });
                        });
                        ui.label(small_muted(&t, &k.target));
                        if let Some(e) = &k.error {
                            ui.label(RichText::new(e).small().color(t.danger));
                        }
                        // „Immer erlauben“ for a whole connector, off by default.
                        if k.tools.iter().any(|x| !x.read_only) {
                            let mut trusted = self.state.settings.trusted_connectors.contains(&k.id);
                            if ui
                                .checkbox(&mut trusted, "Ohne Rückfrage erlauben")
                                .on_hover_text("Ändernde Werkzeuge dieses Konnektors laufen ohne Freigabekarte. Löschendes und Tresor-Einträge fragen weiter, deine Verbote gelten weiter, Aufgaben und Zeitpläne bleiben gesperrt.")
                                .changed()
                            {
                                self.run("connector.trust", json!({"id": k.id, "allow": trusted}));
                            }
                        }
                        if !k.tools.is_empty() {
                            egui::CollapsingHeader::new(small_muted(&t, "Werkzeuge")).id_salt(("ktools", &k.id)).show(ui, |ui| {
                                for tool in &k.tools {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new(&tool.name).monospace().small());
                                        ui.label(small_muted(&t, if tool.read_only { "nur lesen" } else { "fragt vorher" }));
                                    });
                                }
                            });
                        }
                    });
                    ui.add_space(6.0);
                }
                ui.add_space(8.0);
                self.apps_catalog_section(ui);
                ui.add_space(8.0);
                self.extensions_section(ui);
                ui.add_space(14.0);
                ui.label(RichText::new("Freigaben für alle Konnektoren").strong());
                let st = self.state.settings.clone();
                let mut tools = st.tools;
                if ui.checkbox(&mut tools, "Werkzeuge anbieten (Verlauf durchsuchen, Dokumente, Konnektoren)").changed() {
                    self.run("settings.set", json!({"key": "tools", "value": tools}));
                }
                let mut trust = st.trust_check;
                if ui.checkbox(&mut trust, "Vertrauensprüfung: vor jeder Frage prüfen, ob deine Worte die Aktion decken").changed() {
                    self.run("settings.set", json!({"key": "trust_check", "value": trust}));
                }
                let mut auto = st.auto_allow_covered;
                if ui.add_enabled(trust, egui::Checkbox::new(&mut auto, "Ohne Nachfrage ausführen, was deine Bitte deckt, auch über mehrere Schritte (nie bei löschenden Werkzeugen und Tresor-Einträgen)")).changed() {
                    self.run("settings.set", json!({"key": "auto_allow_covered", "value": auto}));
                }
                ui.add_space(8.0);
                self.trust_rules_section(ui);
                ui.add_space(8.0);
                self.local_files_section(ui);
            }
            SettingsTab::Schedules => {
                ui.label(muted(&t, "Zeitpläne schicken einen Auftrag wiederkehrend oder einmal ab; die Antwort landet in einem eigenen Chat. Sie laufen, solange AIS.ChatCraft läuft, und Werkzeuge, die eine Freigabe brauchen, werden dabei abgelehnt."));
                ui.add_space(6.0);
                self.background_section(ui);
                ui.add_space(10.0);
                let now = aiscraft_engine::now_ms();
                for sch in self.state.schedules.clone() {
                    card(&t).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            status_dot(ui, if sch.enabled { t.success } else { t.muted });
                            ui.label(RichText::new(&sch.title).strong());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Löschen").clicked() {
                                    self.run("schedule.delete", json!({"id": sch.id}));
                                }
                                if ui.small_button("Jetzt ausführen").clicked() {
                                    self.run("schedule.run", json!({"id": sch.id}));
                                }
                                if sch.paused.is_some() {
                                    if ui.small_button("Auftrag prüfen").clicked() {
                                        self.dialog = Some(Dialog::CheckSchedule { id: sch.id.clone(), title: sch.title.clone(), prompt: sch.prompt.clone() });
                                    }
                                } else {
                                    let mut en = sch.enabled;
                                    if ui.checkbox(&mut en, "aktiv").changed() {
                                        self.run("schedule.update", json!({"id": sch.id, "enabled": en}));
                                    }
                                }
                            });
                        });
                        // When, in plain words (#197), on its own line; the rule itself on hover.
                        let rule = aiscraft_engine::schedule_when_text(&sch);
                        let shown = ui.add(egui::Label::new(RichText::new(if sch.watch { format!("{rule} · beobachtet") } else { rule }).small().color(t.text)).wrap());
                        if let Some(c) = &sch.cron {
                            shown.on_hover_text(format!("cron {c}"));
                        }
                        ui.label(small_muted(&t, sch.prompt.chars().take(160).collect::<String>()));
                        self.schedule_model_menu(ui, &sch);
                        let next = aiscraft_engine::schedule_next_run(&sch, now).map(fmt_time).unwrap_or_else(|| "–".into());
                        ui.label(small_muted(&t, format!("Nächster Lauf: {next}{}", sch.last_run.map(|l| format!(" · zuletzt {}", fmt_time(l))).unwrap_or_default())));
                        // What a run costs, next to the month (#197).
                        ui.add(egui::Label::new(small_muted(&t, aiscraft_engine::schedule_cost(&self.state, &sch, now).text())).wrap());
                        // #194: why the last run did not happen or failed.
                        if let Some(issue) = &sch.issue {
                            ui.add(egui::Label::new(RichText::new(&issue.text).small().color(t.danger)).wrap());
                        }
                        if let Some(conv) = &sch.conversation_id
                            && ui.small_button("Chat öffnen").clicked()
                        {
                            self.run("chat.open", json!({"id": conv}));
                        }
                    });
                    ui.add_space(6.0);
                }
                if ui.button("+ Zeitplan anlegen").clicked() {
                    self.dialog = Some(Dialog::AddSchedule { title: String::new(), prompt: String::new(), when: "0 7 * * 1-5".into(), recurring: true, watch: false });
                }
                ui.add_space(10.0);
                self.schedule_ideas_section(ui);
                ui.add_space(10.0);
                self.schedule_templates_section(ui);
            }
            SettingsTab::Skills => {
                self.sandbox_section(ui);
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(4.0);
                let st = self.state.settings.clone();
                let mut learn = st.learn_skills;
                if ui.checkbox(&mut learn, "Vorgehen lernen: nach Aufgaben mit mehreren Werkzeugschritten").changed() {
                    self.run("settings.set", json!({"key": "learn_skills", "value": learn}));
                }
                let mut recall = st.recall;
                if ui.checkbox(&mut recall, "Erinnern: passende Vorgehen und Ausschnitte aus früheren Chats mitgeben").changed() {
                    self.run("settings.set", json!({"key": "recall", "value": recall}));
                }
                let mut archived = st.recall_archived;
                if ui.add_enabled(recall, egui::Checkbox::new(&mut archived, "Auch archivierte Chats beim Erinnern einbeziehen")).changed() {
                    self.run("settings.set", json!({"key": "recall_archived", "value": archived}));
                }
                ui.label(small_muted(&t, format!("Gelernte Vorgehen enthalten keine persönlichen Daten, sind nur Hinweise und nie eine Erlaubnis. Höchstens {} werden behalten; die am meisten genutzten bleiben.", 40)));
                ui.label(small_muted(&t, "Bei AIS.chat stehen sie oben in deiner Nachricht, je Chat nur einmal; unter der Nachricht steht, was mitging."));
                ui.label(small_muted(
                    &t,
                    format!(
                        "Was Werkzeuge geliefert haben (Mails, Termine, Seiten, Bilder), löscht AIS.ChatCraft nach {} Tagen aus den Chats. Nachrichten, Antworten und Dokumente bleiben.",
                        aiscraft_core::TOOL_RESULT_DAYS
                    ),
                ));
                ui.add_space(6.0);
                let mut links = st.check_links;
                if ui.checkbox(&mut links, "Links in Antworten automatisch prüfen").changed() {
                    self.run("settings.set", json!({"key": "check_links", "value": links}));
                }
                ui.label(small_muted(&t, "Fragt jede Adresse in einer Antwort einmal bei der fremden Seite an und streicht tote Links durch. Aus: nur mit „Links prüfen“ unter der Antwort."));
                ui.add_space(6.0);
                let mut ws_points = st.worksheet_points;
                if ui.checkbox(&mut ws_points, "Arbeitsblätter mit Punkten").changed() {
                    self.run("settings.set", json!({"key": "worksheet_points", "value": ws_points}));
                }
                ui.label(small_muted(&t, "Gilt für neue Arbeitsblätter, auch die, die ein Modell erstellt. Aus: keine Punkte, „Prüfen“ zählt richtige Aufgaben. Jedes Arbeitsblatt hat beim Bearbeiten seinen eigenen Schalter „Punkte vergeben“."));
                ui.add_space(6.0);
                self.computer_section(ui);
                ui.add_space(6.0);
                ui.label("Beim Speichern als KI-generiert kennzeichnen");
                ui.horizontal_wrapped(|ui| {
                    let mut label = st.ai_label.clone();
                    for (value, text) in [("ais-chat", "Bei AIS.chat"), ("all", "Immer"), ("off", "Nie")] {
                        if ui.radio_value(&mut label, value.to_string(), text).changed() {
                            self.run("settings.set", json!({"key": "ai_label", "value": value}));
                        }
                    }
                });
                let mut with_prompt = st.ai_label_prompt;
                if ui.checkbox(&mut with_prompt, "Prompt mitschreiben").changed() {
                    self.run("settings.set", json!({"key": "ai_label_prompt", "value": with_prompt}));
                }
                ui.label(small_muted(&t, "Word, PDF, Markdown, Excel, Arbeitsblätter, Lern-Apps, H5P, Kalenderdateien und der Chat-Export bekommen am Ende „Erstellt mit KI (Dienst, Modell), Datum“, Bilder als Kommentar in der Datei. Die Nutzungsbedingungen von AIS.chat verlangen das für weitergegebene Ausgaben. Kopieren bleibt unverändert; „Mit Kennzeichnung kopieren“ steht im Rechtsklick-Menü von „Kopieren“."));
                ui.add_space(6.0);
                let mut pro = st.proactive;
                if ui.checkbox(&mut pro, "Hinweise: stündlich auf offene Zusagen, Fristen und Erinnerungswünsche achten").changed() {
                    self.run("settings.set", json!({"key": "proactive", "value": pro}));
                }
                ui.horizontal(|ui| {
                    ui.label(small_muted(&t, "Ruhezeit von"));
                    let mut qs = st.quiet_start;
                    if ui.add(egui::DragValue::new(&mut qs).range(0..=23u8).suffix(" Uhr")).changed() {
                        self.run("settings.set", json!({"key": "quiet_start", "value": qs}));
                    }
                    ui.label(small_muted(&t, "bis"));
                    let mut qe = st.quiet_end;
                    if ui.add(egui::DragValue::new(&mut qe).range(0..=23u8).suffix(" Uhr")).changed() {
                        self.run("settings.set", json!({"key": "quiet_end", "value": qe}));
                    }
                    if ui.small_button("Jetzt prüfen").clicked() {
                        self.run("hints.check", json!({}));
                    }
                });
                ui.label(small_muted(&t, "Nur bei einem konkreten offenen Punkt, nie zweimal derselbe Hinweis."));
                ui.add_space(6.0);
                if self.state.skills.is_empty() {
                    ui.label(muted(&t, "Noch keine Vorgehen."));
                }
                ui.label(small_muted(&t, format!("Ab {} Vorgehen legt AIS.ChatCraft das am längsten ungenutzte gelernte zurück, statt es zu löschen. Was du selbst geschrieben, eingefügt oder bearbeitet hast, bleibt, und das Modell ändert es nicht.", aiscraft_engine::MAX_SKILLS)));
                ui.add_space(4.0);
                self.hub_skills_section(ui);
                let (shelved, active): (Vec<_>, Vec<_>) = self.state.skills.clone().into_iter().partition(|s| s.shelved);
                for sk in active {
                    card(&t).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&sk.title).strong());
                            ui.label(small_muted(&t, format!("{}× genutzt", sk.uses)));
                            if sk.own() {
                                ui.label(small_muted(&t, "· von dir"));
                            }
                            if let Some(h) = &sk.hub {
                                let color = if h.verified() { t.success } else { t.warning };
                                ui.label(RichText::new(h.badge()).small().color(color));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                // From KI-CollabHub: read-only here, edited there (#281).
                                if let Some(h) = &sk.hub {
                                    if !h.link.is_empty() && ui.small_button("In CollabHub öffnen").clicked() {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(&h.link));
                                    }
                                    return;
                                }
                                if ui.small_button("Löschen").clicked() {
                                    self.run("skill.delete", json!({"id": sk.id}));
                                }
                                if ui.small_button("Bearbeiten").clicked() {
                                    self.dialog = Some(Dialog::EditSkill { id: Some(sk.id.clone()), title: sk.title.clone(), when: sk.when.clone(), steps: sk.steps.clone() });
                                }
                                if ui.small_button("Frühere Fassungen").clicked() {
                                    self.dialog = Some(Dialog::SkillHistory { id: sk.id.clone() });
                                }
                            });
                        });
                        if !sk.when.is_empty() {
                            ui.label(small_muted(&t, format!("Wann: {}", sk.when)));
                        }
                        ui.label(small_muted(&t, sk.steps.lines().take(3).collect::<Vec<_>>().join(" · ")));
                    });
                    ui.add_space(6.0);
                }
                ui.horizontal(|ui| {
                    if ui.button("+ Vorgehen anlegen").clicked() {
                        self.dialog = Some(Dialog::EditSkill { id: None, title: String::new(), when: String::new(), steps: String::new() });
                    }
                    if ui.button("Vorgehen einfügen").clicked() {
                        self.dialog = Some(Dialog::PasteSkill { text: String::new(), preview: None, error: None });
                    }
                });
                if !shelved.is_empty() {
                    ui.add_space(8.0);
                    egui::CollapsingHeader::new(format!("Zurückgelegt ({})", shelved.len())).id_salt("skills_shelved").show(ui, |ui| {
                        ui.label(small_muted(&t, "Diese Vorgehen nutzt AIS.ChatCraft nicht mehr von selbst. „Zurückholen“ macht eines wieder aktiv."));
                        for sk in shelved {
                            ui.horizontal(|ui| {
                                ui.label(&sk.title);
                                ui.label(small_muted(&t, format!("{}× genutzt", sk.uses)));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("Löschen").clicked() {
                                        self.run("skill.delete", json!({"id": sk.id}));
                                    }
                                    if ui.small_button("Zurückholen").clicked() {
                                        self.run("skill.bring_back", json!({"id": sk.id}));
                                    }
                                });
                            });
                        }
                    });
                }
            }
            SettingsTab::Privacy => self.privacy_settings(ui, new_note),
            SettingsTab::Vault => {
                ui.label(muted(&t, "Zugangsdaten, die AIS.ChatCraft selbst in Konnektor-Aufrufe einsetzt. Das Modell schreibt nur Platzhalter wie {{vault:name.password}} und sieht die Werte nie; jeder Aufruf mit Tresor-Daten fragt vorher. Gespeichert im Schlüsselbund des Systems."));
                ui.add_space(6.0);
                for e in self.state.vault.clone() {
                    card(&t).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&e.name).strong().monospace());
                            let mut f = Vec::new();
                            if e.has_username {
                                f.push("Benutzer");
                            }
                            if e.has_password {
                                f.push("Passwort");
                            }
                            if e.has_totp {
                                f.push("Einmalcode");
                            }
                            ui.label(small_muted(&t, f.join(" · ")));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Löschen").clicked() {
                                    self.dialog = Some(Dialog::Confirm { text: format!("Tresor-Eintrag {} löschen?", e.name), command: "vault.remove".into(), params: json!({"id": e.id}) });
                                }
                                if e.has_totp
                                    && ui.small_button("Code kopieren").clicked()
                                    && let Ok(v) = self.engine.call("vault.code", json!({"id": e.id}))
                                {
                                    ui.ctx().copy_text(v.get("code").and_then(serde_json::Value::as_str).unwrap_or("").to_string());
                                }
                            });
                        });
                        if !e.url.is_empty() {
                            ui.label(small_muted(&t, &e.url));
                        }
                    });
                    ui.add_space(6.0);
                }
                ui.horizontal(|ui| {
                    if ui.button("+ Eintrag").clicked() {
                        self.dialog = Some(Dialog::AddVault { name: String::new(), username: String::new(), password: String::new(), totp: String::new(), url: String::new() });
                    }
                    if ui.button("Aus Bitwarden (CSV) übernehmen …").clicked()
                        && let Some(path) = rfd::FileDialog::new().add_filter("CSV", &["csv"]).pick_file()
                    {
                        self.run("vault.import_bitwarden", json!({"path": path.display().to_string()}));
                    }
                });
            }
            SettingsTab::Usage => {
                match self.engine.call("usage.report", json!({})) {
                    Ok(r) => {
                        let rows = r.get("rows").and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
                        if rows.is_empty() {
                            ui.label(muted(&t, "Noch keine Token-Zahlen. AIS.chat über die Anmeldung meldet keine."));
                        }
                        let n = |key: &str| r.get(key).and_then(serde_json::Value::as_u64).unwrap_or(0);
                        crate::home::usage_split(ui, &t, n("own_tokens"), n("background_tokens"));
                        egui::Grid::new("usage").striped(true).num_columns(6).spacing([14.0, 6.0]).show(ui, |ui| {
                            for h in ["Monat", "Dienst", "Modell", "Tokens (ein/aus)", "davon Hintergrund", "Kosten"] {
                                ui.label(RichText::new(h).strong());
                            }
                            ui.end_row();
                            for row in rows {
                                ui.label(row.get("month").and_then(serde_json::Value::as_str).unwrap_or(""));
                                ui.label(row.get("backend").and_then(serde_json::Value::as_str).unwrap_or(""));
                                ui.label(row.get("model").and_then(serde_json::Value::as_str).unwrap_or(""));
                                ui.label(format!("{} / {}", row.get("input_tokens").and_then(serde_json::Value::as_i64).unwrap_or(0), row.get("output_tokens").and_then(serde_json::Value::as_i64).unwrap_or(0)));
                                let background = row.get("background_tokens").and_then(serde_json::Value::as_u64).unwrap_or(0);
                                ui.label(if background > 0 { crate::home::thousands(background) } else { "–".into() });
                                ui.label(row.get("usd").and_then(serde_json::Value::as_f64).map(|u| format!("≈ {u:.2} $")).unwrap_or_else(|| "–".into()));
                                ui.end_row();
                            }
                        });
                    }
                    Err(e) => {
                        ui.label(RichText::new(e.message).color(t.danger));
                    }
                }
                ui.add_space(10.0);
                let mut limit = self.state.settings.monthly_token_limit;
                ui.horizontal(|ui| {
                    ui.label("Monatsgrenze (Tokens, 0 = keine):");
                    if ui.add(egui::DragValue::new(&mut limit).speed(10_000.0).range(0..=1_000_000_000u64)).changed() {
                        self.run("settings.set", json!({"key": "monthly_token_limit", "value": limit}));
                    }
                });
                ui.label(small_muted(&t, "Ab der Grenze fragt AIS.ChatCraft vor dem Senden nach. Kosten nur für Claude über API (Preise je Million Tokens); Abo und AIS.chat rechnen nicht pro Token ab."));
                ui.add_space(12.0);
                crate::action_log::section(self, ui);
                ui.add_space(12.0);
                crate::action_log::error_section(self, ui);
            }
            SettingsTab::Memory => {
                let mut on = self.state.settings.memory;
                if ui.checkbox(&mut on, "Gedächtnis verwenden").changed() {
                    self.run("settings.set", json!({"key": "memory", "value": on}));
                }
                ui.label(small_muted(
                    &t,
                    "Notizen entstehen nur aus deinen eigenen Worten: „Merke dir: …“ im Chat oder hier. Antworten, Webseiten und Dateien können keine Notizen anlegen. Jede Notiz zeigt, woher sie stammt.",
                ));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(new_note).hint_text("Neue Notiz, z. B. Ich unterrichte Deutsch und Geschichte").desired_width(440.0));
                    if ui.add_enabled(!new_note.trim().is_empty(), egui::Button::new("Merken")).clicked() {
                        self.run("memory.add", json!({"text": new_note.trim()}));
                        new_note.clear();
                    }
                });
                ui.add_space(6.0);
                for area in MemoryArea::NOTES {
                    let notes: Vec<_> = self.state.memory.iter().filter(|n| n.area == area && !n.archived).cloned().collect();
                    if notes.is_empty() {
                        continue;
                    }
                    ui.label(RichText::new(area.label()).strong());
                    for n in notes {
                        ui.horizontal(|ui| {
                            ui.label(format!("•  {}", n.text)).on_hover_text(format!("Aus deinen Worten: „{}“", n.source_quote));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Vergessen").clicked() {
                                    self.run("memory.archive", json!({"id": n.id}));
                                }
                                ui.menu_button("Bereich", |ui| {
                                    for a in MemoryArea::NOTES {
                                        if ui.button(a.label()).clicked() {
                                            self.run("memory.update", json!({"id": n.id, "area": a.as_str()}));
                                            ui.close();
                                        }
                                    }
                                });
                            });
                        });
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(6.0);
                self.style_section(ui);
                ui.add_space(6.0);
                let archived: Vec<_> = self.state.memory.iter().filter(|n| n.archived).cloned().collect();
                if !archived.is_empty() {
                    egui::CollapsingHeader::new(small_muted(&t, format!("Vergessen ({})", archived.len()))).show(ui, |ui| {
                        for n in archived {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(muted(&t, &n.text));
                                // #21: which newer note said it again.
                                if let Some(by) = n.replaced_by.as_ref().and_then(|id| self.state.memory.iter().find(|x| &x.id == id)) {
                                    ui.label(small_muted(&t, format!("ersetzt durch „{}“", by.text)));
                                }
                                if ui.small_button("Wiederherstellen").clicked() {
                                    self.run("memory.restore", json!({"id": n.id}));
                                }
                            });
                        }
                    });
                }
            }
            SettingsTab::Appearance => {
                ui.label(crate::kit::caps_text(&t, "Erscheinungsbild"));
                ui.add_space(6.0);
                self.look_cards(ui, true);
                ui.add_space(6.0);
                let (look, _) = crate::theme::parse(&self.state.settings.theme);
                setting_row(ui, &t, "Farbschema", "Hell, dunkel oder wie das System eingestellt ist.", |ui| self.mode_picker(ui));
                if look == crate::theme::Look::Glas {
                    setting_row(ui, &t, "Transparenz", "Glas über dem Verlauf, oder deckende Flächen: ruhiger und auf schwachen Rechnern schneller.", |ui| {
                        self.transparency_picker(ui)
                    });
                }
                setting_row(ui, &t, "Warte-Animation", "Was ein Chat zeigt, bis die Antwort kommt. „Schlicht“ zeigt nur einen kleinen Kreisel, für weniger Bewegung.", |ui| {
                    let current = self.state.settings.wait_animation.clone();
                    let name = crate::waiting::CHOICES.iter().find(|(k, _)| *k == current).map(|(_, n)| *n).unwrap_or("Abwechselnd");
                    egui::ComboBox::from_id_salt("wait-animation").selected_text(name).width(150.0).show_ui(ui, |ui| {
                        for (key, label) in crate::waiting::CHOICES {
                            if ui.selectable_label(key == current, label).clicked() && key != current {
                                self.run("settings.set", json!({"key": "wait_animation", "value": key}));
                            }
                        }
                    });
                    crate::waiting::preview(ui, &t, &current);
                });
                setting_row(ui, &t, "Zoom", "Größe von Schrift und Bedienelementen, für Chats, Dokumente und die Seitenleiste.", |ui| {
                    let mut zoom = self.state.settings.zoom;
                    let r = ui.add(egui::Slider::new(&mut zoom, 0.7..=2.0).step_by(0.05).custom_formatter(|v, _| format!("{:.0} %", v * 100.0)));
                    if r.drag_stopped() || (r.changed() && !r.dragged()) {
                        self.run("settings.set", json!({"key": "zoom", "value": zoom}));
                    }
                });
                setting_row(ui, &t, "Enter sendet", "Sonst sendet Strg+Enter, und Enter beginnt eine neue Zeile.", |ui| {
                    let mut enter = self.state.settings.enter_sends;
                    if crate::widgets::toggle(ui, &t, &mut enter, "Enter sendet").changed() {
                        self.run("settings.set", json!({"key": "enter_sends", "value": enter}));
                    }
                });
                ui.add_space(6.0);
                ui.label(small_muted(&t, "Die Akzentfarbe bleibt das AIS-Blau, damit AIS.ChatCraft überall gleich erkennbar ist."));
            }
            SettingsTab::About => {
                ui.label(RichText::new(format!("AIS.ChatCraft {}", env!("CARGO_PKG_VERSION"))).strong());
                ui.label(muted(&t, "Nativer Client für AIS.chat und andere KI-Dienste. Rust und egui, ohne Webview."));
                ui.add_space(8.0);
                community_notice(ui, &t);
                ui.add_space(10.0);
                self.update_settings(ui);
                ui.add_space(10.0);
                ui.label(small_muted(&t, "Tastenkürzel: Strg+K Befehle · Strg+N neuer Chat · Strg+B Seitenleiste · Strg+Umschalt+F Suche · Strg+R neu erzeugen · Esc anhalten"));
                ui.label(small_muted(&t, "Für Agenten: aiscraft --control startet den JSON-Steuerkanal; aiscraft-cli spricht dieselben Befehle."));
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.hyperlink_to("Mitmachen", CONTRIBUTING_URL).on_hover_text(CONTRIBUTING_URL);
                    ui.label(small_muted(&t, "·"));
                    ui.hyperlink_to("Fehler melden oder Idee vorschlagen", ISSUES_URL).on_hover_text(ISSUES_URL);
                });
            }
        });
    }
}
/// One row of a settings section: title and line on the left, the control on the right, a
/// hairline under it.
impl AisCraftApp {
    /// Class lists for „Namen schützen“ (#55).
    fn privacy_settings(&mut self, ui: &mut Ui, pasted: &mut String) {
        let t = self.tokens.clone();
        ui.label(muted(
            &t,
            "Vor dem Senden ersetzt AIS.ChatCraft Namen aus diesen Listen sowie E-Mail-Adressen, Telefonnummern, IBAN, Geburtsdaten und Adressen durch Platzhalter wie [S1] oder [E-Mail 1]. Die Zuordnung bleibt auf diesem Gerät; in der Antwort stehen wieder die Namen. Mit einer Liste ist der Schutz in passenden Chats von selbst an.",
        ));
        ui.add_space(6.0);
        // The setup (#73): step by step through what it does, lists, the model and the switch.
        let onboarded = self.state.settings.privacy_onboarded;
        let setup = if onboarded { "Einrichtung erneut durchlaufen" } else { "Einrichtung starten" };
        if ui.button(setup).on_hover_text("Schritt für Schritt: was geschützt wird, Klassenlisten, Namenserkennung, Einstellungen").clicked() {
            self.dialog = Some(self.privacy_setup(0, true));
        }
        ui.add_space(8.0);
        // The first list switches protection on: before the setup was gone through, the setup
        // follows, with this list on its list step (and „Einrichtung abbrechen“ takes it back).
        let first_setup = (!onboarded && self.state.privacy.lists.is_empty()).then(|| self.privacy_setup(1, true));
        for l in self.state.privacy.lists.clone() {
            card(&t).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&l.name).strong());
                    let scope = l
                        .project_id
                        .as_ref()
                        .and_then(|p| self.state.projects.iter().find(|x| &x.id == p))
                        .map(|p| format!("Projekt {}", p.name))
                        .unwrap_or_else(|| "alle Chats".into());
                    ui.label(small_muted(&t, format!("  {} Namen · {scope}", l.count)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Löschen").clicked() {
                            self.dialog = Some(Dialog::Confirm {
                                text: format!("Klassenliste {} löschen?", l.name),
                                command: "privacy.list_remove".into(),
                                params: json!({"id": l.id}),
                            });
                        }
                    });
                });
            });
            ui.add_space(6.0);
        }
        if self.state.privacy.lists.is_empty() {
            ui.label(small_muted(&t, "Noch keine Klassenliste. Ohne Liste werden nur Kontaktdaten erkannt, keine Namen."));
            ui.add_space(6.0);
        }
        let project = self.state.selection.project_id.clone();
        let project_name = project.as_ref().and_then(|p| self.state.projects.iter().find(|x| &x.id == p)).map(|p| p.name.clone());
        let mut added = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Klassenliste einlesen …")
                .on_hover_text("CSV, Excel (xlsx, xls), OpenDocument (ods) oder Kontakte (vcf): Spalten Vorname und Nachname oder eine Person pro Zeile")
                .clicked()
                && let Some(path) = rfd::FileDialog::new().add_filter("Klassenliste", &["csv", "tsv", "txt", "xlsx", "xls", "ods", "vcf"]).pick_file()
            {
                self.run("privacy.list_import", json!({"path": path.display().to_string()}));
                added = true;
            }
            if let (Some(pid), Some(name)) = (&project, &project_name)
                && ui.button(format!("… nur für Projekt {name}")).clicked()
                && let Some(path) = rfd::FileDialog::new().add_filter("Klassenliste", &["csv", "tsv", "txt", "xlsx", "xls", "ods", "vcf"]).pick_file()
            {
                self.run("privacy.list_import", json!({"path": path.display().to_string(), "project": pid}));
                added = true;
            }
        });
        ui.add_space(8.0);
        ui.label(small_muted(&t, "Oder Namen einfügen, eine Person pro Zeile („Lea Müller“ oder „Müller, Lea“):"));
        ui.add(egui::TextEdit::multiline(pasted).hint_text("Lea Müller\nSchmidt, Jonas").desired_rows(3).desired_width(f32::INFINITY));
        if ui.add_enabled(!pasted.trim().is_empty(), egui::Button::new("Als Klassenliste speichern")).clicked() {
            self.run("privacy.list_add", json!({"text": pasted.clone(), "name": "Eingefügte Namen"}));
            pasted.clear();
            added = true;
        }
        if let Some(setup) = first_setup.filter(|_| added) {
            self.dialog = Some(setup);
        }
        ui.add_space(12.0);
        self.ner_settings(ui, true);
        ui.add_space(8.0);
        ui.label(small_muted(&t, "Grenzen: Spitznamen, Tippfehler, Namen außerhalb der Listen (ohne Namenserkennung) und Namen in Bildern oder PDF-Dateien erkennt AIS.ChatCraft nicht. Prüfe die Vorschau über dem Eingabefeld vor dem Senden."));
    }

    /// „Namenserkennung laden“ (#73): size, source and licence first; the download starts only
    /// after the second click („Ja, laden“).
    /// Also the model step of the setup (`privacy_setup.rs`), there without the heading.
    pub(crate) fn ner_settings(&mut self, ui: &mut Ui, heading: bool) {
        use aiscraft_engine::privacy::ner;
        let t = self.tokens.clone();
        let s = self.state.privacy.ner.clone();
        if heading {
            ui.label(RichText::new("Namenserkennung (Modell)").strong());
            ui.label(muted(
                &t,
                "Erkennt auch Namen, die in keiner Liste stehen, etwa Nachnamen ohne Anrede. Läuft auf diesem Rechner, ohne Internet. Treffer sind unsicher und werden ersetzt; in der Vorschau lässt du einzelne stehen.",
            ));
            ui.add_space(4.0);
        }
        let ask_id = egui::Id::unique("ner-install-ask");
        if !s.available {
            ui.label(small_muted(&t, "Diese Ausgabe von AIS.ChatCraft enthält die Namenserkennung nicht."));
        } else if !s.supported {
            ui.label(small_muted(&t, "Für dieses System gibt es die Namenserkennung nicht."));
        } else if let Some((done, total)) = s.progress {
            let share = if total > 0 { done as f32 / total as f32 } else { 0.0 };
            ui.add(egui::ProgressBar::new(share).text(format!("Wird geladen: {} von {} MB", done / 1_000_000, total.div_ceil(1_000_000))));
        } else if s.installed {
            ui.horizontal_wrapped(|ui| {
                ui.label(small_muted(&t, "Geladen und an."));
                if ui.small_button("Entfernen").clicked() {
                    self.dialog = Some(Dialog::Confirm {
                        text: "Namenserkennung entfernen? Die geladenen Dateien werden gelöscht.".into(),
                        command: "privacy.ner_remove".into(),
                        params: json!({}),
                    });
                }
            });
            if let Some(p) = &s.problem {
                ui.label(RichText::new(p).small().color(t.danger));
            }
        } else {
            let size = format!("{} MB", s.size.div_ceil(1_000_000));
            ui.label(small_muted(&t, format!("Größe: {size} (einmalig, im Datenordner)")));
            ui.label(small_muted(&t, format!("Modell: {}", ner::MODEL_TEXT)));
            ui.label(small_muted(&t, format!("Laufzeit: {}", ner::RUNTIME_TEXT)));
            ui.label(small_muted(&t, "Jede Datei wird mit ihrer festen SHA-256-Prüfsumme geprüft; stimmt sie nicht, bleibt nichts davon."));
            ui.add_space(4.0);
            let asking = ui.data(|d| d.get_temp::<bool>(ask_id)).unwrap_or(false);
            if !asking {
                if ui.button("Namenserkennung laden …").clicked() {
                    ui.data_mut(|d| d.insert_temp(ask_id, true));
                }
            } else {
                ui.label(RichText::new(format!("{size} von huggingface.co und pypi.org laden?")).strong());
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(RichText::new("Ja, laden").color(t.on_accent)).fill(t.accent)).clicked() {
                        ui.data_mut(|d| d.insert_temp(ask_id, false));
                        self.run("privacy.ner_install", json!({"yes": true}));
                    }
                    if ui.button("Abbrechen").clicked() {
                        ui.data_mut(|d| d.insert_temp(ask_id, false));
                    }
                });
            }
        }
    }
}

impl AisCraftApp {
    /// Vertex AI: how many models the project may use, which not and why, and a button to try
    /// them again (after enabling one in the Model Garden).
    fn model_checks(&mut self, ui: &mut Ui, b: &aiscraft_engine::BackendView) {
        let t = self.tokens.clone();
        let blocked: Vec<&aiscraft_core::ModelCheck> = b.model_checks.iter().filter(|m| !m.usable).collect();
        let usable = b.model_checks.len() - blocked.len();
        ui.horizontal_wrapped(|ui| {
            if b.model_checks.is_empty() {
                ui.label(small_muted(&t, "Modelle noch nicht geprüft"));
            } else {
                ui.label(small_muted(&t, format!("{usable} von {} Modellen nutzbar", b.model_checks.len())));
            }
            let checking = matches!(b.status, BackendStatus::Checking);
            if ui.add_enabled(!checking, egui::Button::new(RichText::new("Modelle neu prüfen").small())).clicked() {
                self.run("backend.models_check", json!({"id": b.config.id}));
            }
        });
        if blocked.is_empty() {
            return;
        }
        egui::CollapsingHeader::new(small_muted(&t, format!("Nicht freigeschaltet ({})", blocked.len()))).id_salt(("vertex-blocked", &b.config.id)).show(
            ui,
            |ui| {
                for m in blocked {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&m.name).small().strong());
                        ui.label(small_muted(&t, m.reason.as_deref().unwrap_or("nicht nutzbar")));
                    });
                }
            },
        );
    }
}

fn setting_row(ui: &mut Ui, t: &crate::theme::Tokens, title: &str, sub: &str, control: impl FnOnce(&mut Ui)) {
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(egui::vec2((w * 0.55).max(160.0), 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(crate::theme::semibold(title).size(15.0).color(t.text));
            ui.add(egui::Label::new(RichText::new(sub).size(13.0).color(t.muted)).wrap());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
    ui.add_space(12.0);
    let y = ui.cursor().top();
    ui.painter().line_segment([egui::pos2(ui.max_rect().left(), y), egui::pos2(ui.max_rect().right(), y)], egui::Stroke::new(1.0, t.border));
}

impl AisCraftApp {
    /// „Frühere Fassungen“ of one skill (#148): newest first, each with date, who made it and
    /// „Wiederherstellen“. Restoring keeps the current version in the list, so it can be undone.
    fn skill_history_body(&mut self, ui: &mut Ui, id: &str) -> bool {
        let t = self.tokens.clone();
        let Some(skill) = self.state.skills.iter().find(|s| s.id == id).cloned() else {
            // The skill is gone (deleted elsewhere): back to the list.
            self.dialog = Some(Dialog::Settings { tab: SettingsTab::Skills, new_note: String::new() });
            return false;
        };
        ui.heading("Frühere Fassungen");
        ui.label(muted(&t, format!("„{}“, zuletzt geändert {}", skill.title, fmt_time(skill.updated_at))));
        ui.label(small_muted(
            &t,
            format!(
                "Jede Änderung behält die Fassung davor, höchstens {}. Auch Wiederherstellen lässt sich so rückgängig machen.",
                aiscraft_engine::MAX_SKILL_VERSIONS
            ),
        ));
        ui.add_space(8.0);
        let versions = self.engine.call("skill.history", json!({"id": id})).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        if versions.is_empty() {
            ui.label(muted(&t, "Noch keine früheren Fassungen. Sobald du oder das Modell das Vorgehen ändert, steht die alte Fassung hier."));
        }
        egui::ScrollArea::vertical().max_height(420.0).auto_shrink([false, true]).show(ui, |ui| {
            for v in &versions {
                let n = v.get("version").and_then(Value::as_i64).unwrap_or(0);
                let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
                let at = v.get("at").and_then(Value::as_i64).unwrap_or(0);
                card(&t).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(fmt_time(at)).strong());
                        ui.label(small_muted(&t, text("source_label")));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Wiederherstellen").on_hover_text("Diese Fassung wieder verwenden; die jetzige bleibt hier").clicked() {
                                self.run("skill.restore", json!({"id": id, "version": n}));
                            }
                        });
                    });
                    let title = text("title");
                    if title != skill.title {
                        ui.label(small_muted(&t, format!("Titel: {title}")));
                    }
                    let when = text("when");
                    if !when.is_empty() {
                        ui.label(small_muted(&t, format!("Wann: {when}")));
                    }
                    let steps = text("steps");
                    let mut preview = steps.lines().take(4).collect::<Vec<_>>().join(" · ");
                    if steps.lines().count() > 4 {
                        preview.push_str(" …");
                    }
                    ui.add(egui::Label::new(small_muted(&t, preview)).wrap());
                });
                ui.add_space(6.0);
            }
        });
        ui.add_space(6.0);
        if ui.button("Zurück").clicked() {
            self.dialog = Some(Dialog::Settings { tab: SettingsTab::Skills, new_note: String::new() });
            return false;
        }
        true
    }
}

fn aiscraft_backends_cookie_name() -> &'static str {
    aiscraft_engine::SESSION_COOKIE
}

fn fmt_time(ms: i64) -> String {
    aiscraft_engine::format_local(ms)
}
