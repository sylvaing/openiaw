//! Identification de la famille d'ECU connectée.
//!
//! Cascade portée de `frmMain.cs:377-422` : d'abord le préfixe ISO,
//! puis le préfixe CODRIC en secours. La sentinelle `55D085??????`
//! (16F muet aux adresses ISO) matche naturellement le préfixe `D085`.

use tracing::debug;

use crate::defs::ECU_CATALOG;
use crate::model::EcuDef;

/// Résout la famille depuis l'ISO et/ou le CODRIC.
///
/// L'ordre du catalogue reproduit la cascade C# (les familles V2
/// s'inséreront à leur place). Retourne `None` si rien ne matche —
/// l'appelant remonte alors l'ISO/CODRIC bruts à l'utilisateur.
pub fn detect(iso: Option<&str>, codric: Option<&str>) -> Option<&'static EcuDef> {
    if let Some(iso) = iso {
        for def in ECU_CATALOG {
            if def.matches_iso(iso) {
                debug!("détection par ISO {iso} → {}", def.name);
                return Some(def);
            }
        }
    }
    if let Some(codric) = codric {
        for def in ECU_CATALOG {
            if def.matches_codric(codric) {
                debug!("détection par CODRIC {codric} → {}", def.name);
                return Some(def);
            }
        }
    }
    debug!("détection échouée (iso={iso:?}, codric={codric:?})");
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EcuFamily;
    use crate::protocol::ISO_SENTINEL_16F;

    #[test]
    fn detects_16f_by_iso() {
        // Panda 1108 SPI CA ECE F2 (iaw16f.cs:19)
        let def = detect(Some("55D0850B9449"), None).unwrap();
        assert_eq!(def.family, EcuFamily::Iaw16f);
    }

    #[test]
    fn sentinel_iso_maps_to_16f() {
        // Réf. ecu.cs:120-124 : 16F muet aux adresses ISO
        let def = detect(Some(ISO_SENTINEL_16F), None).unwrap();
        assert_eq!(def.family, EcuFamily::Iaw16f);
    }

    #[test]
    fn falls_back_to_codric() {
        let def = detect(None, Some("6160206301")).unwrap();
        assert_eq!(def.family, EcuFamily::Iaw16f);
    }

    #[test]
    fn unknown_ecu_returns_none() {
        // ISO d'un IAW-8F/18F (V2) : inconnu en V1
        assert!(detect(Some("55318002941C"), Some("6160006301")).is_none());
        assert!(detect(None, None).is_none());
    }
}
