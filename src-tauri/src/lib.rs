mod commands;
mod state;

use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::list_serial_ports,
            commands::get_ecu_catalog,
            commands::connect,
            commands::disconnect,
            commands::select_params,
            commands::set_query_errors,
            commands::run_test,
            commands::clear_codes,
            commands::run_adjustment,
            commands::start_recording,
            commands::stop_recording,
            commands::export_csv,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
