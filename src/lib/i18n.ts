// i18n minimaliste : dictionnaires plats EN/FR, clés partagées avec les
// ids d'iaw-core (PERIODE, ErrTPS…). Un test vitest garantit la parité
// des clés entre les langues.

import { writable, derived, get } from "svelte/store";
import en from "./messages/en.json";
import fr from "./messages/fr.json";

export type Locale = "en" | "fr";

export const dictionaries: Record<Locale, Record<string, string>> = {
  en,
  fr,
};

function detectLocale(): Locale {
  if (typeof navigator !== "undefined" && navigator.language.startsWith("fr")) {
    return "fr";
  }
  return "en";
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
