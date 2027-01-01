//! App events: the ones the plugin hooks itself, and the helpers the app calls for the rest.

use std::collections::HashSet;
use std::ops::Deref;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use lucida::{DeviceClient, Props};
use serde_json::Value;
use tauri::{Manager, Runtime};

/// Query keys whose values never leave the device.
const SECRET_KEYS: [&str; 9] = [
    "token", "code", "secret", "password", "key", "auth", "session", "email", "state",
];

/// Which automatic events are sent. All on by default.
#[derive(Debug, Clone, Copy)]
pub struct AutoEvents {
    /// `$app_installed`, `$app_updated`, `$app_opened` at launch, `$app_closed`.
    pub lifecycle: bool,
    /// `$app_backgrounded` when no window is focused, `$app_opened` (`from_background`) on return.
    pub foreground: bool,
    /// `$window_focused`.
    pub window_focus: bool,
    /// `$tray_menu_action`.
    pub tray: bool,
    /// `$deep_link_opened`.
    pub deep_link: bool,
    /// `$notification_clicked`.
    pub notification: bool,
    /// `$update_checked`, `$update_installed`.
    pub updater: bool,
    /// `$app_second_instance`.
    pub second_instance: bool,
}

impl Default for AutoEvents {
    fn default() -> Self {
        Self {
            lifecycle: true,
            foreground: true,
            window_focus: true,
            tray: true,
            deep_link: true,
            notification: true,
            updater: true,
            second_instance: true,
        }
    }
}

#[derive(Default)]
pub(crate) struct Focus {
    windows: HashSet<String>,
    background: bool,
}

/// The app's one client. Derefs to [`DeviceClient`] for capture, consent, identity and flags.
pub struct Lucida {
    client: DeviceClient,
    auto: AutoEvents,
    send_in_background: bool,
    focus: Mutex<Focus>,
    last_link: Mutex<Option<(String, Instant)>>,
}

impl Deref for Lucida {
    type Target = DeviceClient;

    fn deref(&self) -> &DeviceClient {
        &self.client
    }
}

/// `app.lucida()` on any Tauri manager, once the plugin is registered.
pub trait LucidaExt<R: Runtime> {
    fn lucida(&self) -> Arc<Lucida>;
}

impl<R: Runtime, T: Manager<R>> LucidaExt<R> for T {
    fn lucida(&self) -> Arc<Lucida> {
        Arc::clone(&self.state::<Arc<Lucida>>())
    }
}

fn props<const N: usize>(pairs: [(&str, Value); N]) -> Props {
    pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

/// `url` without its fragment, with secret-looking query values masked, and its query as a map.
fn scrub(url: &str) -> (String, Props) {
    let url = url.split('#').next().unwrap_or_default();
    let Some((base, query)) = url.split_once('?') else {
        return (url.to_owned(), Props::new());
    };
    let mut map = Props::new();
    let mut kept = Vec::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let secret = SECRET_KEYS
            .iter()
            .any(|s| k.to_ascii_lowercase().contains(s));
        let v = if secret { "redacted" } else { v };
        map.insert(k.into(), v.into());
        kept.push(format!("{k}={v}"));
    }
    (format!("{base}?{}", kept.join("&")), map)
}

impl Lucida {
    pub(crate) fn new(client: DeviceClient, auto: AutoEvents, send_in_background: bool) -> Self {
        Self {
            client,
            auto,
            send_in_background,
            focus: Mutex::default(),
            last_link: Mutex::default(),
        }
    }

    fn send(&self, on: bool, event: &str, properties: Props) {
        if on {
            self.client.capture(event, properties);
        }
    }

    pub(crate) fn launched(&self, version: &str) {
        let prev = self.client.swap_app_version(version);
        let on = self.auto.lifecycle;
        match prev {
            None => self.send(on, "$app_installed", Props::new()),
            Some(p) if p != version => {
                self.send(
                    on,
                    "$app_updated",
                    props([("$previous_app_version", p.into())]),
                );
            }
            Some(_) => {}
        }
        self.send(
            on,
            "$app_opened",
            props([("from_background", false.into())]),
        );
    }

