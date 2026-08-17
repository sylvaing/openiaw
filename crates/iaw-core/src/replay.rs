//! Moteur de replay : rejoue une capture JSONL comme une session live.
//!
//! Le log brut (niveau requête) est reconstruit en "frames" — l'image
//! mémoire de l'ECU à chaque borne de cycle — puis rejoué en émettant
//! les mêmes [`SessionEvent`] que la session réelle : tous les écrans
//! de l'app fonctionnent en replay sans modification. Le décodage est
//! refait à la volée : une correction de formule profite aux captures.

use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

use tracing::info;

use crate::decode::EcuBuffer;
use crate::defs::ECU_CATALOG;
use crate::model::EcuDef;
use crate::recording::LogEvent;
use crate::session::{ErrorRow, ParamValue, SessionEvent};

/// Commandes de pilotage du replay.
#[derive(Debug)]
pub enum ReplayCmd {
    Play,
    Pause,
    /// Vitesse de lecture (1.0 = temps réel ; grands nombres = accéléré).
    SetSpeed(f32),
    /// Saut à une position en millisecondes de capture.
    Seek(u64),
    Stop,
}

#[derive(Debug, thiserror::Error)]
pub enum ReplayError {
    #[error("capture vide ou sans entête de session")]
    MissingHeader,
    #[error("famille d'ECU inconnue dans la capture : {0}")]
    UnknownEcu(String),
    #[error("capture sans aucun cycle de données")]
    NoFrames,
}

/// Une image mémoire au moment d'une borne de cycle.
struct Frame {
    t_ms: u64,
    buffer: EcuBuffer,
    valid: [bool; 256],
}

/// Poignée de contrôle d'un replay en cours.
pub struct ReplayHandle {
    cmd_tx: Sender<ReplayCmd>,
    handle: JoinHandle<()>,
}

impl ReplayHandle {
    pub fn send(&self, cmd: ReplayCmd) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn shutdown(self) {
        let _ = self.cmd_tx.send(ReplayCmd::Stop);
        let _ = self.handle.join();
    }
}

/// Démarre le replay d'une capture (en pause au premier frame).
pub fn spawn(events: Vec<LogEvent>, tx: Sender<SessionEvent>) -> Result<ReplayHandle, ReplayError> {
    // Entête → famille d'ECU et identité.
    let Some(LogEvent::Session {
        ecu, iso, codric, ..
    }) = events
        .iter()
        .find(|e| matches!(e, LogEvent::Session { .. }))
    else {
        return Err(ReplayError::MissingHeader);
    };
    let def = ECU_CATALOG
        .iter()
        .find(|d| d.name == ecu)
        .ok_or_else(|| ReplayError::UnknownEcu(ecu.clone()))?;
    let iso = iso.clone();
    let codric = codric.clone();

    // Reconstruction des frames (une par borne de cycle).
    let mut frames: Vec<Frame> = Vec::new();
    let mut buffer: EcuBuffer = [0u8; 256];
    let mut valid = [false; 256];
    for event in &events {
        match event {
            LogEvent::Query { req, resp, ok, .. } => {
                if *ok {
                    buffer[*req as usize] = *resp;
                }
                valid[*req as usize] = *ok;
            }
            LogEvent::Cycle { t_ms } => frames.push(Frame {
                t_ms: *t_ms,
                buffer,
                valid,
            }),
            _ => {}
        }
    }
    if frames.is_empty() {
        return Err(ReplayError::NoFrames);
    }
    // Normalisation : la capture démarre à 0, quel que soit le moment de
    // la session où l'enregistrement a commencé (les t_ms des logs sont
    // relatifs au début de la session, pas de l'enregistrement).
    let t0 = frames[0].t_ms;
    for frame in &mut frames {
        frame.t_ms -= t0;
    }
    info!("replay : {} frames, ECU {}", frames.len(), def.name);

    let (cmd_tx, cmd_rx) = channel();
    let def: &'static EcuDef = def;
    let handle = std::thread::Builder::new()
        .name("iaw-replay".into())
        .spawn(move || run(def, iso, codric, frames, cmd_rx, tx))
        .expect("échec de création du thread de replay");
    Ok(ReplayHandle { cmd_tx, handle })
}

