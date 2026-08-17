// Pont typé vers les commandes et événements du backend Tauri.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface PortInfo {
  name: string;
  usb: [number, number] | null;
  is_ftdi: boolean;
}

export type ConnectionSource =
  | { kind: "serial"; port: string }
  | { kind: "simulation" };

// Événements émis par la session (miroir de SessionEvent côté Rust).
export type SessionEvent =
  | { type: "state_changed"; state: string }
  | {
      type: "connected";
      ecu: string;
      ecu_long: string;
      iso: string | null;
      codric: string | null;
      car_model: string | null;
      has_immo: boolean;
    }
  | { type: "live_data"; t_ms: number; values: ParamValue[] }
  | { type: "error_table"; t_ms: number; engine: ErrorRow[]; immo: ErrorRow[] }
  | { type: "test_result"; id: string; outcome: TestOutcome }
  | {
      type: "adjustment_result";
      id: string;
      ok: boolean;
      status: number | null;
    }
  | { type: "recording_state"; active: boolean; events: number }
  | {
      type: "replay_position";
      t_ms: number;
      total_ms: number;
      playing: boolean;
      speed: number;
    }
  | { type: "fault"; code: string; message: string }
  | { type: "disconnected" };

export interface ParamValue {
  id: string;
  value: number;
  valid: boolean;
}

export interface ErrorRow {
  id: string;
  is_active: boolean;
  is_stored: boolean;
  reason: string;
}

export type TestOutcome =
  | { kind: "passed" }
  | { kind: "failed"; code: number }
  | { kind: "timeout" }
  | { kind: "init_failed" }
  | { kind: "wrong_conditions" };

// Catalogue ECU sérialisé depuis iaw-core (defs statiques).
export interface EcuCatalogEntry {
  family: string;
  name: string;
  long_name: string;
  params: CatalogParam[];
  tests: CatalogTest[];
  adjustments: CatalogAdjust[];
}

export interface CatalogParam {
  id: string;
  unit: string;
  decimals: number;
  requests: number[];
  graphable: boolean;
}

export interface CatalogTest {
  id: string;
  engine_running: boolean;
  timeout_s: number;
}

export interface CatalogAdjust {
  id: string;
  kind: string;
}

export const api = {
  listSerialPorts: () => invoke<PortInfo[]>("list_serial_ports"),
  getEcuCatalog: () => invoke<EcuCatalogEntry[]>("get_ecu_catalog"),
  connect: (source: ConnectionSource) => invoke<void>("connect", { source }),
  disconnect: () => invoke<void>("disconnect"),
  selectParams: (ids: string[]) => invoke<void>("select_params", { ids }),
  setQueryErrors: (enabled: boolean) =>
    invoke<void>("set_query_errors", { enabled }),
  runTest: (id: string) => invoke<void>("run_test", { id }),
  clearCodes: () => invoke<void>("clear_codes"),
  runAdjustment: (id: string, value: number | null) =>
    invoke<void>("run_adjustment", { id, value }),
  startRecording: (path: string) => invoke<void>("start_recording", { path }),
  stopRecording: () => invoke<void>("stop_recording"),
  onSessionEvent: (handler: (e: SessionEvent) => void): Promise<UnlistenFn> =>
    listen<SessionEvent>("session-event", (event) => handler(event.payload)),
  loadReplay: (path: string) => invoke<void>("load_replay", { path }),
  replayCtl: (action: string, value?: number) =>
    invoke<void>("replay_ctl", { action, value: value ?? null }),
  exportCsv: (
    logPath: string,
    outPath: string,
    paramIds: string[],
    labels: Record<string, string>,
  ) => invoke<void>("export_csv", { logPath, outPath, paramIds, labels }),
  setLogLevel: (level: string) => invoke<void>("set_log_level", { level }),
  openLogsFolder: () => invoke<void>("open_logs_folder"),
  /** Exporte les logs en ZIP sur le Bureau ; retourne le chemin créé. */
  exportLogsZip: () => invoke<string>("export_logs_zip"),
};
