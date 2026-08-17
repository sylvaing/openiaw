//! Primitives du protocole diagnostic Magneti-Marelli IAW.
//!
//! Séquence d'éveil à 1200 bauds, requête/réponse octet à octet à
//! 7680 bauds (avec écho KKL à jeter), lecture ISO/CODRIC, entrée et
//! sortie du mode de diagnostic actif (ADM).
//! Port fidèle de `ecu.cs` et `frmMain.cs` d'IES_2 — références en
//! commentaire. Les délais sont des minimums protocole : dormir plus
//! longtemps ne casse rien, dormir moins si.

use std::time::Duration;

use tracing::{debug, trace};

use crate::transport::{Transport, TransportError};
use crate::{COMM_BAUD, INIT_BAUD};

/// Timeout de lecture standard du mode passif. Réf. `frmMain.cs:632`.
pub const READ_TIMEOUT: Duration = Duration::from_millis(300);

/// Délai entre deux requêtes passives (mode normal). Réf. `frmMain.cs:87`.
pub const PASV_DELAY: Duration = Duration::from_millis(4);

/// Délai entre deux requêtes passives (mode compatibilité).
/// Réf. `frmMain.cs:1272-1275`.
pub const PASV_DELAY_COMPAT: Duration = Duration::from_millis(20);

/// Octet de synchronisation ouvrant le code ISO diffusé par l'ECU.
pub const ISO_SYNC: u8 = 0x55;

/// Commande d'entrée en mode actif (ADM) et son écho attendu.
pub const ADM_ENTER: u8 = 0xAA;

/// Commande de sortie du mode actif / abandon de test.
pub const ADM_EXIT: u8 = 0xFF;

/// Réveille l'ECU et passe le lien en mode diagnostic.
///
/// Séquence à 1200 bauds : 0x0F, 110 ms, 0xAA, 110 ms, 0xCC, 150 ms,
/// purge du buffer, puis bascule à 7680 bauds.
/// Réf. `ecu.cs:58-72` (`InitPasvDiag`).
pub fn init_pasv_diag(t: &mut dyn Transport) -> Result<(), TransportError> {
    debug!("init diag : séquence de réveil à {INIT_BAUD} bauds");
    t.set_baud(INIT_BAUD)?;
    t.write(&[0x0F])?;
    t.sleep(Duration::from_millis(110));
    t.write(&[0xAA])?;
    t.sleep(Duration::from_millis(110));
    t.write(&[0xCC])?;
    t.sleep(Duration::from_millis(150));
    t.discard_input()?;
    t.set_baud(COMM_BAUD)?;
    debug!("init diag : lien à {COMM_BAUD} bauds");
    Ok(())
}

/// Interroge une adresse : purge, émet la requête, jette l'écho KKL,
/// lit la réponse. Réf. `ecu.cs:89-104` (`Query`).
pub fn query(t: &mut dyn Transport, request: u8) -> Result<u8, TransportError> {
    t.discard_input()?;
    t.write(&[request])?;
    if t.has_echo() {
        let echo = t.read_byte()?;
        if echo != request {
            trace!("écho inattendu : req=0x{request:02X} echo=0x{echo:02X}");
        }
    }
    let response = t.read_byte()?;
    trace!("query req=0x{request:02X} resp=0x{response:02X}");
    Ok(response)
}

/// Lit le code ISO en mode diagnostic (adresses `iso_requests`).
///
/// Retourne l'ISO en hexadécimal compact (`"55D0850B9449"`), ou la
/// sentinelle `"55D085??????"` si le premier octet n'est pas 0x55 —
/// signature d'un 16F qui ne répond pas à ces adresses.
/// Réf. `ecu.cs:109-131` (`ReadISO`).
pub fn read_iso(
    t: &mut dyn Transport,
    iso_requests: &[u8],
) -> Result<Option<String>, TransportError> {
    let mut bytes = Vec::with_capacity(iso_requests.len());
    for (i, &request) in iso_requests.iter().enumerate() {
        t.sleep(Duration::from_millis(5));
        let response = query(t, request)?;
        if i == 0 && response != ISO_SYNC {
            // Réf. ecu.cs:120-124 : erreur de sync → probablement IAW-16F.
            debug!("ISO : premier octet 0x{response:02X} ≠ 0x55, sentinelle 16F");
            return Ok(None);
        }
        bytes.push(response);
    }
    let iso: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
    debug!("ISO lu : {iso}");
    Ok(Some(iso))
}

