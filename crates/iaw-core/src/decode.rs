//! Interprétation des octets bruts de l'ECU.
//!
//! Les formules de conversion des paramètres et les décodeurs d'erreurs
//! sont un ensemble fermé et minuscule : plutôt qu'un mini-langage, un
//! enum [`Formula`] interprété ici, exhaustif et testable. Chaque variante
//! est portée depuis les fonctions de décodage C# d'IES_2 (réf. en
//! commentaire dans les defs).

use serde::Serialize;

use crate::model::{ErrorDef, ErrorState};

/// Image mémoire de l'ECU : la réponse de chaque adresse interrogée.
pub type EcuBuffer = [u8; 256];

/// Formule de conversion d'un paramètre brut vers sa valeur physique.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Formula {
    /// `raw * scale + offset` sur un octet non signé.
    U8Linear { scale: f64, offset: f64 },
    /// `(raw as i8) * scale + offset` (complément à deux sur un octet).
    I8Linear { scale: f64, offset: f64 },
    /// Mot 16 bits big-endian non signé : `((hi<<8)|lo) * scale + offset`.
    U16BeLinear { scale: f64, offset: f64 },
    /// Mot 16 bits big-endian signé (complément à deux).
    I16BeLinear { scale: f64, offset: f64 },
    /// Régime moteur : `numerator / mot16`, 0 si le mot vaut 0x0000 ou 0xFFFF.
    /// Réf. IES_2 `iaw16f.cs:159-167` (15e6) et `iaw04k.cs:217-225` (30e6).
    RpmPeriod { numerator: f64 },
    /// Bit d'état : `(raw >> bit) & 1`, éventuellement inversé
    /// (ex. Power-Latch OK, réf. `iaw16f.cs:197`).
    Bit { bit: u8, inverted: bool },
}

