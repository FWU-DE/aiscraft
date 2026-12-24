//! Ansichten (#303, `design/ansichten`): „Büroalltag“ and „Unterricht“ show less than „Alles“.
//! This file draws what is theirs: the short sidebar with „Mehr Funktionen“, the small composer
//! with its plus menu and marks, the two start pages, the question on a first start and
//! Einstellungen › Ansicht. Only what shows changes; every command, the search and approvals
//! work the same in each view (`view.set` in the engine).

use aiscraft_core::BackendKind;
use aiscraft_engine::{BackendStatus, TaskStatus, ViewAreas};
use egui::{Align, Color32, CornerRadius, Id, Layout, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value, json};

use crate::app::AisCraftApp;
use crate::dialogs::{Dialog, SettingsTab, compact_row};
use crate::home::{GAP, TWO_COLUMNS, card_head, kind_name, starter_card};
use crate::icons::Icon;
use crate::theme::Tokens;
use crate::widgets::{accent_button, link_button, muted, plain, small_muted};

/// A failed task shows outside „Geplant“ for this long.
const FAILED_SHOWN_MS: i64 = 24 * 3_600_000;
/// „Dein Tag“ and „Geplant“ are equally high: a heading and three entries.
const CARD_HEIGHT: f32 = 184.0;
/// Edge of choice cards and switched-off switches: at least 3:1 on every surface.
pub(crate) const CONTROL_EDGE: Color32 = Color32::from_rgb(0x74, 0x86, 0x9a);

/// The areas of the sidebar that hold entries of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Area {
    Schedules,
    Bots,
    Projects,
    Create,
}

impl Area {
    fn icon(self) -> Icon {
        match self {
            Area::Schedules => Icon::Calendar,
            Area::Bots => Icon::Bot,
            Area::Projects => Icon::Folder,
            Area::Create => Icon::Pen,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Area::Schedules => "Geplant",
            Area::Bots => "Bots",
            Area::Projects => "Projekte",
            Area::Create => "Erstellen",
        }
    }
    fn on(self, a: ViewAreas) -> bool {
        match self {
            Area::Schedules => a.schedules,
            Area::Bots => a.bots,
            Area::Projects => a.projects,
            Area::Create => a.create,
        }
    }
}

/// The pages of the composer's plus menu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PlusPage {
    #[default]
    Main,
    Sources,
    Style,
    Create,
}

/// A mark in the composer: something the person changed, or what the next text creates.
struct Mark {
    icon: Icon,
    label: String,
    /// The menu page a click opens.
    page: PlusPage,
    reset: Reset,
}

#[derive(Clone, Copy)]
enum Reset {
    Protect,
    Sources,
    Style,
    Create,
}

/// Something that waits for the person.
struct Waiting {
    title: String,
    text: String,
    button: &'static str,
    command: &'static str,
    params: Value,
}

/// The view's name for people.
fn views() -> [(&'static str, Icon, &'static str); 3] {
    [("office", Icon::House, "Büroalltag"), ("teaching", Icon::Book, "Unterricht"), ("all", Icon::Layers, "Alles")]
}

impl AisCraftApp {
    /// „Büroalltag“ or „Unterricht“.
    pub(crate) fn slim_view(&self) -> bool {
        self.state.settings.view != "all"
    }

    /// Whether an area shows in the sidebar: switched on, or opened through „Mehr Funktionen“.
    pub(crate) fn area_shown(&self, area: Area) -> bool {
        area.on(self.state.settings.view_areas) || self.side_open == Some(area)
    }

    /// The first AIS.chat that offers pictures.
    pub(crate) fn image_backend(&self) -> Option<String> {
        self.state
            .backends
            .iter()
            .find(|b| b.config.kind == BackendKind::AisChat && matches!(b.status, BackendStatus::Ready { .. }) && !b.image_models.is_empty())
            .map(|b| b.config.id.clone())
    }

    pub(crate) fn new_image(&mut self, backend: &str) {
        self.leave_pages();
        self.run("chat.new_image", json!({"backend": backend}));
        self.focus_composer = true;
    }

    /// From „Entdecken“, the archive or the documents back to the chat or the start page.
    fn leave_pages(&mut self) {
        self.explore = None;
        self.archive = None;
        self.documents = None;
    }

    fn open_settings(&mut self, tab: SettingsTab) {
        self.dialog = Some(Dialog::Settings { tab, new_note: String::new() });
    }

    // ---- sidebar ---------------------------------------------------------------------------

    /// The sidebar of a slim view: a row per area, whose entries unfold below it, then the chats.
    pub(crate) fn slim_sidebar(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        let on_start = self.state.current.is_none() && self.explore.is_none() && self.archive.is_none() && self.documents.is_none();
        if crate::kit::side_area_item(ui, &t, Icon::House, "Start", 0, on_start, false).clicked() {
            self.close_chat();
        }
        if self.area_shown(Area::Schedules) {
            let n = self.state.schedules.iter().filter(|s| s.enabled).count();
            self.area_row(ui, Area::Schedules, n);
        }
        if self.side_open != Some(Area::Schedules) {
            self.background_rows(ui);
        }
        if self.area_shown(Area::Bots) {
            self.area_row(ui, Area::Bots, self.state.bots.len());
        }
        if self.area_shown(Area::Create) {
            self.area_row(ui, Area::Create, 0);
        }
        if self.state.settings.view_areas.explore {
            let r = crate::kit::side_area_item(ui, &t, Icon::Explore, "Entdecken", 0, self.explore.is_some(), false);
            if r.on_hover_text("Assistenten, Dialogpartner und Lernszenarien aus AIS.chat").clicked() {
                self.open_explore();
            }
        }
        if self.area_shown(Area::Projects) {
            self.area_row(ui, Area::Projects, self.state.projects.len());
        }
        ui.add_space(12.0);
        self.chat_list(ui);
        self.remote_section(ui);
    }

