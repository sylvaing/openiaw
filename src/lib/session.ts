// Store de session : état UI dérivé du flux d'événements du backend.
// La réduction est une fonction pure (reduceSession) pour être testable
// sans Tauri ni composant.

import { writable, get } from "svelte/store";
import type { ErrorRow, ParamValue, SessionEvent, TestOutcome } from "./api";

export type Phase =
  | "disconnected"
  | "waiting_iso"
  | "initializing"
  | "passive_diag"
  | "replay";

export interface EcuInfo {
  ecu: string;
  ecuLong: string;
  iso: string | null;
  codric: string | null;
  carModel: string | null;
  hasImmo: boolean;
}

/** Résultat d'un test/réglage, ou "running" pendant l'exécution. */
export type RunState =
  | { kind: "running" }
  | { kind: "outcome"; outcome: TestOutcome }
  | { kind: "adjust"; ok: boolean; status: number | null };

export interface SessionState {
  phase: Phase;
  ecu: EcuInfo | null;
  /** Dernière valeur reçue par id de paramètre. */
  values: Record<string, ParamValue>;
  lastTms: number;
  engineErrors: ErrorRow[];
  immoErrors: ErrorRow[];
  /** Au moins un tableau d'erreurs a été reçu (pour l'état vide). */
  errorsReceived: boolean;
  fault: { code: string; message: string } | null;
  recording: { active: boolean; events: number };
  /** État d'exécution par id de test/réglage. */
  runs: Record<string, RunState>;
  /** Position de lecture quand un replay est chargé. */
  replay: {
    tMs: number;
    totalMs: number;
    playing: boolean;
    speed: number;
  } | null;
}

export const initialState: SessionState = {
  phase: "disconnected",
  ecu: null,
  values: {},
  lastTms: 0,
  engineErrors: [],
  immoErrors: [],
  errorsReceived: false,
  fault: null,
  recording: { active: false, events: 0 },
  runs: {},
  replay: null,
};

/** Applique un événement de session à l'état courant (pur). */
export function reduceSession(
  state: SessionState,
  event: SessionEvent,
): SessionState {
  switch (event.type) {
    case "state_changed": {
      const phase = event.state as Phase;
      return { ...state, phase, fault: phase === "disconnected" ? state.fault : state.fault };
    }
    case "connected":
      return {
        ...state,
        ecu: {
          ecu: event.ecu,
          ecuLong: event.ecu_long,
          iso: event.iso,
          codric: event.codric,
          carModel: event.car_model,
          hasImmo: event.has_immo,
        },
        fault: null,
      };
    case "live_data": {
      // Replay : chaque frame est un instantané complet — on REMPLACE,
      // pour que la marche arrière retire ce qui n'existait pas encore.
      // Live : les batches ne contiennent que les paramètres interrogés,
      // on fusionne.
      const values: Record<string, ParamValue> =
        state.phase === "replay" ? {} : { ...state.values };
      for (const v of event.values) {
        values[v.id] = v;
      }
      return { ...state, values, lastTms: event.t_ms };
    }
    case "error_table":
      return {
        ...state,
        engineErrors: event.engine,
        immoErrors: event.immo,
        errorsReceived: true,
      };
    case "test_result":
      return {
        ...state,
        runs: {
          ...state.runs,
          [event.id]: { kind: "outcome", outcome: event.outcome },
        },
      };
    case "adjustment_result":
      return {
        ...state,
        runs: {
          ...state.runs,
          [event.id]: { kind: "adjust", ok: event.ok, status: event.status },
        },
      };
    case "fault":
      return { ...state, fault: { code: event.code, message: event.message } };
    case "recording_state":
      return {
        ...state,
        recording: { active: event.active, events: event.events },
      };
    case "replay_position":
      return {
        ...state,
        replay: {
          tMs: event.t_ms,
          totalMs: event.total_ms,
          playing: event.playing,
          speed: event.speed,
        },
      };
    case "disconnected":
      return {
        ...initialState,
        fault: state.fault, // la panne reste affichée après déconnexion
      };
    default:
      return state;
  }
}

/** Store applicatif branché sur les événements. */
export const session = writable<SessionState>(initialState);

export function applySessionEvent(event: SessionEvent): void {
  session.set(reduceSession(get(session), event));
}

export function resetSession(): void {
  session.set(initialState);
}

/** Marque un test/réglage comme en cours (avant l'envoi de la commande). */
export function markRunning(id: string): void {
  session.update((s) => ({
    ...s,
    runs: { ...s.runs, [id]: { kind: "running" } },
  }));
}
