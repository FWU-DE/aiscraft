//! The AIS.ChatCraft desktop shell (layer 3), on egui. Thin: it renders the engine's state and
//! dispatches the engine's commands. Pure view state (open dialogs, text being typed, scroll)
//! lives here; everything else lives in the engine.

mod action_log;
mod answer_tools;
mod app;
mod app_catalog;
mod approval;
mod archive_view;
mod artifact_panel;
mod backdrop;
mod background;
mod bots_view;
mod browser_panel;
mod cards;
mod chat_import;
mod chat_menu;
mod citations;
mod computer;
mod conversation;
mod dialogs;
mod documents_view;
mod downloads;
mod drafts;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod embedded_view;
mod explore;
mod extensions;
mod h5p_panel;
mod home;
mod hub_projects_view;
mod hub_skills_view;
pub mod icons;
mod kit;
mod know;
mod learn_panel;
mod local_files;
mod looks;
pub mod manual;
pub mod markup;
pub mod math;
mod memory_view;
pub mod mermaid;
mod nod_settings;
mod onboarding;
mod palette;
mod panel_tabs;
pub mod plot;
mod privacy_panel;
mod privacy_setup;
mod rich;
mod sandbox_settings;
mod share;
mod sidebar;
mod slim;
mod status_line;
pub mod theme;
mod trust_rules;
mod update;
mod views;
pub mod waiting;
mod whats_new;
mod widgets;
mod windows;
pub mod worksheet;

pub use app::{AisCraftApp, PanelLayout, UiRequest};
pub use kit::hidden_side_rows;
