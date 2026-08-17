//! Abstraction du lien physique vers l'ECU.
//!
//! Trois implémentations prévues : série réelle (câble KKL/FTDI),
//! simulateur (faux ECU en mémoire) et replay (relecture d'un log JSONL).
//! Toute la session ne parle qu'à ce trait, jamais au port directement.

use std::time::Duration;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum TransportError {
    /// Aucun octet reçu dans le délai imparti (`set_read_timeout`).
    #[error("délai de lecture dépassé")]
    Timeout,
    /// Le lien physique a disparu (câble débranché, port fermé).
    #[error("port indisponible : {0}")]
    PortGone(String),
    /// Erreur d'entrée/sortie sous-jacente.
    #[error("erreur d'E/S : {0}")]
    Io(#[from] std::io::Error),
    /// Paramétrage refusé par le driver (débit non supporté, etc.).
    #[error("configuration refusée : {0}")]
    Config(String),
}

/// Lien octet-par-octet, half-duplex, piloté côté maître (nous).
///
/// Les câbles KKL relient TX et RX sur la ligne K : chaque octet émis
/// revient en écho sur la réception (`has_echo`), à jeter avant de lire
/// la vraie réponse de l'ECU.
pub trait Transport: Send {
    /// Change le débit du lien (1200 bauds pour l'init, 7680 pour le diag).
    fn set_baud(&mut self, baud: u32) -> Result<(), TransportError>;

    /// Émet des octets tels quels.
    fn write(&mut self, bytes: &[u8]) -> Result<(), TransportError>;

    /// Lit exactement un octet, en bloquant jusqu'au timeout courant.
    fn read_byte(&mut self) -> Result<u8, TransportError>;

    /// Fixe le délai maximal de `read_byte`.
    fn set_read_timeout(&mut self, timeout: Duration) -> Result<(), TransportError>;

    /// Vide le tampon de réception (octets parasites, échos accumulés).
    fn discard_input(&mut self) -> Result<(), TransportError>;

    /// Vrai si chaque octet émis revient en écho sur la réception.
    fn has_echo(&self) -> bool {
        true
    }

    /// Attente protocolaire. Le transport replay la court-circuite pour
    /// avancer un temps virtuel ; les autres dorment réellement.
    fn sleep(&mut self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Transport factice minimal pour valider le contrat du trait.
    struct FakeTransport {
        rx: VecDeque<u8>,
        tx: Vec<u8>,
        baud: u32,
        echo: bool,
    }

    impl Transport for FakeTransport {
        fn set_baud(&mut self, baud: u32) -> Result<(), TransportError> {
            self.baud = baud;
            Ok(())
        }
        fn write(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
            self.tx.extend_from_slice(bytes);
            if self.echo {
                self.rx.extend(bytes.iter().copied());
            }
            Ok(())
        }
        fn read_byte(&mut self) -> Result<u8, TransportError> {
            self.rx.pop_front().ok_or(TransportError::Timeout)
        }
        fn set_read_timeout(&mut self, _timeout: Duration) -> Result<(), TransportError> {
            Ok(())
        }
        fn discard_input(&mut self) -> Result<(), TransportError> {
            self.rx.clear();
            Ok(())
        }
        fn has_echo(&self) -> bool {
            self.echo
        }
        fn sleep(&mut self, _duration: Duration) {}
    }

    #[test]
    fn echo_is_visible_on_rx_after_write() {
        let mut t = FakeTransport {
            rx: VecDeque::new(),
            tx: vec![],
            baud: 0,
            echo: true,
        };
        t.write(&[0x0F]).unwrap();
        assert_eq!(t.read_byte().unwrap(), 0x0F);
        assert!(matches!(t.read_byte(), Err(TransportError::Timeout)));
    }

    #[test]
    fn discard_input_clears_pending_bytes() {
        let mut t = FakeTransport {
            rx: VecDeque::from(vec![1, 2, 3]),
            tx: vec![],
            baud: 0,
            echo: false,
        };
        t.discard_input().unwrap();
        assert!(matches!(t.read_byte(), Err(TransportError::Timeout)));
    }

    #[test]
    fn baud_constants_match_ies2() {
        assert_eq!(crate::INIT_BAUD, 1200);
        assert_eq!(crate::COMM_BAUD, 7680);
    }
}