    /// A quiet heading in the sidebar.
    pub(crate) fn plain_heading(&self, ui: &mut Ui, text: &str) {
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(crate::theme::semibold(text).size(12.5).color(self.tokens.side_muted));
        });
        ui.add_space(4.0);
    }

    fn area_row(&mut self, ui: &mut Ui, area: Area, count: usize) {
        let t = self.tokens.clone();
        let open = self.side_open == Some(area);
        let r = crate::kit::side_area_item(ui, &t, area.icon(), area.label(), count, false, open);
        let r = r.on_hover_text(if open { format!("{} zuklappen", area.label()) } else { format!("{} zeigen", area.label()) });
        if r.clicked() {
            self.side_open = (!open).then_some(area);
        }
        if !open {
            return;
        }
        self.side_nested = true;
        ui.indent(("side-area", area.label()), |ui| match area {
            Area::Schedules => {
                self.schedules_section(ui);
                self.tasks_section(ui);
            }
            Area::Bots => self.bots_section(ui),
            Area::Projects => self.projects_section(ui),
            Area::Create => {
                let r = crate::kit::side_item(ui, &t, Icon::Sparkles, "Mit KI erstellen", false);
                let r = r.on_hover_text("Lern-App, Arbeitsblatt, H5P-Quiz, Whiteboard oder Termine erstellen lassen");
                egui::Popup::menu(&r).show(|ui| self.create_items(ui));
                self.image_entry(ui);
                self.artifacts_section(ui);
            }
        });
        self.side_nested = false;
        ui.add_space(6.0);
    }

    /// Background work that must not go unseen while „Geplant“ is folded or switched off: what
    /// runs, waits for the person or failed.
    pub(crate) fn background_rows(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        let now = aiscraft_engine::now_ms();
        let mut rows: Vec<(TaskStatus, String, &'static str, Value)> = Vec::new();
        for s in &self.state.schedules {
            let Some(st) = aiscraft_engine::schedule_status(&self.state, s).filter(|st| *st != TaskStatus::Done) else { continue };
            let (cmd, params) = match &s.conversation_id {
                Some(c) => ("chat.open", json!({"id": c})),
                None => ("app.settings", json!({"open": true, "tab": "schedules"})),
            };
            rows.push((st, s.title.clone(), cmd, params));
        }
        for x in &self.state.tasks {
            let st = aiscraft_engine::task_status(&self.state, x);
            let recent = x.finished_at.is_none_or(|at| now - at < FAILED_SHOWN_MS);
            if st != TaskStatus::Done && recent {
                rows.push((st, x.title.clone(), "task.open", json!({"id": x.id})));
            }
        }
        if rows.is_empty() {
            return;
        }
        rows.truncate(4);
        if self.slim_view() && self.area_shown(Area::Schedules) {
            // They belong to „Geplant“ above.
            ui.indent("side-background", |ui| self.paint_background_rows(ui, &t, rows));
        } else {
            self.paint_background_rows(ui, &t, rows);
        }
    }

    fn paint_background_rows(&mut self, ui: &mut Ui, t: &Tokens, rows: Vec<(TaskStatus, String, &'static str, Value)>) {
        for (st, title, cmd, params) in rows {
            let icon = match st {
                TaskStatus::Working => Icon::Refresh,
                TaskStatus::Waiting => Icon::Bell,
                TaskStatus::Failed => Icon::Warning,
                TaskStatus::Done => Icon::Info,
            };
            // The icon shows the status, the tooltip and screen readers say it.
            let label = format!("{title} · {}", st.label());
            let r = crate::kit::side_item(ui, t, icon, &title, false);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
            if r.on_hover_text(&label).clicked() {
                self.leave_pages();
                self.run(cmd, params);
            }
        }
    }

    /// „Mehr Funktionen“ above the account: the areas that do not show, the archive, and the
    /// way to change what shows. Nothing where everything shows.
    pub(crate) fn more_functions(&mut self, ui: &mut Ui) {
        let areas = self.state.settings.view_areas;
        if !self.slim_view() && areas == ViewAreas::default() {
            return;
        }
        let t = self.tokens.clone();
        let r = crate::kit::side_area_item(ui, &t, Icon::Grid, "Mehr Funktionen", 0, false, false);
        Icon::ChevronRight.paint(ui.painter(), crate::kit::side_more_rect(r.rect).center(), 15.0, t.side_muted);
        ui.add_space(6.0);
        let width = (r.rect.width() - 2.0 * f32::from(ui.style().spacing.menu_margin.left) - 2.0).max(160.0);
        egui::Popup::menu(&r).show(|ui| {
            // The menu lies on the page, not on the sidebar.
            let key = &self.theme_key;
            let t = crate::theme::resolve(&key.0, key.1, key.2 == "off", &self.omarchy);
            ui.visuals_mut().override_text_color = Some(t.text);
            // As wide as its row, so it covers the sidebar only.
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(small_muted(&t, "In deiner Seitenleiste ausgeblendet"));
            for area in [Area::Schedules, Area::Bots, Area::Create, Area::Projects] {
                if area.on(areas) {
                    continue;
                }
                let value = if self.side_open == Some(area) { "wird gezeigt" } else { "" };
                if menu_row(ui, &t, area.icon(), area.label(), value, false).clicked() {
                    self.side_open = (self.side_open != Some(area)).then_some(area);
                    self.sidebar_open = true;
                    ui.close();
                }
            }
            if !areas.create && menu_row(ui, &t, Icon::File, "Dokumente", "", false).clicked() {
                self.open_documents();
                ui.close();
            }
            if !areas.explore && menu_row(ui, &t, Icon::Explore, "Entdecken", "", false).clicked() {
                self.open_explore();
                ui.close();
            }
            if menu_row(ui, &t, Icon::History, "Archiv und Papierkorb", "", false).clicked() {
                self.open_archive(false);
                ui.close();
            }
            ui.separator();
            if menu_row(ui, &t, Icon::Sliders, "Seitenleiste anpassen", "", false).clicked() {
                self.open_settings(SettingsTab::View);
                ui.close();
            }
        });
    }

    // ---- composer --------------------------------------------------------------------------

    /// „AIS.chat, GPT-5“.
    pub(crate) fn service_and_model(&self) -> String {
        let sel = &self.state.selection;
        match self.state.backend(&sel.backend_id) {
            Some(b) if sel.model_id.is_empty() => format!("{}, kein Modell", b.config.name),
            Some(b) => format!("{}, {}", b.config.name, self.state.model_name(&sel.backend_id, &sel.model_id)),
            None => "Dienst wählen".into(),
        }
    }

    /// Whether the person changed the sources. A service that takes no notes by itself (AIS.chat
    /// without consent) is no change.
    fn sources_changed(&self) -> bool {
        let (s, d) = (&self.state.selection.sources, aiscraft_core::Sources::default());
        (s.tools, s.memory, s.project, s.history, s.web, s.inline, s.other_services, s.own_style, s.knowledge)
            != (d.tools, d.memory, d.project, d.history, d.web, d.inline, d.other_services, d.own_style, d.knowledge)
            || s.connectors.is_some()
            || s.effort.is_some()
    }

    fn style_name(&self) -> Option<&'static str> {
        let id = self.state.selection.sources.style.as_deref()?;
        aiscraft_core::STYLES.iter().find(|(k, _)| *k == id).map(|(_, l)| *l)
    }

    fn marks(&self) -> Vec<Mark> {
        let mut out = Vec::new();
        if let Some((cmd, what)) = self.create_pending {
            out.push(Mark { icon: create_icon(cmd), label: what.to_string(), page: PlusPage::Create, reset: Reset::Create });
        }
        if self.state.protection_on() {
            out.push(Mark { icon: Icon::Shield, label: "Namen geschützt".into(), page: PlusPage::Main, reset: Reset::Protect });
        }
        if self.sources_changed() {
            let on = self.sources_on();
            let label = if on < 4 { format!("Quellen {on} von 4") } else { "Quellen angepasst".to_string() };
            out.push(Mark { icon: Icon::Book, label, page: PlusPage::Sources, reset: Reset::Sources });
        }
        if let Some(style) = self.style_name() {
            out.push(Mark { icon: Icon::Pen, label: format!("Stil: {style}"), page: PlusPage::Style, reset: Reset::Style });
        }
        out
    }

    fn reset_mark(&mut self, r: Reset) {
        match r {
            Reset::Protect => self.toggle_protection(),
            Reset::Sources => self.run(
                "chat.set_sources",
                json!({"tools": true, "memory": true, "project": true, "history": true, "web": true, "inline": false, "other_services": false,
                    "own_style": true, "knowledge": true, "connectors": null, "effort": null}),
            ),
            Reset::Style => self.run("chat.set_style", json!({"style": "normal"})),
            Reset::Create => self.create_pending = None,
        }
        self.focus_composer = true;
    }

    /// The small composer's row: plus and marks on the left; model, microphone and send on the
    /// right. Marks that do not fit get a row of their own above.
    pub(crate) fn slim_tools(&mut self, ui: &mut Ui, generating: bool, send: &mut bool) {
        let t = self.tokens.clone();
        self.composer_need = 0.0;
        let marks = self.marks();
        let voice = self.state.voice_mode.is_some();
        let avail = ui.available_width();
        // Next to the model: plus, microphone, send and the gaps; the model gets what is left.
        let model_max = (avail - 200.0).clamp(40.0, 260.0);
        let model_w = crate::kit::line(ui, &self.service_and_model(), crate::kit::font(14.0, crate::theme::MEDIUM), t.text2, model_max).size().x;
        let right = if voice { 210.0 } else { model_w + 36.0 + 36.0 + 40.0 + 24.0 };
        let marks_w: f32 = marks.iter().map(|m| mark_width(ui, &t, m) + 6.0).sum();
        let fits = 46.0 + marks_w + right <= avail;
        // (menu page to open, thing to reset)
        let draw = |ui: &mut Ui, out: &mut (Option<PlusPage>, Option<Reset>)| {
            for m in &marks {
                let (body, x) = mark(ui, &t, m);
                if x {
                    out.1 = Some(m.reset);
                } else if body {
                    out.0 = Some(m.page);
                }
            }
        };
        let mut hit = (None, None);
        if !fits && !marks.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                draw(ui, &mut hit);
            });
            ui.add_space(6.0);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // An id of its own: marks coming and going must not close the open menu.
            let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            let plus = ui.interact(rect, Id::unique("composer-plus"), Sense::click());
            plus.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Anhängen und einstellen"));
            let popup = egui::Popup::default_response_id(&plus);
            let is_open = egui::Popup::is_id_open(ui.ctx(), popup);
            let (fill, fg) = if is_open { (t.accent_soft, t.accent_ink) } else { (t.chip, t.chip_text) };
            ui.painter().circle_filled(rect.center(), 20.0, fill);
            if plus.hovered() || plus.has_focus() {
                ui.painter().circle_filled(rect.center(), 20.0, t.text.gamma_multiply(0.06));
            }
            Icon::Plus.paint(ui.painter(), rect.center(), 20.0, fg);
            crate::kit::focus_ring(ui, &plus, rect, 20.0, 2.0, t.accent);
            if plus.clicked() && !is_open {
                self.plus_page = PlusPage::Main;
            }
            egui::Popup::from_toggle_button_response(&plus).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| self.plus_menu(ui, popup));
            // Esc closed the menu: the keyboard goes on at its button.
            if is_open && !egui::Popup::is_id_open(ui.ctx(), popup) && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                plus.request_focus();
            }
            plus.on_hover_text("Anhängen, Quellen, Stil, Erstellen");
            if fits {
                draw(ui, &mut hit);
            }
            if let Some(page) = hit.0 {
                self.plus_page = page;
                egui::Popup::open_id(ui.ctx(), popup);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if voice {
                    if crate::kit::pill(ui, &t, crate::kit::Pill::Accent2, Some(Icon::Speaker), "Sprachmodus beenden", 14.5, None).clicked() {
                        self.run("voice.mode", json!({"on": false}));
                    }
                    return;
                }
                self.send_button(ui, generating, false, send);
                self.mic_button(ui);
                if !self.state.recording || avail > 520.0 {
                    self.model_menu(ui, Some(model_max));
                }
            });
        });
        if let Some(r) = hit.1 {
            self.reset_mark(r);
        }
    }

    fn plus_menu(&mut self, ui: &mut Ui, popup: Id) {
        let t = self.tokens.clone();
        ui.set_width(330.0_f32.min(ui.ctx().content_rect().width() - 60.0));
        ui.spacing_mut().item_spacing.y = 2.0;
        if self.plus_page != PlusPage::Main {
            let title = match self.plus_page {
                PlusPage::Sources => "Quellen",
                PlusPage::Style => "Antwortstil",
                _ => "Etwas erstellen",
            };
            if menu_row(ui, &t, Icon::ChevronLeft, title, "zurück", false).clicked() {
                self.plus_page = PlusPage::Main;
                self.style_draft = None;
                return;
            }
            ui.separator();
        }
        let max = (ui.ctx().content_rect().height() * 0.6).max(200.0);
        egui::ScrollArea::vertical().max_height(max).min_scrolled_height(max).auto_shrink([false, true]).show(ui, |ui| match self.plus_page {
            PlusPage::Main => self.plus_main(ui),
            PlusPage::Sources => self.sources_body(ui, popup),
            PlusPage::Style => self.style_body(ui, popup),
            PlusPage::Create => self.create_page(ui),
        });
    }

    fn plus_main(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        if menu_row(ui, &t, Icon::Clip, "Datei anhängen", "", false).clicked() {
            ui.close();
            if let Some(files) = rfd::FileDialog::new().pick_files() {
                self.take_files(files);
            }
        }
        if menu_row(ui, &t, Icon::Globe, "Webseite anhängen", "", false).clicked() {
            self.link_input = Some(String::new());
            ui.close();
        }
        ui.separator();
        let on = self.sources_on();
        let sources = if on == 4 && !self.sources_changed() { "Alle".to_string() } else { format!("{on} von 4") };
        if menu_row(ui, &t, Icon::Book, "Quellen", &sources, true).clicked() {
            self.plus_page = PlusPage::Sources;
        }
        if menu_row(ui, &t, Icon::Pen, "Antwortstil", self.style_name().unwrap_or("Normal"), true).clicked() {
            self.plus_page = PlusPage::Style;
        }
        let on = self.state.protection_on();
        let r = menu_row(ui, &t, Icon::Shield, "Namen schützen", "", false);
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, "Namen schützen"));
        let knob = egui::Rect::from_center_size(pos2(r.rect.right() - 31.0, r.rect.center().y), vec2(42.0, 24.0));
        crate::widgets::paint_toggle(ui, &t, knob, on, if on { 1.0 } else { 0.0 });
        if r.on_hover_text("Ersetzt Namen aus deinen Klassenlisten und Kontaktdaten vor dem Senden durch Platzhalter.").clicked() {
            self.toggle_protection();
            if self.dialog.is_some() {
                ui.close();
            }
        }
        ui.separator();
        if menu_row(ui, &t, Icon::Speaker, "Sprachmodus starten", "", false).clicked() {
            self.run("voice.mode", json!({"on": true}));
            ui.close();
        }
        if menu_row(ui, &t, Icon::Layers, "Etwas erstellen", "Dokument, Quiz, Bild", true).clicked() {
            self.plus_page = PlusPage::Create;
        }
    }

    /// What the model creates from a topic, an empty document, and a picture where AIS.chat offers it.
    fn create_page(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        for (_, cmd, what, tip) in crate::learn_panel::CREATE_KINDS {
            if menu_row(ui, &t, create_icon(cmd), what, "", false).on_hover_text(tip).clicked() {
                self.create_kind(cmd, what);
                ui.close();
            }
        }
        ui.separator();
        if menu_row(ui, &t, Icon::File, "Leeres Dokument", "", false).clicked() {
            self.run("artifact.create", json!({"kind": "document"}));
            ui.close();
        }
        if let Some(b) = self.image_backend()
            && menu_row(ui, &t, Icon::Image, "Bild", "", false).on_hover_text("Neuer Bild-Chat: beschreibe, was das Bild zeigen soll").clicked()
        {
            self.new_image(&b);
            ui.close();
        }
    }

    /// Under the first thing created by asking, while „Erstellen“ does not show: whether it
    /// should. Asked once.
    pub(crate) fn create_offer(&mut self, ui: &mut Ui) {
        let s = &self.state.settings;
        if s.view_areas.create || s.create_hint_done {
            return;
        }
        let Some(chat) = self.state.current.as_deref() else { return };
        if self.state.is_generating(chat) || !self.state.artifacts.iter().any(|a| a.conversation_id.as_deref() == Some(chat)) {
            return;
        }
        let t = self.tokens.clone();
        let mut answer = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(muted(&t, "Brauchst du das öfter? „Erstellen“ kann in der Seitenleiste stehen."));
            if crate::kit::pill(ui, &t, crate::kit::Pill::Ghost, None, "Anzeigen", 13.5, None).clicked() {
                answer = Some(true);
            }
            if link_button(ui, &t, "Nein danke").clicked() {
                answer = Some(false);
            }
        });
        ui.add_space(12.0);
        if let Some(show) = answer {
            if show {
                self.run("view.set", json!({"areas": {"create": true}}));
            }
            self.run("settings.set", json!({"key": "create_hint_done", "value": true}));
        }
    }

    // ---- start pages -----------------------------------------------------------------------

    /// The start page of „Büroalltag“ and „Unterricht“.
    pub(crate) fn slim_home(&mut self, ui: &mut Ui, first: Option<&str>, date: &str, hello: &str) {
        let t = self.tokens.clone();
        let w = ui.available_width();
        let narrow = w < TWO_COLUMNS;
        let fresh = self.state.conversations.is_empty() && self.state.schedules.is_empty();
        let hello = if fresh { "Willkommen" } else { hello };
        let greeting = first.map_or_else(|| format!("{hello}."), |n| format!("{hello}, {n}."));
        ui.label(crate::theme::medium(date).size(15.0).color(t.text2));
        ui.add_space(2.0);
        ui.add(egui::Label::new(crate::theme::bold(greeting).size(if narrow { 34.0 } else { 40.0 }).color(t.text)).wrap());
        ui.add_space(16.0);
        self.signed_out_banner(ui);
        self.composer_big = true;
        self.composer(ui);
        ui.add_space(14.0);
        self.waiting_banner(ui);
        if self.state.settings.view == "teaching" {
            self.teaching_home(ui, w);
        } else {
            // Side by side both are equally high; stacked, each is as high as its content.
            if narrow {
                self.card_row(ui, false, |a, ui| a.day_card(ui, 0.0), |a, ui| a.planned_card(ui, 0.0));
            } else {
                self.card_row(ui, true, |a, ui| a.day_card(ui, CARD_HEIGHT), |a, ui| a.planned_card(ui, CARD_HEIGHT));
            }
        }
        ui.add_space(24.0);
    }

    /// The chosen AIS.chat has signed the person out: say so above the composer. Without any
    /// service, the card of the other view.
    fn signed_out_banner(&mut self, ui: &mut Ui) {
        let sel = self.state.selection.backend_id.clone();
        let out = self
            .state
            .backend(&sel)
            .filter(|b| b.config.kind == BackendKind::AisChat && b.has_secret && matches!(b.status, BackendStatus::SignedOut { .. }))
            .map(|b| b.config.name.clone());
        let Some(name) = out else {
            self.not_connected_card(ui);
            return;
        };
        let t = self.tokens.clone();
        let title = format!("Du bist bei {name} abgemeldet");
        let look = Banner { fill: t.surface, edge: CONTROL_EDGE, icon: Icon::Info, icon_color: t.danger, text: t.text, text2: t.text2 };
        if banner(ui, &t, &look, &title, "Dein Text bleibt stehen. Zum Senden meldest du dich neu an.", "Neu anmelden", |_| {}) {
            self.dialog = Some(Dialog::login(&sel));
        }
        ui.add_space(14.0);
    }

    /// What waits for the person, the oldest first: approvals in any chat, then bots' questions.
    fn waiting(&self) -> Vec<Waiting> {
        let mut out: Vec<Waiting> = self
            .state
            .approvals
            .iter()
            .map(|a| {
                let title = self.state.conversation(&a.conversation_id).map(|c| self.engine.reveal(&c.id, &c.title)).filter(|t| !t.trim().is_empty());
                Waiting {
                    title: title.unwrap_or_else(|| "Rückfrage".into()),
                    text: waiting_text(&a.tool, &a.label),
                    button: "Prüfen",
                    command: "chat.open",
                    params: json!({"id": a.conversation_id}),
                }
            })
            .collect();
        out.extend(self.state.bots.iter().filter_map(|b| {
            let q = b.question.as_deref()?;
            Some(Waiting {
                title: format!("{} hat eine Frage", b.name),
                text: plain(&self.engine.reveal(&b.conversation_id, q)),
                button: "Antworten",
                command: "bot.open",
                params: json!({"id": b.id}),
            })
        }));
        out
    }

    fn waiting_banner(&mut self, ui: &mut Ui) {
        let list = self.waiting();
        let Some(first) = list.first() else { return };
        let t = self.tokens.clone();
        let look =
            Banner { fill: t.accent2_soft, edge: t.accent2.gamma_multiply(0.4), icon: Icon::Bell, icon_color: t.accent2_ink, text: t.text, text2: t.text2 };
        let mut go: Option<usize> = None;
        let title = format!("Wartet auf dich: {}", first.title);
        let clicked = banner(ui, &t, &look, &title, &first.text, first.button, |ui| {
            if list.len() > 1 {
                let r = crate::kit::pill(ui, &t, crate::kit::Pill::Link, None, &format!("und {} weitere", list.len() - 1), 13.5, Some(Icon::ChevronDown));
                egui::Popup::menu(&r).show(|ui| {
                    ui.set_width(320.0);
                    for (i, w) in list.iter().enumerate().skip(1) {
                        if menu_row(ui, &t, Icon::Bell, &w.title, "", true).on_hover_text(&w.text).clicked() {
                            go = Some(i);
                            ui.close();
                        }
                    }
                });
            }
        });
        if let Some(w) = go.or(clicked.then_some(0)).and_then(|i| list.get(i)) {
            self.run(w.command, w.params.clone());
        }
        ui.add_space(14.0);
    }

    /// The schedule „Dein Tag“ shows: the one named so, else the first that runs every (work)day.
    fn day_schedule(&self) -> Option<aiscraft_engine::Schedule> {
        let named = |s: &&aiscraft_engine::Schedule| s.title.to_lowercase().contains("tagesüberblick");
        let daily = |s: &&aiscraft_engine::Schedule| {
            let f: Vec<&str> = s.cron.as_deref().unwrap_or_default().split_whitespace().collect();
            matches!(f.as_slice(), [m, h, "*", "*", "*" | "1-5"] if m.parse::<u8>().is_ok() && h.parse::<u8>().is_ok())
        };
        let live = || self.state.schedules.iter().filter(|s| s.enabled && !s.watch);
        live().find(named).or_else(|| live().find(daily)).cloned()
    }

    fn day_card(&mut self, ui: &mut Ui, height: f32) {
        self.home_card(ui, |app, ui| {
            let t = app.tokens.clone();
            ui.set_min_height(height);
            let Some(s) = app.day_schedule() else {
                card_head(ui, &t, "Dein Tag", None);
                app.day_empty(ui);
                return;
            };
            let job = s.conversation_id.as_ref().and_then(|c| app.state.running.iter().find(|j| &j.id == c)).cloned();
            let has = job.is_none() && s.issue.is_none() && s.last_result.is_some();
            if card_head(ui, &t, "Dein Tag", has.then_some("Öffnen"))
                && let Some(c) = &s.conversation_id
            {
                app.run("chat.open", json!({"id": c}));
            }
            let run_now = |app: &mut Self, ui: &mut Ui| {
                ui.add_space(8.0);
                if crate::kit::pill(ui, &t, crate::kit::Pill::Ghost, None, "Jetzt ausführen", 14.0, None).clicked() {
                    app.run("schedule.run", json!({"id": s.id}));
                }
            };
            if let Some(job) = job {
                let step = job.step.map(|x| format!(": {x}")).unwrap_or_default();
                ui.add(egui::Label::new(muted(&t, format!("Überblick wird erstellt{step}"))).wrap());
                ui.add_space(6.0);
                for share in [0.8, 0.65, 0.5] {
                    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width() * share, 12.0), Sense::hover());
                    ui.painter().rect_filled(rect, CornerRadius::same(6), t.opaque(t.sunken));
                    ui.add_space(8.0);
                }
            } else if let Some(issue) = &s.issue {
                ui.add(egui::Label::new(RichText::new(&issue.text).color(t.text2)).wrap());
                run_now(app, ui);
            } else if let Some(result) = &s.last_result {
                let text = s.conversation_id.as_ref().map(|c| app.engine.reveal(c, result)).unwrap_or_else(|| result.clone());
                let lines = day_lines(&text);
                let font = || crate::kit::font(14.5, crate::theme::SEMIBOLD);
                let times = lines.iter().filter_map(|l| l.0.as_ref()).map(|x| crate::kit::line(ui, x, font(), t.accent_ink, 130.0).size().x);
                let col = times.fold(0.0, f32::max);
                for line in lines {
                    ui.horizontal(|ui| match line {
                        (Some(time), title) => {
                            let g = crate::kit::line(ui, &time, font(), t.accent_ink, 130.0);
                            let (rect, r) = ui.allocate_exact_size(vec2(col, g.size().y), Sense::hover());
                            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &time));
                            ui.painter().galley(rect.min, g, t.accent_ink);
                            ui.add_space(8.0);
                            ui.add(egui::Label::new(RichText::new(&title).size(14.5)).truncate()).on_hover_text(&title);
                        }
                        (None, title) => {
                            ui.add(egui::Label::new(RichText::new(&title).size(14.5)).truncate()).on_hover_text(&title);
                        }
                    });
                    ui.add_space(3.0);
                }
                let at = s.last_run.map(|at| aiscraft_engine::friendly_time(at, aiscraft_engine::now_ms())).unwrap_or_default();
                ui.add_space(4.0);
                ui.add(egui::Label::new(small_muted(&t, format!("Aus „{}“, {at}", s.title))).truncate());
            } else {
                let next = aiscraft_engine::schedule_next_run(&s, aiscraft_engine::now_ms()).map(aiscraft_engine::format_local).unwrap_or_default();
                ui.add(egui::Label::new(muted(&t, format!("Hier steht das Ergebnis von „{}“. Nächster Lauf: {next}.", s.title))).wrap());
                run_now(app, ui);
            }
        });
    }

    /// „Dein Tag“ before there is a schedule: first the calendar, then the schedule.
    fn day_empty(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        let connected = self.state.connectors.iter().any(|c| c.enabled && has_calendar_or_mail(c));
        let (text, button) = if connected {
            ("Lass dir jeden Werktag um 7:00 zusammenstellen, was ansteht.", "Tagesüberblick anlegen")
        } else {
            ("Verbinde Kalender und Mail. Dann steht hier jeden Morgen, was ansteht.", "Kalender verbinden")
        };
        ui.add(egui::Label::new(muted(&t, text)).wrap());
        ui.add_space(10.0);
        if crate::kit::pill(ui, &t, crate::kit::Pill::Ghost, None, button, 14.0, None).clicked() {
            if connected {
                self.dialog = Some(Dialog::AddSchedule {
                    title: "Tagesüberblick".into(),
                    prompt: "Stell mir zusammen, was heute ansteht: die Termine aus meinem Kalender und Mails, auf die ich antworten muss. Zeig die Termine als Ablauf-Karte (aiscraft-card, Typ schedule). Ändere und sende nichts.".into(),
                    when: "0 7 * * 1-5".into(),
                    recurring: true,
                    watch: false,
                });
            } else {
                self.open_settings(SettingsTab::Connectors);
            }
        }
    }

    fn planned_card(&mut self, ui: &mut Ui, height: f32) {
        self.home_card(ui, |app, ui| {
            let t = app.tokens.clone();
            ui.set_min_height(height);
            if card_head(ui, &t, "Geplant", (!app.state.schedules.is_empty()).then_some("Alle")) {
                app.open_settings(SettingsTab::Schedules);
            }
            if app.state.schedules.is_empty() {
                ui.add(egui::Label::new(muted(&t, "Lass einen Auftrag regelmäßig laufen, etwa freitags den Wochenbericht.")).wrap());
                ui.add_space(10.0);
                if crate::kit::pill(ui, &t, crate::kit::Pill::Ghost, None, "Zeitplan anlegen", 14.0, None).clicked() {
                    app.dialog =
                        Some(Dialog::AddSchedule { title: String::new(), prompt: String::new(), when: "0 14 * * 5".into(), recurring: true, watch: false });
                }
                return;
            }
            let now = aiscraft_engine::now_ms();
            let mut list: Vec<_> = app.state.schedules.iter().map(|s| (s.clone(), aiscraft_engine::schedule_next_run(s, now))).collect();
            // What failed first, then by the next run, paused ones last.
            list.sort_by_key(|(s, next)| (s.issue.is_none(), !s.enabled || next.is_none(), next.unwrap_or(i64::MAX)));
            for (s, next) in list.iter().take(3) {
                let status = aiscraft_engine::schedule_status(&app.state, s);
                let (line, color) = match (status, s.enabled) {
                    (Some(TaskStatus::Working), _) => ("Läuft gerade".to_string(), t.muted),
                    (Some(TaskStatus::Waiting), _) => ("Wartet auf dich".to_string(), t.accent2_ink),
                    (Some(TaskStatus::Failed), _) => {
                        let at = s.issue.as_ref().map(|i| aiscraft_engine::friendly_time(i.at, now)).unwrap_or_default();
                        (format!("Gescheitert, {at}"), t.danger)
                    }
                    (_, false) => ("Pausiert".to_string(), t.muted),
                    _ => match (&s.cron, next) {
                        (Some(rule), _) => (aiscraft_engine::schedule_rule_text(rule), t.muted),
                        (None, Some(at)) => (aiscraft_engine::format_local(*at), t.muted),
                        (None, None) => ("Kein weiterer Lauf".to_string(), t.muted),
                    },
                };
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}, {line}", s.title)));
                if r.hovered() || r.has_focus() {
                    ui.painter().rect_filled(rect.expand2(vec2(8.0, 1.0)), CornerRadius::same(8), t.text.gamma_multiply(0.05));
                }
                crate::kit::focus_ring(ui, &r, rect.expand2(vec2(8.0, 1.0)), 8.0, -2.0, t.accent);
                let g1 = crate::kit::line(ui, &s.title, crate::kit::font(14.5, crate::theme::SEMIBOLD), t.text, rect.width());
                let g2 = crate::kit::line(ui, &line, crate::kit::font(13.0, ""), color, rect.width());
                ui.painter().galley(rect.min + vec2(0.0, 1.0), g1, t.text);
                ui.painter().galley(rect.min + vec2(0.0, 19.0), g2, color);
                if r.clicked() {
                    match &s.conversation_id {
                        Some(c) => app.run("chat.open", json!({"id": c})),
                        None => app.open_settings(SettingsTab::Schedules),
                    }
                }
                ui.add_space(4.0);
            }
            if list.len() > 3 {
                ui.label(small_muted(&t, format!("und {} weitere", list.len() - 3)));
            }
        });
    }

    fn teaching_home(&mut self, ui: &mut Ui, w: f32) {
        let t = self.tokens.clone();
        const CARDS: [(Icon, &str, &str, &str); 3] = [
            (Icon::Table, "Arbeitsblatt", "Am Rechner oder auf Papier", "worksheet.request"),
            (Icon::Quiz, "H5P-Quiz", "Für Moodle, Mebis und ByCS", "h5p.request"),
            (Icon::App, "Lern-App", "Interaktiv, läuft im Browser", "learning_app.request"),
        ];
        let cols = if w < 520.0 { 1 } else { 3 };
        let cw = ((w - GAP * (cols as f32 - 1.0)) / cols as f32).max(80.0);
        for row in CARDS.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                for (icon, what, line, cmd) in row {
                    // The next text is the topic; one already typed stays and waits for Enter.
                    if starter_card(ui, &t, *icon, what, line, cw).clicked() {
                        self.create_pending = Some((cmd, what));
                        self.focus_composer = true;
                    }
                }
            });
            ui.add_space(GAP);
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label(crate::theme::bold("Zuletzt bearbeitet").size(18.0).color(t.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.state.artifacts.is_empty() && crate::kit::pill(ui, &t, crate::kit::Pill::Link, None, "Alle", 14.0, None).clicked() {
                    self.open_documents();
                }
            });
        });
        ui.add_space(6.0);
        let mut items: Vec<_> = self.state.artifacts.clone();
        items.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        items.truncate(4);
        self.home_card(ui, |app, ui| {
            if items.is_empty() {
                ui.add(egui::Label::new(muted(&t, "Noch nichts erstellt. Wähle oben, was entstehen soll, oder beschreib es im Eingabefeld.")).wrap());
                return;
            }
            let now = aiscraft_engine::now_ms();
            for (i, a) in items.iter().enumerate() {
                if i > 0 {
                    let y = ui.cursor().top();
                    ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, t.border));
                }
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &a.title));
                if r.hovered() || r.has_focus() {
                    ui.painter().rect_filled(rect.expand2(vec2(8.0, 0.0)), CornerRadius::same(8), t.text.gamma_multiply(0.05));
                }
                crate::kit::focus_ring(ui, &r, rect.expand2(vec2(8.0, 0.0)), 8.0, -2.0, t.accent);
                let p = ui.painter();
                crate::learn_panel::kind_lucide(a.kind).paint(p, pos2(rect.left() + 9.0, rect.center().y), 18.0, t.text2);
                let kind = format!("{}, {}", kind_name(a.kind), aiscraft_engine::friendly_time(a.updated_at, now));
                let g2 = crate::kit::line(ui, &kind, crate::kit::font(13.0, ""), t.muted, rect.width() * 0.5);
                let room = rect.width() - 30.0 - g2.size().x - 12.0;
                let g1 = crate::kit::line(ui, &a.title, crate::kit::font(14.5, crate::theme::SEMIBOLD), t.text, room.max(40.0));
                p.galley(pos2(rect.left() + 30.0, rect.center().y - g1.size().y / 2.0), g1, t.text);
                p.galley(pos2(rect.right() - g2.size().x, rect.center().y - g2.size().y / 2.0), g2, t.muted);
                if r.clicked() {
                    app.save_if_dirty();
                    app.run("artifact.open", json!({"id": a.id}));
                }
            }
        });
    }

    // ---- first start and settings ----------------------------------------------------------

    /// „Wofür nutzt du AIS.ChatCraft vor allem?“: true once it is answered, or put off (then
    /// everything shows).
    pub(crate) fn view_question(&mut self, ui: &mut Ui, choice: &mut Option<&'static str>) -> bool {
        let t = self.tokens.clone();
        ui.label(crate::theme::bold("Wofür nutzt du AIS.ChatCraft vor allem?").size(26.0).color(t.text));
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(muted(&t, "Danach richtet sich, was du zuerst siehst. Alles andere bleibt erreichbar, und du kannst jederzeit wechseln.")).wrap(),
        );
        ui.add_space(11.0);
        const TEXTS: [(&str, &str, &[&str]); 3] = [
            (
                "Für den Büroalltag",
                "Mail, Termine und wiederkehrende Aufgaben.",
                &["Dein Tag auf einen Blick", "Zeitpläne und Bots", "Freigaben vor dem Senden"],
            ),
            (
                "Für den Unterricht",
                "Material erstellen und mit Klassen arbeiten.",
                &["Arbeitsblätter, Quiz, Lern-Apps", "Assistenten aus AIS.chat", "Projekte je Klasse"],
            ),
            ("Für alles", "Du willst alle Funktionen gleich sehen.", &["Beide Bereiche zusammen", "Modell und Quellen immer sichtbar"]),
        ];
        let w = ui.available_width();
        let cols = if w < 640.0 { 1 } else { 3 };
        // Stacked, the cards scroll: the bar gets room next to them.
        let cw = (w - GAP * (cols as f32 - 1.0)) / cols as f32 - if cols == 1 { 14.0 } else { 0.0 };
        let cards: Vec<_> = views().into_iter().zip(TEXTS).collect();
        let max = (ui.ctx().content_rect().height() - 300.0).max(160.0);
        egui::ScrollArea::vertical().id_salt("view-cards").max_height(max).auto_shrink([false, true]).show(ui, |ui| {
            // Room for the focus ring of the first row.
            ui.add_space(5.0);
            for row in cards.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for ((key, icon, _), (title, line, points)) in row {
                        if view_card(ui, &t, *icon, title, line, points, *choice == Some(*key), cw, cols == 1).clicked() {
                            *choice = Some(*key);
                        }
                    }
                });
                ui.add_space(GAP);
            }
        });
        ui.add_space(8.0);
        let mut picked = None;
        ui.horizontal(|ui| {
            if link_button(ui, &t, "Später entscheiden").clicked() {
                picked = Some("all");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(choice.is_some(), |ui| {
                    if accent_button(ui, &t, "Weiter").clicked() {
                        picked = *choice;
                    }
                });
            });
        });
        let Some(view) = picked else { return false };
        self.set_view(view);
        true
    }

    fn set_view(&mut self, view: &str) {
        self.side_open = None;
        self.settings_more = None;
        self.run("view.set", json!({"view": view}));
    }

    /// Einstellungen › Ansicht.
    pub(crate) fn view_settings(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        let current = views().iter().map(|v| v.0).find(|k| *k == self.state.settings.view).unwrap_or("all");
        let mut view = current;
        crate::widgets::segmented_icons(ui, &t, &mut view, views().map(|(k, i, l)| (k, Some(i), l)));
        if view != current {
            self.set_view(view);
        }
        ui.add_space(8.0);
        ui.label(crate::theme::bold("In der Seitenleiste zeigen").size(16.0).color(t.text));
        let a = self.state.settings.view_areas;
        for (key, on, title, line) in [
            ("schedules", a.schedules, "Geplant", "Zeitpläne und Aufgaben im Hintergrund"),
            ("bots", a.bots, "Bots", "Helfer mit eigenem Chat und eigenen Anweisungen"),
            ("projects", a.projects, "Projekte", "Chats mit gemeinsamen Dateien und Anweisungen"),
            ("create", a.create, "Erstellen", "Dokumente, Arbeitsblätter, Quiz, Lern-Apps, Bilder"),
            ("explore", a.explore, "Entdecken", "Assistenten und Lernszenarien aus AIS.chat"),
        ] {
            compact_row(ui, &t, title, line, |ui| {
                let mut v = on;
                if crate::widgets::toggle(ui, &t, &mut v, title).changed() {
                    self.run("view.set", json!({"areas": {key: v}}));
                }
            });
        }
        ui.add_space(16.0);
        ui.label(crate::theme::bold("Im Eingabefeld").size(16.0).color(t.text));
        compact_row(ui, &t, "Alle Schalter zeigen", "Quellen, Antwortstil und Erstellen direkt statt im Plus-Menü", |ui| {
            let mut v = self.state.settings.all_controls;
            if crate::widgets::toggle(ui, &t, &mut v, "Alle Schalter zeigen").changed() {
                self.run("view.set", json!({"all_controls": v}));
            }
        });
    }

    /// „Erweitert“ in the settings' list: folds the parts few people need; folded, it names them.
    pub(crate) fn rail_more(&self, ui: &mut Ui, open: bool) -> egui::Response {
        let t = &self.tokens;
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), if open { 34.0 } else { 70.0 }), Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, "Erweitert"));
        if r.hovered() || r.has_focus() {
            ui.painter().rect_filled(rect, CornerRadius::same(12), t.text.gamma_multiply(0.06));
        }
        let y = rect.top() + 17.0;
        (if open { Icon::ChevronDown } else { Icon::ChevronRight }).paint(ui.painter(), pos2(rect.left() + 21.0, y), 17.0, t.text2);
        let g = crate::kit::line(ui, "Erweitert", crate::kit::font(15.0, ""), t.text2, 160.0);
        ui.painter().galley(pos2(rect.left() + 41.0, y - g.size().y / 2.0), g, t.text2);
        if !open {
            let g = ui.painter().layout("Zeitpläne, Fähigkeiten, Tresor, Nutzung".into(), crate::kit::font(12.5, ""), t.muted, rect.width() - 50.0);
            ui.painter().galley(pos2(rect.left() + 41.0, rect.top() + 32.0), g, t.muted);
        }
        crate::kit::focus_ring(ui, &r, rect, 12.0, -4.0, t.accent);
        r
    }
}

