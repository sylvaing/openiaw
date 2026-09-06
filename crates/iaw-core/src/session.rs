//! Session de diagnostic : machine à états et boucle de polling.
//!
//! La session tourne dans un thread OS dédié qui possède le transport.
//! Elle est pilotée par des [`SessionCmd`] (mpsc) et publie des
//! [`SessionEvent`] vers l'UI. Le protocole étant half-duplex à délais
//! courts, le blocant est plus simple et plus juste que l'async.
//!
//! Cycle de vie (réf. `frmMain.cs`) :
//! `WaitingIso` (broadcast à 1200 bauds, 10 s max) → `Initializing`
//! (réveil, CODRIC/ISO, détection) → `PassiveDiag` (polling) ⇄
//! `ActiveDiag` (tests/réglages/effacement) → `Disconnected`.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Serialize;
use tracing::{debug, info, warn};

use crate::decode::EcuBuffer;
use crate::detect::detect;
use crate::model::{AdjustKind, EcuDef, TestDef};
use crate::protocol::{self, ISO_SENTINEL_16F, ISO_SYNC, PASV_DELAY, READ_TIMEOUT};
use crate::recording::{LogEvent, Recorder};
use crate::transport::Transport;
use crate::INIT_BAUD;

/// Attente maximale du broadcast ISO. Réf. `frmMain.cs:554`.
const ISO_WAIT: Duration = Duration::from_secs(10);
/// Pause après réception de l'ISO avant le réveil. Réf. `frmMain.cs:601`.
const POST_ISO_PAUSE: Duration = Duration::from_millis(550);
/// Nombre d'échecs consécutifs déclarant la connexion perdue.
/// Réf. `frmMain.cs:703` (`ComErrCnt > 1`).
const COMM_LOST_THRESHOLD: u32 = 2;
/// Un cycle sur N interroge les erreurs. Réf. `frmMain.cs:664,709-710`.
const ERROR_CYCLE_PERIOD: u32 = 5;

/// Commandes de l'UI vers la session.
#[derive(Debug)]
pub enum SessionCmd {
    Disconnect,
    /// Ids des paramètres à interroger à chaque cycle.
    SetSelectedParams(Vec<String>),
    /// Active/désactive l'interrogation des erreurs.
    SetQueryErrors(bool),
    RunTest(String),
    ClearCodes,
    RunAdjustment {
        id: String,
        value: Option<u8>,
    },
    StartRecording(PathBuf),
    StopRecording,
}

/// Valeur décodée d'un paramètre à un instant donné.
#[derive(Debug, Clone, Serialize)]
pub struct ParamValue {
    pub id: &'static str,
    pub value: f64,
    /// Faux si une des requêtes du paramètre a échoué (timeout).
    pub valid: bool,
}

/// Ligne du tableau de défauts (seuls les défauts présents sont émis).
#[derive(Debug, Clone, Serialize)]
pub struct ErrorRow {
    pub id: &'static str,
    pub is_active: bool,
    pub is_stored: bool,
    pub reason: &'static str,
}

/// Résultat d'un test actionneur. Réf. `frmMain.cs:858-870`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TestOutcome {
    Passed,
    Failed {
        code: u8,
    },
    Timeout,
    InitFailed,
    /// L'état moteur ne correspond pas aux prérequis du test
    /// (réf. v1 `Form1.cs:1551-1566`, résultat "WrongCond").
    WrongConditions,
}

/// Code de panne de session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultCode {
    /// Plus de réponse de l'ECU en mode passif.
    CommLost,
    /// ISO/CODRIC lus mais aucune famille ne correspond.
    UnknownEcu,
    /// Pas de broadcast ISO et échec de l'identification directe.
    IsoTimeout,
}

/// Événements de la session vers l'UI.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    /// Changement d'état de la machine (clé i18n).
    StateChanged {
        state: &'static str,
    },
    Connected {
        ecu: &'static str,
        ecu_long: &'static str,
        iso: Option<String>,
        codric: Option<String>,
        car_model: Option<&'static str>,
        has_immo: bool,
    },
    LiveData {
        t_ms: u64,
        values: Vec<ParamValue>,
    },
    ErrorTable {
        t_ms: u64,
        engine: Vec<ErrorRow>,
        immo: Vec<ErrorRow>,
    },
    TestResult {
        id: String,
        outcome: TestOutcome,
    },
    AdjustmentResult {
        id: String,
        ok: bool,
        /// Valeur relue avant réglage (réglages "onebyte").
        status: Option<u8>,
    },
    RecordingState {
        active: bool,
        events: u64,
    },
    /// Position courante d'un replay (émis par le moteur de replay).
    ReplayPosition {
        t_ms: u64,
        total_ms: u64,
        playing: bool,
        speed: f32,
    },
    Fault {
        code: FaultCode,
        message: String,
    },
    Disconnected,
}

