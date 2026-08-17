<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { api } from "$lib/api";
  import { catalog } from "$lib/catalog";
  import { session } from "$lib/session";
  import { t, tr } from "$lib/i18n";
  import { unitKey } from "$lib/format";

  let loadedPath = $state<string | null>(null);
  let exportedPath = $state<string | null>(null);
  let error = $state<string | null>(null);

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

  async function exportCsv() {
    if (!loadedPath) return;
    const out = await save({
      defaultPath: "openiaw-export.csv",
      filters: [{ name: "CSV", extensions: ["csv"] }],
    });
    if (!out) return;
    try {
      // Libellés de colonnes traduits, avec unité ("Régime moteur (tr/min)").
      const ids = Object.keys($session.values);
      const labels: Record<string, string> = {};
      for (const id of ids) {
        const p = $catalog[0]?.params.find((p) => p.id === id);
        const unit = p ? tr(unitKey(p)) : "";
        labels[id] = unit ? `${tr(id)} (${unit})` : tr(id);
      }
      await api.exportCsv(loadedPath, out, ids, labels);
      exportedPath = out;
    } catch (e) {
      error = String(e);
    }
  }
</script>

<h1>{$t("replay.title")}</h1>

<div class="toolbar">
  <button onclick={openCapture}>{$t("replay.open")}</button>
  {#if loadedPath && $session.phase === "replay"}
    <button class="secondary" onclick={exportCsv}>{$t("replay.export")}</button>
  {/if}
</div>
{#if error}<p class="error">{error}</p>{/if}
{#if exportedPath}
  <p class="exported">✓ {$t("replay.exported")} <code>{exportedPath}</code></p>
{/if}

{#if $session.phase === "replay"}
  <p class="muted">{$t("replay.hint")}</p>
  {#if loadedPath}<p class="muted"><code>{loadedPath}</code></p>{/if}
{:else}
  <p class="muted">{$t("replay.none")}</p>
{/if}

<style>
  .toolbar {
    display: flex;
    gap: 0.6rem;
    margin-bottom: 1rem;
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