/// The first three lines of a day's overview: an answer card's times and titles, else plain text.
fn day_lines(text: &str) -> Vec<(Option<String>, String)> {
    let fence = format!("```{}", aiscraft_core::cards::CARD_LANGUAGE);
    for part in text.split(fence.as_str()).skip(1) {
        let body = part.split("```").next().unwrap_or_default();
        if let Ok(aiscraft_core::cards::Card::Schedule(c)) = aiscraft_core::cards::parse(body) {
            return c.items.into_iter().take(3).map(|s| (Some(s.time), s.title)).collect();
        }
    }
    let mut code = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        let l = plain(line);
        if !code && l.chars().any(char::is_alphanumeric) {
            out.push((None, l));
        }
        if out.len() == 3 {
            break;
        }
    }
    out
}

/// What an approval waits for. A tool without a title for people has only its technical name in
/// `label` („Kalender · notify“); that one is left out.
fn waiting_text(tool: &str, label: &str) -> String {
    match label.split_once(" · ") {
        Some((who, what)) if !what.is_empty() && tool.ends_with(what) => format!("{who} möchte etwas ausführen. Es passiert erst, wenn du zustimmst."),
        _ => format!("{label}: Es passiert erst, wenn du zustimmst."),
    }
}

/// Whether a connector gives access to a calendar or to mail, judged by its name, address and tools.
fn has_calendar_or_mail(c: &aiscraft_engine::ConnectorView) -> bool {
    const WORDS: [&str; 8] = ["kalender", "calendar", "caldav", "mail", "outlook", "microsoft 365", "ms-365", "google workspace"];
    let named = |s: &str| {
        let s = s.to_lowercase();
        WORDS.iter().any(|w| s.contains(w))
    };
    named(&c.name) || named(&c.target) || c.tools.iter().any(|t| named(&t.name) || named(&t.title))
}

