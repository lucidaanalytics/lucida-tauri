const COMMANDS: &[&str] = &[
    "capture",
    "screen",
    "identify",
    "reset",
    "group",
    "opt_in",
    "opt_out",
    "is_opted_out",
    "distinct_id",
    "feature_flag",
    "feature_flag_payload",
    "all_flags",
    "reload_flags",
    "flush",
    "tray_menu_action",
    "deep_link_opened",
    "notification_clicked",
    "update_checked",
    "update_installed",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();
}
