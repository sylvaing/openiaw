//! Faux ECU IAW-6F/16F en mémoire.
//!
//! Sert à la fois de mode Simulation dans l'app (développer sans voiture)
//! et de banc de test d'intégration : il rejoue le comportement observable
//! d'un 16F — broadcast ISO à l'allumage, écho KKL, réponses mémoire,
//! handshake ADM — avec des valeurs animées de façon déterministe et des
//! fautes injectables.

use std::collections::VecDeque;
use std::time::Duration;

use crate::decode::EcuBuffer;
use crate::protocol::{ADM_ENTER, ADM_EXIT};
use crate::transport::{Transport, TransportError};

/// Faute injectable pour tester la robustesse de la session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimFault {
    /// L'ECU ne répond plus (requêtes sans réponse, écho conservé).
    Silent,
    /// L'écho KKL disparaît (câble défectueux).
    DropEcho,
    /// La prochaine réponse est corrompue (octet aléatoire fixe 0x5A).
    CorruptNext,
}

/// État du mode actif simulé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AdmState {
    Passive,
    /// En ADM, en attente d'une commande de test.
    Active,
    /// Test lancé : le résultat (0xFF = succès) sera servi au prochain read.
    TestRunning {
        result: u8,
    },
}

/// Transport simulant un IAW-16F de Panda 1108 SPI au ralenti.
pub struct SimTransport {
    baud: u32,
    rx: VecDeque<u8>,
    memory: EcuBuffer,
    adm: AdmState,
    /// Compteur d'animation, incrémenté à chaque requête.
    tick: u64,
    fault: Option<SimFault>,
    /// Vrai tant que le broadcast ISO n'a pas été consommé.
    iso_pending: bool,
    /// Temps réel : respecte les délais protocole et simule la durée de
    /// transmission de chaque octet (10 bits au débit courant). Faux par
    /// défaut pour garder les tests instantanés.
    realtime: bool,
    /// Moteur tournant (ralenti animé) ou arrêté (contact mis, scénario
    /// banc de diagnostic — requis pour les tests actionneurs).
    engine_on: bool,
}

/// ISO de la Panda 1108 SPI CA ECE F2 (réf. `iaw16f.cs:19`).
pub const SIM_ISO_BYTES: [u8; 6] = [0x55, 0xD0, 0x85, 0x0B, 0x94, 0x49];

/// CODRIC plausible d'un 16F (préfixe 61602, réf. `iaw16f.cs:59-64`).
pub const SIM_CODRIC: &str = "6160206301";

impl SimTransport {
    /// Crée un 16F "contact mis" : le broadcast ISO part à la première
    /// lecture à 1200 bauds (réf. comportement décrit dans `frmMain.cs:549-603`).
    pub fn new() -> Self {
        let mut memory = [0u8; 256];
        // Valeurs de ralenti plausibles (décodage via defs/iaw16f.rs) :
        // ~900 tr/min → 15e6/900 ≈ 16667 = 0x411B
        memory[0x01] = 0x41;
        memory[0x02] = 0x1B;
        // T_INJ ~3.2 ms → 1600 = 0x0640
        memory[0x03] = 0x06;
        memory[0x04] = 0x40;
        memory[0x05] = 20; // avance 10°
        memory[0x06] = 100; // MAP 400 hPa
        memory[0x07] = 65; // air 25 °C
        memory[0x08] = 130; // eau 90 °C
        memory[0x09] = 10; // papillon ~1.3°
        memory[0x0A] = 224; // batterie 14.0 V
        memory[0x0B] = 128; // K_O2 ~1.00
        memory[0x0C] = 47; // stepper 47 pas
        memory[0x0F] = 128; // trim 0
                            // Statuts : moteur tournant, capteurs OK, boucle fermée (0x13)
        memory[0x13] = 0b0001_0110;
        // Stepper autocal OK, power-latch OK (bit 6 à 0) (0x2A)
        memory[0x2A] = 0b0000_0100;
        memory[0x26] = 113; // consigne ralenti 904 tr/min
        memory[0x27] = 128; // offset 0
        memory[0x28] = 128; // DELREG 0
        memory[0x29] = 128; // ALFAFTR 0
                            // CODRIC ASCII aux adresses 0x17-0x20 (réf. ecu.cs:135)
        for (i, b) in SIM_CODRIC.bytes().enumerate() {
            memory[0x17 + i] = b;
        }
        // ISO lisible par requêtes 0x2A-0x2F : NON — sur 16F ces adresses
        // servent les bitmaps de cause étendue ; l'ISO ne s'obtient que par
        // le broadcast à l'allumage (d'où la sentinelle, réf. ecu.cs:120-124).
        Self {
            baud: 0,
            rx: VecDeque::new(),
            memory,
            adm: AdmState::Passive,
            tick: 0,
            fault: None,
            iso_pending: true,
            realtime: false,
            engine_on: true,
        }
    }

