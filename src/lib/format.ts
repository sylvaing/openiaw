// Formatage des valeurs de paramètres pour l'affichage.

import type { CatalogParam } from "./api";

/** Formate une valeur selon les décimales du catalogue ; les booléens
 * (bits d'état) deviennent des clés yes/no à traduire par l'appelant. */
export function formatValue(param: CatalogParam, value: number): string {
  if (param.unit === "bool") {
    return value >= 0.5 ? "yes" : "no";
  }
  return value.toFixed(param.decimals);
}

/** Clé i18n de l'unité d'un paramètre. */
export function unitKey(param: CatalogParam): string {
  return `unit.${param.unit}`;
}
