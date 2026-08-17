import { describe, expect, it } from "vitest";
import { formatOutcome, formatRunState } from "./format";
import { translate } from "./i18n";

const t = (key: string) => translate("fr", key);

describe("formatOutcome / formatRunState", () => {
  it("traduit les résultats de test", () => {
    expect(formatOutcome({ kind: "passed" }, t)).toBe("RÉUSSI");
    expect(formatOutcome({ kind: "wrong_conditions" }, t)).toBe(
      "État moteur incorrect",
    );
  });

  it("injecte le code d'échec", () => {
    expect(formatOutcome({ kind: "failed", code: 187 }, t)).toBe(
      "ÉCHEC (code 187)",
    );
  });

  it("gère les états d'exécution", () => {
    expect(formatRunState(undefined, t)).toBe("");
    expect(formatRunState({ kind: "running" }, t)).toBe("en cours…");
    expect(
      formatRunState({ kind: "outcome", outcome: { kind: "timeout" } }, t),
    ).toBe("Délai dépassé");
    expect(formatRunState({ kind: "adjust", ok: true, status: 130 }, t)).toBe(
      "Appliqué",
    );
    expect(formatRunState({ kind: "adjust", ok: false, status: null }, t)).toBe(
      "Échec",
    );
  });
});