/// Poignée de contrôle d'une session en cours.
pub struct SessionHandle {
    cmd_tx: Sender<SessionCmd>,
    handle: JoinHandle<()>,
}

impl SessionHandle {
    /// Envoie une commande (silencieux si la session est déjà terminée).
    pub fn send(&self, cmd: SessionCmd) {
        let _ = self.cmd_tx.send(cmd);
    }

    /// Demande la déconnexion et attend la fin du thread.
    pub fn shutdown(self) {
        let _ = self.cmd_tx.send(SessionCmd::Disconnect);
        let _ = self.handle.join();
    }
}

/// Démarre une session sur le transport donné.
///
/// `events` reçoit tout le cycle de vie ; le thread s'arrête sur
/// `Disconnect`, sur panne, ou si le récepteur d'événements est fermé.
pub fn spawn(transport: Box<dyn Transport>, events: Sender<SessionEvent>) -> SessionHandle {
    let (cmd_tx, cmd_rx) = channel();
    let handle = std::thread::Builder::new()
        .name("iaw-session".into())
        .spawn(move || run(transport, cmd_rx, events))
        .expect("échec de création du thread de session");
    SessionHandle { cmd_tx, handle }
}

/// Corps du thread de session.
fn run(mut t: Box<dyn Transport>, cmds: Receiver<SessionCmd>, events: Sender<SessionEvent>) {
    let emit = |e: SessionEvent| {
        let _ = events.send(e);
    };

    // ---- WaitingIso -------------------------------------------------
    emit(SessionEvent::StateChanged {
        state: "waiting_iso",
    });
    // Commandes reçues avant la connexion (ex. StartRecording du probe) :
    // mises de côté, rejouées en tête de la boucle passive.
    let mut deferred: Vec<SessionCmd> = Vec::new();
    let iso = match wait_iso(t.as_mut(), &cmds, &mut deferred) {
        IsoWait::Cancelled => {
            emit(SessionEvent::Disconnected);
            return;
        }
        IsoWait::Received(iso) => {
            t.sleep(POST_ISO_PAUSE);
            Some(iso)
        }
        // Pas de broadcast : on tente quand même l'identification directe
        // (réf. v1 Form1.cs:1806-1837 — ECU pas complètement éteint).
        IsoWait::TimedOut => None,
    };

    // ---- Initializing -----------------------------------------------
    emit(SessionEvent::StateChanged {
        state: "initializing",
    });
    if protocol::init_pasv_diag(t.as_mut()).is_err() {
        emit(SessionEvent::Fault {
            code: FaultCode::CommLost,
            message: "échec de la séquence de réveil".into(),
        });
        emit(SessionEvent::Disconnected);
        return;
    }
    let _ = t.set_read_timeout(READ_TIMEOUT);

    // CODRIC : adresses 16F par défaut, comme le C# (ecu.cs:135).
    let codric = protocol::read_codric(t.as_mut(), crate::defs::IAW16F.codric_requests).ok();
    // ISO par requêtes si le broadcast a manqué (sentinelle 16F si muet).
    let iso = match iso {
        Some(iso) => Some(iso),
        None => match protocol::read_iso(t.as_mut(), crate::defs::IAW16F.iso_requests) {
            Ok(Some(iso)) => Some(iso),
            Ok(None) => Some(ISO_SENTINEL_16F.to_string()),
            Err(_) => None,
        },
    };

    let Some(def) = detect(iso.as_deref(), codric.as_deref()) else {
        emit(SessionEvent::Fault {
            code: if iso.is_none() && codric.is_none() {
                FaultCode::IsoTimeout
            } else {
                FaultCode::UnknownEcu
            },
            message: format!("ECU non identifié (iso={iso:?}, codric={codric:?})"),
        });
        emit(SessionEvent::Disconnected);
        return;
    };

    let has_immo = !def.immo_err_requests.is_empty() && protocol::check_immo(t.as_mut());
    info!(
        "connecté : {} (iso={iso:?}, codric={codric:?}, immo={has_immo})",
        def.name
    );
    emit(SessionEvent::Connected {
        ecu: def.name,
        ecu_long: def.long_name,
        iso: iso.clone(),
        codric: codric.clone(),
        car_model: iso.as_deref().and_then(|i| def.car_model(i)),
        has_immo,
    });

    // ---- PassiveDiag ------------------------------------------------
    emit(SessionEvent::StateChanged {
        state: "passive_diag",
    });
    passive_loop(
        t.as_mut(),
        def,
        has_immo,
        iso,
        codric,
        deferred,
        &cmds,
        &events,
    );
    emit(SessionEvent::Disconnected);
}

