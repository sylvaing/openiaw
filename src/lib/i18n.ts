// i18n minimaliste : dictionnaires plats, clés partagées avec les ids
// d'iaw-core (PERIODE, ErrTPS…). Un test vitest garantit la parité des clés
// entre EN et FR, et vérifie que les langues importées ne contiennent que
// des clés connues.
//
// EN et FR sont complets. Les sept autres langues viennent des catalogues
// d'IAW-Scan 2 (voir THIRD-PARTY-NOTICES.md) : elles ne couvrent que le
// vocabulaire métier, l'habillage de l'interface retombe sur l'anglais.

import { writable, derived, get } from "svelte/store";
import en from "./messages/en.json";
import fr from "./messages/fr.json";
import de from "./messages/de.json";
import hr from "./messages/hr.json";
import it from "./messages/it.json";
import nl from "./messages/nl.json";
import pl from "./messages/pl.json";
import pt from "./messages/pt.json";
import sr from "./messages/sr.json";

export type Locale = "en" | "fr" | "de" | "hr" | "it" | "nl" | "pl" | "pt" | "sr";

export const dictionaries: Record<Locale, Record<string, string>> = {
  en,
  fr,
  de,
  hr,
  it,
  nl,
  pl,
  pt,
  sr,
};

/** Langues complètes : tout le texte de l'interface y est traduit. */
export const completeLocales: Locale[] = ["en", "fr"];

/** Nom de chaque langue dans sa propre langue (pour un futur sélecteur). */
export const localeNames: Record<Locale, string> = {
  en: "English",
  fr: "Français",
  de: "Deutsch",
  hr: "Hrvatski",
  it: "Italiano",
  nl: "Nederlands",
  pl: "Polski",
  pt: "Português",
  sr: "Srpski",
};

function detectLocale(): Locale {
  if (typeof navigator === "undefined") return "en";
  // `navigator.language` vaut "fr", "fr-FR", "pt-BR"… : seul le préfixe compte.
  const prefix = navigator.language.split("-")[0];
  return prefix in dictionaries ? (prefix as Locale) : "en";
}

export const locale = writable<Locale>(detectLocale());

/** Traduit une clé ; retombe sur l'anglais puis sur la clé brute. */
export function translate(loc: Locale, key: string): string {
  return dictionaries[loc][key] ?? dictionaries.en[key] ?? key;
}

/** Store réactif : `$t("nav.connect")`. */
export const t = derived(locale, (loc) => (key: string) => translate(loc, key));

/** Accès hors composant (tests, formatage). */
export function tr(key: string): string {
  return translate(get(locale), key);
}
