<script lang="ts">
  import { api, type ErrorRow } from "$lib/api";
  import { markRunning, session } from "$lib/session";
  import { t } from "$lib/i18n";
  import { formatRunState } from "$lib/format";

  let confirming = $state(false);

  const clearRun = $derived($session.runs["ClearCodes"]);
  const hasErrors = $derived(
    $session.engineErrors.length > 0 || $session.immoErrors.length > 0,
  );

  function clearCodes() {
    if (!confirming) {
      confirming = true;
      setTimeout(() => (confirming = false), 4000);
      return;
    }
    confirming = false;
    markRunning("ClearCodes");
    api.clearCodes();
  }
</script>

{#snippet errorTable(rows: ErrorRow[], title: string)}
  {#if rows.length > 0}
    <h2>{title}</h2>
    <table>
      <thead>
        <tr>
          <th>{$t("errors.fault")}</th>
          <th>{$t("errors.state")}</th>
          <th>{$t("errors.cause")}</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as row (row.id)}
          <tr>
            <td>{$t(row.id)}</td>
            <td>
              {#if row.is_active}<span class="badge active">{$t("errors.active")}</span>{/if}
              {#if row.is_stored}<span class="badge stored">{$t("errors.stored")}</span>{/if}
            </td>
            <td>{row.reason ? $t(row.reason) : "—"}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
{/snippet}

<h1>{$t("errors.title")}</h1>

{#if $session.phase !== "passive_diag"}
  <p class="muted">{$t("state.disconnected")}</p>
{:else if !hasErrors}
  <p class="muted">
    {$session.errorsReceived ? $t("errors.none") : "…"}
  </p>
{:else}
  {@render errorTable($session.engineErrors, $t("errors.engine"))}
  {@render errorTable($session.immoErrors, $t("errors.immo"))}
{/if}

{#if $session.phase === "passive_diag"}
  <div class="actions">
    <button
      class={confirming ? "danger" : "secondary"}
      onclick={clearCodes}
      disabled={clearRun?.kind === "running"}
    >
      {confirming ? $t("errors.clear_confirm") : $t("errors.clear")}
    </button>
    <span class="result">{formatRunState(clearRun, $t)}</span>
  </div>
  <p class="muted">{$t("errors.clear_hint")}</p>
{/if}

<style>
  h2 {
    font-size: 1rem;
    color: #8a939e;
    margin: 1.25rem 0 0.5rem;
  }
  .badge {
    display: inline-block;
    padding: 0.1rem 0.5rem;
    border-radius: 999px;
    font-size: 0.78rem;
    margin-right: 0.3rem;
  }
  .badge.active {
    background: #7a2d2d;
    color: #ffd9d9;
  }
  .badge.stored {
    background: #6b5b1e;
    color: #ffedb0;
  }
  .actions {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    margin-top: 1.5rem;
  }
  :global(button.danger) {
    background: #b33636;
  }
  .muted {
    color: #8a939e;
  }
  .result {
    font-weight: 600;
  }
</style>
