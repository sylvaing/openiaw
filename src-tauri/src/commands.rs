//! Commandes exposées à la webview.
//!
//! Fines : elles traduisent l'IPC en [`SessionCmd`] ou lisent le
//! catalogue statique. Tout le travail réel se passe dans iaw-core.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};
use tracing::info;

use iaw_core::defs::ECU_CATALOG;
use iaw_core::serial::{list_ports as core_list_ports, PortInfo, SerialTransport};
use iaw_core::session::{spawn, SessionCmd, SessionEvent};
use iaw_core::sim::SimTransport;
use iaw_core::transport::Transport;

use crate::state::AppState;

/// Source de connexion demandée par l'UI.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConnectionSource {
    /// Port série réel (câble KKL).
    Serial { port: String },
    /// Faux ECU embarqué (mode Simulation).
    Simulation,
}

/// Événement session enveloppé pour l'UI.
#[derive(Serialize, Clone)]
struct UiEvent<'a> {
    #[serde(flatten)]
    event: &'a SessionEvent,
}

#[tauri::command]
pub fn list_serial_ports() -> Vec<PortInfo> {
    core_list_ports()
}

/// Catalogue des familles d'ECU (paramètres, tests, réglages, erreurs)
/// pour que l'UI construise ses écrans sans dupliquer les définitions.
#[tauri::command]
pub fn get_ecu_catalog() -> serde_json::Value {
    serde_json::to_value(ECU_CATALOG).expect("catalogue sérialisable")
}

#[tauri::command]
pub fn connect(
    source: ConnectionSource,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let mut guard = state.session.lock().map_err(|e| e.to_string())?;
    if guard.is_some() {
        return Err("une session est déjà active".into());
    }
    let transport: Box<dyn Transport> = match source {
        ConnectionSource::Serial { port } => {
            Box::new(SerialTransport::open(&port).map_err(|e| e.to_string())?)
        }
        ConnectionSource::Simulation => {
            info!("connexion en mode simulation");
            // Temps réel : le rythme de polling doit être celui d'un vrai
            // câble, sinon les graphes défilent à plusieurs centaines de Hz.
            Box::new(SimTransport::new_realtime())
        }
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = spawn(transport, tx);
    *guard = Some(handle);
    // Thread relais : chaque événement de session part vers la webview.
    std::thread::Builder::new()
        .name("iaw-event-bridge".into())
        .spawn(move || {
            for event in rx {
                let done = matches!(event, SessionEvent::Disconnected);
                let _ = app.emit("session-event", UiEvent { event: &event });
                if done {
                    break;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn disconnect(state: State<'_, AppState>) {
    if let Ok(mut guard) = state.session.lock() {
        if let Some(session) = guard.take() {
            session.shutdown();
        }
    }
    if let Ok(mut guard) = state.replay.lock() {
        if let Some(replay) = guard.take() {
            replay.shutdown();
        }
    }
}

/// Charge une capture JSONL et démarre son replay (en pause).
#[tauri::command]
pub fn load_replay(
    path: PathBuf,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    {
        let session = state.session.lock().map_err(|e| e.to_string())?;
        if session.is_some() {
            return Err("déconnecte la session avant de lancer un replay".into());
        }
    }
    let mut guard = state.replay.lock().map_err(|e| e.to_string())?;
    if let Some(previous) = guard.take() {
        previous.shutdown();
    }
    let events = iaw_core::recording::read_log(&path).map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = iaw_core::replay::spawn(events, tx).map_err(|e| e.to_string())?;
    *guard = Some(handle);
    std::thread::Builder::new()
        .name("iaw-replay-bridge".into())
        .spawn(move || {
            for event in rx {
                let done = matches!(event, SessionEvent::Disconnected);
                let _ = app.emit("session-event", UiEvent { event: &event });
                if done {
                    break;
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Pilote le replay : `play`, `pause`, `speed` (value), `seek` (value en ms).
#[tauri::command]
pub fn replay_ctl(
    action: String,
    value: Option<f64>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    use iaw_core::replay::ReplayCmd;
    let guard = state.replay.lock().map_err(|e| e.to_string())?;
    let Some(replay) = guard.as_ref() else {
        return Err("aucun replay en cours".into());
    };
    let cmd = match action.as_str() {
        "play" => ReplayCmd::Play,
        "pause" => ReplayCmd::Pause,
        "speed" => ReplayCmd::SetSpeed(value.unwrap_or(1.0) as f32),
        "seek" => ReplayCmd::Seek(value.unwrap_or(0.0) as u64),
        other => return Err(format!("action replay inconnue : {other}")),
    };
    replay.send(cmd);
    Ok(())
}

fn send(state: &State<'_, AppState>, cmd: SessionCmd) -> Result<(), String> {
    let guard = state.session.lock().map_err(|e| e.to_string())?;
    match guard.as_ref() {
        Some(session) => {
            session.send(cmd);
            Ok(())
        }
        None => Err("aucune session active".into()),
    }
}

#[tauri::command]
pub fn select_params(ids: Vec<String>, state: State<'_, AppState>) -> Result<(), String> {
    send(&state, SessionCmd::SetSelectedParams(ids))
}

#[tauri::command]
pub fn set_query_errors(enabled: bool, state: State<'_, AppState>) -> Result<(), String> {
    send(&state, SessionCmd::SetQueryErrors(enabled))
}

#[tauri::command]
pub fn run_test(id: String, state: State<'_, AppState>) -> Result<(), String> {
    send(&state, SessionCmd::RunTest(id))
}

#[tauri::command]
pub fn clear_codes(state: State<'_, AppState>) -> Result<(), String> {
    send(&state, SessionCmd::ClearCodes)
}

#[tauri::command]
pub fn run_adjustment(
    id: String,
    value: Option<u8>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    send(&state, SessionCmd::RunAdjustment { id, value })
}

#[tauri::command]
pub fn start_recording(path: PathBuf, state: State<'_, AppState>) -> Result<(), String> {
    send(&state, SessionCmd::StartRecording(path))
}

#[tauri::command]
pub fn stop_recording(state: State<'_, AppState>) -> Result<(), String> {
    send(&state, SessionCmd::StopRecording)
}

/// Exporte en CSV enrichi les paramètres choisis d'une capture JSONL.
/// `labels` : libellés de colonnes traduits par l'UI (id → "Libellé (unité)").
#[tauri::command]
pub fn export_csv(
    log_path: PathBuf,
    out_path: PathBuf,
    param_ids: Vec<String>,
    labels: std::collections::HashMap<String, String>,
) -> Result<(), String> {
    let events = iaw_core::recording::read_log(&log_path).map_err(|e| e.to_string())?;
    let ids: Vec<&str> = param_ids.iter().map(String::as_str).collect();
    let mut out = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
    iaw_core::recording::export_csv(&events, &iaw_core::defs::IAW16F, &ids, &labels, &mut out)
        .map_err(|e| e.to_string())
}
