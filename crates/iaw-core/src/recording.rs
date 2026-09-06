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
        /// Date locale de début d'enregistrement (`AAAA-MM-JJ HH:MM:SS`).
        /// Optionnelle pour rester compatible avec les captures antérieures.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        date: Option<String>,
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
    let lines: Vec<String> = reader.lines().collect::<Result<_, _>>()?;
    let mut events = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<LogEvent>(line) {
            Ok(event) => events.push(event),
            // Un enregistrement interrompu (Ctrl-C, coupure) laisse sa
            // dernière ligne tronquée : on la tolère. Une ligne corrompue
            // en milieu de fichier reste une erreur.
            Err(_) if i + 1 == lines.len() => break,
            Err(e) => {
                return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, e));
            }
        }
    }
    Ok(events)
}

/// Exporte en CSV enrichi les paramètres choisis, une ligne par cycle.
///
/// Format pensé pour l'analyse externe (tableur, autre logiciel, IA) :
/// entête commenté (`#`) avec l'identité complète de la capture, colonnes
/// `horodatage;secondes;evenement` puis un libellé par paramètre
/// (`labels`, repli sur l'id), colonne événement alimentée par les
/// transitions de défauts (dérivées du brut), et pied de fichier avec les
/// formules de décodage. Le décodage est refait à l'export : régénérer un
/// CSV après correction de formule met à jour les valeurs.
pub fn export_csv(
    events: &[LogEvent],
    def: &EcuDef,
    param_ids: &[&str],
    labels: &std::collections::HashMap<String, String>,
    out: &mut dyn Write,
) -> std::io::Result<()> {
    let params: Vec<_> = def
        .params
        .iter()
        .filter(|p| param_ids.contains(&p.id))
        .collect();
    let label = |id: &str| labels.get(id).cloned().unwrap_or_else(|| id.to_string());

    // -- Entête commenté ------------------------------------------------
    let header = events.iter().find_map(|e| match e {
        LogEvent::Session {
            app,
            ecu,
            iso,
            codric,
            date,
        } => Some((app, ecu, iso, codric, date)),
        _ => None,
    });
    let cycles: Vec<u64> = events
        .iter()
        .filter_map(|e| match e {
            LogEvent::Cycle { t_ms } => Some(*t_ms),
            _ => None,
        })
        .collect();
    let t0 = cycles.first().copied().unwrap_or(0);
    let duration_s = cycles.last().map(|t| (t - t0) / 1000).unwrap_or(0);
    let start_date = header
        .and_then(|(_, _, _, _, date)| date.clone())
        .and_then(|d| chrono::NaiveDateTime::parse_from_str(&d, "%Y-%m-%d %H:%M:%S").ok());

    if let Some((app, ecu, iso, codric, date)) = header {
        writeln!(out, "# {app} — export de capture")?;
        if let Some(date) = date {
            writeln!(
                out,
                "# Capture  : {date} (durée {duration_s} s, {} cycles)",
                cycles.len()
            )?;
        } else {
            writeln!(
                out,
                "# Capture  : durée {duration_s} s, {} cycles",
                cycles.len()
            )?;
        }
        writeln!(out, "# ECU      : {ecu} — {}", def.long_name)?;
        let car = iso.as_deref().and_then(|i| def.car_model(i));
        writeln!(
            out,
            "# ISO      : {}{}",
            iso.as_deref().unwrap_or("-"),
            car.map(|c| format!(" — {c}")).unwrap_or_default()
        )?;
        writeln!(out, "# CODRIC   : {}", codric.as_deref().unwrap_or("-"))?;
        writeln!(out, "#")?;
        writeln!(
            out,
            "# Colonne 'evenement' : defauts apparus (+) ou disparus (-) a ce cycle [A]=actif [S]=memorise."
        )?;
        writeln!(out, "# Definitions des mesures en pied de fichier.")?;
        writeln!(out, "#")?;
    }

    // -- Ligne de titres -------------------------------------------------
    write!(out, "horodatage;secondes;evenement")?;
    for p in &params {
        write!(out, ";{}", label(p.id))?;
    }
    writeln!(out)?;

    // -- Données ----------------------------------------------------------
    let error_state = |buffer: &EcuBuffer| -> Vec<(&'static str, bool, bool)> {
        def.engine_errors
            .iter()
            .chain(def.immo_errors.iter())
            .map(|e| {
                let s = def.error_decode.decode(buffer, e);
                (e.id, s.is_active, s.is_stored)
            })
            .filter(|(_, a, s)| *a || *s)
            .collect()
    };
    let mut buffer: EcuBuffer = [0u8; 256];
    let mut valid = [false; 256];
    let mut previous_errors: Vec<(&str, bool, bool)> = Vec::new();
    for event in events {
        match event {
            LogEvent::Query { req, resp, ok, .. } => {
                if *ok {
                    buffer[*req as usize] = *resp;
                }
                valid[*req as usize] = *ok;
            }
            LogEvent::Cycle { t_ms } => {
                let rel_ms = t_ms - t0;
                let stamp = start_date
                    .map(|d| {
                        (d + chrono::Duration::milliseconds(rel_ms as i64))
                            .format("%Y-%m-%d %H:%M:%S%.3f")
                            .to_string()
                    })
                    .unwrap_or_default();
                // Transitions de défauts depuis le cycle précédent.
                let errors = error_state(&buffer);
                let mut changes: Vec<String> = Vec::new();
                let tag = |a: &bool, s: &bool| {
                    format!(
                        "[{}{}]",
                        if *a { "A" } else { "" },
                        if *s { "S" } else { "" }
                    )
                };
                for (id, a, s) in &errors {
                    match previous_errors.iter().find(|(pid, _, _)| pid == id) {
                        None => changes.push(format!("+{id}{}", tag(a, s))),
                        Some((_, pa, ps)) if pa != a || ps != s => {
                            changes.push(format!("{id}{}", tag(a, s)))
                        }
                        _ => {}
                    }
                }
                for (id, _, _) in &previous_errors {
                    if !errors.iter().any(|(nid, _, _)| nid == id) {
                        changes.push(format!("-{id}"));
                    }
                }
                previous_errors = errors;

                write!(
                    out,
                    "{stamp};{}.{:03};{}",
                    rel_ms / 1000,
                    rel_ms % 1000,
                    changes.join(" ")
                )?;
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

    // -- Pied de fichier : définitions ------------------------------------
    writeln!(out, "#")?;
    writeln!(out, "# --- Definitions des mesures ---")?;
    for p in &params {
        writeln!(
            out,
            "# {} [{}] = {}",
            label(p.id),
            p.id,
            p.formula.describe(p.requests)
        )?;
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
            date: Some("2026-08-17 10:21:00".into()),
        }
    }

    fn labels() -> std::collections::HashMap<String, String> {
        std::collections::HashMap::from([(
            "V_BATT".to_string(),
            "Tension batterie (V)".to_string(),
        )])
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
    fn csv_export_decodes_per_cycle_with_rich_header() {
        // Deux cycles : batterie 14.0 V puis 12.5 V (raw 224 puis 200),
        // enregistrement démarré à t=5000 ms de session (normalisé à 0).
        let events = vec![
            header(),
            LogEvent::Query {
                t_ms: 5_000,
                req: 0x0A,
                resp: 224,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 5_000 },
            LogEvent::Query {
                t_ms: 5_500,
                req: 0x0A,
                resp: 200,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 5_500 },
        ];
        let mut out = Vec::new();
        export_csv(&events, &IAW16F, &["V_BATT"], &labels(), &mut out).unwrap();
        let csv = String::from_utf8(out).unwrap();
        // Entête commenté : identité complète de la capture.
        assert!(csv.contains("# openiaw-test — export de capture"));
        assert!(csv.contains("# Capture  : 2026-08-17 10:21:00"));
        assert!(csv.contains("Panda 1108 SPI CA ECE F2"));
        assert!(csv.contains("# CODRIC   : 6160206301"));
        // Titres : libellé traduit fourni, colonnes fixes en tête.
        let title = csv
            .lines()
            .find(|l| l.starts_with("horodatage"))
            .expect("ligne de titres");
        assert_eq!(title, "horodatage;secondes;evenement;Tension batterie (V)");
        // Données : secondes normalisées à 0, horodatage absolu calculé.
        let data: Vec<&str> = csv
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("horodatage"))
            .collect();
        assert_eq!(data[0], "2026-08-17 10:21:00.000;0.000;;14.00");
        assert_eq!(data[1], "2026-08-17 10:21:00.500;0.500;;12.50");
        // Pied de fichier : formule documentée.
        assert!(csv.contains("# Tension batterie (V) [V_BATT] = u8(0x0A) * 0.0625"));
    }

    #[test]
    fn csv_export_reports_fault_transitions_in_event_column() {
        // Un défaut TPS actif apparaît au 2e cycle puis disparaît au 3e.
        let events = vec![
            header(),
            LogEvent::Cycle { t_ms: 0 },
            LogEvent::Query {
                t_ms: 10,
                req: 0x10,
                resp: 0b0000_0001,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 20 },
            LogEvent::Query {
                t_ms: 30,
                req: 0x10,
                resp: 0,
                ok: true,
            },
            LogEvent::Cycle { t_ms: 40 },
        ];
        let mut out = Vec::new();
        export_csv(&events, &IAW16F, &[], &labels(), &mut out).unwrap();
        let csv = String::from_utf8(out).unwrap();
        let events_col: Vec<&str> = csv
            .lines()
            .filter(|l| !l.starts_with('#') && !l.starts_with("horodatage"))
            .map(|l| l.split(';').nth(2).unwrap())
            .collect();
        assert_eq!(events_col, vec!["", "+ErrTPS[A]", "-ErrTPS"]);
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
        export_csv(&events, &IAW16F, &["V_BATT"], &labels(), &mut out).unwrap();
        let csv = String::from_utf8(out).unwrap();
        let data = csv
            .lines()
            .find(|l| !l.starts_with('#') && !l.starts_with("horodatage"))
            .unwrap();
        assert!(
            data.ends_with(';'),
            "valeur invalide → colonne vide : {data}"
        );
    }

    #[test]
    fn old_captures_without_date_still_parse_and_export() {
        // Rétro-compatibilité : les captures antérieures n'ont pas de date.
        let line = r#"{"kind":"session","app":"openiaw 0.1.0","ecu":"IAW-6F/16F","iso":null,"codric":null}"#;
        let event: LogEvent = serde_json::from_str(line).unwrap();
        assert!(matches!(event, LogEvent::Session { date: None, .. }));
        let events = vec![event, LogEvent::Cycle { t_ms: 0 }];
        let mut out = Vec::new();
        export_csv(&events, &IAW16F, &[], &labels(), &mut out).unwrap();
        let csv = String::from_utf8(out).unwrap();
        // Pas de date : horodatage vide mais secondes présentes.
        assert!(csv.lines().any(|l| l.starts_with(";0.000;")));
    }
}
