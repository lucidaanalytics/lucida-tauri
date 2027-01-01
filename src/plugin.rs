//! Plugin wiring. The [`Plugin`] trait is implemented directly (not `tauri::plugin::Builder`) because
//! the initialization script must carry the ids of the moment a webview is created.

use std::sync::Arc;

use lucida::{ChangeHook, DeviceClient, DeviceOptions, Handshake};
use serde_json::Value;
use tauri::ipc::Invoke;
use tauri::plugin::Plugin;
use tauri::webview::PageLoadPayload;
use tauri::{AppHandle, Manager, RunEvent, Runtime, Webview, WindowEvent};

use crate::commands;
use crate::events::{AutoEvents, Lucida};
use crate::handshake::script;

/// Plugin settings; set fields of [`Config::new`].
#[derive(Debug, Clone)]
pub struct Config {
    /// The project's public key (`lc_pk_...`).
    pub api_key: String,
    /// `app_dir` defaults to `<app data>/lucida`.
    pub options: DeviceOptions,
    pub auto: AutoEvents,
    /// Remote origins (`https://app.example.com`) that receive the webview handshake.
    pub handshake_origins: Vec<String>,
    /// Keep sending while no window is focused. Default false: events queue (on disk) until a window
    /// is focused or the app quits, so a woken machine makes no request. Set for tray-only apps.
    pub send_in_background: bool,
}

impl Config {
    #[must_use]
    pub fn new(api_key: &str) -> Self {
        Self {
            api_key: api_key.into(),
            options: DeviceOptions::default(),
            auto: AutoEvents::default(),
            handshake_origins: Vec::new(),
            send_in_background: false,
        }
    }
}

type Handler<R> = Box<dyn Fn(Invoke<R>) -> bool + Send + Sync>;

struct LucidaPlugin<R: Runtime> {
    config: Config,
    client: Option<Arc<Lucida>>,
    handler: Handler<R>,
}

/// `tauri::Builder::default().plugin(tauri_plugin_lucida::init(Config::new("lc_pk_...")))`
#[must_use]
pub fn init<R: Runtime>(config: Config) -> impl Plugin<R> {
    LucidaPlugin {
        config,
        client: None,
        handler: Box::new(tauri::generate_handler![
            commands::capture,
            commands::screen,
            commands::identify,
            commands::reset,
            commands::group,
            commands::opt_in,
            commands::opt_out,
            commands::is_opted_out,
            commands::distinct_id,
            commands::feature_flag,
            commands::feature_flag_payload,
            commands::all_flags,
            commands::reload_flags,
            commands::flush,
            commands::tray_menu_action,
            commands::deep_link_opened,
            commands::notification_clicked,
            commands::update_checked,
            commands::update_installed,
        ]),
    }
}

fn options<R: Runtime>(app: &AppHandle<R>, config: &Config) -> Result<DeviceOptions, tauri::Error> {
    let mut o = config.options.clone();
    if o.app_dir.is_none() {
        o.app_dir = Some(app.path().app_data_dir()?.join("lucida"));
    }
    let info = app.package_info();
    o.library = ("lucida-tauri".into(), env!("CARGO_PKG_VERSION").into());
    for (k, v) in [
        ("$app_version", info.version.to_string()),
        ("$app_name", info.name.clone()),
    ] {
        o.properties.entry(k).or_insert_with(|| v.into());
    }
    let handle = app.clone();
    let origins = config.handshake_origins.clone();
    o.on_change = Some(ChangeHook::new(move |h: Option<Handshake>| {
        let js = script(h.as_ref(), &origins);
        for w in handle.webview_windows().values() {
            // a window that is closing has no page to update
            let _ = w.eval(js.as_str());
        }
    }));
    Ok(o)
}

impl<R: Runtime> Plugin<R> for LucidaPlugin<R> {
    fn name(&self) -> &'static str {
        "lucida"
    }

    fn initialize(
        &mut self,
        app: &AppHandle<R>,
        _config: Value,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let client = DeviceClient::new(&self.config.api_key, options(app, &self.config)?);
        let lucida = Arc::new(Lucida::new(
            client,
            self.config.auto,
            self.config.send_in_background,
        ));
        app.manage(Arc::clone(&lucida));
        lucida.launched(&app.package_info().version.to_string());
        self.client = Some(lucida);
        Ok(())
    }

    fn initialization_script(&self) -> Option<String> {
        let h = self.client.as_ref()?.handshake();
        Some(script(h.as_ref(), &self.config.handshake_origins))
    }

    /// A reload runs the creation-time script again, so push the current ids over it.
    fn on_page_load(&mut self, webview: &Webview<R>, _payload: &PageLoadPayload<'_>) {
        if let Some(c) = &self.client {
            let js = script(c.handshake().as_ref(), &self.config.handshake_origins);
            let _ = webview.eval(js.as_str());
        }
    }

    fn on_event(&mut self, app: &AppHandle<R>, event: &RunEvent) {
        let Some(c) = &self.client else {
            return;
        };
        match event {
            RunEvent::Exit => c.quit(),
            RunEvent::WindowEvent {
                label,
                event: WindowEvent::Focused(focused),
                ..
            } => {
                if *focused {
                    c.focused(label);
                    // the session may have rotated since the page last heard of it
                    if let Some(w) = app.get_webview_window(label) {
                        let js = script(c.handshake().as_ref(), &self.config.handshake_origins);
                        let _ = w.eval(js.as_str());
                    }
                } else {
                    c.blurred(label);
                }
            }
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            RunEvent::Opened { urls } => {
                for url in urls.iter().filter(|u| u.scheme() != "file") {
                    c.deep_link_opened(url.as_str());
                }
            }
            _ => {}
        }
    }

    fn extend_api(&mut self, invoke: Invoke<R>) -> bool {
        (self.handler)(invoke)
    }
}