/// The icon of what a creating command makes.
fn create_icon(cmd: &str) -> Icon {
    match cmd {
        "worksheet.request" => Icon::Table,
        "h5p.request" => Icon::Quiz,
        "board.request" => Icon::Note,
        "calendar.request" => Icon::Calendar,
        _ => Icon::App,
    }
}

/// A row of a menu: icon, label, a value on the right and an arrow where it leads on.
fn menu_row(ui: &mut Ui, t: &Tokens, icon: Icon, label: &str, value: &str, more: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, CornerRadius::same(10), t.text.gamma_multiply(0.06));
    }
    // Inside: the rows fill the menu.
    crate::kit::focus_ring(ui, &r, rect, 10.0, -2.0, t.accent);
    let y = rect.center().y;
    icon.paint(ui.painter(), pos2(rect.left() + 20.0, y), 18.0, t.text2);
    let mut right = rect.right() - 10.0;
    if more {
        Icon::ChevronRight.paint(ui.painter(), pos2(right - 8.0, y), 16.0, t.muted);
        right -= 24.0;
    }
    if !value.is_empty() {
        let g = crate::kit::line(ui, value, crate::kit::font(13.5, ""), t.muted, rect.width() * 0.5);
        right -= g.size().x;
        ui.painter().galley(pos2(right, y - g.size().y / 2.0), g, t.muted);
        right -= 10.0;
    }
    let x = rect.left() + 40.0;
    let g = crate::kit::line(ui, label, crate::kit::font(14.5, crate::theme::MEDIUM), t.text, (right - x).max(40.0));
    ui.painter().galley(pos2(x, y - g.size().y / 2.0), g, t.text);
    r
}

