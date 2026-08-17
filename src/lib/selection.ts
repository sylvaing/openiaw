// Gestionnaire central de la sélection de paramètres interrogés.
//
// Chaque écran déclare ses besoins (cases cochées, canaux de graphe,
// jauges du dashboard) ; l'union est poussée à la session. Aucun écran
// n'écrase plus la sélection des autres.

import { derived, writable } from "svelte/store";
import { api } from "./api";
import { loadPref, savePref } from "./prefs";
import { session } from "./session";

/** Cases cochées de l'écran Paramètres (persistées). */
export const paramsSelection = writable<Set<string>>(
  new Set(loadPref<string[]>("params", [])),
);

/** Canaux actifs de l'écran Graphes. */
export const graphSelection = writable<Set<string>>(new Set());

/** Besoins du Dashboard (renseignés quand l'écran est affiché). */
export const dashboardSelection = writable<Set<string>>(new Set());

/** Paramètres qu'affiche le dashboard 16F. */
export const DASHBOARD_PARAM_IDS = [
  "PERIODE",
  "MT_EAU_L",
  "MT_AIR_L",
  "V_BATT",
  "MP2_MP8",
  "K_O2",
  "ANG_PAP0",
  "StaEngRun",
  "StaClLoop",
  "StaAirCoON",
  "StaMixACOK",
];

/** Union ordonnée et dédupliquée de plusieurs ensembles d'ids. */
export function unionSelection(...sets: Set<string>[]): string[] {
  const out = new Set<string>();
  for (const set of sets) {
    for (const id of set) {
      out.add(id);
    }
  }
  return [...out];
}

const union = derived(
  [paramsSelection, graphSelection, dashboardSelection],
  ([params, graphs, dashboard]) => unionSelection(params, graphs, dashboard),
);

/** Synchronise l'union avec la session (à appeler une fois, au layout).
 * Persiste aussi les cases cochées. Retourne la fonction de nettoyage. */
export function initSelectionSync(): () => void {
  let lastPushed = "";
  const unsubPersist = paramsSelection.subscribe((set) =>
    savePref("params", [...set]),
  );
  const combined = derived([union, session], ([ids, s]) => ({
    ids,
    phase: s.phase,
  }));
  const unsubPush = combined.subscribe(({ ids, phase }) => {
    if (phase !== "passive_diag") {
      lastPushed = ""; // re-poussera à la prochaine connexion
      return;
    }
    const key = ids.join(",");
    if (key !== lastPushed) {
      lastPushed = key;
      api.selectParams(ids).catch(() => {});
    }
  });
  return () => {
    unsubPersist();
    unsubPush();
  };
}
