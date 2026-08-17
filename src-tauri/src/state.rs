//! État partagé de l'application Tauri.
//!
//! Détient la session iaw-core en cours (au plus une) et le thread qui
//! relaie ses événements vers la webview.

use std::sync::Mutex;

use iaw_core::session::SessionHandle;

/// Session active, protégée pour l'accès concurrent des commandes.
#[derive(Default)]
pub struct AppState {
    pub session: Mutex<Option<SessionHandle>>,
}