enum IsoWait {
    Received(String),
    TimedOut,
    Cancelled,
}

/// Attend le broadcast ISO à 1200 bauds. Réf. `frmMain.cs:549-603`.
/// Les commandes autres que Disconnect arrivées pendant l'attente sont
/// empilées dans `deferred` pour être traitées une fois connecté.
fn wait_iso(
    t: &mut dyn Transport,
    cmds: &Receiver<SessionCmd>,
    deferred: &mut Vec<SessionCmd>,
) -> IsoWait {
    if t.set_baud(INIT_BAUD).is_err() {
        return IsoWait::TimedOut;
    }
    let _ = t.set_read_timeout(READ_TIMEOUT);
    let deadline = Instant::now() + ISO_WAIT;
    let mut bytes = Vec::with_capacity(6);
    while Instant::now() < deadline {
        match cmds.try_recv() {
            Ok(SessionCmd::Disconnect) | Err(TryRecvError::Disconnected) => {
                return IsoWait::Cancelled
            }
            Ok(cmd) => deferred.push(cmd),
            Err(TryRecvError::Empty) => {}
        }
        match t.read_byte() {
            Ok(b) if bytes.is_empty() => {
                if b == ISO_SYNC {
                    bytes.push(b);
                }
                // Octets parasites avant le sync : ignorés.
            }
            Ok(b) => {
                bytes.push(b);
                if bytes.len() == 6 {
                    let iso: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
                    debug!("broadcast ISO reçu : {iso}");
                    return IsoWait::Received(iso);
                }
            }
            Err(_) => t.sleep(Duration::from_millis(15)),
        }
    }
    warn!("pas de broadcast ISO en {ISO_WAIT:?}");
    IsoWait::TimedOut
}

