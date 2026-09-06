//! Tests golden sur la première capture réelle : Fiat Punto 55 1.1 SPI de
//! Sylvain, 06/09/2026, contact mis moteur arrêté (probe + câble KKL FTDI).
//!
//! La fixture est gardée telle que produite sur la voiture : enregistrement
//! interrompu en cours d'écriture, donc **dernière ligne tronquée** —
//! `read_log` doit la tolérer (non-régression). L'ISO de l'entête est la
//! sentinelle `55D085??????` : le probe a été lancé contact déjà mis, le
//! broadcast ISO (émis une seule fois à la mise du contact) a été manqué.

use std::collections::HashMap;
use std::path::PathBuf;

use iaw_core::decode::EcuBuffer;
use iaw_core::defs::IAW16F;
use iaw_core::recording::{export_csv, read_log, LogEvent};

fn fixture() -> Vec<LogEvent> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/punto55-20260906-contact.jsonl");
    read_log(&path).expect("la capture réelle doit se relire malgré sa fin tronquée")
}

#[test]
fn real_capture_reads_back_with_expected_identity() {
    let events = fixture();
    let LogEvent::Session { ecu, codric, .. } = &events[0] else {
        panic!("le premier événement doit être l'entête de session");
    };
    assert_eq!(ecu, "IAW-6F/16F");
    assert_eq!(codric.as_deref(), Some("6160206301"));
    let cycles = events
        .iter()
        .filter(|e| matches!(e, LogEvent::Cycle { .. }))
        .count();
    assert!(cycles >= 10, "au moins 10 cycles complets, vu {cycles}");
}

#[test]
fn real_capture_decodes_plausible_engine_off_values() {
    let events = fixture();
    let mut buffer: EcuBuffer = [0; 256];
    let mut valid = [false; 256];
    for e in &events {
        if let LogEvent::Query {
            req,
            resp,
            ok: true,
            ..
        } = e
        {
            buffer[*req as usize] = *resp;
            valid[*req as usize] = true;
        }
    }
    let value = |id: &str| {
        let p = IAW16F.params.iter().find(|p| p.id == id).unwrap();
        assert!(
            p.requests.iter().all(|r| valid[*r as usize]),
            "{id} : requêtes incomplètes dans la capture"
        );
        p.formula.eval(&buffer, p.requests)
    };
    // Valeurs golden : décodage exact de cette capture (contact mis,
    // moteur arrêté mais encore chaud des essais précédents). Tout écart
    // signale une régression des formules de décodage 16F.
    assert_eq!(value("PERIODE"), 0.0, "régime nul moteur arrêté");
    assert_eq!(value("T_INJ_AP"), 0.0, "pas d'injection moteur arrêté");
    assert!((value("V_BATT") - 12.625).abs() < 1e-9);
    assert_eq!(value("MT_EAU_L"), 54.0);
    assert!((value("ANG_PAP0") - 7.1978).abs() < 1e-3);
}

#[test]
fn real_capture_exports_csv_rows_per_cycle() {
    let events = fixture();
    let cycles = events
        .iter()
        .filter(|e| matches!(e, LogEvent::Cycle { .. }))
        .count();
    let mut csv = Vec::new();
    export_csv(
        &events,
        &IAW16F,
        &["V_BATT", "MT_EAU_L"],
        &HashMap::new(),
        &mut csv,
    )
    .unwrap();
    let csv = String::from_utf8(csv).unwrap();
    let data = csv
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("horodatage"))
        .count();
    assert_eq!(data, cycles, "une ligne de données par cycle");
}
