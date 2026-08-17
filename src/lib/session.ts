// Store de session : état UI dérivé du flux d'événements du backend.
// La réduction est une fonction pure (reduceSession) pour être testable
// sans Tauri ni composant.

import { writable, get } from "svelte/store";
import type { ErrorRow, ParamValue, SessionEvent } from "./api";

export type Phase =
  | "disconnected"
  | "waiting_iso"
  | "initializing"
  | "passive_diag";

export interface EcuInfo {
  ecu: string;
  ecuLong: string;
  iso: string | null;
  codric: string | null;
  carModel: string | null;
  hasImmo: boolean;
}

export interface SessionState {
  phase: Phase;
  ecu: EcuInfo | null;
  /** Dernière valeur reçue par id de paramètre. */
  values: Record<string, ParamValue>;
  lastTms: number;
  engineErrors: ErrorRow[];
  immoErrors: ErrorRow[];
  fault: { code: string; message: string } | null;
  recording: { active: boolean; events: number };
}

export const initialState: SessionState = {
  phase: "disconnected",
  ecu: null,
  values: {},
  lastTms: 0,
  engineErrors: [],
  immoErrors: [],
  fault: null,
  recording: { active: false, events: 0 },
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
      const values = { ...state.values };
      for (const v of event.values) {
        values[v.id] = v;
      }
      return { ...state, values, lastTms: event.t_ms };
    }
    case "error_table":
      return { ...state, engineErrors: event.engine, immoErrors: event.immo };
    case "fault":
      return { ...state, fault: { code: event.code, message: event.message } };
    case "recording_state":
      return {
        ...state,
        recording: { active: event.active, events: event.events },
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