/// Boucle de polling passif + traitement des commandes.
/// Réf. `frmMain.cs:625-713` (`bgwParameters_DoWork`).
#[allow(clippy::too_many_arguments)]
fn passive_loop(
    t: &mut dyn Transport,
    def: &'static EcuDef,
    has_immo: bool,
    iso: Option<String>,
    codric: Option<String>,
    deferred: Vec<SessionCmd>,
    cmds: &Receiver<SessionCmd>,
    events: &Sender<SessionEvent>,
) {
    let emit = |e: SessionEvent| {
        let _ = events.send(e);
    };
    let start = Instant::now();
    let t_ms = |start: &Instant| start.elapsed().as_millis() as u64;

    let mut buffer: EcuBuffer = [0u8; 256];
    let mut valid = [false; 256];
    let mut selected_ids: Vec<String> = Vec::new();
    let mut query_errors = true;
    let mut comm_errors: u32 = 0;
    let mut cycle: u32 = 0;
    let mut recorder: Option<Recorder> = None;
    let mut deferred: std::collections::VecDeque<SessionCmd> = deferred.into();

    loop {
        // -- Commandes en attente (différées d'abord) --------------------
        loop {
            let cmd = match deferred.pop_front() {
                Some(c) => Ok(c),
                None => cmds.try_recv(),
            };
            match cmd {
                Ok(SessionCmd::Disconnect) | Err(TryRecvError::Disconnected) => {
                    if let Some(mut rec) = recorder.take() {
                        let _ = rec.flush();
                    }
                    return;
                }
                Ok(SessionCmd::SetSelectedParams(ids)) => selected_ids = ids,
                Ok(SessionCmd::SetQueryErrors(enabled)) => query_errors = enabled,
                Ok(SessionCmd::RunTest(id)) => {
                    if let Some(test) = def.tests.iter().find(|t| t.id == id) {
                        let outcome = if engine_state_mismatch(t, def, test) {
                            TestOutcome::WrongConditions
                        } else {
                            run_adm_test(t, test)
                        };
                        emit(SessionEvent::TestResult { id, outcome });
                    }
                }
                Ok(SessionCmd::ClearCodes) => {
                    let outcome = if engine_state_mismatch(t, def, &def.clear_codes) {
                        TestOutcome::WrongConditions
                    } else {
                        run_adm_test(t, &def.clear_codes)
                    };
                    emit(SessionEvent::TestResult {
                        id: def.clear_codes.id.to_string(),
                        outcome,
                    });
                }
                Ok(SessionCmd::RunAdjustment { id, value }) => {
                    if let Some(adj) = def.adjustments.iter().find(|a| a.id == id) {
                        let (ok, status) = run_adjustment(t, adj, value);
                        emit(SessionEvent::AdjustmentResult { id, ok, status });
                    }
                }
                Ok(SessionCmd::StartRecording(path)) => {
                    let header = LogEvent::Session {
                        app: format!("openiaw {}", env!("CARGO_PKG_VERSION")),
                        ecu: def.name.to_string(),
                        iso: iso.clone(),
                        codric: codric.clone(),
                        date: Some(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()),
                    };
                    match Recorder::create(&path, &header) {
                        Ok(rec) => {
                            recorder = Some(rec);
                            emit(SessionEvent::RecordingState {
                                active: true,
                                events: 1,
                            });
                        }
                        Err(e) => warn!("enregistrement impossible : {e}"),
                    }
                }
                Ok(SessionCmd::StopRecording) => {
                    if let Some(mut rec) = recorder.take() {
                        let _ = rec.flush();
                        emit(SessionEvent::RecordingState {
                            active: false,
                            events: rec.events,
                        });
                    }
                }
                Err(TryRecvError::Empty) => break,
            }
        }

        // -- Cycle de paramètres ---------------------------------------
        let selected: Vec<&crate::model::ParamDef> = def
            .params
            .iter()
            .filter(|p| selected_ids.iter().any(|id| id == p.id))
            .collect();
        if selected.is_empty() {
            t.sleep(Duration::from_millis(20));
        } else {
            // Union dédupliquée des adresses, dans l'ordre de déclaration.
            let mut requests: Vec<u8> = Vec::new();
            for p in &selected {
                for &r in p.requests {
                    if !requests.contains(&r) {
                        requests.push(r);
                    }
                }
            }
            for &req in &requests {
                match protocol::query(t, req) {
                    Ok(resp) => {
                        buffer[req as usize] = resp;
                        valid[req as usize] = true;
                        comm_errors = 0;
                    }
                    Err(_) => {
                        valid[req as usize] = false;
                        comm_errors += 1;
                    }
                }
                if let Some(rec) = recorder.as_mut() {
                    let _ = rec.write(&LogEvent::Query {
                        t_ms: t_ms(&start),
                        req,
                        resp: buffer[req as usize],
                        ok: valid[req as usize],
                    });
                }
                t.sleep(PASV_DELAY);
            }
            if let Some(rec) = recorder.as_mut() {
                let _ = rec.write(&LogEvent::Cycle { t_ms: t_ms(&start) });
            }
            let values = selected
                .iter()
                .map(|p| ParamValue {
                    id: p.id,
                    value: p.formula.eval(&buffer, p.requests),
                    valid: p.requests.iter().all(|r| valid[*r as usize]),
                })
                .collect();
            emit(SessionEvent::LiveData {
                t_ms: t_ms(&start),
                values,
            });
        }

        // -- Cycle d'erreurs (1 sur ERROR_CYCLE_PERIOD) ------------------
        if query_errors && cycle.is_multiple_of(ERROR_CYCLE_PERIOD) {
            let mut requests: Vec<u8> = def.engine_err_requests.to_vec();
            if has_immo {
                requests.extend_from_slice(def.immo_err_requests);
            }
            for &req in &requests {
                match protocol::query(t, req) {
                    Ok(resp) => {
                        buffer[req as usize] = resp;
                        valid[req as usize] = true;
                        comm_errors = 0;
                    }
                    Err(_) => {
                        valid[req as usize] = false;
                        comm_errors += 1;
                    }
                }
                if let Some(rec) = recorder.as_mut() {
                    let _ = rec.write(&LogEvent::Query {
                        t_ms: t_ms(&start),
                        req,
                        resp: buffer[req as usize],
                        ok: valid[req as usize],
                    });
                }
                t.sleep(PASV_DELAY);
            }
            let decode_rows = |defs: &'static [crate::model::ErrorDef]| {
                defs.iter()
                    .map(|e| (e, def.error_decode.decode(&buffer, e)))
                    .filter(|(_, s)| s.is_present())
                    .map(|(e, s)| ErrorRow {
                        id: e.id,
                        is_active: s.is_active,
                        is_stored: s.is_stored,
                        reason: s.reason,
                    })
                    .collect::<Vec<_>>()
            };
            let engine = decode_rows(def.engine_errors);
            let immo = if has_immo {
                decode_rows(def.immo_errors)
            } else {
                Vec::new()
            };
            emit(SessionEvent::ErrorTable {
                t_ms: t_ms(&start),
                engine,
                immo,
            });
        }

        // -- Perte de communication ------------------------------------
        // Réf. frmMain.cs:703-706 : 2 échecs consécutifs = connexion perdue.
        if comm_errors >= COMM_LOST_THRESHOLD {
            warn!("communication perdue ({comm_errors} échecs consécutifs)");
            if let Some(mut rec) = recorder.take() {
                let _ = rec.flush();
            }
            emit(SessionEvent::Fault {
                code: FaultCode::CommLost,
                message: "l'ECU ne répond plus".into(),
            });
            return;
        }
        cycle = cycle.wrapping_add(1);
    }
}

