//! Définition de la famille Magneti-Marelli IAW-6F/16F (injection monopoint).
//!
//! Couvre notamment la Fiat Panda 1.1 1996 (1108 FIRE SPI).
//! Port fidèle de `iaw16f.cs` d'IES_2 v0.85 — chaque bloc référence les
//! lignes du C# d'origine. Ne rien "corriger" ici sans capture réelle
//! prouvant l'écart : ces valeurs sont validées par des années de terrain.

use crate::decode::{ErrorDecodeKind, Formula};
use crate::model::{AdjustDef, AdjustKind, EcuDef, EcuFamily, ErrorDef, ParamDef, TestDef, Unit};

/// Paramètres live + bits d'état. Réf. `iaw16f.cs:68-99` (déclaration)
/// et `iaw16f.cs:158-198` (formules).
static PARAMS: &[ParamDef] = &[
    // iaw16f.cs:159-167 — PERIODE = 15e6 / mot16, 0 si 0x0000/0xFFFF
    ParamDef {
        id: "PERIODE",
        unit: Unit::Rpm,
        decimals: 0,
        requests: &[0x01, 0x02],
        formula: Formula::RpmPeriod { numerator: 15e6 },
        graphable: true,
    },
    // iaw16f.cs:168 — T_INJ_AP = mot16 / 500 (ms)
    ParamDef {
        id: "T_INJ_AP",
        unit: Unit::Ms,
        decimals: 2,
        requests: &[0x03, 0x04],
        formula: Formula::U16BeLinear {
            scale: 1.0 / 500.0,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:169 — AVANCE = raw / 2 (°)
    ParamDef {
        id: "AVANCE",
        unit: Unit::Deg,
        decimals: 2,
        requests: &[0x05],
        formula: Formula::U8Linear {
            scale: 0.5,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:170 — MP2_MP8 = raw * 4 (hPa)
    ParamDef {
        id: "MP2_MP8",
        unit: Unit::HPa,
        decimals: 0,
        requests: &[0x06],
        formula: Formula::U8Linear {
            scale: 4.0,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:171 — MT_AIR_L = raw - 40 (°C)
    ParamDef {
        id: "MT_AIR_L",
        unit: Unit::Celsius,
        decimals: 0,
        requests: &[0x07],
        formula: Formula::U8Linear {
            scale: 1.0,
            offset: -40.0,
        },
        graphable: true,
    },
    // iaw16f.cs:172 — MT_EAU_L = raw - 40 (°C)
    ParamDef {
        id: "MT_EAU_L",
        unit: Unit::Celsius,
        decimals: 0,
        requests: &[0x08],
        formula: Formula::U8Linear {
            scale: 1.0,
            offset: -40.0,
        },
        graphable: true,
    },
    // iaw16f.cs:173 — ANG_PAP0 = raw * 0.4234 - 2.9638 (°)
    ParamDef {
        id: "ANG_PAP0",
        unit: Unit::Deg,
        decimals: 2,
        requests: &[0x09],
        formula: Formula::U8Linear {
            scale: 0.4234,
            offset: -2.9638,
        },
        graphable: true,
    },
    // iaw16f.cs:174 — M_VBATT = raw * 0.0625 (V)
    ParamDef {
        id: "V_BATT",
        unit: Unit::Volt,
        decimals: 2,
        requests: &[0x0A],
        formula: Formula::U8Linear {
            scale: 0.0625,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:175 — K_O2 = raw * 0.002656 + 0.66
    ParamDef {
        id: "K_O2",
        unit: Unit::None,
        decimals: 2,
        requests: &[0x0B],
        formula: Formula::U8Linear {
            scale: 0.002656,
            offset: 0.66,
        },
        graphable: true,
    },
    // iaw16f.cs:176 — ALFAR = raw (pas)
    ParamDef {
        id: "ALFAR",
        unit: Unit::Steps,
        decimals: 0,
        requests: &[0x0C],
        formula: Formula::U8Linear {
            scale: 1.0,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:177 — INTEGR = i8 (complément à deux)
    ParamDef {
        id: "INTEGR",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x0D],
        formula: Formula::I8Linear {
            scale: 1.0,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:178 — PROP = i8 (complément à deux)
    ParamDef {
        id: "PROP",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x0E],
        formula: Formula::I8Linear {
            scale: 1.0,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:179 — TRIMRAM = raw - 128 (pas)
    ParamDef {
        id: "TRIMRAM",
        unit: Unit::Steps,
        decimals: 0,
        requests: &[0x0F],
        formula: Formula::U8Linear {
            scale: 1.0,
            offset: -128.0,
        },
        graphable: true,
    },
    // iaw16f.cs:180 — ALFAU = i16 big-endian
    ParamDef {
        id: "ALFAU",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x22, 0x23],
        formula: Formula::I16BeLinear {
            scale: 1.0,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:181 — ALFAUC = i16 big-endian
    ParamDef {
        id: "ALFAUC",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x24, 0x25],
        formula: Formula::I16BeLinear {
            scale: 1.0,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:182 — CONS_REG = raw * 8 (tr/min)
    ParamDef {
        id: "CONS_REG",
        unit: Unit::Rpm,
        decimals: 0,
        requests: &[0x26],
        formula: Formula::U8Linear {
            scale: 8.0,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:183 — OFNNTR = (raw - 128) * 8 (tr/min)
    ParamDef {
        id: "OFNNTR",
        unit: Unit::Rpm,
        decimals: 0,
        requests: &[0x27],
        formula: Formula::U8Linear {
            scale: 8.0,
            offset: -1024.0,
        },
        graphable: true,
    },
    // iaw16f.cs:184 — DELREG = raw - 128
    ParamDef {
        id: "DELREG",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x28],
        formula: Formula::U8Linear {
            scale: 1.0,
            offset: -128.0,
        },
        graphable: true,
    },
    // iaw16f.cs:185 — ALFAFTR = raw - 128
    ParamDef {
        id: "ALFAFTR",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x29],
        formula: Formula::U8Linear {
            scale: 1.0,
            offset: -128.0,
        },
        graphable: true,
    },
    // iaw16f.cs:186-189 — paramètres d'autocalibration, i16 big-endian
    ParamDef {
        id: "ADOFFSET",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x32, 0x33],
        formula: Formula::I16BeLinear {
            scale: 1.0,
            offset: 0.0,
        },
        graphable: true,
    },
    ParamDef {
        id: "ADOFFPURG",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x34, 0x35],
        formula: Formula::I16BeLinear {
            scale: 1.0,
            offset: 0.0,
        },
        graphable: true,
    },
    ParamDef {
        id: "ADOFFPL",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x36, 0x37],
        formula: Formula::I16BeLinear {
            scale: 1.0,
            offset: 0.0,
        },
        graphable: true,
    },
    ParamDef {
        id: "ADGAIN",
        unit: Unit::None,
        decimals: 0,
        requests: &[0x38, 0x39],
        formula: Formula::I16BeLinear {
            scale: 1.0,
            offset: 0.0,
        },
        graphable: true,
    },
    // iaw16f.cs:190-195 — bits d'état du registre 0x13
    ParamDef {
        id: "StaEngRun",
        unit: Unit::Bool,
        decimals: 0,
        requests: &[0x13],
        formula: Formula::Bit {
            bit: 1,
            inverted: false,
        },
        graphable: false,
    },
    ParamDef {
        id: "StaSensOK",
        unit: Unit::Bool,
        decimals: 0,
        requests: &[0x13],
        formula: Formula::Bit {
            bit: 2,
            inverted: false,
        },
        graphable: false,
    },
    ParamDef {
        id: "StaThrMM",
        unit: Unit::Bool,
        decimals: 0,
        requests: &[0x13],
        formula: Formula::Bit {
            bit: 3,
            inverted: false,
        },
        graphable: false,
    },
    ParamDef {
        id: "StaClLoop",
        unit: Unit::Bool,
        decimals: 0,
        requests: &[0x13],
        formula: Formula::Bit {
            bit: 4,
            inverted: false,
        },
        graphable: false,
    },
    ParamDef {
        id: "StaAirCoON",
        unit: Unit::Bool,
        decimals: 0,
        requests: &[0x13],
        formula: Formula::Bit {
            bit: 5,
            inverted: false,
        },
        graphable: false,
    },
    ParamDef {
        id: "StaMixACOK",
        unit: Unit::Bool,
        decimals: 0,
        requests: &[0x13],
        formula: Formula::Bit {
            bit: 6,
            inverted: false,
        },
        graphable: false,
    },
    // iaw16f.cs:196-197 — bits d'état du registre 0x2A (Power-Latch inversé)
    ParamDef {
        id: "StaStepACOK",
        unit: Unit::Bool,
        decimals: 0,
        requests: &[0x2A],
        formula: Formula::Bit {
            bit: 2,
            inverted: false,
        },
        graphable: false,
    },
    ParamDef {
        id: "StaPLatchOK",
        unit: Unit::Bool,
        decimals: 0,
        requests: &[0x2A],
        formula: Formula::Bit {
            bit: 6,
            inverted: true,
        },
        graphable: false,
    },
];

/// Tests actionneurs du mode actif. Réf. `iaw16f.cs:100-109`.
static TESTS: &[TestDef] = &[
    TestDef {
        id: "FuelPump",
        engine_running: false,
        timeout_s: 30,
        codes: &[0x80],
    },
    TestDef {
        id: "Injector",
        engine_running: false,
        timeout_s: 5,
        codes: &[0x81],
    },
    TestDef {
        id: "Coil1",
        engine_running: false,
        timeout_s: 5,
        codes: &[0x82],
    },
    TestDef {
        id: "Coil2",
        engine_running: false,
        timeout_s: 5,
        codes: &[0x83],
    },
    TestDef {
        id: "EVAP",
        engine_running: false,
        timeout_s: 7,
        codes: &[0x85],
    },
    TestDef {
        id: "REVmeter",
        engine_running: false,
        timeout_s: 2,
        codes: &[0x86],
    },
    TestDef {
        id: "ACrelay",
        engine_running: false,
        timeout_s: 30,
        codes: &[0x87],
    },
    TestDef {
        id: "GenericRelay",
        engine_running: false,
        timeout_s: 30,
        codes: &[0x88],
    },
];

/// Réglages/adaptations. Réf. `iaw16f.cs:110-116`.
static ADJUSTMENTS: &[AdjustDef] = &[
    AdjustDef {
        id: "ToggleTrimAC",
        kind: AdjustKind::Toggle,
        pre_codes: &[0x89],
        post_codes: &[],
        status_byte: 0x00,
        status_mask: 0x00,
    },
    AdjustDef {
        id: "ToggleStepAC",
        kind: AdjustKind::Toggle,
        pre_codes: &[0x91],
        post_codes: &[],
        status_byte: 0x00,
        status_mask: 0x00,
    },
    AdjustDef {
        id: "TrimReset",
        kind: AdjustKind::Toggle,
        pre_codes: &[0x89, 0x89],
        post_codes: &[],
        status_byte: 0x00,
        status_mask: 0x00,
    },
    AdjustDef {
        id: "StepReset",
        kind: AdjustKind::Toggle,
        pre_codes: &[0x91, 0x91],
        post_codes: &[],
        status_byte: 0x00,
        status_mask: 0x00,
    },
    AdjustDef {
        id: "TrimSet",
        kind: AdjustKind::OneByte,
        pre_codes: &[0x8F],
        post_codes: &[0xFF],
        status_byte: 0x0F,
        status_mask: 0xFF,
    },
    AdjustDef {
        id: "StepSet",
        kind: AdjustKind::OneByte,
        pre_codes: &[0x92],
        post_codes: &[0xFF],
        status_byte: 0x29,
        status_mask: 0xFF,
    },
];

/// Défauts moteur : 3 groupes de 8 bits (entrées 0x10/0x14, sorties
/// 0x11/0x15, fonctionnels 0x12/0x16) + bitmaps de cause étendue
/// (0x2B-0x2D actifs, 0x2E-0x30 mémorisés). Réf. `iaw16f.cs:120-145`.
static ENGINE_ERRORS: &[ErrorDef] = &[
    ErrorDef {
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
    },
    ErrorDef {
        id: "ErrMAP",
        active_addr: 0x10,
        verified_addr: 0,
        stored_addr: 0x14,
        bit: 1,
        ext_active_addr: 0x2B,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2E,
        ext_bit: 1,
        cause_high: "ShortToVcc",
        cause_low: "ShortToGND",
    },
    ErrorDef {
        id: "ErrLambda",
        active_addr: 0x10,
        verified_addr: 0,
        stored_addr: 0x14,
        bit: 2,
        ext_active_addr: 0x2B,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2E,
        ext_bit: 2,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrECT",
        active_addr: 0x10,
        verified_addr: 0,
        stored_addr: 0x14,
        bit: 3,
        ext_active_addr: 0x2B,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2E,
        ext_bit: 3,
        cause_high: "ShortToGND",
        cause_low: "ShortToVcc",
    },
    ErrorDef {
        id: "ErrIAT",
        active_addr: 0x10,
        verified_addr: 0,
        stored_addr: 0x14,
        bit: 4,
        ext_active_addr: 0x2B,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2E,
        ext_bit: 4,
        cause_high: "ShortToGND",
        cause_low: "ShortToVcc",
    },
    ErrorDef {
        id: "ErrBattV",
        active_addr: 0x10,
        verified_addr: 0,
        stored_addr: 0x14,
        bit: 5,
        ext_active_addr: 0x2B,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2E,
        ext_bit: 5,
        cause_high: "AtMAX",
        cause_low: "AtMIN",
    },
    ErrorDef {
        id: "ErrIdleReg",
        active_addr: 0x10,
        verified_addr: 0,
        stored_addr: 0x14,
        bit: 6,
        ext_active_addr: 0x2B,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2E,
        ext_bit: 6,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrI8",
        active_addr: 0x10,
        verified_addr: 0,
        stored_addr: 0x14,
        bit: 7,
        ext_active_addr: 0x2B,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2E,
        ext_bit: 7,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrInj",
        active_addr: 0x11,
        verified_addr: 0,
        stored_addr: 0x15,
        bit: 0,
        ext_active_addr: 0x2C,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2F,
        ext_bit: 0,
        cause_high: "Therm",
        cause_low: "OpenCircuit",
    },
    ErrorDef {
        id: "ErrCoil1",
        active_addr: 0x11,
        verified_addr: 0,
        stored_addr: 0x15,
        bit: 1,
        ext_active_addr: 0x2C,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2F,
        ext_bit: 1,
        cause_high: "ShortToVcc",
        cause_low: "ShortToGNDorOpen",
    },
    ErrorDef {
        id: "ErrCoil2",
        active_addr: 0x11,
        verified_addr: 0,
        stored_addr: 0x15,
        bit: 2,
        ext_active_addr: 0x2C,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2F,
        ext_bit: 2,
        cause_high: "ShortToVcc",
        cause_low: "ShortToGNDorOpen",
    },
    ErrorDef {
        id: "ErrIAV",
        active_addr: 0x11,
        verified_addr: 0,
        stored_addr: 0x15,
        bit: 3,
        ext_active_addr: 0x2C,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2F,
        ext_bit: 3,
        cause_high: "Therm",
        cause_low: "OpenCircuit",
    },
    ErrorDef {
        id: "ErrEVAP",
        active_addr: 0x11,
        verified_addr: 0,
        stored_addr: 0x15,
        bit: 4,
        ext_active_addr: 0x2C,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2F,
        ext_bit: 4,
        cause_high: "ShortToVcc",
        cause_low: "ShortToGNDorOpen",
    },
    ErrorDef {
        id: "ErrAirCo",
        active_addr: 0x11,
        verified_addr: 0,
        stored_addr: 0x15,
        bit: 5,
        ext_active_addr: 0x2C,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2F,
        ext_bit: 5,
        cause_high: "ShortToVcc",
        cause_low: "ShortToGNDorOpen",
    },
    ErrorDef {
        id: "ErrFuelPump",
        active_addr: 0x11,
        verified_addr: 0,
        stored_addr: 0x15,
        bit: 6,
        ext_active_addr: 0x2C,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2F,
        ext_bit: 6,
        cause_high: "ShortToVcc",
        cause_low: "ShortToGNDorOpen",
    },
    ErrorDef {
        id: "ErrGenRel",
        active_addr: 0x11,
        verified_addr: 0,
        stored_addr: 0x15,
        bit: 7,
        ext_active_addr: 0x2C,
        ext_verified_addr: 0,
        ext_stored_addr: 0x2F,
        ext_bit: 7,
        cause_high: "ShortToVcc",
        cause_low: "ShortToGNDorOpen",
    },
    ErrorDef {
        id: "ErrACParam",
        active_addr: 0x12,
        verified_addr: 0,
        stored_addr: 0x16,
        bit: 0,
        ext_active_addr: 0x2D,
        ext_verified_addr: 0,
        ext_stored_addr: 0x30,
        ext_bit: 0,
        cause_high: "MaxRICH",
        cause_low: "MaxLEAN",
    },
    ErrorDef {
        id: "ErrRAM",
        active_addr: 0x12,
        verified_addr: 0,
        stored_addr: 0x16,
        bit: 1,
        ext_active_addr: 0x2D,
        ext_verified_addr: 0,
        ext_stored_addr: 0x30,
        ext_bit: 1,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrROM",
        active_addr: 0x12,
        verified_addr: 0,
        stored_addr: 0x16,
        bit: 2,
        ext_active_addr: 0x2D,
        ext_verified_addr: 0,
        ext_stored_addr: 0x30,
        ext_bit: 2,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrEEPROM",
        active_addr: 0x12,
        verified_addr: 0,
        stored_addr: 0x16,
        bit: 3,
        ext_active_addr: 0x2D,
        ext_verified_addr: 0,
        ext_stored_addr: 0x30,
        ext_bit: 3,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrCPU",
        active_addr: 0x12,
        verified_addr: 0,
        stored_addr: 0x16,
        bit: 4,
        ext_active_addr: 0x2D,
        ext_verified_addr: 0,
        ext_stored_addr: 0x30,
        ext_bit: 4,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrRPMSens",
        active_addr: 0x12,
        verified_addr: 0,
        stored_addr: 0x16,
        bit: 5,
        ext_active_addr: 0x2D,
        ext_verified_addr: 0,
        ext_stored_addr: 0x30,
        ext_bit: 5,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrF7",
        active_addr: 0x12,
        verified_addr: 0,
        stored_addr: 0x16,
        bit: 6,
        ext_active_addr: 0x2D,
        ext_verified_addr: 0,
        ext_stored_addr: 0x30,
        ext_bit: 6,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrF8",
        active_addr: 0x12,
        verified_addr: 0,
        stored_addr: 0x16,
        bit: 7,
        ext_active_addr: 0x2D,
        ext_verified_addr: 0,
        ext_stored_addr: 0x30,
        ext_bit: 7,
        cause_high: "",
        cause_low: "",
    },
];

/// Défauts immobilizer FIAT CODE (actifs 0x71, mémorisés 0x72).
/// Réf. `iaw16f.cs:146-155`.
static IMMO_ERRORS: &[ErrorDef] = &[
    ErrorDef {
        id: "ErrNoSync",
        active_addr: 0x71,
        verified_addr: 0,
        stored_addr: 0x72,
        bit: 0,
        ext_active_addr: 0,
        ext_verified_addr: 0,
        ext_stored_addr: 0,
        ext_bit: 0,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrStartDis",
        active_addr: 0x71,
        verified_addr: 0,
        stored_addr: 0x72,
        bit: 1,
        ext_active_addr: 0,
        ext_verified_addr: 0,
        ext_stored_addr: 0,
        ext_bit: 0,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrUniCode",
        active_addr: 0x71,
        verified_addr: 0,
        stored_addr: 0x72,
        bit: 2,
        ext_active_addr: 0,
        ext_verified_addr: 0,
        ext_stored_addr: 0,
        ext_bit: 0,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrC4",
        active_addr: 0x71,
        verified_addr: 0,
        stored_addr: 0x72,
        bit: 3,
        ext_active_addr: 0,
        ext_verified_addr: 0,
        ext_stored_addr: 0,
        ext_bit: 0,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrBackdoor",
        active_addr: 0x71,
        verified_addr: 0,
        stored_addr: 0x72,
        bit: 4,
        ext_active_addr: 0,
        ext_verified_addr: 0,
        ext_stored_addr: 0,
        ext_bit: 0,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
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
    },
    ErrorDef {
        id: "ErrUnrCode",
        active_addr: 0x71,
        verified_addr: 0,
        stored_addr: 0x72,
        bit: 6,
        ext_active_addr: 0,
        ext_verified_addr: 0,
        ext_stored_addr: 0,
        ext_bit: 0,
        cause_high: "",
        cause_low: "",
    },
    ErrorDef {
        id: "ErrLinkDown",
        active_addr: 0x71,
        verified_addr: 0,
        stored_addr: 0x72,
        bit: 7,
        ext_active_addr: 0,
        ext_verified_addr: 0,
        ext_stored_addr: 0,
        ext_bit: 0,
        cause_high: "",
        cause_low: "",
    },
];

/// Table d'identification véhicule. Réf. `iaw16f.cs:10-29`.
static CARS: &[(&str, &str)] = &[
    ("55D085859443", "Cinquecento 899 SPI ECE F2"),
    ("55D0858694C4", "Cinquecento 1108 SPI ECE F2"),
    ("55D0850194BF", "Punto 1.1 SPI Em.04 Est Europa"),
    ("55D085029440", "Punto 55 1.1 SPI 5M/6M ECE F2"),
    ("55D0850494C2", "Punto 60 1.2 SPI CM ECE F2 T.i.T."),
    ("55D085079445", "Punto Selecta 1.2 SPI ECE F2"),
    ("554C851092C8", "Panda 1000 SPI ECOL"),
    ("55D085089446", "Panda 1000 SPI ECE F2"),
    ("55D0850B9449", "Panda 1108 SPI CA ECE F2"),
    ("55D0850E15CD", "Tipo/Tempra 1.6 SPI USA'83 (TOFAS)"),
    ("55D08510154F", "Lancia Y 1.2 SPI CA ECE F2"),
    ("55D0858994C7", "Panda 899 SPI ECE F2"),
    ("55D0858A94C8", "Panda 1108 4x4/4x4 ECE F2"),
    ("55D0858C15CB", "Tipo/Tempra 1.6 SPI Em.04 (TOFAS)"),
    ("55D0858F15CE", "Lancia Y 1.2 SPI CM ECE F2"),
    ("55D085911651", "Tipo 1372 SPI ECE 04 (TOFAS)"),
    ("55D085921652", "131 Bn/Sw 1.6 SPI USA'83 (TOFAS)"),
    ("55D085139754", "Seicento 0.9 CM SPI F2"),
];

/// La famille IAW-6F/16F complète.
pub static IAW16F: EcuDef = EcuDef {
    family: EcuFamily::Iaw16f,
    name: "IAW-6F/16F",
    long_name: "Magneti-Marelli IAW-6F/16F SPI",
    needs_slow_init: true,
    // Réf. ecu.cs:112 — lecture ISO aux adresses 0x2A-0x2F
    iso_requests: &[0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F],
    // Réf. ecu.cs:135 — lecture CODRIC aux adresses 0x17-0x20
    codric_requests: &[0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20],
    params: PARAMS,
    tests: TESTS,
    adjustments: ADJUSTMENTS,
    // Réf. iaw16f.cs:117
    engine_err_requests: &[
        0x10, 0x11, 0x12, 0x14, 0x15, 0x16, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30,
    ],
    // Réf. iaw16f.cs:118
    immo_err_requests: &[0x71, 0x72],
    engine_errors: ENGINE_ERRORS,
    immo_errors: IMMO_ERRORS,
    // Réf. iaw16f.cs:119 — effacement des défauts : 0x84 en ADM, 10 s
    clear_codes: TestDef {
        id: "ClearCodes",
        engine_running: false,
        timeout_s: 10,
        codes: &[0x84],
    },
    error_decode: ErrorDecodeKind::Style16F,
    cars: CARS,
    // Réf. iaw16f.cs:52-58 (préfixe D085) ; 4C85 (Panda ECOL) était reconnu
    // 16F par la v1 (Form1.cs:453) et figure dans la table véhicules.
    iso_prefixes: &[(2, "D085"), (2, "4C85")],
    // Réf. iaw16f.cs:59-64
    codric_prefixes: &["61602"],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::EcuBuffer;

    fn buf(pairs: &[(u8, u8)]) -> EcuBuffer {
        let mut b = [0u8; 256];
        for &(addr, val) in pairs {
            b[addr as usize] = val;
        }
        b
    }

    fn eval(id: &str, buffer: &EcuBuffer) -> f64 {
        let p = PARAMS.iter().find(|p| p.id == id).unwrap();
        p.formula.eval(buffer, p.requests)
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "attendu {expected}, obtenu {actual}"
        );
    }

    // Fixtures calculées à la main depuis les formules C# (iaw16f.cs:158-198).
    #[test]
    fn decode_fixtures_match_ies2_formulas() {
        // PERIODE (iaw16f.cs:159-167) : 0x0EA6=3750 → 4000 tr/min
        assert_close(eval("PERIODE", &buf(&[(0x01, 0x0E), (0x02, 0xA6)])), 4000.0);
        assert_close(eval("PERIODE", &buf(&[])), 0.0);
        assert_close(eval("PERIODE", &buf(&[(0x01, 0xFF), (0x02, 0xFF)])), 0.0);
        // T_INJ_AP (iaw16f.cs:168) : 2500/500 → 5.00 ms
        assert_close(eval("T_INJ_AP", &buf(&[(0x03, 0x09), (0x04, 0xC4)])), 5.0);
        // AVANCE (iaw16f.cs:169) : 20/2 → 10°
        assert_close(eval("AVANCE", &buf(&[(0x05, 20)])), 10.0);
        // MP2_MP8 (iaw16f.cs:170) : 250*4 → 1000 hPa
        assert_close(eval("MP2_MP8", &buf(&[(0x06, 250)])), 1000.0);
        // MT_AIR_L / MT_EAU_L (iaw16f.cs:171-172) : 65-40 → 25 °C
        assert_close(eval("MT_AIR_L", &buf(&[(0x07, 65)])), 25.0);
        assert_close(eval("MT_EAU_L", &buf(&[(0x08, 130)])), 90.0);
        // ANG_PAP0 (iaw16f.cs:173) : 100*0.4234-2.9638 → 39.3762°
        assert_close(eval("ANG_PAP0", &buf(&[(0x09, 100)])), 39.3762);
        // V_BATT (iaw16f.cs:174) : 224*0.0625 → 14.00 V
        assert_close(eval("V_BATT", &buf(&[(0x0A, 224)])), 14.0);
        // K_O2 (iaw16f.cs:175) : 128*0.002656+0.66 → 0.999968
        assert_close(eval("K_O2", &buf(&[(0x0B, 128)])), 0.999968);
        // ALFAR (iaw16f.cs:176) : identité
        assert_close(eval("ALFAR", &buf(&[(0x0C, 47)])), 47.0);
        // INTEGR/PROP (iaw16f.cs:177-178) : complément à deux
        assert_close(eval("INTEGR", &buf(&[(0x0D, 0xFF)])), -1.0);
        assert_close(eval("PROP", &buf(&[(0x0E, 0x80)])), -128.0);
        // TRIMRAM (iaw16f.cs:179) : 128 → 0, 0 → -128
        assert_close(eval("TRIMRAM", &buf(&[(0x0F, 128)])), 0.0);
        assert_close(eval("TRIMRAM", &buf(&[])), -128.0);
        // ALFAU (iaw16f.cs:180) : 0xFFFF → -1
        assert_close(eval("ALFAU", &buf(&[(0x22, 0xFF), (0x23, 0xFF)])), -1.0);
        // CONS_REG (iaw16f.cs:182) : 113*8 → 904 tr/min
        assert_close(eval("CONS_REG", &buf(&[(0x26, 113)])), 904.0);
        // OFNNTR (iaw16f.cs:183) : (120-128)*8 → -64 tr/min
        assert_close(eval("OFNNTR", &buf(&[(0x27, 120)])), -64.0);
        // DELREG (iaw16f.cs:184) : 130-128 → 2
        assert_close(eval("DELREG", &buf(&[(0x28, 130)])), 2.0);
        // ADGAIN (iaw16f.cs:189) : 0x0102 → 258
        assert_close(eval("ADGAIN", &buf(&[(0x38, 0x01), (0x39, 0x02)])), 258.0);
        // Bits d'état (iaw16f.cs:190-197)
        assert_close(eval("StaEngRun", &buf(&[(0x13, 0b0000_0010)])), 1.0);
        assert_close(eval("StaClLoop", &buf(&[(0x13, 0b0001_0000)])), 1.0);
        assert_close(eval("StaPLatchOK", &buf(&[])), 1.0); // bit 6 à 0 → OK
        assert_close(eval("StaPLatchOK", &buf(&[(0x2A, 0b0100_0000)])), 0.0);
    }

    #[test]
    fn panda_1996_is_identified() {
        // La voiture cible du projet (iaw16f.cs:19) et sa variante 4x4 (l.23).
        assert_eq!(
            IAW16F.car_model("55D0850B9449"),
            Some("Panda 1108 SPI CA ECE F2")
        );
        assert_eq!(
            IAW16F.car_model("55D0858A94C8"),
            Some("Panda 1108 4x4/4x4 ECE F2")
        );
        assert!(IAW16F.matches_iso("55D0850B9449"));
    }

    #[test]
    fn iso_and_codric_matching() {
        // Réf. iaw16f.cs:52-64
        assert!(IAW16F.matches_iso("55D085029440"));
        assert!(IAW16F.matches_iso("554C851092C8")); // Panda ECOL (v1 Form1.cs:453)
        assert!(!IAW16F.matches_iso("55318002941C")); // IAW-8F/18F
        assert!(IAW16F.matches_codric("6160206301"));
        assert!(!IAW16F.matches_codric("6160006301")); // préfixe 18F
    }

    #[test]
    fn def_tables_have_expected_sizes() {
        // Garde-fou de portage : mêmes cardinalités que iaw16f.cs.
        assert_eq!(PARAMS.len(), 31);
        assert_eq!(TESTS.len(), 8);
        assert_eq!(ADJUSTMENTS.len(), 6);
        assert_eq!(ENGINE_ERRORS.len(), 24);
        assert_eq!(IMMO_ERRORS.len(), 8);
        assert_eq!(CARS.len(), 18);
    }

    #[test]
    fn all_param_ids_are_unique() {
        let mut ids: Vec<&str> = PARAMS.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before, "id de paramètre dupliqué");
    }
}
