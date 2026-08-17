mod commands;
mod logs;
mod state;

use state::AppState;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

pub fn run_impl() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            // Construit en Trace : le tri se fait à chaud via
            // log::set_max_level (commande set_log_level).
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Trace)
                .max_file_size(5_000_000)
                .rotation_strategy(RotationStrategy::KeepAll)
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir {
                        file_name: Some("openiaw".into()),
                    }),
                ])
                .build(),
        )
        .setup(|_app| {
            // Niveau par défaut : INFO (TRACE activable depuis l'UI).
            log::set_max_level(log::LevelFilter::Info);
            log::info!("OpenIAW démarré (v{})", env!("CARGO_PKG_VERSION"));
            Ok(())
        })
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
            commands::load_replay,
            commands::replay_ctl,
            logs::set_log_level,
            logs::open_logs_folder,
            logs::export_logs_zip,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    run_impl();
}