impl Formula {
    /// Évalue la formule sur l'image mémoire, aux adresses de `requests`.
    ///
    /// `requests[0]` est l'octet (ou l'octet fort du mot 16 bits),
    /// `requests[1]` l'octet faible le cas échéant.
    pub fn eval(&self, buffer: &EcuBuffer, requests: &[u8]) -> f64 {
        let b0 = buffer[requests[0] as usize];
        match *self {
            Formula::U8Linear { scale, offset } => f64::from(b0) * scale + offset,
            Formula::I8Linear { scale, offset } => f64::from(b0 as i8) * scale + offset,
            Formula::U16BeLinear { scale, offset } => {
                let word = u16::from_be_bytes([b0, buffer[requests[1] as usize]]);
                f64::from(word) * scale + offset
            }
            Formula::I16BeLinear { scale, offset } => {
                let word = i16::from_be_bytes([b0, buffer[requests[1] as usize]]);
                f64::from(word) * scale + offset
            }
            Formula::RpmPeriod { numerator } => {
                let lo = buffer[requests[1] as usize];
                // Réf. iaw16f.cs:161-166 : 0x0000 => moteur arrêté,
                // 0xFFFF => compteur saturé, les deux affichés 0 tr/min.
                if (b0 | lo) == 0 || (b0 & lo) == 0xFF {
                    0.0
                } else {
                    numerator / f64::from(u16::from_be_bytes([b0, lo]))
                }
            }
            Formula::Bit { bit, inverted } => {
                let set = (b0 >> bit) & 1 == 1;
                if set != inverted {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }
}

impl Formula {
    /// Description lisible de la formule (pied de fichier des exports CSV).
    pub fn describe(&self, requests: &[u8]) -> String {
        let addr = |i: usize| format!("0x{:02X}", requests[i]);
        let linear = |base: String, scale: f64, offset: f64| {
            let mut s = base;
            if scale != 1.0 {
                s.push_str(&format!(" * {scale}"));
            }
            if offset != 0.0 {
                s.push_str(&format!(
                    " {} {}",
                    if offset < 0.0 { "-" } else { "+" },
                    offset.abs()
                ));
            }
            s
        };
        match *self {
            Formula::U8Linear { scale, offset } => {
                linear(format!("u8({})", addr(0)), scale, offset)
            }
            Formula::I8Linear { scale, offset } => {
                linear(format!("i8({})", addr(0)), scale, offset)
            }
            Formula::U16BeLinear { scale, offset } => {
                linear(format!("u16be({},{})", addr(0), addr(1)), scale, offset)
            }
            Formula::I16BeLinear { scale, offset } => {
                linear(format!("i16be({},{})", addr(0), addr(1)), scale, offset)
            }
            Formula::RpmPeriod { numerator } => format!(
                "{numerator} / u16be({},{}) ; 0 si 0x0000 ou 0xFFFF",
                addr(0),
                addr(1)
            ),
            Formula::Bit { bit, inverted } => format!(
                "bit {bit} de {}{}",
                addr(0),
                if inverted { " (inversé)" } else { "" }
            ),
        }
    }
}

/// Variante de décodage des bitmaps d'erreurs, propre à chaque famille.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorDecodeKind {
    /// IAW-6F/16F : actif + mémorisé, cause choisie sur le bitmap étendu
    /// du même état (mémorisé prioritaire). Réf. `iaw16f.cs:200-208`.
    Style16F,
    /// FIAT CODE (immobilizer) : actif + mémorisé, cause fixe.
    /// Réf. `iaw16f.cs:209-216` / `code.cs:112-119`.
    StyleCode,
}

impl ErrorDecodeKind {
    /// Décode l'état d'un défaut depuis l'image mémoire.
    pub fn decode(&self, buffer: &EcuBuffer, def: &ErrorDef) -> ErrorState {
        let bit = |addr: u8, bit: u8| (buffer[addr as usize] >> bit) & 1 == 1;
        match self {
            ErrorDecodeKind::Style16F => {
                let is_active = bit(def.active_addr, def.bit);
                let is_stored = bit(def.stored_addr, def.bit);
                // Réf. iaw16f.cs:206 : si l'erreur est mémorisée, la cause
                // vient du bitmap étendu "mémorisé", sinon de l'"actif".
                let ext = if is_stored {
                    bit(def.ext_stored_addr, def.ext_bit)
                } else {
                    bit(def.ext_active_addr, def.ext_bit)
                };
                ErrorState {
                    is_active,
                    is_verified: false,
                    is_stored,
                    reason: if ext { def.cause_high } else { def.cause_low },
                }
            }
            ErrorDecodeKind::StyleCode => ErrorState {
                is_active: bit(def.active_addr, def.bit),
                is_verified: false,
                is_stored: bit(def.stored_addr, def.bit),
                reason: "FiatCode",
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf(pairs: &[(u8, u8)]) -> EcuBuffer {
        let mut b = [0u8; 256];
        for &(addr, val) in pairs {
            b[addr as usize] = val;
        }
        b
    }

    #[test]
    fn u8_linear_applies_scale_and_offset() {
        // MT_AIR_L 16F : raw - 40 (iaw16f.cs:171) — 65 → 25 °C
        let f = Formula::U8Linear {
            scale: 1.0,
            offset: -40.0,
        };
        assert_eq!(f.eval(&buf(&[(0x07, 65)]), &[0x07]), 25.0);
    }

    #[test]
    fn i8_linear_uses_twos_complement() {
        // INTEGR 16F (iaw16f.cs:177) — 0xFF → -1, 0x80 → -128
        let f = Formula::I8Linear {
            scale: 1.0,
            offset: 0.0,
        };
        assert_eq!(f.eval(&buf(&[(0x0D, 0xFF)]), &[0x0D]), -1.0);
        assert_eq!(f.eval(&buf(&[(0x0D, 0x80)]), &[0x0D]), -128.0);
    }

    #[test]
    fn u16_be_linear_reads_big_endian_word() {
        // T_INJ_AP 16F : mot/500 (iaw16f.cs:168) — 0x09C4=2500 → 5.0 ms
        let f = Formula::U16BeLinear {
            scale: 1.0 / 500.0,
            offset: 0.0,
        };
        assert_eq!(
            f.eval(&buf(&[(0x03, 0x09), (0x04, 0xC4)]), &[0x03, 0x04]),
            5.0
        );
    }

    #[test]
    fn i16_be_linear_is_signed() {
        // ALFAU 16F (iaw16f.cs:180) — 0xFFFF → -1
        let f = Formula::I16BeLinear {
            scale: 1.0,
            offset: 0.0,
        };
        assert_eq!(
            f.eval(&buf(&[(0x22, 0xFF), (0x23, 0xFF)]), &[0x22, 0x23]),
            -1.0
        );
    }

    #[test]
    fn rpm_period_zero_and_saturated_read_as_zero() {
        // PERIODE 16F (iaw16f.cs:159-167)
        let f = Formula::RpmPeriod { numerator: 15e6 };
        assert_eq!(f.eval(&buf(&[]), &[0x01, 0x02]), 0.0); // 0x0000
        assert_eq!(
            f.eval(&buf(&[(0x01, 0xFF), (0x02, 0xFF)]), &[0x01, 0x02]),
            0.0 // 0xFFFF
        );
        // 0x0EA6 = 3750 → 15e6/3750 = 4000 tr/min
        assert_eq!(
            f.eval(&buf(&[(0x01, 0x0E), (0x02, 0xA6)]), &[0x01, 0x02]),
            4000.0
        );
    }

    #[test]
    fn bit_formula_reads_and_inverts() {
        // StaEngRun bit1 de 0x13 (iaw16f.cs:190), StaPLatchOK bit6 inversé (iaw16f.cs:197)
        let running = Formula::Bit {
            bit: 1,
            inverted: false,
        };
        assert_eq!(running.eval(&buf(&[(0x13, 0b0000_0010)]), &[0x13]), 1.0);
        assert_eq!(running.eval(&buf(&[(0x13, 0)]), &[0x13]), 0.0);
        let platch_ok = Formula::Bit {
            bit: 6,
            inverted: true,
        };
        assert_eq!(platch_ok.eval(&buf(&[(0x2A, 0)]), &[0x2A]), 1.0);
        assert_eq!(platch_ok.eval(&buf(&[(0x2A, 0b0100_0000)]), &[0x2A]), 0.0);
    }

    #[test]
    fn formula_describe_documents_each_variant() {
        // Réf. formules 16F (iaw16f.cs:158-198) — utilisées dans le pied
        // de fichier de l'export CSV.
        assert_eq!(
            Formula::U8Linear {
                scale: 1.0,
                offset: -40.0
            }
            .describe(&[0x07]),
            "u8(0x07) - 40"
        );
        assert_eq!(
            Formula::U16BeLinear {
                scale: 0.002,
                offset: 0.0
            }
            .describe(&[0x03, 0x04]),
            "u16be(0x03,0x04) * 0.002"
        );
        assert_eq!(
            Formula::RpmPeriod { numerator: 15e6 }.describe(&[0x01, 0x02]),
            "15000000 / u16be(0x01,0x02) ; 0 si 0x0000 ou 0xFFFF"
        );
        assert_eq!(
            Formula::Bit {
                bit: 6,
                inverted: true
            }
            .describe(&[0x2A]),
            "bit 6 de 0x2A (inversé)"
        );
        assert_eq!(
            Formula::I8Linear {
                scale: 1.0,
                offset: 0.0
            }
            .describe(&[0x0D]),
            "i8(0x0D)"
        );
    }

    #[test]
    fn style16f_prefers_stored_extended_cause() {
        // Réf. iaw16f.cs:206 : mémorisé → cause du bitmap étendu mémorisé.
        let def = ErrorDef {
            id: "ErrTPS",
            active_addr: 0x10,
            verified_addr: 0,
            stored_addr: 0x14,
            bit: 0,
            ext_active_addr: 0x2B,
            ext_verified_addr: 0,
            ext_stored_addr: 0x2E,
            ext_bit: 0,
            cause_high: "ShortToGND",
            cause_low: "ShortToVcc",
        };
        // Actif seul, bit étendu actif à 1 → cause_high
        let state = ErrorDecodeKind::Style16F.decode(&buf(&[(0x10, 1), (0x2B, 1)]), &def);
        assert!(state.is_active && !state.is_stored);
        assert_eq!(state.reason, "ShortToGND");
        // Mémorisé : la cause vient du bitmap étendu mémorisé (0x2E),
        // même si le bitmap étendu actif dit l'inverse.
        let state =
            ErrorDecodeKind::Style16F.decode(&buf(&[(0x10, 1), (0x14, 1), (0x2B, 1)]), &def);
        assert!(state.is_active && state.is_stored);
        assert_eq!(state.reason, "ShortToVcc");
    }

    #[test]
    fn style_code_flags_active_and_stored() {
        let def = ErrorDef {
            id: "ErrKeyCode",
            active_addr: 0x71,
            verified_addr: 0,
            stored_addr: 0x72,
            bit: 5,
            ext_active_addr: 0,
            ext_verified_addr: 0,
            ext_stored_addr: 0,
            ext_bit: 0,
            cause_high: "",
            cause_low: "",
        };
        let state =
            ErrorDecodeKind::StyleCode.decode(&buf(&[(0x71, 0b0010_0000), (0x72, 0)]), &def);
        assert!(state.is_active && !state.is_stored);
        let state = ErrorDecodeKind::StyleCode.decode(&buf(&[(0x72, 0b0010_0000)]), &def);
        assert!(!state.is_active && state.is_stored);
    }
}