/// Sentinelle ISO utilisée quand `read_iso` détecte un 16F muet.
/// Réf. `ecu.cs:122`.
pub const ISO_SENTINEL_16F: &str = "55D085??????";

/// Lit le CODRIC (code pièce de rechange, 10 caractères ASCII).
/// Réf. `ecu.cs:132-147` (`ReadCODRIC`).
pub fn read_codric(
    t: &mut dyn Transport,
    codric_requests: &[u8],
) -> Result<String, TransportError> {
    let mut codric = String::with_capacity(codric_requests.len());
    for &request in codric_requests {
        t.sleep(Duration::from_millis(5));
        codric.push(char::from(query(t, request)?));
    }
    debug!("CODRIC lu : {codric}");
    Ok(codric)
}

/// Vérifie la présence de l'immobilizer FIAT CODE : l'adresse 0x71
/// répond → immo présent. Réf. `ecu.cs:195-199` (`CheckCODE`) — noter
/// que le C# retourne le succès de la requête, donc true = immo présent
/// (les ECOL sans immo ne répondent pas à 0x71).
pub fn check_immo(t: &mut dyn Transport) -> bool {
    query(t, 0x71).is_ok()
}

/// Entre en mode de diagnostic actif : envoie 0xAA et attend son retour.
/// Réf. `frmMain.cs:755-764` (`InitActiveDiag`).
pub fn enter_active_diag(t: &mut dyn Transport) -> Result<(), TransportError> {
    let response = query(t, ADM_ENTER)?;
    if response != ADM_ENTER {
        return Err(TransportError::Config(format!(
            "entrée ADM refusée : réponse 0x{response:02X}"
        )));
    }
    debug!("mode actif (ADM) engagé");
    Ok(())
}

