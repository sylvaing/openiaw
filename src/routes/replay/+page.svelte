<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { api } from "$lib/api";
  import { session } from "$lib/session";
  import { t } from "$lib/i18n";

  let loadedPath = $state<string | null>(null);
  let exportedPath = $state<string | null>(null);
  let error = $state<string | null>(null);

  const replay = $derived($session.replay);
  const speeds = [0.5, 1, 2, 4, 10];

  async function openCapture() {
    error = null;
    const path = await open({
      multiple: false,
      filters: [{ name: "Capture OpenIAW", extensions: ["jsonl"] }],
    });
    if (typeof path !== "string") return;
    try {
      await api.loadReplay(path);
      loadedPath = path;
      exportedPath = null;
    } catch (e) {
      error = String(e);
    }
  }

  function togglePlay() {
    api.replayCtl(replay?.playing ? "pause" : "play");
  }

  function seek(event: Event) {
    const value = Number((event.target as HTMLInputElement).value);
    api.replayCtl("seek", value);
  }

  function setSpeed(event: Event) {
    api.replayCtl("speed", Number((event.target as HTMLSelectElement).value));
  }

  async function exportCsv() {
    if (!loadedPath) return;
    const out = await save({
      defaultPath: "openiaw-export.csv",
      filters: [{ name: "CSV", extensions: ["csv"] }],
    });
    if (!out) return;
    try {
      await api.exportCsv(loadedPath, out, Object.keys($session.values));
      exportedPath = out;
    } catch (e) {
      error = String(e);
    }
  }

  function fmtTime(ms: number): string {
    const s = Math.floor(ms / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  }
</script>

<h1>{$t("replay.title")}</h1>

<div class="toolbar">
  <button onclick={openCapture}>{$t("replay.open")}</button>
  {#if loadedPath && replay}
    <button class="secondary" onclick={exportCsv}>{$t("replay.export")}</button>
  {/if}
</div>
{#if error}<p class="error">{error}</p>{/if}
{#if exportedPath}
  <p class="exported">✓ {$t("replay.exported")} <code>{exportedPath}</code></p>
{/if}

{#if replay && $session.phase === "replay"}
  <section class="card">
    <div class="transport">
      <button onclick={togglePlay}>
        {replay.playing ? "⏸ " + $t("replay.pause") : "▶ " + $t("replay.play")}
      </button>
      <span class="time">{fmtTime(replay.tMs)}</span>
      <input
        type="range"
        min="0"
        max={replay.totalMs}
        value={replay.tMs}
        oninput={seek}
      />
      <span class="time">{fmtTime(replay.totalMs)}</span>
      <label>
        {$t("replay.speed")}
        <select value={String(replay.speed)} onchange={setSpeed}>
          {#each speeds as s}
            <option value={String(s)}>×{s}</option>
          {/each}
        </select>
      </label>
    </div>
    <p class="muted">{$t("replay.hint")}</p>
    {#if loadedPath}<p class="muted"><code>{loadedPath}</code></p>{/if}
  </section>
{:else}
  <p class="muted">{$t("replay.none")}</p>
{/if}

<style>
  .toolbar {
    display: flex;
    gap: 0.6rem;
    margin-bottom: 1rem;
  }
  .card {
    background: #1d2229;
    border: 1px solid #2c333d;
    border-radius: 10px;
    padding: 1rem;
    max-width: 46rem;
  }
  .transport {
    display: flex;
    align-items: center;
    gap: 0.7rem;
  }
  input[type="range"] {
    flex: 1;
    accent-color: #f0b429;
  }
  .time {
    font-variant-numeric: tabular-nums;
    color: #aab2bd;
    min-width: 3rem;
  }
  label {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    color: #8a939e;
    font-size: 0.85rem;
  }
  select {
    background: #14171c;
    color: #e6e8eb;
    border: 1px solid #2c333d;
    border-radius: 6px;
    padding: 0.3rem;
  }
  .muted {
    color: #8a939e;
  }
  .error {
    color: #ff8484;
  }
  .exported {
    color: #4cd07d;
    word-break: break-all;
  }
</style>
