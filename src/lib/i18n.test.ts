import { describe, expect, it } from "vitest";
import { dictionaries, translate } from "./i18n";

describe("i18n", () => {
  it("les dictionnaires EN et FR ont exactement les mêmes clés", () => {
    const en = Object.keys(dictionaries.en).sort();
    const fr = Object.keys(dictionaries.fr).sort();
    expect(fr).toEqual(en);
  });

  it("aucune traduction vide (hors unités volontairement vides)", () => {
    for (const [loc, dict] of Object.entries(dictionaries)) {
      for (const [key, value] of Object.entries(dict)) {
        if (key.startsWith("unit.")) continue;
        expect(value.trim(), `${loc}:${key}`).not.toBe("");
      }
    }
  });

  it("retombe sur l'anglais puis la clé brute", () => {
    expect(translate("fr", "nav.connect")).toBe("Connexion");
    expect(translate("fr", "cle.inexistante")).toBe("cle.inexistante");
  });
});
