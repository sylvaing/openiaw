import { beforeEach, describe, expect, it } from "vitest";
import { loadPref, savePref } from "./prefs";

// localStorage factice pour l'environnement node.
const store = new Map<string, string>();
beforeEach(() => {
  store.clear();
  globalThis.localStorage = {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => void store.set(k, v),
    removeItem: (k: string) => void store.delete(k),
    clear: () => store.clear(),
    key: () => null,
    length: 0,
  } as Storage;
});

describe("prefs", () => {
  it("fait l'aller-retour de valeurs JSON", () => {
    savePref("params", ["PERIODE", "V_BATT"]);
    expect(loadPref<string[]>("params", [])).toEqual(["PERIODE", "V_BATT"]);
  });

  it("retourne le défaut si absent ou corrompu", () => {
    expect(loadPref("inconnu", "def")).toBe("def");
    store.set("openiaw.casse", "{pas du json");
    expect(loadPref("casse", 42)).toBe(42);
  });
});
