//! CLI de validation matérielle — le "gate" du jalon M1.
//!
//! Usage :
//!   cargo run -p iaw-core --example probe -- --list
//!   cargo run -p iaw-core --example probe -- --sim
//!   cargo run -p iaw-core --example probe -- /dev/cu.usbserial-XXXX [--seconds 30] [--record capture.jsonl]
//!
//! Sur la voiture : brancher le câble KKL, lancer la commande, mettre le
//! contact quand "waiting_iso" s'affiche. Le CLI affiche l'identification
//! (ISO, CODRIC, modèle) puis les données live jusqu'à expiration.
//! `RUST_LOG=trace` pour voir chaque octet échangé.

use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

use iaw_core::serial::{list_ports, SerialTransport};
use iaw_core::session::{spawn, SessionCmd, SessionEvent};
use iaw_core::sim::SimTransport;
use iaw_core::transport::Transport;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        eprintln!("usage: probe --list | --sim | <port> [--seconds N] [--record FICHIER]");
        std::process::exit(2);
    }

    if args[0] == "--list" {
        let ports = list_ports();
        if ports.is_empty() {
            println!("Aucun port série détecté.");
        }
        for p in ports {
            let tag = if p.is_ftdi { " [FTDI ✓]" } else { "" };
            let usb = p
                .usb
                .map(|(v, i)| format!(" (USB {v:04x}:{i:04x})"))
                .unwrap_or_default();
            println!("{}{usb}{tag}", p.name);
        }
        return;
    }

    let seconds: u64 = arg_value(&args, "--seconds")
        .and_then(|s| s.parse().ok())
        .unwrap_or(15);
    let record = arg_value(&args, "--record");

    let transport: Box<dyn Transport> = if args[0] == "--sim" {
        println!("Mode simulation (faux IAW-16F de Panda 1108).");
        Box::new(SimTransport::new_realtime())
    } else {
        match SerialTransport::open(&args[0]) {
            Ok(t) => Box::new(t),
            Err(e) => {
                eprintln!("Erreur : {e}");
                std::process::exit(1);
            }
        }
    };

    let (tx, rx) = channel();
    let session = spawn(transport, tx);
    if let Some(path) = record {
        session.send(SessionCmd::StartRecording(path.into()));
    }

    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut last_live = Instant::now();
    loop {
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .unwrap_or(Duration::ZERO);
        match rx.recv_timeout(remaining.min(Duration::from_millis(500))) {
            Ok(SessionEvent::StateChanged { state }) => println!("── état : {state}"),
            Ok(SessionEvent::Connected {
                ecu,
                ecu_long,
                iso,
                codric,
                car_model,
                has_immo,
            }) => {
                println!("── connecté : {ecu} ({ecu_long})");
                println!("   ISO     : {}", iso.as_deref().unwrap_or("-"));
                println!("   CODRIC  : {}", codric.as_deref().unwrap_or("-"));
                println!("   Modèle  : {}", car_model.unwrap_or("inconnu"));
                println!(
                    "   FIAT CODE : {}",
                    if has_immo {
                        "présent"
                    } else {
                        "absent (ECOL)"
                    }
                );
                // Interroge tous les paramètres de la famille.
                session.send(SessionCmd::SetSelectedParams(
                    iaw_core::defs::IAW16F
                        .params
                        .iter()
                        .map(|p| p.id.to_string())
                        .collect(),
                ));
            }
            Ok(SessionEvent::LiveData { t_ms, values }) => {
                // Affichage throttlé à 2 Hz pour rester lisible.
                if last_live.elapsed() >= Duration::from_millis(500) {
                    last_live = Instant::now();
                    let line: Vec<String> = values
                        .iter()
                        .filter(|v| {
                            ["PERIODE", "T_INJ_AP", "MT_EAU_L", "V_BATT", "ANG_PAP0"]
                                .contains(&v.id)
                        })
                        .map(|v| {
                            format!(
                                "{}={}{}",
                                v.id,
                                v.value.round(),
                                if v.valid { "" } else { "?" }
                            )
                        })
                        .collect();
                    println!("[{t_ms:>7} ms] {}", line.join("  "));
                }
            }
            Ok(SessionEvent::ErrorTable { engine, immo, .. }) => {
                for row in engine.iter().chain(immo.iter()) {
                    println!(
                        "   défaut : {} [{}{}] {}",
                        row.id,
                        if row.is_active { "A" } else { "" },
                        if row.is_stored { "S" } else { "" },
                        row.reason
                    );
                }
            }
            Ok(SessionEvent::Fault { code, message }) => {
                eprintln!("── panne : {code:?} — {message}");
            }
            Ok(SessionEvent::Disconnected) => {
                println!("── déconnecté");
                return;
            }
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {
                if Instant::now() >= deadline {
                    println!("── durée écoulée, déconnexion…");
                    session.shutdown();
                    return;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn arg_value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}