    /// Variante temps réel pour l'app (mode Simulation) : les délais
    /// protocole sont respectés et chaque octet lu coûte son temps de
    /// transmission — le rythme de polling est celui d'un vrai câble.
    ///
    /// Scénario "banc de diagnostic" : contact mis, **moteur arrêté**
    /// (les tests actionneurs 16F exigent moteur à l'arrêt,
    /// réf. v1 `Form1.cs:1551-1566`). `set_engine(true)` pour le ralenti.
    pub fn new_realtime() -> Self {
        let mut sim = Self {
            realtime: true,
            ..Self::new()
        };
        sim.set_engine(false);
        // Défauts de démonstration (esprit du mode démo IES_2,
        // réf. frmMain.cs:980-989) : TPS actif court-circuit masse,
        // MAP actif+mémorisé, immobilizer sans synchro. L'effacement
        // des codes (0x84) les fait réellement disparaître.
        sim.memory[0x10] = 0b0000_0011; // TPS + MAP actifs
        sim.memory[0x14] = 0b0000_0010; // MAP mémorisé
        sim.memory[0x2B] = 0b0000_0001; // cause TPS : bit haut
        sim.memory[0x2E] = 0b0000_0010; // cause MAP mémorisé : bit haut
        sim.memory[0x71] = 0b0000_0001; // CODE : pas de synchro (actif)
        sim
    }

    /// Démarre/arrête le moteur simulé (bit "moteur tournant" + valeurs).
    pub fn set_engine(&mut self, on: bool) {
        self.engine_on = on;
        if on {
            self.memory[0x01] = 0x41; // ~900 tr/min
            self.memory[0x02] = 0x1B;
            self.memory[0x03] = 0x06; // T_INJ ~3.2 ms
            self.memory[0x04] = 0x40;
            self.memory[0x0A] = 224; // 14.0 V (alternateur)
            self.memory[0x13] = 0b0001_0110; // tournant, capteurs OK, boucle fermée
        } else {
            self.memory[0x01] = 0; // moteur arrêté : régime nul
            self.memory[0x02] = 0;
            self.memory[0x03] = 0; // pas d'injection
            self.memory[0x04] = 0;
            self.memory[0x0A] = 198; // 12.4 V (batterie seule)
            self.memory[0x13] = 0b0000_0100; // capteurs OK seulement
        }
    }

    /// Durée de transmission d'un octet (10 bits) au débit courant.
    fn byte_time(&self) -> Duration {
        if self.baud == 0 {
            return Duration::ZERO;
        }
        Duration::from_secs_f64(10.0 / f64::from(self.baud))
    }

    /// Injecte une faute (ou l'annule avec `None`).
    pub fn set_fault(&mut self, fault: Option<SimFault>) {
        self.fault = fault;
    }

    /// Modifie la mémoire simulée (pour provoquer défauts et scénarios).
    pub fn set_memory(&mut self, addr: u8, value: u8) {
        self.memory[addr as usize] = value;
    }

    /// Animation déterministe : le régime oscille autour du ralenti et la
    /// température d'eau monte lentement vers 90 °C. Moteur arrêté :
    /// tout reste figé (contact mis, banc de diagnostic).
    fn animate(&mut self) {
        if !self.engine_on {
            return;
        }
        self.tick += 1;
        // Régime : 900 ± ~40 tr/min, période ~64 requêtes.
        let phase = (self.tick % 64) as i32;
        let swing = if phase < 32 { phase - 16 } else { 48 - phase }; // -16..16
        let rpm = (900 + swing * 5) as f64;
        let word = (15e6 / rpm) as u16;
        self.memory[0x01] = (word >> 8) as u8;
        self.memory[0x02] = (word & 0xFF) as u8;
        // Eau : de 20 °C (raw 60) vers 90 °C (raw 130), 1 °C / 8 requêtes.
        let water = self.memory[0x08];
        if water < 130 && self.tick.is_multiple_of(8) {
            self.memory[0x08] = water + 1;
        }
    }

