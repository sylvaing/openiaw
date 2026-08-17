//! Modèle déclaratif des familles d'ECU.
//!
//! Chaque famille est décrite par un [`EcuDef`] statique : paramètres live,
//! tests actionneurs, réglages, cartes d'erreurs et table d'identification
//! véhicule. Les structures sont sérialisables pour exposer le catalogue à
//! l'UI. Porté depuis `DataStructs.cs` d'IES_2.

use serde::Serialize;

use crate::decode::{ErrorDecodeKind, Formula};

/// Famille de calculateur supportée.
///
/// V1 : seul `Iaw16f` est porté (Panda 1.1 1996 incluse).
/// Les autres variantes arriveront en V2 avec leurs defs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EcuFamily {
    Iaw16f,
}

/// Unité d'affichage d'un paramètre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Rpm,
    Ms,
    Deg,
    HPa,
    Celsius,
    Volt,
    Steps,
    /// Grandeur sans unité (facteur de correction, compteur…).
    None,
    /// Drapeau binaire oui/non (bits d'état).
    Bool,
}

/// Paramètre live : quelles adresses interroger et comment décoder.
/// Réf. IES_2 `DataStructs.cs:3-27` (`dataElement`).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ParamDef {
    /// Clé stable, sert aussi de clé i18n (mêmes noms que `lang.resx`).
    pub id: &'static str,
    pub unit: Unit,
    /// Nombre de décimales à afficher (remplace le format string C#).
    pub decimals: u8,
    /// Adresses mémoire à interroger (1 ou 2 octets).
    pub requests: &'static [u8],
    pub formula: Formula,
    /// Faux pour les bits d'état (exclus des graphes).
    pub graphable: bool,
}

/// Test actionneur du mode de diagnostic actif (ADM).
/// Réf. IES_2 `DataStructs.cs:29-48` (`testElement`).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct TestDef {
    /// Clé stable / i18n.
    pub id: &'static str,
    /// Vrai si le test exige moteur tournant (aucun en 16F).
    pub engine_running: bool,
    /// Délai maximal d'attente du résultat, en secondes.
    pub timeout_s: u8,
    /// Octets de commande à envoyer en ADM.
    pub codes: &'static [u8],
}

/// Type d'interaction d'un réglage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AdjustKind {
    /// Bascule on/off (une commande, pas de valeur).
    Toggle,
    /// Écriture d'un octet de consigne (commande puis valeur).
    OneByte,
}

/// Réglage/adaptation (reset autocalibration, consigne trim/stepper…).
/// Réf. IES_2 `DataStructs.cs:50-75` (`adjustElement`).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct AdjustDef {
    /// Clé stable / i18n.
    pub id: &'static str,
    pub kind: AdjustKind,
    /// Séquence de commande envoyée en ADM.
    pub pre_codes: &'static [u8],
    /// Séquence de clôture envoyée après la valeur (réf. `frmMain.cs:1404-1420`).
    pub post_codes: &'static [u8],
    /// Adresse de lecture de la valeur courante AVANT le réglage
    /// (0 = pas de lecture préalable). Réf. `frmMain.cs:1360-1371`.
    pub status_byte: u8,
    /// Masque appliqué à l'octet de statut relu.
    pub status_mask: u8,
}

/// Carte d'un défaut : où lire ses bits actif/mémorisé et sa cause étendue.
/// Réf. IES_2 `DataStructs.cs:77-124` (`errorElement`).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ErrorDef {
    /// Clé stable / i18n (ex. `ErrTPS`).
    pub id: &'static str,
    /// Adresse du bitmap "erreur active" (RAM).
    pub active_addr: u8,
    /// Adresse du bitmap "erreur vérifiée" (0 si la famille n'en a pas).
    pub verified_addr: u8,
    /// Adresse du bitmap "erreur mémorisée" (EEPROM).
    pub stored_addr: u8,
    /// Bit du défaut dans les bitmaps de base.
    pub bit: u8,
    /// Adresses/bit du bitmap de cause étendue (0 = pas de cause).
    pub ext_active_addr: u8,
    pub ext_verified_addr: u8,
    pub ext_stored_addr: u8,
    pub ext_bit: u8,
    /// Clés i18n de cause : bit étendu à 1 → `cause_high`, à 0 → `cause_low`.
    pub cause_high: &'static str,
    pub cause_low: &'static str,
}

/// État décodé d'un défaut à un instant donné.
/// Réf. IES_2 `DataStructs.cs:143-148` (`errorState`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorState {
    pub is_active: bool,
    pub is_verified: bool,
    pub is_stored: bool,
    /// Clé i18n de la cause (vide si non applicable).
    pub reason: &'static str,
}

impl ErrorState {
    /// Un défaut est visible s'il est signalé sous au moins une forme.
    pub fn is_present(&self) -> bool {
        self.is_active || self.is_verified || self.is_stored
    }
}

/// Définition complète d'une famille d'ECU.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct EcuDef {
    pub family: EcuFamily,
    pub name: &'static str,
    pub long_name: &'static str,
    /// Faux pour l'IAW-04K (connexion directe à 7680 bauds, V2).
    pub needs_slow_init: bool,
    /// Adresses de lecture du code ISO (identification véhicule).
    pub iso_requests: &'static [u8],
    /// Adresses de lecture du CODRIC (code pièce de rechange).
    pub codric_requests: &'static [u8],
    pub params: &'static [ParamDef],
    pub tests: &'static [TestDef],
    pub adjustments: &'static [AdjustDef],
    /// Adresses des bitmaps d'erreurs moteur à interroger.
    pub engine_err_requests: &'static [u8],
    /// Adresses des bitmaps d'erreurs immobilizer (vide si sans immo).
    pub immo_err_requests: &'static [u8],
    pub engine_errors: &'static [ErrorDef],
    pub immo_errors: &'static [ErrorDef],
    /// Commande ADM d'effacement des défauts.
    pub clear_codes: TestDef,
    pub error_decode: ErrorDecodeKind,
    /// Table `code ISO (hex) → libellé véhicule`.
    pub cars: &'static [(&'static str, &'static str)],
    /// Préfixe ISO identifiant la famille : (offset hex-string, motif).
    pub iso_prefixes: &'static [(usize, &'static str)],
    /// Préfixes CODRIC de secours quand l'ISO est indisponible.
    pub codric_prefixes: &'static [&'static str],
}

impl EcuDef {
    /// Libellé du véhicule pour un code ISO, s'il est connu.
    pub fn car_model(&self, iso: &str) -> Option<&'static str> {
        self.cars
            .iter()
            .find(|(code, _)| *code == iso)
            .map(|(_, model)| *model)
    }

    /// Vrai si le code ISO correspond à cette famille.
    pub fn matches_iso(&self, iso: &str) -> bool {
        self.iso_prefixes
            .iter()
            .any(|(offset, prefix)| iso.get(*offset..offset + prefix.len()) == Some(*prefix))
    }

    /// Vrai si le CODRIC correspond à cette famille.
    pub fn matches_codric(&self, codric: &str) -> bool {
        self.codric_prefixes
            .iter()
            .any(|prefix| codric.starts_with(prefix))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_state_presence() {
        let none = ErrorState {
            is_active: false,
            is_verified: false,
            is_stored: false,
            reason: "",
        };
        assert!(!none.is_present());
        let stored = ErrorState {
            is_stored: true,
            ..none.clone()
        };
        assert!(stored.is_present());
    }
}
