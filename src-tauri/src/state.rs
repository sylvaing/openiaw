//! État partagé de l'application Tauri.
//!
//! Détient la session iaw-core en cours (au plus une) ou le replay en
//! cours, et les threads qui relaient leurs événements vers la webview.

use std::sync::Mutex;

use iaw_core::replay::ReplayHandle;
use iaw_core::session::SessionHandle;

/// Session/replay actifs, protégés pour l'accès concurrent des commandes.
#[derive(Default)]
pub struct AppState {
    pub session: Mutex<Option<SessionHandle>>,
    pub replay: Mutex<Option<ReplayHandle>>,
}
