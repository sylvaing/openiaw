//! Enregistrement brut des sessions et export CSV décodé.
//!
//! Le log est au niveau requête (JSONL, un événement par ligne) : le
//! replay re-décode tout, si bien qu'une correction de formule profite
//! rétroactivement aux captures, et chaque session réelle devient une
//! fixture de non-régression. L'export CSV décodé assure la parité avec
//! le log CSV d'IES_2.

use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::decode::EcuBuffer;
use crate::model::EcuDef;

/// Un événement du log brut.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LogEvent {
    /// Entête : première ligne du fichier.
    Session {
        app: String,
        ecu: String,
        iso: Option<String>,
        codric: Option<String>,
    },
    /// Une requête passive et sa réponse (ok=false : timeout).
    Query {
        t_ms: u64,
        req: u8,
        resp: u8,
        ok: bool,
    },
    /// Fin d'un cycle de polling des paramètres (borne pour l'export CSV).
    Cycle { t_ms: u64 },
    /// Changement d'état de session (lisibilité du log).
    State { t_ms: u64, state: String },
}

/// Écrit le log brut d'une session, ligne par ligne.
pub struct Recorder {
    writer: BufWriter<File>,
    /// Nombre d'événements écrits (exposé à l'UI).
    pub events: u64,
}

impl Recorder {
    /// Crée le fichier et écrit l'entête de session.
    pub fn create(path: &Path, header: &LogEvent) -> std::io::Result<Self> {
        let mut recorder = Self {
            writer: BufWriter::new(File::create(path)?),
            events: 0,
        };
        recorder.write(header)?;
        Ok(recorder)
    }

    /// Ajoute un événement (une ligne JSON).
    pub fn write(&mut self, event: &LogEvent) -> std::io::Result<()> {
        serde_json::to_writer(&mut self.writer, event)?;
        self.writer.write_all(b"\n")?;
        self.events += 1;
        Ok(())
    }

    /// Force l'écriture sur disque (appelé en fin de session).
    pub fn flush(&mut self) -> std::io::Result<()> {
        self.writer.flush()
    }
}

/// Lit un log brut complet.
pub fn read_log(path: &Path) -> std::io::Result<Vec<LogEvent>> {
    let reader = BufReader::new(File::open(path)?);
    let mut events = Vec::new();
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let event: LogEvent = serde_json::from_str(&line)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        events.push(event);
    }
    Ok(events)
}

/// Exporte en CSV les paramètres choisis, une ligne par cycle de polling.
///
/// Rejoue les événements `Query` dans une image mémoire et décode les
/// paramètres à chaque borne `Cycle` — même logique que le live.
pub fn export_csv(
    events: &[LogEvent],
    def: &EcuDef,
    param_ids: &[&str],
    out: &mut dyn Write,
) -> std::io::Result<()> {
    let params: Vec<_> = def
        .params
        .iter()
        .filter(|p| param_ids.contains(&p.id))
        .collect();
    write!(out, "t_ms")?;
    for p in &params {
        write!(out, ";{}", p.id)?;
    }
    writeln!(out)?;
    let mut buffer: EcuBuffer = [0u8; 256];
    let mut valid = [false; 256];
    for event in events {
        match event {
            LogEvent::Query { req, resp, ok, .. } => {
                if *ok {
                    buffer[*req as usize] = *resp;
                }
                valid[*req as usize] = *ok;
            }
            LogEvent::Cycle { t_ms } => {
                write!(out, "{t_ms}")?;
                for p in &params {
                    let all_valid = p.requests.iter().all(|r| valid[*r as usize]);
                    if all_valid {
                        let value = p.formula.eval(&buffer, p.requests);
                        write!(out, ";{value:.prec$}", prec = p.decimals as usize)?;
                    } else {
                        write!(out, ";")?;
                    }
                }
                writeln!(out)?;
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::IAW16F;

    fn header() -> LogEvent {
        LogEvent::Session {
            app: "openiaw-test".into(),
            ecu: "IAW-6F/16F".into(),
            iso: Some("55D0850B9449".into()),
            codric: Some("6160206301".into()),
        }
    }

    #[test]
    fn roundtrip_write_then_read() {
        let dir = std::env::temp_dir().join("openiaw-test-recording");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("roundtrip.jsonl");
        let mut rec = Recorder::create(&path, &header()).unwrap();
        rec.write(&LogEvent::Query {
            t_ms: 10,
            req: 0x0A,
            resp: 224,
            ok: true,
        })
        .unwrap();
        rec.write(&LogEvent::Cycle { t_ms: 12 }).unwrap();
        rec.flush().unwrap();
        let events = read_log(&path).unwrap();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0], header());
        assert!(matches!(events[2], LogEvent::Cycle { t_ms: 12 }));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn csv_export_decodes_per_cycle() {
        // Deux cycles : batterie 14.0 V puis 12.5 V (raw 224 puis 200).
        let events = vec![
            header(),
            LogEvent::Query {
                t_ms: 5,
                req: 0x0A,
                resp: 224,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 6 },
            LogEvent::Query {
                t_ms: 15,
                req: 0x0A,
                resp: 200,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 16 },
        ];
        let mut out = Vec::new();
        export_csv(&events, &IAW16F, &["V_BATT"], &mut out).unwrap();
        let csv = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(lines[0], "t_ms;V_BATT");
        assert_eq!(lines[1], "6;14.00");
        assert_eq!(lines[2], "16;12.50");
    }

    #[test]
    fn csv_export_leaves_invalid_values_empty() {
        let events = vec![
            header(),
            LogEvent::Query {
                t_ms: 5,
                req: 0x0A,
                resp: 0,
                ok: false, // timeout
            },
            LogEvent::Cycle { t_ms: 6 },
        ];
        let mut out = Vec::new();
        export_csv(&events, &IAW16F, &["V_BATT"], &mut out).unwrap();
        let csv = String::from_utf8(out).unwrap();
        assert_eq!(csv.lines().nth(1).unwrap(), "6;");
    }
}