/// The model as text with an arrow, for the small composer.
pub(crate) fn plain_model(ui: &mut Ui, t: &Tokens, label: &str, max_w: f32) -> egui::Response {
    let g = crate::kit::line(ui, label, crate::kit::font(14.0, crate::theme::MEDIUM), t.text2, max_w);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 36.0, 40.0), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, CornerRadius::same(20), t.text.gamma_multiply(0.06));
    }
    crate::kit::focus_ring(ui, &r, rect, 20.0, 2.0, t.accent);
    let w = g.size().x;
    ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0), g, t.text2);
    Icon::ChevronDown.paint(ui.painter(), pos2(rect.left() + 10.0 + w + 12.0, rect.center().y), 15.0, t.text2);
    r
}

fn mark_width(ui: &Ui, t: &Tokens, m: &Mark) -> f32 {
    crate::kit::line(ui, &m.label, crate::kit::font(13.5, crate::theme::SEMIBOLD), t.accent_ink, 220.0).size().x + 34.0 + 34.0
}

/// A mark: (its body was clicked, its × was clicked).
fn mark(ui: &mut Ui, t: &Tokens, m: &Mark) -> (bool, bool) {
    let g = crate::kit::line(ui, &m.label, crate::kit::font(13.5, crate::theme::SEMIBOLD), t.accent_ink, 220.0);
    let (rect, _) = ui.allocate_exact_size(vec2(g.size().x + 68.0, 40.0), Sense::hover());
    let x_rect = egui::Rect::from_min_max(pos2(rect.right() - 34.0, rect.top()), rect.max);
    let body_rect = egui::Rect::from_min_max(rect.min, pos2(x_rect.left(), rect.bottom()));
    let id = ui.scope_id().with(("composer-mark", &m.label));
    let body = ui.interact(body_rect, id, Sense::click());
    body.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &m.label));
    let reset = format!("{} zurücksetzen", m.label);
    let x = ui.interact(x_rect, id.with("x"), Sense::click());
    x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &reset));
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(20), t.accent_soft);
    if body.hovered() || body.has_focus() {
        p.rect_filled(rect, CornerRadius::same(20), t.text.gamma_multiply(0.05));
    }
    if x.hovered() || x.has_focus() {
        p.circle_filled(x_rect.center() - vec2(3.0, 0.0), 12.0, t.accent_ink.gamma_multiply(0.14));
    }
    crate::kit::focus_ring(ui, &body, rect, 20.0, 2.0, t.accent);
    crate::kit::focus_ring(ui, &x, egui::Rect::from_center_size(x_rect.center() - vec2(3.0, 0.0), vec2(24.0, 24.0)), 12.0, 0.0, t.accent);
    m.icon.paint(p, pos2(rect.left() + 20.0, rect.center().y), 16.0, t.accent_ink);
    p.galley(pos2(rect.left() + 34.0, rect.center().y - g.size().y / 2.0), g, t.accent_ink);
    Icon::X.paint(p, x_rect.center() - vec2(3.0, 0.0), 15.0, t.accent_ink);
    (body.clicked(), x.on_hover_text(reset).clicked())
}

