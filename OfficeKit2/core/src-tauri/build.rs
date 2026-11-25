// Every app command is declared here so it needs an explicit grant in capabilities/*.json.
// Keep this list equal to the handlers in src/lib.rs (a unit test checks that).
fn main() {
    println!("cargo:rerun-if-changed=sdk/ok.js");
    let commands = &[
        "module_call",
        "core_state",
        "modules_reload",
        "module_enable",
        "module_disable",
        "module_open",
        "module_hide_all",
        "module_set_rect",
        "modules_modal",
        "module_close",
        "module_wait",
        "module_setting_set",
        "settings_set",
        "hotkey_set",
        "search_query",
        "search_run",
        "popup_hide",
        "popup_state",
        "app_ready",
        "app_quit",
        "open_modules_folder",
        "open_data_folder",
        "autostart_get",
        "autostart_set",
        "log_line",
        "data_dir_pick",
        "data_dir_set",
        "alert_state",
        "alert_answer",
        "alert_resize",
        "alert_ready",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("failed to run tauri-build");
}