fn run(
    def: &'static EcuDef,
    iso: Option<String>,
    codric: Option<String>,
    frames: Vec<Frame>,
    cmds: Receiver<ReplayCmd>,
    tx: Sender<SessionEvent>,
) {
    let emit = |e: SessionEvent| {
        let _ = tx.send(e);
    };
    let total_ms = frames.last().map(|f| f.t_ms).unwrap_or(0);

    emit(SessionEvent::StateChanged { state: "replay" });
    emit(SessionEvent::Connected {
        ecu: def.name,
        ecu_long: def.long_name,
        iso: iso.clone(),
        codric,
        car_model: iso.as_deref().and_then(|i| def.car_model(i)),
        has_immo: !def.immo_err_requests.is_empty(),
    });

    let mut index: usize = 0;
    let mut playing = false;
    let mut speed: f32 = 1.0;

    // Position initiale : premier frame affiché, en pause.
    emit_frame(def, &frames[0], &emit);
    emit(SessionEvent::ReplayPosition {
        t_ms: frames[0].t_ms,
        total_ms,
        playing,
        speed,
    });

    loop {
        // En pause : on attend une commande ; en lecture : on attend le
        // délai jusqu'au frame suivant (à la vitesse choisie).
        let wait = if playing {
            let dt = if index + 1 < frames.len() {
                frames[index + 1].t_ms.saturating_sub(frames[index].t_ms)
            } else {
                0
            };
            Duration::from_millis((dt as f32 / speed.max(0.01)) as u64).min(Duration::from_secs(1))
        } else {
            Duration::from_millis(250)
        };
        let cmd = match cmds.recv_timeout(wait) {
            Ok(cmd) => Some(cmd),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match cmd {
            Some(ReplayCmd::Stop) => break,
            Some(ReplayCmd::Play) => playing = true,
            Some(ReplayCmd::Pause) => playing = false,
            Some(ReplayCmd::SetSpeed(s)) => speed = s.clamp(0.1, 1000.0),
            Some(ReplayCmd::Seek(t)) => {
                index = frames
                    .iter()
                    .position(|f| f.t_ms >= t)
                    .unwrap_or(frames.len() - 1);
                emit_frame(def, &frames[index], &emit);
            }
            None if playing => {
                if index + 1 < frames.len() {
                    index += 1;
                    emit_frame(def, &frames[index], &emit);
                } else {
                    playing = false; // fin de capture
                }
            }
            None => {}
        }
        emit(SessionEvent::ReplayPosition {
            t_ms: frames[index].t_ms,
            total_ms,
            playing,
            speed,
        });
    }
    emit(SessionEvent::Disconnected);
}

/// Émet les données décodées d'un frame (paramètres + défauts).
fn emit_frame(def: &'static EcuDef, frame: &Frame, emit: &dyn Fn(SessionEvent)) {
    let values: Vec<ParamValue> = def
        .params
        .iter()
        .filter(|p| p.requests.iter().all(|r| frame.valid[*r as usize]))
        .map(|p| ParamValue {
            id: p.id,
            value: p.formula.eval(&frame.buffer, p.requests),
            valid: true,
        })
        .collect();
    if !values.is_empty() {
        emit(SessionEvent::LiveData {
            t_ms: frame.t_ms,
            values,
        });
    }
    let rows = |defs: &'static [crate::model::ErrorDef]| {
        defs.iter()
            .map(|e| (e, def.error_decode.decode(&frame.buffer, e)))
            .filter(|(_, s)| s.is_present())
            .map(|(e, s)| ErrorRow {
                id: e.id,
                is_active: s.is_active,
                is_stored: s.is_stored,
                reason: s.reason,
            })
            .collect::<Vec<_>>()
    };
    emit(SessionEvent::ErrorTable {
        t_ms: frame.t_ms,
        engine: rows(def.engine_errors),
        immo: rows(def.immo_errors),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn capture() -> Vec<LogEvent> {
        vec![
            LogEvent::Session {
                app: "test".into(),
                ecu: "IAW-6F/16F".into(),
                iso: Some("55D0850B9449".into()),
                codric: Some("6160206301".into()),
                date: None,
            },
            // Frame 1 : batterie 14.0 V
            LogEvent::Query {
                t_ms: 5,
                req: 0x0A,
                resp: 224,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 10 },
            // Frame 2 : batterie 12.5 V + défaut TPS actif
            LogEvent::Query {
                t_ms: 55,
                req: 0x0A,
                resp: 200,
                ok: true,
            },
            LogEvent::Query {
                t_ms: 58,
                req: 0x10,
                resp: 1,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 60 },
        ]
    }

    fn wait_for<F: Fn(&SessionEvent) -> bool>(
        rx: &Receiver<SessionEvent>,
        pred: F,
    ) -> SessionEvent {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let rest = deadline
                .checked_duration_since(Instant::now())
                .unwrap_or(Duration::ZERO);
            match rx.recv_timeout(rest) {
                Ok(e) if pred(&e) => return e,
                Ok(_) => continue,
                Err(_) => panic!("événement attendu jamais reçu"),
            }
        }
    }

    #[test]
    fn replay_identifies_ecu_and_pauses_on_first_frame() {
        let (tx, rx) = channel();
        let replay = spawn(capture(), tx).unwrap();
        let connected = wait_for(&rx, |e| matches!(e, SessionEvent::Connected { .. }));
        if let SessionEvent::Connected { ecu, car_model, .. } = connected {
            assert_eq!(ecu, "IAW-6F/16F");
            assert_eq!(car_model, Some("Panda 1108 SPI CA ECE F2"));
        }
        // Premier frame émis en pause : V_BATT = 14.0, timeline normalisée à 0.
        let live = wait_for(&rx, |e| matches!(e, SessionEvent::LiveData { .. }));
        if let SessionEvent::LiveData { t_ms, values } = live {
            assert_eq!(t_ms, 0);
            let batt = values.iter().find(|v| v.id == "V_BATT").unwrap();
            assert!((batt.value - 14.0).abs() < 1e-9);
        }
        let pos = wait_for(&rx, |e| matches!(e, SessionEvent::ReplayPosition { .. }));
        if let SessionEvent::ReplayPosition {
            playing, total_ms, ..
        } = pos
        {
            assert!(!playing);
            assert_eq!(total_ms, 50); // 60 - 10 (normalisé)
        }
        replay.shutdown();
    }

    #[test]
    fn play_advances_to_next_frame_and_stops_at_end() {
        let (tx, rx) = channel();
        let replay = spawn(capture(), tx).unwrap();
        wait_for(&rx, |e| matches!(e, SessionEvent::LiveData { .. }));
        replay.send(ReplayCmd::SetSpeed(1000.0));
        replay.send(ReplayCmd::Play);
        // Frame 2 (t normalisé 50 ms) : batterie 12.5 V + défaut TPS
        let live = wait_for(&rx, |e| {
            matches!(e, SessionEvent::LiveData { t_ms: 50, .. })
        });
        if let SessionEvent::LiveData { values, .. } = live {
            let batt = values.iter().find(|v| v.id == "V_BATT").unwrap();
            assert!((batt.value - 12.5).abs() < 1e-9);
        }
        let table = wait_for(
            &rx,
            |e| matches!(e, SessionEvent::ErrorTable { engine, .. } if !engine.is_empty()),
        );
        if let SessionEvent::ErrorTable { engine, .. } = table {
            assert_eq!(engine[0].id, "ErrTPS");
        }
        // Fin de capture : la lecture s'arrête d'elle-même.
        wait_for(&rx, |e| {
            matches!(
                e,
                SessionEvent::ReplayPosition {
                    playing: false,
                    t_ms: 50,
                    ..
                }
            )
        });
        replay.shutdown();
    }

    #[test]
    fn seek_jumps_to_requested_time() {
        let (tx, rx) = channel();
        let replay = spawn(capture(), tx).unwrap();
        wait_for(&rx, |e| matches!(e, SessionEvent::LiveData { .. }));
        replay.send(ReplayCmd::Seek(50));
        let live = wait_for(&rx, |e| {
            matches!(e, SessionEvent::LiveData { t_ms: 50, .. })
        });
        if let SessionEvent::LiveData { values, .. } = live {
            let batt = values.iter().find(|v| v.id == "V_BATT").unwrap();
            assert!((batt.value - 12.5).abs() < 1e-9);
        }
        replay.shutdown();
    }

    #[test]
    fn timeline_is_normalized_to_zero() {
        // Non-régression : un enregistrement démarré à t=68s de session
        // doit se rejouer de 0 à (durée de capture), pas de 68s à 68s+d.
        let events = vec![
            LogEvent::Session {
                app: "test".into(),
                ecu: "IAW-6F/16F".into(),
                iso: None,
                codric: None,
                date: None,
            },
            LogEvent::Query {
                t_ms: 68_000,
                req: 0x0A,
                resp: 224,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 68_000 },
            LogEvent::Query {
                t_ms: 68_500,
                req: 0x0A,
                resp: 200,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 68_500 },
        ];
        let (tx, rx) = channel();
        let replay = spawn(events, tx).unwrap();
        let pos = wait_for(&rx, |e| matches!(e, SessionEvent::ReplayPosition { .. }));
        if let SessionEvent::ReplayPosition { t_ms, total_ms, .. } = pos {
            assert_eq!(t_ms, 0, "la position initiale doit être 0");
            assert_eq!(total_ms, 500, "la durée doit être celle de la capture");
        }
        replay.shutdown();
    }

    #[test]
    fn rejects_capture_without_header_or_frames() {
        let (tx, _rx) = channel();
        assert!(matches!(spawn(vec![], tx), Err(ReplayError::MissingHeader)));
        let (tx, _rx) = channel();
        let only_header = vec![LogEvent::Session {
            app: "t".into(),
            ecu: "IAW-6F/16F".into(),
            iso: None,
            codric: None,
            date: None,
        }];
        assert!(matches!(spawn(only_header, tx), Err(ReplayError::NoFrames)));
    }
}