/// Vrai si l'état moteur observé contredit les prérequis du test :
/// on n'actionne pas la pompe ou les injecteurs moteur tournant.
/// Réf. v1 `Form1.cs:1551-1566` (résultat "WrongCond").
fn engine_state_mismatch(t: &mut dyn Transport, def: &EcuDef, test: &TestDef) -> bool {
    let Some(param) = def.params.iter().find(|p| p.id == "StaEngRun") else {
        return false; // famille sans bit d'état moteur : pas de garde
    };
    let mut buffer: EcuBuffer = [0u8; 256];
    for &req in param.requests {
        match protocol::query(t, req) {
            Ok(resp) => buffer[req as usize] = resp,
            // État moteur illisible : ne pas bloquer, l'ADM tranchera.
            Err(_) => return false,
        }
    }
    let running = param.formula.eval(&buffer, param.requests) >= 0.5;
    if running != test.engine_running {
        warn!(
            "test {} refusé : moteur {} alors que requis {}",
            test.id,
            if running { "tournant" } else { "arrêté" },
            if test.engine_running {
                "tournant"
            } else {
                "arrêté"
            }
        );
        return true;
    }
    false
}

/// Exécute un test/effacement en mode actif. Réf. `frmMain.cs:781-837`.
fn run_adm_test(t: &mut dyn Transport, test: &TestDef) -> TestOutcome {
    let _ = t.set_read_timeout(Duration::from_millis(500));
    if protocol::enter_active_diag(t).is_err() {
        let _ = t.set_read_timeout(READ_TIMEOUT);
        return TestOutcome::InitFailed;
    }
    for &code in test.codes {
        t.sleep(Duration::from_millis(5));
        match protocol::query(t, code) {
            Ok(resp) if resp == code => {}
            _ => {
                let _ = protocol::exit_active_diag(t);
                let _ = t.set_read_timeout(READ_TIMEOUT);
                return TestOutcome::InitFailed;
            }
        }
    }
    // Attente du résultat poussé par l'ECU (0xFF = succès).
    let deadline = Instant::now() + Duration::from_secs(u64::from(test.timeout_s) + 1);
    let outcome = loop {
        match t.read_byte() {
            Ok(0xFF) => break TestOutcome::Passed,
            Ok(code) => break TestOutcome::Failed { code },
            Err(_) if Instant::now() < deadline => t.sleep(Duration::from_millis(15)),
            Err(_) => {
                // Timeout : abandon du test. Réf. frmMain.cs:830-834.
                let _ = protocol::query(t, protocol::ADM_EXIT);
                break TestOutcome::Timeout;
            }
        }
    };
    let _ = protocol::exit_active_diag(t);
    let _ = t.set_read_timeout(READ_TIMEOUT);
    info!("test {} : {outcome:?}", test.id);
    outcome
}