    fn respond(&mut self, request: u8) {
        let response = match self.adm {
            AdmState::Passive => {
                if request == ADM_ENTER {
                    self.adm = AdmState::Active;
                    ADM_ENTER
                } else {
                    self.animate();
                    self.memory[request as usize]
                }
            }
            AdmState::Active => match request {
                ADM_EXIT => {
                    self.adm = AdmState::Passive;
                    ADM_EXIT
                }
                // Commandes de test/réglage 16F (réf. iaw16f.cs:100-119) :
                // l'ECU acquitte en renvoyant le code, le résultat suit.
                0x80..=0x92 => {
                    if request == 0x84 {
                        // Effacement des défauts (iaw16f.cs:119) : les
                        // bitmaps d'erreurs sont réellement vidés.
                        for addr in [
                            0x10, 0x11, 0x12, 0x14, 0x15, 0x16, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
                            0x71, 0x72,
                        ] {
                            self.memory[addr as usize] = 0;
                        }
                    }
                    self.adm = AdmState::TestRunning { result: 0xFF };
                    request
                }
                // Valeur brute d'un réglage onebyte : simple acquittement.
                other => other,
            },
            AdmState::TestRunning { result } => {
                if request == ADM_EXIT {
                    self.adm = AdmState::Passive;
                    ADM_EXIT
                } else {
                    // Toute lecture pendant le test sert le résultat.
                    self.adm = AdmState::Active;
                    result
                }
            }
        };
        if let Some(SimFault::CorruptNext) = self.fault {
            self.fault = None;
            self.rx.push_back(0x5A);
        } else {
            self.rx.push_back(response);
        }
    }

    /// Sert le résultat du test en attente sans nouvelle requête
    /// (l'ECU pousse le résultat spontanément, réf. `frmMain.cs:812-828`).
    fn push_pending_test_result(&mut self) {
        if let AdmState::TestRunning { result } = self.adm {
            self.adm = AdmState::Active;
            self.rx.push_back(result);
        }
    }
}

impl Default for SimTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for SimTransport {
    fn set_baud(&mut self, baud: u32) -> Result<(), TransportError> {
        self.baud = baud;
        Ok(())
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
        for &b in bytes {
            // Écho KKL, sauf faute DropEcho.
            if !matches!(self.fault, Some(SimFault::DropEcho)) {
                self.rx.push_back(b);
            }
            // À 1200 bauds l'ECU n'interprète pas (séquence de réveil).
            if self.baud == crate::COMM_BAUD && !matches!(self.fault, Some(SimFault::Silent)) {
                self.respond(b);
            }
        }
        Ok(())
    }

    fn read_byte(&mut self) -> Result<u8, TransportError> {
        // Broadcast ISO à 1200 bauds, une seule fois (contact mis).
        if self.iso_pending && self.baud == crate::INIT_BAUD {
            self.iso_pending = false;
            for &b in SIM_ISO_BYTES.iter() {
                self.rx.push_back(b);
            }
        }
        if self.rx.is_empty() {
            self.push_pending_test_result();
        }
        let byte = self.rx.pop_front().ok_or(TransportError::Timeout)?;
        // Temps réel : un octet lu a occupé la ligne pendant sa transmission.
        if self.realtime {
            std::thread::sleep(self.byte_time());
        }
        Ok(byte)
    }

    fn set_read_timeout(&mut self, _timeout: Duration) -> Result<(), TransportError> {
        Ok(())
    }

    fn discard_input(&mut self) -> Result<(), TransportError> {
        self.rx.clear();
        Ok(())
    }

    fn has_echo(&self) -> bool {
        true
    }

