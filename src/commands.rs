//! The JS bridge. Every command forwards to the native client and returns without waiting on the network.

use std::collections::HashMap;
use std::sync::Arc;

use lucida::Props;
use serde_json::Value;
use tauri::State;

use crate::events::Lucida;

type Client<'a> = State<'a, Arc<Lucida>>;

#[tauri::command]
pub(crate) fn capture(lucida: Client<'_>, event: String, properties: Option<Props>) {
    lucida.capture(&event, properties.unwrap_or_default());
}

#[tauri::command]
pub(crate) fn screen(lucida: Client<'_>, name: String, properties: Option<Props>) {
    lucida.screen(&name, properties.unwrap_or_default());
}

#[tauri::command]
pub(crate) fn identify(
    lucida: Client<'_>,
    account_id: String,
    set: Option<Props>,
    set_once: Option<Props>,
) {
    lucida.identify(
        &account_id,
        set.unwrap_or_default(),
        set_once.unwrap_or_default(),
    );
}

#[tauri::command]
pub(crate) fn reset(lucida: Client<'_>) {
    lucida.reset();
}

#[tauri::command]
pub(crate) fn group(
    lucida: Client<'_>,
    group_type: String,
    key: String,
    properties: Option<Props>,
) {
    lucida.group(&group_type, &key, properties.unwrap_or_default());
}

#[tauri::command]
pub(crate) fn opt_in(lucida: Client<'_>) {
    lucida.opt_in();
}

#[tauri::command]
pub(crate) fn opt_out(lucida: Client<'_>) {
    lucida.opt_out();
}

#[tauri::command]
pub(crate) fn is_opted_out(lucida: Client<'_>) -> bool {
    lucida.is_opted_out()
}

#[tauri::command]
pub(crate) fn distinct_id(lucida: Client<'_>) -> String {
    lucida.distinct_id()
}

#[tauri::command]
pub(crate) fn feature_flag(lucida: Client<'_>, key: String) -> Option<Value> {
    lucida.get_feature_flag(&key).map(|v| v.to_json())
}

#[tauri::command]
pub(crate) fn feature_flag_payload(lucida: Client<'_>, key: String) -> Option<Value> {
    lucida.get_feature_flag_payload(&key)
}

#[tauri::command]
pub(crate) fn all_flags(lucida: Client<'_>) -> HashMap<String, Value> {
    lucida
        .get_all_flags()
        .into_iter()
        .map(|(k, v)| (k, v.to_json()))
        .collect()
}

#[tauri::command]
pub(crate) fn reload_flags(lucida: Client<'_>) {
    lucida.reload_flags();
}

#[tauri::command]
pub(crate) fn flush(lucida: Client<'_>) {
    lucida.request_flush();
}

#[tauri::command]
pub(crate) fn tray_menu_action(lucida: Client<'_>, id: String) {
    lucida.tray_menu_action(&id);
}

#[tauri::command]
pub(crate) fn deep_link_opened(lucida: Client<'_>, url: String) {
    lucida.deep_link_opened(&url);
}

#[tauri::command]
pub(crate) fn notification_clicked(lucida: Client<'_>, id: String) {
    lucida.notification_clicked(&id);
}

#[tauri::command]
pub(crate) fn update_checked(lucida: Client<'_>, from: String, to: Option<String>) {
    lucida.update_checked(&from, to.as_deref());
}

#[tauri::command]
pub(crate) fn update_installed(lucida: Client<'_>, from: String, to: String) {
    lucida.update_installed(&from, &to);
}
