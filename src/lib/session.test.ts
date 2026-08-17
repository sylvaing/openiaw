import { describe, expect, it } from "vitest";
import { initialState, reduceSession } from "./session";
import type { SessionEvent } from "./api";

const connected: SessionEvent = {
  type: "connected",
  ecu: "IAW-6F/16F",
  ecu_long: "Magneti-Marelli IAW-6F/16F SPI",
  iso: "55D0850B9449",
  codric: "6160206301",
  car_model: "Panda 1108 SPI CA ECE F2",
  has_immo: true,
};

describe("reduceSession", () => {
  it("suit les transitions d'état", () => {
    let s = reduceSession(initialState, {
      type: "state_changed",
      state: "waiting_iso",
    });
    expect(s.phase).toBe("waiting_iso");
    s = reduceSession(s, { type: "state_changed", state: "passive_diag" });
    expect(s.phase).toBe("passive_diag");
  });

  it("mémorise l'identité de l'ECU à la connexion", () => {
    const s = reduceSession(initialState, connected);
    expect(s.ecu?.carModel).toBe("Panda 1108 SPI CA ECE F2");
    expect(s.ecu?.hasImmo).toBe(true);
    expect(s.fault).toBeNull();
  });

  it("fusionne les valeurs live par id", () => {
    let s = reduceSession(initialState, {
      type: "live_data",
      t_ms: 100,
      values: [{ id: "PERIODE", value: 900, valid: true }],
    });
    s = reduceSession(s, {
      type: "live_data",
      t_ms: 200,
      values: [{ id: "V_BATT", value: 14, valid: true }],
    });
    expect(s.values["PERIODE"].value).toBe(900);
    expect(s.values["V_BATT"].value).toBe(14);
    expect(s.lastTms).toBe(200);
  });

  it("en replay, chaque frame REMPLACE les valeurs (marche arrière fidèle)", () => {
    // Non-régression : en reculant dans une capture, les paramètres pas
    // encore enregistrés à cet instant doivent disparaître de l'écran.
    let s = reduceSession(initialState, {
      type: "state_changed",
      state: "replay",
    });
    s = reduceSession(s, {
      type: "live_data",
      t_ms: 5000,
      values: [
        { id: "PERIODE", value: 900, valid: true },
        { id: "V_BATT", value: 14, valid: true },
      ],
    });
    expect(Object.keys(s.values)).toHaveLength(2);
    // Seek en arrière : frame où seule la batterie était enregistrée.
    s = reduceSession(s, {
      type: "live_data",
      t_ms: 100,
      values: [{ id: "V_BATT", value: 12.5, valid: true }],
    });
    expect(s.values["PERIODE"]).toBeUndefined();
    expect(s.values["V_BATT"].value).toBe(12.5);
  });

  it("conserve la panne après déconnexion", () => {
    let s = reduceSession(initialState, {
      type: "fault",
      code: "comm_lost",
      message: "plus de réponse",
    });
    s = reduceSession(s, { type: "disconnected" });
    expect(s.phase).toBe("disconnected");
    expect(s.fault?.code).toBe("comm_lost");
    expect(s.values).toEqual({});
  });

  it("suit les résultats de tests et réglages", () => {
    let s = reduceSession(initialState, {
      type: "test_result",
      id: "FuelPump",
      outcome: { kind: "passed" },
    });
    expect(s.runs["FuelPump"]).toEqual({
      kind: "outcome",
      outcome: { kind: "passed" },
    });
    s = reduceSession(s, {
      type: "test_result",
      id: "Injector",
      outcome: { kind: "wrong_conditions" },
    });
    expect(s.runs["Injector"]).toEqual({
      kind: "outcome",
      outcome: { kind: "wrong_conditions" },
    });
    s = reduceSession(s, {
      type: "adjustment_result",
      id: "TrimSet",
      ok: true,
      status: 130,
    });
    expect(s.runs["TrimSet"]).toEqual({ kind: "adjust", ok: true, status: 130 });
  });

  it("met à jour les tableaux d'erreurs", () => {
    const s = reduceSession(initialState, {
      type: "error_table",
      t_ms: 50,
      engine: [
        { id: "ErrTPS", is_active: true, is_stored: false, reason: "ShortToGND" },
      ],
      immo: [],
    });
    expect(s.engineErrors).toHaveLength(1);
    expect(s.engineErrors[0].id).toBe("ErrTPS");
  });
});