    /// Instantané par défaut (tests) ; réel en mode temps réel (app),
    /// pour que le polling ait le rythme d'un vrai câble.
    fn sleep(&mut self, duration: Duration) {
        if self.realtime {
            std::thread::sleep(duration);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::IAW16F;
    use crate::protocol;
    use crate::{COMM_BAUD, INIT_BAUD};

    #[test]
    fn broadcasts_iso_at_init_baud_once() {
        let mut sim = SimTransport::new();
        sim.set_baud(INIT_BAUD).unwrap();
        let mut received = Vec::new();
        while let Ok(b) = sim.read_byte() {
            received.push(b);
        }
        assert_eq!(received, SIM_ISO_BYTES);
        // Le broadcast ne se répète pas.
        assert!(sim.read_byte().is_err());
    }

    #[test]
    fn full_init_and_identity_read() {
        let mut sim = SimTransport::new();
        protocol::init_pasv_diag(&mut sim).unwrap();
        let codric = protocol::read_codric(&mut sim, IAW16F.codric_requests).unwrap();
        assert_eq!(codric, SIM_CODRIC);
        assert!(IAW16F.matches_codric(&codric));
        assert!(protocol::check_immo(&mut sim));
    }

    #[test]
    fn passive_queries_return_animated_idle_values() {
        let mut sim = SimTransport::new();
        sim.set_baud(COMM_BAUD).unwrap();
        // Batterie : 224 * 0.0625 = 14.0 V
        assert_eq!(protocol::query(&mut sim, 0x0A).unwrap(), 224);
        // Le régime reste dans une plage de ralenti plausible.
        for _ in 0..100 {
            let hi = protocol::query(&mut sim, 0x01).unwrap();
            let lo = protocol::query(&mut sim, 0x02).unwrap();
            let word = u16::from_be_bytes([hi, lo]);
            let rpm = 15e6 / f64::from(word);
            assert!(
                (800.0..=1000.0).contains(&rpm),
                "régime hors ralenti : {rpm}"
            );
        }
    }

    #[test]
    fn adm_test_cycle_passes() {
        // Cycle complet : entrée ADM, test pompe (0x80), résultat, sortie.
        let mut sim = SimTransport::new();
        sim.set_baud(COMM_BAUD).unwrap();
        protocol::enter_active_diag(&mut sim).unwrap();
        assert_eq!(protocol::query(&mut sim, 0x80).unwrap(), 0x80); // ack
        assert_eq!(sim.read_byte().unwrap(), 0xFF); // résultat : succès
        protocol::exit_active_diag(&mut sim).unwrap();
        // De retour en passif : les requêtes mémoire répondent.
        assert_eq!(protocol::query(&mut sim, 0x0A).unwrap(), 224);
    }

    #[test]
    fn silent_fault_times_out_queries() {
        let mut sim = SimTransport::new();
        sim.set_baud(COMM_BAUD).unwrap();
        sim.set_fault(Some(SimFault::Silent));
        // L'écho revient mais pas de réponse → timeout.
        assert!(protocol::query(&mut sim, 0x0A).is_err());
        sim.set_fault(None);
        assert!(protocol::query(&mut sim, 0x0A).is_ok());
    }

    #[test]
    fn default_sim_is_instant() {
        // Non-régression : les tests ne doivent jamais dormir réellement.
        let mut sim = SimTransport::new();
        sim.set_baud(COMM_BAUD).unwrap();
        let start = std::time::Instant::now();
        sim.sleep(Duration::from_secs(1));
        protocol::query(&mut sim, 0x0A).unwrap();
        assert!(
            start.elapsed() < Duration::from_millis(200),
            "le sim par défaut doit être instantané"
        );
    }

    #[test]
    fn realtime_sim_paces_like_a_real_cable() {
        // Non-régression du bug "graphe qui défile trop vite" : en mode
        // Simulation de l'app, les délais protocole et le temps de ligne
        // doivent être respectés (~10-20 cycles/s, pas des centaines).
        let mut sim = SimTransport::new_realtime();
        sim.set_baud(COMM_BAUD).unwrap();
        let start = std::time::Instant::now();
        sim.sleep(Duration::from_millis(20));
        assert!(
            start.elapsed() >= Duration::from_millis(20),
            "sleep doit être réel en mode temps réel"
        );
        // Une requête = écho + réponse : ≥ 2 octets × ~1.3 ms à 7680 bauds.
        let start = std::time::Instant::now();
        protocol::query(&mut sim, 0x0A).unwrap();
        assert!(
            start.elapsed() >= Duration::from_micros(2_500),
            "chaque octet lu doit coûter son temps de transmission"
        );
    }

    #[test]
    fn corrupt_fault_hits_one_response() {
        let mut sim = SimTransport::new();
        sim.set_baud(COMM_BAUD).unwrap();
        sim.set_fault(Some(SimFault::CorruptNext));
        assert_eq!(protocol::query(&mut sim, 0x0A).unwrap(), 0x5A); // corrompu
        assert_eq!(protocol::query(&mut sim, 0x0A).unwrap(), 224); // rétabli
    }

    #[test]
    fn injected_error_bits_are_decodable() {
        // Provoque un défaut TPS actif court-circuit masse (bits addr 0x10/0x2B)
        let mut sim = SimTransport::new();
        sim.set_memory(0x10, 0b0000_0001);
        sim.set_memory(0x2B, 0b0000_0001);
        sim.set_baud(COMM_BAUD).unwrap();
        let mut buffer = [0u8; 256];
        for &addr in IAW16F.engine_err_requests {
            buffer[addr as usize] = protocol::query(&mut sim, addr).unwrap();
        }
        let def = &IAW16F.engine_errors[0]; // ErrTPS
        let state = IAW16F.error_decode.decode(&buffer, def);
        assert!(state.is_active && !state.is_stored);
        assert_eq!(state.reason, "ShortToGND");
    }
}