/// Sort du mode actif : envoie 0xFF et attend sa confirmation.
/// Réf. `frmMain.cs:766-779` (`ExitActiveDiag`).
pub fn exit_active_diag(t: &mut dyn Transport) -> Result<(), TransportError> {
    let response = query(t, ADM_EXIT)?;
    if response != ADM_EXIT {
        return Err(TransportError::Config(format!(
            "sortie ADM non confirmée : réponse 0x{response:02X}"
        )));
    }
    debug!("mode actif (ADM) quitté");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Mock enregistrant tout ce que le protocole fait du transport.
    #[derive(Default)]
    struct MockTransport {
        /// Réponses de l'ECU simulé, servies dans l'ordre (après écho).
        pub ecu_responses: VecDeque<u8>,
        /// File de réception effective (échos + réponses).
        rx: VecDeque<u8>,
        pub written: Vec<u8>,
        pub bauds: Vec<u32>,
        pub sleeps_ms: Vec<u64>,
        pub discards: usize,
        pub echo: bool,
    }

    impl Transport for MockTransport {
        fn set_baud(&mut self, baud: u32) -> Result<(), TransportError> {
            self.bauds.push(baud);
            Ok(())
        }
        fn write(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
            for &b in bytes {
                self.written.push(b);
                if self.echo {
                    self.rx.push_back(b); // écho KKL
                }
                if let Some(resp) = self.ecu_responses.pop_front() {
                    self.rx.push_back(resp);
                }
            }
            Ok(())
        }
        fn read_byte(&mut self) -> Result<u8, TransportError> {
            self.rx.pop_front().ok_or(TransportError::Timeout)
        }
        fn set_read_timeout(&mut self, _t: Duration) -> Result<(), TransportError> {
            Ok(())
        }
        fn discard_input(&mut self) -> Result<(), TransportError> {
            self.discards += 1;
            self.rx.clear();
            Ok(())
        }
        fn has_echo(&self) -> bool {
            self.echo
        }
        fn sleep(&mut self, d: Duration) {
            self.sleeps_ms.push(d.as_millis() as u64);
        }
    }

    fn mock_with(responses: &[u8]) -> MockTransport {
        MockTransport {
            ecu_responses: responses.iter().copied().collect(),
            echo: true,
            ..Default::default()
        }
    }

    #[test]
    fn init_sends_wakeup_bytes_in_order_with_delays() {
        // Réf. ecu.cs:58-72 : 0x0F / 110ms / 0xAA / 110ms / 0xCC / 150ms
        let mut t = MockTransport {
            echo: true,
            ..Default::default()
        };
        init_pasv_diag(&mut t).unwrap();
        assert_eq!(t.written, vec![0x0F, 0xAA, 0xCC]);
        assert_eq!(t.sleeps_ms, vec![110, 110, 150]);
        assert_eq!(t.bauds, vec![1200, 7680]);
        assert!(t.discards >= 1, "le buffer doit être purgé avant 7680");
    }

    #[test]
    fn query_discards_echo_then_reads_response() {
        // Réf. ecu.cs:89-104
        let mut t = mock_with(&[0x42]);
        let resp = query(&mut t, 0x07).unwrap();
        assert_eq!(resp, 0x42);
        assert_eq!(t.written, vec![0x07]);
        assert_eq!(t.discards, 1, "purge avant chaque requête");
    }

    #[test]
    fn query_without_echo_reads_response_directly() {
        let mut t = MockTransport {
            ecu_responses: VecDeque::from(vec![0x42]),
            echo: false,
            ..Default::default()
        };
        assert_eq!(query(&mut t, 0x07).unwrap(), 0x42);
    }

    #[test]
    fn query_times_out_when_ecu_is_silent() {
        let mut t = MockTransport {
            echo: true,
            ..Default::default()
        };
        assert!(matches!(query(&mut t, 0x01), Err(TransportError::Timeout)));
    }

    #[test]
    fn read_iso_builds_hex_string() {
        // Réf. ecu.cs:109-131 — ISO de la Panda 1108 (iaw16f.cs:19)
        let mut t = mock_with(&[0x55, 0xD0, 0x85, 0x0B, 0x94, 0x49]);
        let iso = read_iso(&mut t, &[0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F]).unwrap();
        assert_eq!(iso.as_deref(), Some("55D0850B9449"));
        // 5 ms avant chaque requête (ecu.cs:118)
        assert_eq!(t.sleeps_ms, vec![5; 6]);
    }

    #[test]
    fn read_iso_returns_sentinel_case_on_bad_sync() {
        // Réf. ecu.cs:120-124 : premier octet ≠ 0x55 → 16F présumé
        let mut t = mock_with(&[0x00, 0xD0, 0x85, 0x0B, 0x94, 0x49]);
        let iso = read_iso(&mut t, &[0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F]).unwrap();
        assert_eq!(iso, None);
    }

    #[test]
    fn read_codric_decodes_ascii() {
        // Réf. ecu.cs:132-147 — CODRIC "6160206301" (chiffres ASCII)
        let ascii: Vec<u8> = "6160206301".bytes().collect();
        let mut t = mock_with(&ascii);
        let codric = read_codric(
            &mut t,
            &[0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20],
        )
        .unwrap();
        assert_eq!(codric, "6160206301");
    }

    #[test]
    fn immo_detection_follows_query_success() {
        // Réf. ecu.cs:195-199 : 0x71 répond → immo présent
        let mut with_immo = mock_with(&[0x00]);
        assert!(check_immo(&mut with_immo));
        let mut without_immo = MockTransport {
            echo: true,
            ..Default::default()
        };
        assert!(!check_immo(&mut without_immo));
    }

    #[test]
    fn adm_enter_and_exit_require_confirmation() {
        // Réf. frmMain.cs:755-779
        let mut t = mock_with(&[0xAA]);
        enter_active_diag(&mut t).unwrap();
        let mut t = mock_with(&[0x00]);
        assert!(enter_active_diag(&mut t).is_err());
        let mut t = mock_with(&[0xFF]);
        exit_active_diag(&mut t).unwrap();
        let mut t = mock_with(&[0x00]);
        assert!(exit_active_diag(&mut t).is_err());
    }
}
