<script lang="ts">
  import { api } from "$lib/api";
  import { catalog } from "$lib/catalog";
  import { markRunning, session } from "$lib/session";
  import { t } from "$lib/i18n";
  import { formatRunState } from "$lib/format";

  const adjustments = $derived($catalog[0]?.adjustments ?? []);
  let confirming = $state<string | null>(null);
  let values = $state<Record<string, number>>({});
  const anyRunning = $derived(
    Object.values($session.runs).some((r) => r.kind === "running"),
  );

  function run(id: string, kind: string) {
    if (confirming !== id) {
      confirming = id;
      setTimeout(() => {
        if (confirming === id) confirming = null;
      }, 4000);
      return;
    }
    confirming = null;
    markRunning(id);
    api.runAdjustment(id, kind === "one_byte" ? (values[id] ?? 128) : null);
  }

  function statusOf(id: string): string {
    const run = $session.runs[id];
    if (run?.kind === "adjust" && run.status !== null) {
      return ` (${$t("adjust.previous")} : ${run.status})`;
    }
    return "";
  }
</script>

<h1>{$t("adjust.title")}</h1>

{#if $session.phase !== "passive_diag"}
  <p class="muted">{$t("state.disconnected")}</p>
{:else}
  <p class="warn">⚠ {$t("adjust.hint")}</p>
  <table>
    <thead>
      <tr>
        <th>{$t("adjust.adjustment")}</th>
        <th>{$t("adjust.value")}</th>
        <th>{$t("tests.result")}</th>
        <th></th>
      </tr>
    </thead>
    <tbody>
      {#each adjustments as adj (adj.id)}
        <tr>
          <td>{$t(adj.id)}</td>
          <td>
            {#if adj.kind === "one_byte"}
              <input
                type="number"
                min="0"
                max="255"
                bind:value={values[adj.id]}
                placeholder="128"
              />
            {:else}
              —
            {/if}
          </td>
          <td class="result">
            {formatRunState($session.runs[adj.id], $t)}{statusOf(adj.id)}
          </td>
          <td>
            <button
              class={confirming === adj.id ? "danger" : "secondary"}
              disabled={anyRunning}
              onclick={() => run(adj.id, adj.kind)}
            >
              {confirming === adj.id ? $t("adjust.confirm") : $t("adjust.run")}
            </button>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

<style>
  .muted {
    color: #8a939e;
  }
  .warn {
    color: #ffce6b;
  }
  .result {
    font-weight: 600;
    min-width: 9rem;
  }
  input {
    width: 5rem;
    background: #14171c;
    color: #e6e8eb;
    border: 1px solid #2c333d;
    border-radius: 6px;
    padding: 0.3rem;
  }
</style>
