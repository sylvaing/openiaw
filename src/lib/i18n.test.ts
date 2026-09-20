import { describe, expect, it } from "vitest";
import {
  completeLocales,
  dictionaries,
  localeNames,
  translate,
  type Locale,
} from "./i18n";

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

  it("les langues importées n'introduisent aucune clé inconnue", () => {
    // Une clé absente d'en.json ne serait jamais lue : signe d'un import
    // désynchronisé du catalogue de référence.
    const known = new Set(Object.keys(dictionaries.en));
    for (const [loc, dict] of Object.entries(dictionaries)) {
      const unknown = Object.keys(dict).filter((k) => !known.has(k));
      expect(unknown, `clés inconnues en ${loc}`).toEqual([]);
    }
  });

  it("les langues importées traduisent le vocabulaire métier", () => {
    // Garde-fou d'import : un .resx mal analysé produirait un fichier vide
    // ou minuscule sans que rien d'autre ne le signale.
    const imported = (Object.keys(dictionaries) as Locale[]).filter(
      (loc) => !completeLocales.includes(loc),
    );
    expect(imported.length).toBe(7);
    for (const loc of imported) {
      expect(
        Object.keys(dictionaries[loc]).length,
        `${loc} : catalogue trop pauvre, import à refaire`,
      ).toBeGreaterThan(50);
    }
  });

  it("chaque langue a un nom affichable", () => {
    for (const loc of Object.keys(dictionaries)) {
      expect(localeNames[loc as Locale]?.trim()).toBeTruthy();
    }
  });

  it("retombe sur l'anglais puis la clé brute", () => {
    expect(translate("fr", "nav.connect")).toBe("Connexion");
    // L'italien ne traduit pas l'habillage : repli sur l'anglais.
    expect(translate("it", "nav.connect")).toBe(dictionaries.en["nav.connect"]);
    expect(translate("fr", "cle.inexistante")).toBe("cle.inexistante");
  });
});
