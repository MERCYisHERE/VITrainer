#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde_json::Value;
use tauri::{Emitter, State, WindowEvent};
use vise_manager_lib::bridge::ManagerBridge;
use vise_manager_lib::protocol;

#[tauri::command]
async fn bridge_call(
    state: State<'_, ManagerBridge>,
    method: String,
    args: Vec<Value>,
) -> Result<Value, String> {
    let bridge = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || bridge.dispatch(&method, &args))
        .await
        .map_err(|e| format!("Worker task error: {}", e))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--apply-self-update") {
        let code = vise_manager_lib::self_update::run_apply_self_update(&args);
        std::process::exit(code);
    }
    vise_manager_lib::self_update::cleanup_updater_from_args(&args);
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!(
            "{} {}",
            vise_manager_lib::models::APP_NAME,
            vise_manager_lib::models::APP_VERSION
        );
        return;
    }
    if args.iter().any(|a| a == "--self-test") {
        let mut env = vise_manager_lib::models::EnvMap::new();
        let tmp = std::env::temp_dir().join("vise-manager-selftest");
        env.insert("LOCALAPPDATA".into(), tmp.to_string_lossy().to_string());
        let bridge = ManagerBridge::new(Some(env), None, None);
        let state = bridge.get_state();
        if state.get("app").and_then(|a| a.get("version")).is_some() {
            println!("self-test OK");
            return;
        }
        eprintln!("self-test FAILED: invalid state payload");
        std::process::exit(1);
    }

    let startup_slug = protocol::extract_slug_from_args(&args);
    let _ = protocol::ensure_protocol_registered(None);
    let bridge = ManagerBridge::new(None, None, startup_slug);
    let bridge_for_single = bridge.clone();
    let bridge_for_setup = bridge.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(move |_app, argv, _cwd| {
            if let Some(slug) = protocol::extract_slug_from_args(&argv) {
                bridge_for_single.handle_deep_link(&slug);
            } else {
                bridge_for_single.focus_window();
            }
        }))
        .manage(bridge)
        .invoke_handler(tauri::generate_handler![bridge_call])
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(focused) = event {
                let _ = window.emit("vise-window-focus", *focused);
            }
        })
        .setup(move |app| {
            bridge_for_setup.attach_app(app.handle().clone());
            bridge_for_setup.auto_check_on_startup();
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running VISE Manager");
}
