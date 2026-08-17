//! Transport série réel (câble KKL USB, FTDI recommandé).
//!
//! S'appuie sur la crate `serialport`, qui applique les débits non
//! standards (7680 bauds) via `IOSSIOSPEED` sur macOS et `BOTHER` sur
//! Linux — les puces FTDI génèrent 7680 exactement (3 MHz / 390,625).
//! Sur macOS, toujours ouvrir `/dev/cu.*` (jamais `tty.*`, qui bloque
//! sur la détection de porteuse).

use std::io::{ErrorKind, Read, Write};
use std::time::Duration;

use serde::Serialize;
use serialport::{ClearBuffer, DataBits, FlowControl, Parity, SerialPort, StopBits};
use tracing::info;

use crate::protocol::READ_TIMEOUT;
use crate::transport::{Transport, TransportError};

/// Identifiant USB des puces FTDI (FT232 et dérivés).
const FTDI_VID: u16 = 0x0403;

/// Un port série candidat, tel que présenté à l'utilisateur.
#[derive(Debug, Clone, Serialize)]
pub struct PortInfo {
    /// Chemin d'ouverture (`/dev/cu.usbserial-XXXX`, `COM3`…).
    pub name: String,
    /// VID/PID USB si le port est un adaptateur USB.
    pub usb: Option<(u16, u16)>,
    /// Vrai pour les puces FTDI — le matériel recommandé.
    pub is_ftdi: bool,
}

/// Énumère les ports série de la machine, FTDI signalés.
///
/// Sur macOS, seuls les périphériques `cu.*` sont retournés.
pub fn list_ports() -> Vec<PortInfo> {
    let Ok(ports) = serialport::available_ports() else {
        return Vec::new();
    };
    ports
        .into_iter()
        .filter(|p| !cfg!(target_os = "macos") || p.port_name.starts_with("/dev/cu."))
        .map(|p| {
            let usb = match &p.port_type {
                serialport::SerialPortType::UsbPort(info) => Some((info.vid, info.pid)),
                _ => None,
            };
            PortInfo {
                name: p.port_name,
                usb,
                is_ftdi: usb.is_some_and(|(vid, _)| vid == FTDI_VID),
            }
        })
        .collect()
}

/// Lien série réel vers l'ECU.
pub struct SerialTransport {
    port: Box<dyn SerialPort>,
}

impl SerialTransport {
    /// Ouvre le port en 8N1 sans contrôle de flux, timeout standard.
    pub fn open(path: &str) -> Result<Self, TransportError> {
        let port = serialport::new(path, crate::COMM_BAUD)
            .data_bits(DataBits::Eight)
            .parity(Parity::None)
            .stop_bits(StopBits::One)
            .flow_control(FlowControl::None)
            .timeout(READ_TIMEOUT)
            .open()
            .map_err(|e| TransportError::Config(format!("ouverture de {path} : {e}")))?;
        info!("port série ouvert : {path}");
        Ok(Self { port })
    }
}

impl Transport for SerialTransport {
    fn set_baud(&mut self, baud: u32) -> Result<(), TransportError> {
        self.port
            .set_baud_rate(baud)
            .map_err(|e| TransportError::Config(format!("baud {baud} refusé : {e}")))
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), TransportError> {
        self.port.write_all(bytes)?;
        self.port.flush()?;
        Ok(())
    }

    fn read_byte(&mut self) -> Result<u8, TransportError> {
        let mut buf = [0u8; 1];
        match self.port.read_exact(&mut buf) {
            Ok(()) => Ok(buf[0]),
            Err(e) if e.kind() == ErrorKind::TimedOut => Err(TransportError::Timeout),
            Err(e) => Err(TransportError::Io(e)),
        }
    }

    fn set_read_timeout(&mut self, timeout: Duration) -> Result<(), TransportError> {
        self.port
            .set_timeout(timeout)
            .map_err(|e| TransportError::Config(e.to_string()))
    }

    fn discard_input(&mut self) -> Result<(), TransportError> {
        self.port
            .clear(ClearBuffer::Input)
            .map_err(|e| TransportError::Io(std::io::Error::other(e)))
    }
}
