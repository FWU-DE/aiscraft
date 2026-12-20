//! The side panel of a connector view (MCP Apps, #74) as a webview embedded in the main window,
//! with the same lockdown as the separate preview (AGENTS.md: HTML only sandboxed;
//! `aiscraft_core::web_sandbox`): its own origin per launch on a private scheme, the policy the
//! engine checked (no network but the connector's declared domains), incognito, no navigation
//! away, no new windows, no downloads, every permission refused, no WebRTC, no clipboard. The
//! page talks only to the engine's bridge, whose calls follow the normal approval rules. macOS
//! and Windows only; elsewhere the preview window docks over the panel.

use std::borrow::Cow;

use aiscraft_core::web_sandbox::{BRIDGE_JS, NO_WEBRTC_JS, launch_label, launch_scheme, origin_of, same_origin};
use aiscraft_engine::EmbeddedView;
use wry::http::{Response, header::CONTENT_TYPE};
use wry::{NewWindowResponse, WebViewBuilder};

/// Longest message between view and app (as the engine's cap).
const MAX_MESSAGE: usize = 1024 * 1024;

/// The open embedded view: its webview and its end of the bridge.
pub(crate) struct Panel {
    pub id: u64,
    webview: wry::WebView,
    to_view: std::sync::mpsc::Receiver<String>,
    shown: Option<(egui::Rect, bool)>,
}

impl Panel {
    /// Build the webview as a child of the main window. The page comes only from this launch's
    /// private scheme, with the engine's policy as a header.
    pub(crate) fn open(parent: &eframe::Frame, view: EmbeddedView) -> Result<Panel, String> {
        let EmbeddedView { id, html, csp, from_view, to_view, .. } = view;
        let scheme = launch_scheme("aiscraft-panel", &launch_label());
        let origin = origin_of(&scheme);
        let start = format!("{origin}/");
        let page = html.into_bytes();
        let builder = WebViewBuilder::new()
            .with_incognito(true)
            .with_permission_handler(|_| wry::PermissionResponse::Deny)
            .with_clipboard(false)
            .with_initialization_script(NO_WEBRTC_JS)
            .with_initialization_script(BRIDGE_JS)
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_download_started_handler(|_, _| false)
            .with_devtools(cfg!(debug_assertions))
            .with_visible(false)
            .with_custom_protocol(scheme, move |_id, request| {
                // One page; anything else the page asks for does not exist.
                let path = request.uri().path();
                let (status, body, mime): (u16, Cow<'static, [u8]>, &str) = if path == "/" || path == "/index.html" {
                    (200, Cow::Owned(page.clone()), "text/html; charset=utf-8")
                } else {
                    (404, Cow::Borrowed(b"".as_slice()), "text/plain")
                };
                Response::builder()
                    .status(status)
                    .header(CONTENT_TYPE, mime)
                    .header("Content-Security-Policy", csp.as_str())
                    .header("X-Content-Type-Options", "nosniff")
                    .body(body)
                    .unwrap_or_else(|_| Response::new(Cow::Borrowed(b"".as_slice())))
            })
            .with_url(start)
            .with_navigation_handler({
                let origin = origin.clone();
                move |url| same_origin(&url, &origin)
            })
            .with_ipc_handler(move |req| {
                // One message per line, within the cap; the engine checks everything else.
                let body = req.body();
                if body.len() <= MAX_MESSAGE && !body.contains('\n') && !body.contains('\r') {
                    let _ = from_view.send(body.clone());
                }
            });
        #[cfg(target_os = "windows")]
        let builder = {
            use wry::WebViewBuilderExtWindows as _;
            builder.with_additional_browser_args(aiscraft_core::web_sandbox::BROWSER_ARGS)
        };
        let webview = builder.build_as_child(parent).map_err(|e| e.to_string())?;
        Ok(Panel { id, webview, to_view, shown: None })
    }

    /// Place it over the panel (`rect` in the window's points) and show or hide it; only changes
    /// go to the webview.
    pub(crate) fn place(&mut self, rect: egui::Rect, visible: bool) {
        if self.shown == Some((rect, visible)) {
            return;
        }
        self.shown = Some((rect, visible));
        let bounds = wry::Rect {
            position: wry::dpi::LogicalPosition::new(f64::from(rect.min.x), f64::from(rect.min.y)).into(),
            size: wry::dpi::LogicalSize::new(f64::from(rect.width().max(1.0)), f64::from(rect.height().max(1.0))).into(),
        };
        let _ = self.webview.set_bounds(bounds);
        let _ = self.webview.set_visible(visible);
    }

    /// Hide it behind another tab, where it last stood; it keeps running.
    pub(crate) fn hide(&mut self) {
        let rect = self.shown.map_or(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1.0, 1.0)), |(r, _)| r);
        self.place(rect, false);
    }

    /// Hand what the engine said to the page. `false` when the panel is to close (the engine
    /// closed it or the bridge ended).
    pub(crate) fn deliver(&mut self) -> bool {
        loop {
            match self.to_view.try_recv() {
                Ok(line) => {
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                    if let Some(w) = v.get("aiscraft/window") {
                        if w.get("close").and_then(serde_json::Value::as_bool) == Some(true) {
                            return false;
                        }
                        // Sizes and display modes steer a window; the panel keeps its place.
                        continue;
                    }
                    if v.is_object() {
                        // Parsed and written again: nothing but JSON reaches the page.
                        let _ = self.webview.evaluate_script(&format!("window.__aiscraftDeliver({v});"));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return false,
            }
        }
    }
}
