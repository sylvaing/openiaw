import { describe, expect, it } from "vitest";
import { unionSelection, DASHBOARD_PARAM_IDS } from "./selection";

describe("unionSelection", () => {
  it("fusionne sans doublon les besoins des écrans", () => {
    // Non-régression : l'écran Graphes écrasait la sélection des autres.
    const params = new Set(["V_BATT", "PERIODE"]);
    const graphs = new Set(["PERIODE", "MT_EAU_L"]);
    const dash = new Set(["PERIODE", "K_O2"]);
    const union = unionSelection(params, graphs, dash);
    expect(union.sort()).toEqual(["K_O2", "MT_EAU_L", "PERIODE", "V_BATT"]);
  });

  it("gère les ensembles vides", () => {
    expect(unionSelection(new Set(), new Set())).toEqual([]);
  });

  it("le dashboard déclare tous ses paramètres de jauges et voyants", () => {
    for (const id of ["PERIODE", "MT_EAU_L", "V_BATT", "StaEngRun"]) {
      expect(DASHBOARD_PARAM_IDS).toContain(id);
    }
  });
});