    pub(crate) fn quit(&self) {
        self.send(self.auto.lifecycle, "$app_closed", Props::new());
        self.client.shutdown(Duration::from_secs(2));
    }

    pub(crate) fn focused(&self, window: &str) {
        let returned = {
            let mut f = self.focus.lock().unwrap_or_else(PoisonError::into_inner);
            f.windows.insert(window.into());
            std::mem::take(&mut f.background)
        };
        if returned {
            self.client.set_foreground(true);
            let p = props([("from_background", true.into())]);
            self.send(self.auto.foreground, "$app_opened", p);
        }
        let p = props([("window", window.into())]);
        self.send(self.auto.window_focus, "$window_focused", p);
    }

    /// Focus moving between two windows blurs one before focusing the other, so decide a moment later.
    pub(crate) fn blurred(self: &Arc<Self>, window: &str) {
        self.focus
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .windows
            .remove(window);
        let me = Arc::clone(self);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            {
                let mut f = me.focus.lock().unwrap_or_else(PoisonError::into_inner);
                if f.background || !f.windows.is_empty() {
                    return;
                }
                f.background = true;
            }
            me.send(me.auto.foreground, "$app_backgrounded", Props::new());
            me.client.request_flush();
            // under the focus lock, so a window focused meanwhile is not left paused
            let f = me.focus.lock().unwrap_or_else(PoisonError::into_inner);
            if f.background && !me.send_in_background {
                me.client.set_foreground(false);
            }
        });
    }

    /// Call from the tray's `on_menu_event` with the menu item id.
    pub fn tray_menu_action(&self, id: &str) {
        let p = props([("id", id.into())]);
        self.send(self.auto.tray, "$tray_menu_action", p);
    }

    /// Call from `tauri-plugin-deep-link`'s `on_open_url`. The same URL within 2 s counts once
    /// (macOS also reports it as a run event, which the plugin already hooks).
    pub fn deep_link_opened(&self, url: &str) {
        {
            let mut last = self
                .last_link
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let now = Instant::now();
            let repeat = last.as_ref().is_some_and(|(u, at)| {
                u == url && now.duration_since(*at) < Duration::from_secs(2)
            });
            *last = Some((url.to_owned(), now));
            if repeat {
                return;
            }
        }
        let (url, query) = scrub(url);
        let p = props([("url", url.into()), ("query", Value::Object(query))]);
        self.send(self.auto.deep_link, "$deep_link_opened", p);
    }

    /// Call when a notification of yours is clicked.
    pub fn notification_clicked(&self, id: &str) {
        let p = props([("id", id.into())]);
        self.send(self.auto.notification, "$notification_clicked", p);
    }

    /// Call after `updater.check()`; `to` is the offered version, if any.
    pub fn update_checked(&self, from: &str, to: Option<&str>) {
        let p = props([
            ("available", to.is_some().into()),
            ("from_version", from.into()),
            ("to_version", to.into()),
        ]);
        self.send(self.auto.updater, "$update_checked", p);
    }

    /// Call after `download_and_install` succeeded, before restarting.
    pub fn update_installed(&self, from: &str, to: &str) {
        let p = props([("from_version", from.into()), ("to_version", to.into())]);
        self.send(self.auto.updater, "$update_installed", p);
    }

    /// Call from `tauri-plugin-single-instance`'s callback. Arguments are counted, never sent:
    /// they can carry file paths and tokens.
    pub fn second_instance(&self, args: &[String]) {
        let count = args.len().saturating_sub(1);
        let p = props([("arg_count", count.into())]);
        self.send(self.auto.second_instance, "$app_second_instance", p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_links_lose_secrets() {
        let (url, query) = scrub("app://open?id=7&access_token=abc#frag=1");
        assert_eq!(url, "app://open?id=7&access_token=redacted");
        assert_eq!(query["access_token"], "redacted");
        assert_eq!(query["id"], "7");
    }
}