struct Banner {
    fill: Color32,
    edge: Color32,
    icon: Icon,
    icon_color: Color32,
    text: Color32,
    text2: Color32,
}

/// A line across the start page with one button; narrow, the button goes below. `extra` sits
/// next to the button.
fn banner(ui: &mut Ui, t: &Tokens, look: &Banner, title: &str, text: &str, button: &str, extra: impl FnOnce(&mut Ui)) -> bool {
    let mut clicked = false;
    egui::Frame::new()
        .fill(look.fill)
        .stroke(Stroke::new(1.0, look.edge))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let words = |ui: &mut Ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(egui::Label::new(crate::theme::bold(title).size(15.0).color(look.text)).truncate());
                    ui.add(egui::Label::new(RichText::new(text).size(13.5).color(look.text2)).truncate()).on_hover_text(text);
                });
            };
            if ui.available_width() < 520.0 {
                words(ui);
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    clicked = accent_button(ui, t, button).clicked();
                    extra(ui);
                });
                return;
            }
            ui.horizontal(|ui| {
                ui.label(look.icon.text(20.0).color(look.icon_color));
                ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    clicked = accent_button(ui, t, button).clicked();
                    extra(ui);
                    ui.add_space(8.0);
                    ui.with_layout(Layout::left_to_right(Align::Center), words);
                });
            });
        });
    clicked
}

