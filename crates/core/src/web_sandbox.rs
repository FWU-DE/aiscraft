//! The lockdown every webview of AIS.ChatCraft shares (AGENTS.md: HTML only sandboxed): the
//! separate `aiscraft-preview` and the side panel embedded in the main window. Data and pure
//! functions only; each side builds its webview with these and refuses navigation, new windows,
//! downloads and every permission.

/// Stands in for `window.parent` of a view: posts go to the app, the app's answers come back as
/// `message` events whose source is this stand-in.
pub const BRIDGE_JS: &str = r#"(() => {
  const host = { postMessage: (m) => { try { window.ipc.postMessage(typeof m === 'string' ? m : JSON.stringify(m)); } catch (e) {} } };
  try { Object.defineProperty(window, 'parent', { get: () => host, configurable: false }); } catch (e) {}
  Object.defineProperty(window, '__aiscraftDeliver', { value: (m) => {
    const e = new MessageEvent('message', { data: m, origin: window.location.origin });
    try { Object.defineProperty(e, 'source', { value: host }); } catch (_) {}
    window.dispatchEvent(e);
  }, writable: false, configurable: false });
})();"#;

/// Takes WebRTC away from the page: a peer connection would reach STUN servers past the policy
/// (`connect-src` does not cover it) and tell them the device's addresses.
pub const NO_WEBRTC_JS: &str = r#"(() => {
  for (const k of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel', 'RTCIceCandidate', 'RTCSessionDescription', 'RTCRtpSender', 'RTCRtpReceiver', 'RTCRtpTransceiver', 'RTCDtlsTransport', 'RTCIceTransport', 'RTCSctpTransport']) {
    try { Object.defineProperty(window, k, { value: undefined, writable: false, configurable: false }); } catch (e) {}
  }
})();"#;

/// WebView2's start arguments: wry's defaults, and WebRTC only through a proxy (there is none),
/// so no UDP to STUN servers even if a page found a way around [`NO_WEBRTC_JS`].
pub const BROWSER_ARGS: &str =
    "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --webrtc-ip-handling-policy=disable_non_proxied_udp --force-webrtc-ip-handling-policy";

/// A label for this launch, new each time: the page's origin carries it, so no two windows
/// (learning apps, H5P, connector views) ever share an origin, its storage or its grants.
pub fn launch_label() -> String {
    use std::hash::{BuildHasher as _, Hasher as _};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u32(std::process::id());
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default());
    format!("{:016x}", h.finish())
}

/// The scheme of this launch: `<base>-<label>` (lower case letters, digits and dashes, so it is
/// also a valid host label for WebView2).
pub fn launch_scheme(base: &str, label: &str) -> String {
    format!("{base}-{label}")
}

/// Where a custom scheme lives: WebView2 maps custom schemes to `http://<name>.localhost`.
pub fn origin_of(scheme: &str) -> String {
    if cfg!(target_os = "windows") { format!("http://{scheme}.localhost") } else { format!("{scheme}://localhost") }
}

/// Navigation stays on the page's own origin (and its path), never a look-alike host.
pub fn same_origin(url: &str, origin: &str) -> bool {
    url.strip_prefix(origin).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_launch_has_its_own_origin_and_navigation_stays_on_it() {
        let (a, b) = (launch_label(), launch_label());
        assert_ne!(origin_of(&launch_scheme("aiscraft-view", &a)), origin_of(&launch_scheme("aiscraft-view", &b)));
        let o = origin_of(&launch_scheme("aiscraft-view", &a));
        assert!(same_origin(&o, &o) && same_origin(&format!("{o}/index.html"), &o));
        assert!(!same_origin(&format!("{o}.evil.example/"), &o) && !same_origin("https://example.org/", &o));
        assert!(BRIDGE_JS.contains("__aiscraftDeliver") && NO_WEBRTC_JS.contains("RTCPeerConnection"));
    }
}
