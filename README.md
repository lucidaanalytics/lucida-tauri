# tauri-plugin-lucida

Lucida analytics and feature flags for Tauri 2. One native client per app (`DeviceClient` from `lucida-analytics`);
the webview forwards commands and never sends anything itself. JavaScript package: `@lucida-analytics/tauri`.

## Install

Not on a registry yet. Use a path or git dependency on this directory (it expects `sdks/rust` beside it).

```toml
# src-tauri/Cargo.toml
tauri-plugin-lucida = { path = "../vendor/lucida/sdks/tauri-plugin-lucida" }
```

```rust
use tauri_plugin_lucida::{Config, LucidaExt};

tauri::Builder::default()
    .plugin(tauri_plugin_lucida::init(Config::new("lc_pk_...")))
```

```json
// src-tauri/capabilities/default.json
{ "permissions": ["lucida:default"] }
```

A page on a remote origin also needs `"remote": { "urls": ["https://app.example.com/*"] }` in that capability.
Never put a secret key (`lc_sk_...`) in a desktop app.

## Consent

Consent is `opt_in`: nothing is queued or written until the user agrees. The decision is remembered.

```ts
import { optIn, optOut, reset } from "@lucida-analytics/tauri";
await optIn();              // from your consent screen
await optOut(); await reset(); // withdraw: queue deleted, anonymous id rotated
```

or natively: `app.lucida().opt_in()`.

`DO_NOT_TRACK=1` counts as no consent.

Launch events run before a first-time user can agree, so a first launch has no `$app_installed` or `$app_opened`.

## Identify

```ts
await identify("account-42", { plan: "pro" }); // after optIn
await reset();                                  // on sign-out
```

## Events

Automatic events follow the web and phone names. Each group has a toggle in `Config::auto`.

| Event | Toggle | Source |
|---|---|---|
| `$app_installed`, `$app_updated` (`$previous_app_version`), `$app_opened`, `$app_closed` | `lifecycle` | automatic |
| `$app_backgrounded`, `$app_opened` (`from_background: true`) | `foreground` | automatic |
| `$window_focused` (`window`) | `window_focus` | automatic |
| `$tray_menu_action` (`id`) | `tray` | you call `tray_menu_action` |
| `$deep_link_opened` (`url`, `query`) | `deep_link` | automatic on macOS/iOS; elsewhere call `deep_link_opened` |
| `$notification_clicked` (`id`) | `notification` | you call `notification_clicked` |
| `$update_checked`, `$update_installed` (`from_version`, `to_version`) | `updater` | you call them |
| `$app_second_instance` (`arg_count`) | `second_instance` | you call `second_instance` |

While no window is focused nothing is sent (so a woken computer stays quiet); set `Config::send_in_background` for a
tray-only app. Test mode: `config.options.test_sink = Some(TestSink::new())` sends nothing.

Deep links drop the fragment and mask query values whose key looks secret (`token`, `code`, `key`, `email`, ...).

```rust
// tray
TrayIconBuilder::new().on_menu_event(|app, e| app.lucida().tray_menu_action(e.id().as_ref()));
// tauri-plugin-single-instance (register it first)
.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| app.lucida().second_instance(&args)))
// tauri-plugin-deep-link
app.deep_link().on_open_url(move |e| for url in e.urls() { handle.lucida().deep_link_opened(url.as_str()) });
// tauri-plugin-updater
let update = app.updater()?.check().await?;
let from = app.package_info().version.to_string();
app.lucida().update_checked(&from, update.as_ref().map(|u| u.version.as_str()));
if let Some(u) = update {
    u.download_and_install(|_, _| {}, || {}).await?;
    app.lucida().update_installed(&from, &u.version);
}
```

## Webview handshake

So that app and web count as one user and session, the plugin sets
`window.__LUCIDA_NATIVE__ = { distinctId, sessionId, identified }` in your pages (before they load, on reload, and on
identify, reset and consent changes, with a `lucida:native` event). `@lucida-analytics/browser` versions that include
the handshake adopt these ids over what the page stored; there is nothing to configure.

- `tauri://localhost` and `tauri.localhost` are included. List remote origins in `Config::handshake_origins`;
  no other page receives the ids.
- The ids are set only after `opt_in`. The page keeps its own consent: if it is `opt_in`, call the browser client's
  `optIn()` when the user has agreed in the app.
- The native session rotates after 30 minutes without native events, independently of page activity. The page picks
  up the new id at the next push (load, window focus, identify).

## Mac App Store sandbox

- Entitlement `com.apple.security.network.client` is required to send.
- Identity and queue live in the app container (`app_data_dir`); the key is a generic password in the user's keychain.
- The App Store forbids self-updating: ship without `tauri-plugin-updater`.
- `tauri-plugin-single-instance` uses a socket outside the container and macOS already runs one instance: leave it out.
- Declare the data you collect (identifiers, usage data) in App Store Connect's privacy labels.

---

This repository is a read-only mirror of the Lucida monorepo (synced by a script, never edited by hand); releases and provenance attestations are built here by GitHub Actions. Issues are welcome, changes land upstream.
