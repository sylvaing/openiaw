<script lang="ts">
  import { api } from "$lib/api";
  import { catalog } from "$lib/catalog";
  import { markRunning, session } from "$lib/session";
  import { t } from "$lib/i18n";
  import { formatRunState } from "$lib/format";

  const tests = $derived($catalog[0]?.tests ?? []);
  let confirming = $state<string | null>(null);
  const anyRunning = $derived(
    Object.values($session.runs).some((r) => r.kind === "running"),
  );

  function run(id: string) {
    if (confirming !== id) {
      confirming = id;
      setTimeout(() => {
        if (confirming === id) confirming = null;
      }, 4000);
      return;
    }
    confirming = null;
    markRunning(id);
    api.runTest(id);
  }
</script>

<h1>{$t("tests.title")}</h1>

{#if $session.phase !== "passive_diag"}
  <p class="muted">{$t("state.disconnected")}</p>
{:else}
  <p class="muted">{$t("tests.hint")}</p>
  <table>
    <thead>
      <tr>
        <th>{$t("tests.test")}</th>
        <th>{$t("tests.duration")}</th>
        <th>{$t("tests.engine")}</th>
        <th>{$t("tests.result")}</th>
        <th></th>
      </tr>
    </thead>
    <tbody>
      {#each tests as test (test.id)}
        <tr>
          <td>{$t(test.id)}</td>
          <td>{test.timeout_s} {$t("tests.seconds")}</td>
          <td>
            {test.engine_running ? $t("tests.engine_on") : $t("tests.engine_off")}
          </td>
          <td class="result">{formatRunState($session.runs[test.id], $t)}</td>
          <td>
            <button
              class={confirming === test.id ? "danger" : "secondary"}
              disabled={anyRunning}
              onclick={() => run(test.id)}
            >
              {confirming === test.id ? $t("tests.confirm") : $t("tests.run")}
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
  .result {
    font-weight: 600;
    min-width: 9rem;
  }
</style>
