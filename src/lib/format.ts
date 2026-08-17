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

import type { TestOutcome } from "./api";
import type { RunState } from "./session";

/** Horodatage m:ss d'une position en millisecondes. */
export function formatClock(ms: number): string {
  const s = Math.floor(ms / 1000);
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

/** Libellé d'un résultat de test, via la fonction de traduction fournie. */
export function formatOutcome(
  outcome: TestOutcome,
  t: (key: string) => string,
): string {
  if (outcome.kind === "failed") {
    return t("outcome.failed").replace("{code}", String(outcome.code));
  }
  return t(`outcome.${outcome.kind}`);
}

/** Libellé de l'état d'exécution d'un test ou réglage. */
export function formatRunState(
  run: RunState | undefined,
  t: (key: string) => string,
): string {
  if (!run) return "";
  switch (run.kind) {
    case "running":
      return t("outcome.running");
    case "outcome":
      return formatOutcome(run.outcome, t);
    case "adjust":
      return run.ok ? t("outcome.ok") : t("outcome.nok");
  }
}
