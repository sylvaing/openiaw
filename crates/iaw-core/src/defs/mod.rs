//! Catalogue des familles d'ECU supportées.
//!
//! V1 : IAW-6F/16F uniquement (Fiat Panda 1.1 1996 incluse).
//! V2 : iaw18f, iaw8f_68, iaw18fd, iaw04k, code (immobilizer standalone).

mod iaw16f;

pub use iaw16f::IAW16F;

use crate::model::EcuDef;

/// Toutes les familles connues, dans l'ordre de la cascade de détection
/// (réf. `frmMain.cs:377-422` — les familles V2 s'inséreront avant/après
/// le 16F selon l'ordre du C# : 18FD → 18F → 8F_68 → 16F → 04K).
pub static ECU_CATALOG: &[&EcuDef] = &[&IAW16F];