#[allow(clippy::too_many_arguments)]
fn view_card(ui: &mut Ui, t: &Tokens, icon: Icon, title: &str, line: &str, points: &[&str], on: bool, w: f32, flat: bool) -> egui::Response {
    let sub = ui.painter().layout(line.to_string(), crate::kit::font(14.0, ""), t.text2, w - 40.0);
    let h = if flat { 102.0 + sub.size().y + points.len() as f32 * 26.0 } else { 244.0 };
    let (rect, r) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, title));
    let p = ui.painter();
    let (fill, edge) = if on { (t.opaque(t.accent_soft), Stroke::new(2.0, t.accent)) } else { (t.opaque(t.surface), Stroke::new(1.0, CONTROL_EDGE)) };
    p.rect(rect, CornerRadius::same(18), fill, edge, StrokeKind::Inside);
    if r.hovered() || r.has_focus() {
        p.rect_filled(rect, CornerRadius::same(18), t.text.gamma_multiply(0.04));
    }
    crate::kit::focus_ring(ui, &r, rect, 18.0, 2.0, t.accent);
    let x = rect.left() + 20.0;
    icon.paint(p, pos2(x + 11.0, rect.top() + 30.0), 22.0, t.accent_ink);
    let c = pos2(rect.right() - 30.0, rect.top() + 30.0);
    if on {
        p.circle_filled(c, 11.0, t.accent);
        Icon::Check.paint(p, c, 14.0, t.on_accent);
    } else {
        p.circle_stroke(c, 10.5, Stroke::new(1.5, CONTROL_EDGE));
    }
    let g = crate::kit::line(ui, title, crate::kit::font(18.0, crate::theme::BOLD), t.text, w - 40.0);
    p.galley(pos2(x, rect.top() + 50.0), g, t.text);
    p.galley(pos2(x, rect.top() + 78.0), sub, t.text2);
    for (i, point) in points.iter().rev().enumerate() {
        let y = rect.bottom() - 26.0 - i as f32 * 26.0;
        Icon::Check.paint(p, pos2(x + 8.0, y), 15.0, t.accent_ink);
        let g = crate::kit::line(ui, point, crate::kit::font(13.5, crate::theme::MEDIUM), t.text2, w - 66.0);
        p.galley(pos2(x + 24.0, y - g.size().y / 2.0), g, t.text2);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_never_shows_a_technical_name() {
        assert_eq!(waiting_text("kalender__notify", "Kalender · notify"), "Kalender möchte etwas ausführen. Es passiert erst, wenn du zustimmst.");
        assert_eq!(waiting_text("mail__send_mail", "Mail · Mail senden"), "Mail · Mail senden: Es passiert erst, wenn du zustimmst.");
    }

    #[test]
    fn the_day_shows_a_cards_times_or_the_first_lines() {
        let card = "Guten Morgen!\n\n```aiscraft-card\n{\"type\":\"schedule\",\"items\":[{\"time\":\"10:00\",\"title\":\"Jour fixe\"},{\"time\":\"13:30\",\"title\":\"Druckerei\"},{\"time\":\"15:00\",\"title\":\"Durchsicht\"},{\"time\":\"16:00\",\"title\":\"Zuviel\"}]}\n```\n";
        let lines = day_lines(card);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], (Some("10:00".to_string()), "Jour fixe".to_string()));
        // No card, a broken card, and other code: the text around it.
        let text = "## Heute\n\n- **10:00** Jour fixe\n```\ncode\n```\n---\nDanach frei\nMehr\nNoch mehr";
        assert_eq!(day_lines(text), [(None, "Heute".to_string()), (None, "10:00 Jour fixe".into()), (None, "Danach frei".into())]);
        assert_eq!(day_lines("```aiscraft-card\n{kaputt\n```\nNur Text"), [(None, "Nur Text".to_string())]);
        assert!(day_lines("").is_empty());
    }
}
