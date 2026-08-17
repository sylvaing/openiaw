<script lang="ts">
  import { catalog } from "$lib/catalog";
  import { session } from "$lib/session";
  import { paramsSelection } from "$lib/selection";
  import { t } from "$lib/i18n";
  import { formatValue, unitKey } from "$lib/format";

  // V1 : une seule famille dans le catalogue (IAW-6F/16F).
  const params = $derived($catalog[0]?.params ?? []);
  const inReplay = $derived($session.phase === "replay");

  function toggle(id: string) {
    paramsSelection.update((set) => {
      const next = new Set(set);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function selectAll() {
    paramsSelection.set(new Set(params.map((p) => p.id)));
  }

  function selectNone() {
    paramsSelection.set(new Set());
  }

  // En replay : une ligne est visible si la capture a la valeur à cet
  // instant. En live : si elle est cochée.
  function rowActive(id: string): boolean {
    return inReplay ? id in $session.values : $paramsSelection.has(id);
  }

  function display(id: string): string {
    const p = params.find((p) => p.id === id);
    const v = $session.values[id];
    if (!p || !v) return "";
    if (!v.valid) return "#ERR";
    const s = formatValue(p, v.value);
    return s === "yes" ? $t("yes") : s === "no" ? $t("no") : s;
  }
</script>

<h1>{$t("params.title")}</h1>

{#if !inReplay}
  <div class="toolbar">
    <button class="secondary" onclick={selectAll}>{$t("params.select_all")}</button>
    <button class="secondary" onclick={selectNone}>{$t("params.select_none")}</button>
  </div>
{/if}

<table>
  <thead>
    <tr>
      {#if !inReplay}<th></th>{/if}
      <th>{$t("params.parameter")}</th>
      <th>{$t("params.value")}</th>
      <th>{$t("params.unit")}</th>
    </tr>
  </thead>
  <tbody>
    {#each params as p (p.id)}
      <tr class:inactive={!rowActive(p.id)}>
        {#if !inReplay}
          <td>
            <input
              type="checkbox"
              checked={$paramsSelection.has(p.id)}
              onchange={() => toggle(p.id)}
            />
          </td>
        {/if}
        <td>{$t(p.id)}</td>
        <td class="value">{rowActive(p.id) ? display(p.id) : ""}</td>
        <td>{$t(unitKey(p))}</td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .toolbar {
    display: flex;
    gap: 0.6rem;
    margin-bottom: 1rem;
  }
  tr.inactive {
    color: #6b737e;
  }
  .value {
    min-width: 6rem;
    font-weight: 600;
  }
</style>
