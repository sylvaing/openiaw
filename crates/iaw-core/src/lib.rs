//! Cœur protocole Magneti-Marelli IAW.
//!
//! Ce crate est indépendant de toute UI : il expose les transports
//! (série réelle, simulateur, replay), la machine à états de session,
//! le décodage des paramètres/erreurs et les définitions des familles d'ECU.
//!
//! Références protocole : IAW-Scan 2 (IES_2 v0.85) de Tomasz Orczyk,
//! licence BSD 3-clauses — voir THIRD-PARTY-NOTICES.md à la racine du dépôt.

pub mod decode;
pub mod defs;
pub mod detect;
pub mod model;
pub mod protocol;
pub mod recording;
pub mod replay;
pub mod serial;
pub mod session;
pub mod sim;
pub mod transport;

/// Débit série du mode d'initialisation diagnostique (broadcast ISO + réveil).
/// Réf. IES_2 `ecu.cs:34` (`initBaud`).
pub const INIT_BAUD: u32 = 1200;

/// Débit série du mode diagnostic (non standard : 3 MHz / 390,625 sur FTDI).
/// Réf. IES_2 `ecu.cs:35` (`commBaud`).
pub const COMM_BAUD: u32 = 7680;