/// Exécute un réglage en mode actif. Réf. `frmMain.cs:1337-1424`.
fn run_adjustment(
    t: &mut dyn Transport,
    adj: &crate::model::AdjustDef,
    value: Option<u8>,
) -> (bool, Option<u8>) {
    let _ = t.set_read_timeout(READ_TIMEOUT);
    // Lecture de la valeur courante avant réglage (frmMain.cs:1360-1371).
    let status = if adj.status_byte != 0 {
        match protocol::query(t, adj.status_byte) {
            Ok(v) => Some(v & adj.status_mask),
            Err(_) => return (false, None),
        }
    } else {
        None
    };
    if protocol::enter_active_diag(t).is_err() {
        return (false, status);
    }
    for &code in adj.pre_codes {
        t.sleep(Duration::from_millis(5));
        match protocol::query(t, code) {
            Ok(resp) if resp == code => {}
            _ => {
                let _ = protocol::exit_active_diag(t);
                let _ = protocol::exit_active_diag(t);
                return (false, status);
            }
        }
    }
    // Valeur de consigne pour les réglages "onebyte" (frmOneByte.cs:24-29).
    if adj.kind == AdjustKind::OneByte {
        if let Some(v) = value {
            t.sleep(Duration::from_millis(5));
            if protocol::query(t, v).is_err() {
                let _ = protocol::exit_active_diag(t);
                return (false, status);
            }
        }
    }
    for &code in adj.post_codes {
        t.sleep(Duration::from_millis(5));
        match protocol::query(t, code) {
            Ok(resp) if resp == code => {}
            _ => {
                let _ = protocol::exit_active_diag(t);
                let _ = protocol::exit_active_diag(t);
                return (false, status);
            }
        }
    }
    let _ = protocol::exit_active_diag(t);
    info!("réglage {} appliqué", adj.id);
    (true, status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{SimFault, SimTransport};
    use std::sync::mpsc::RecvTimeoutError;
    use std::sync::{Arc, Mutex};

    /// Enveloppe partagée : permet d'injecter des fautes dans le sim
    /// pendant que la session (autre thread) le possède.
    #[derive(Clone)]
    struct SharedSim(Arc<Mutex<SimTransport>>);

    impl SharedSim {
        fn new() -> Self {
            Self(Arc::new(Mutex::new(SimTransport::new())))
        }
        fn set_fault(&self, fault: Option<SimFault>) {
            self.0.lock().unwrap().set_fault(fault);
        }
        fn set_memory(&self, addr: u8, value: u8) {
            self.0.lock().unwrap().set_memory(addr, value);
        }
        fn set_engine(&self, on: bool) {
            self.0.lock().unwrap().set_engine(on);
        }
    }

    impl Transport for SharedSim {
        fn set_baud(&mut self, baud: u32) -> Result<(), crate::transport::TransportError> {
            self.0.lock().unwrap().set_baud(baud)
        }
        fn write(&mut self, bytes: &[u8]) -> Result<(), crate::transport::TransportError> {
            self.0.lock().unwrap().write(bytes)
        }
        fn read_byte(&mut self) -> Result<u8, crate::transport::TransportError> {
            self.0.lock().unwrap().read_byte()
        }
        fn set_read_timeout(
            &mut self,
            timeout: Duration,
        ) -> Result<(), crate::transport::TransportError> {
            self.0.lock().unwrap().set_read_timeout(timeout)
        }
        fn discard_input(&mut self) -> Result<(), crate::transport::TransportError> {
            self.0.lock().unwrap().discard_input()
        }
        fn has_echo(&self) -> bool {
            true
        }
        fn sleep(&mut self, _d: Duration) {}
    }

    const TIMEOUT: Duration = Duration::from_secs(10);

    fn wait_for<F: Fn(&SessionEvent) -> bool>(
        rx: &Receiver<SessionEvent>,
        pred: F,
    ) -> SessionEvent {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .unwrap_or(Duration::ZERO);
            match rx.recv_timeout(remaining) {
                Ok(e) if pred(&e) => return e,
                Ok(_) => continue,
                Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {
                    panic!("événement attendu jamais reçu")
                }
            }
        }
    }

    #[test]
    fn connects_to_sim_and_streams_live_data() {
        let sim = SharedSim::new();
        let (tx, rx) = channel();
        let session = spawn(Box::new(sim), tx);
        // Connexion : Panda identifiée par le broadcast ISO.
        let connected = wait_for(&rx, |e| matches!(e, SessionEvent::Connected { .. }));
        if let SessionEvent::Connected {
            ecu,
            iso,
            car_model,
            has_immo,
            ..
        } = connected
        {
            assert_eq!(ecu, "IAW-6F/16F");
            assert_eq!(iso.as_deref(), Some("55D0850B9449"));
            assert_eq!(car_model, Some("Panda 1108 SPI CA ECE F2"));
            assert!(has_immo);
        }
        // Live data sur les paramètres choisis.
        session.send(SessionCmd::SetSelectedParams(vec![
            "PERIODE".into(),
            "V_BATT".into(),
        ]));
        let live = wait_for(&rx, |e| matches!(e, SessionEvent::LiveData { .. }));
        if let SessionEvent::LiveData { values, .. } = live {
            assert_eq!(values.len(), 2);
            let rpm = values.iter().find(|v| v.id == "PERIODE").unwrap();
            assert!(rpm.valid && (800.0..=1000.0).contains(&rpm.value));
            let batt = values.iter().find(|v| v.id == "V_BATT").unwrap();
            assert!(batt.valid && (batt.value - 14.0).abs() < 1e-9);
        }
        session.shutdown();
    }

    #[test]
    fn comm_lost_after_consecutive_failures() {
        let sim = SharedSim::new();
        let handle = sim.clone();
        let (tx, rx) = channel();
        let session = spawn(Box::new(sim), tx);
        wait_for(&rx, |e| matches!(e, SessionEvent::Connected { .. }));
        session.send(SessionCmd::SetSelectedParams(vec!["V_BATT".into()]));
        wait_for(&rx, |e| matches!(e, SessionEvent::LiveData { .. }));
        handle.set_fault(Some(SimFault::Silent));
        let fault = wait_for(&rx, |e| matches!(e, SessionEvent::Fault { .. }));
        if let SessionEvent::Fault { code, .. } = fault {
            assert_eq!(code, FaultCode::CommLost);
        }
        wait_for(&rx, |e| matches!(e, SessionEvent::Disconnected));
        session.shutdown();
    }

    #[test]
    fn actuator_test_passes_with_engine_off() {
        let sim = SharedSim::new();
        sim.set_engine(false); // banc de diagnostic : contact mis, moteur arrêté
        let (tx, rx) = channel();
        let session = spawn(Box::new(sim), tx);
        wait_for(&rx, |e| matches!(e, SessionEvent::Connected { .. }));
        session.send(SessionCmd::RunTest("FuelPump".into()));
        let result = wait_for(&rx, |e| matches!(e, SessionEvent::TestResult { .. }));
        if let SessionEvent::TestResult { id, outcome } = result {
            assert_eq!(id, "FuelPump");
            assert_eq!(outcome, TestOutcome::Passed);
        }
        session.shutdown();
    }

    #[test]
    fn actuator_test_refused_while_engine_runs() {
        // Garde-fou (réf. v1 Form1.cs:1551-1566) : pas de test actionneur
        // moteur tournant quand le test exige moteur arrêté.
        let sim = SharedSim::new(); // moteur tournant par défaut
        let (tx, rx) = channel();
        let session = spawn(Box::new(sim), tx);
        wait_for(&rx, |e| matches!(e, SessionEvent::Connected { .. }));
        session.send(SessionCmd::RunTest("FuelPump".into()));
        let result = wait_for(&rx, |e| matches!(e, SessionEvent::TestResult { .. }));
        if let SessionEvent::TestResult { outcome, .. } = result {
            assert_eq!(outcome, TestOutcome::WrongConditions);
        }
        session.shutdown();
    }

    #[test]
    fn clear_codes_guarded_then_passes() {
        let sim = SharedSim::new();
        sim.set_engine(false);
        let (tx, rx) = channel();
        let session = spawn(Box::new(sim), tx);
        wait_for(&rx, |e| matches!(e, SessionEvent::Connected { .. }));
        session.send(SessionCmd::ClearCodes);
        let result = wait_for(&rx, |e| matches!(e, SessionEvent::TestResult { .. }));
        if let SessionEvent::TestResult { id, outcome } = result {
            assert_eq!(id, "ClearCodes");
            assert_eq!(outcome, TestOutcome::Passed);
        }
        session.shutdown();
    }

    #[test]
    fn injected_error_shows_in_error_table() {
        let sim = SharedSim::new();
        // Défaut TPS actif, court-circuit masse (iaw16f.cs:121).
        sim.set_memory(0x10, 0b0000_0001);
        sim.set_memory(0x2B, 0b0000_0001);
        let (tx, rx) = channel();
        let session = spawn(Box::new(sim), tx);
        wait_for(&rx, |e| matches!(e, SessionEvent::Connected { .. }));
        let table = wait_for(
            &rx,
            |e| matches!(e, SessionEvent::ErrorTable { engine, .. } if !engine.is_empty()),
        );
        if let SessionEvent::ErrorTable { engine, .. } = table {
            let tps = engine.iter().find(|r| r.id == "ErrTPS").unwrap();
            assert!(tps.is_active && !tps.is_stored);
            assert_eq!(tps.reason, "ShortToGND");
        }
        session.shutdown();
    }

    #[test]
    fn adjustment_reads_status_and_applies() {
        let sim = SharedSim::new();
        sim.set_memory(0x0F, 130); // trim courant : +2
        let (tx, rx) = channel();
        let session = spawn(Box::new(sim), tx);
        wait_for(&rx, |e| matches!(e, SessionEvent::Connected { .. }));
        session.send(SessionCmd::RunAdjustment {
            id: "TrimSet".into(),
            value: Some(128),
        });
        let result = wait_for(&rx, |e| matches!(e, SessionEvent::AdjustmentResult { .. }));
        if let SessionEvent::AdjustmentResult { id, ok, status } = result {
            assert_eq!(id, "TrimSet");
            assert!(ok);
            assert_eq!(status, Some(130));
        }
        session.shutdown();
    }

    #[test]
    fn recording_requested_before_connection_is_honored() {
        // Régression : le probe envoie StartRecording pendant waiting_iso ;
        // wait_iso consommait la commande sans la traiter → aucun fichier
        // créé malgré une connexion réussie (constaté sur la Panda, 06/09).
        let dir = std::env::temp_dir().join("openiaw-test-session");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("capture-early.jsonl");
        std::fs::remove_file(&path).ok();
        let sim = SharedSim::new();
        let (tx, rx) = channel();
        let session = spawn(Box::new(sim), tx);
        // Envoyées avant tout événement, donc pendant l'attente de l'ISO.
        session.send(SessionCmd::StartRecording(path.clone()));
        session.send(SessionCmd::SetSelectedParams(vec!["V_BATT".into()]));
        wait_for(&rx, |e| {
            matches!(e, SessionEvent::RecordingState { active: true, .. })
        });
        wait_for(&rx, |e| matches!(e, SessionEvent::LiveData { .. }));
        session.send(SessionCmd::StopRecording);
        wait_for(&rx, |e| {
            matches!(e, SessionEvent::RecordingState { active: false, .. })
        });
        session.shutdown();
        let events = crate::recording::read_log(&path).unwrap();
        assert!(
            matches!(&events[0], LogEvent::Session { ecu, .. } if ecu == "IAW-6F/16F"),
            "l'entête doit porter l'ECU identifié"
        );
        assert!(events.iter().any(|e| matches!(e, LogEvent::Query { .. })));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn recording_produces_replayable_log() {
        let dir = std::env::temp_dir().join("openiaw-test-session");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("capture.jsonl");
        let sim = SharedSim::new();
        let (tx, rx) = channel();
        let session = spawn(Box::new(sim), tx);
        wait_for(&rx, |e| matches!(e, SessionEvent::Connected { .. }));
        session.send(SessionCmd::StartRecording(path.clone()));
        session.send(SessionCmd::SetSelectedParams(vec!["V_BATT".into()]));
        // Quelques cycles enregistrés.
        for _ in 0..3 {
            wait_for(&rx, |e| matches!(e, SessionEvent::LiveData { .. }));
        }
        session.send(SessionCmd::StopRecording);
        wait_for(&rx, |e| {
            matches!(e, SessionEvent::RecordingState { active: false, .. })
        });
        session.shutdown();
        // Le log se relit et s'exporte en CSV.
        let events = crate::recording::read_log(&path).unwrap();
        assert!(matches!(events[0], LogEvent::Session { .. }));
        assert!(events
            .iter()
            .any(|e| matches!(e, LogEvent::Query { req: 0x0A, .. })));
        let mut csv = Vec::new();
        crate::recording::export_csv(
            &events,
            &crate::defs::IAW16F,
            &["V_BATT"],
            &std::collections::HashMap::new(),
            &mut csv,
        )
        .unwrap();
        let csv = String::from_utf8(csv).unwrap();
        let data: Vec<&str> = csv
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("horodatage"))
            .collect();
        assert!(!data.is_empty(), "au moins une ligne de données");
        assert!(data[0].ends_with(";14.00"), "ligne : {}", data[0]);
        std::fs::remove_file(&path).ok();
    }
}
