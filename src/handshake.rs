//! The script that hands the native ids to `@lucida-analytics/browser` in a webview.

use lucida::Handshake;
use serde_json::{Value, json};

/// The app's own pages; remote origins must be listed in [`crate::Config::handshake_origins`].
const LOCAL: [&str; 3] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
];

/// Sets (or, without consent, removes) `window.__LUCIDA_NATIVE__` on allowed pages only: an account
/// id must not reach a third-party page the webview navigates to, such as a sign-in provider.
pub(crate) fn script(h: Option<&Handshake>, origins: &[String]) -> String {
    let allowed: Vec<&str> = LOCAL
        .into_iter()
        .chain(origins.iter().map(|o| o.trim_end_matches('/')))
        .collect();
    let value = h.map_or(Value::Null, |h| {
        json!({"distinctId": h.distinct_id, "sessionId": h.session_id, "identified": h.identified})
    });
    // `location.origin` is "null" for custom schemes in some webviews, so compare protocol and host.
    format!(
        "(function(){{if(!{}.includes(location.protocol+'//'+location.host))return;\
         window.__LUCIDA_NATIVE__={value}||undefined;\
         window.dispatchEvent(new Event('lucida:native'));}})();",
        json!(allowed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_escaped_and_origins_limited() {
        let h = Handshake {
            distinct_id: "a\"b".into(),
            session_id: "s".into(),
            identified: true,
        };
        let js = script(Some(&h), &["https://app.example.com/".into()]);
        assert!(js.contains(r#""distinctId":"a\"b""#));
        assert!(js.contains(r#""https://app.example.com""#));
        assert!(script(None, &[]).contains("__LUCIDA_NATIVE__=null||undefined"));
    }
}
