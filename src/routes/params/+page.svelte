<script lang="ts">
  import { api } from "$lib/api";
  import { catalog } from "$lib/catalog";
  import { session } from "$lib/session";
  import { t } from "$lib/i18n";
  import { formatValue, unitKey } from "$lib/format";

  import { loadPref, savePref } from "$lib/prefs";

  // V1 : une seule famille dans le catalogue (IAW-6F/16F).
  const params = $derived($catalog[0]?.params ?? []);
  let selected = $state<Set<string>>(new Set(loadPref<string[]>("params", [])));

  // Restaure la sélection persistée sur la session en cours.
  $effect(() => {
    if ($session.phase === "passive_diag" && selected.size > 0) {
      api.selectParams([...selected]);
    }
  });

  function pushSelection() {
    savePref("params", [...selected]);
    api.selectParams([...selected]);
  }

  function toggle(id: string) {
    if (selected.has(id)) selected.delete(id);
    else selected.add(id);
    selected = new Set(selected);
    pushSelection();
  }

  function selectAll() {
    selected = new Set(params.map((p) => p.id));
    pushSelection();
  }

  function selectNone() {
    selected = new Set();
    pushSelection();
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

<div class="toolbar">
  <button class="secondary" onclick={selectAll}>{$t("params.select_all")}</button>
  <button class="secondary" onclick={selectNone}>{$t("params.select_none")}</button>
</div>

<table>
  <thead>
    <tr>
      <th></th>
      <th>{$t("params.parameter")}</th>
      <th>{$t("params.value")}</th>
      <th>{$t("params.unit")}</th>
    </tr>
  </thead>
  <tbody>
    {#each params as p (p.id)}
      <tr class:inactive={!selected.has(p.id)}>
        <td>
          <input
            type="checkbox"
            checked={selected.has(p.id)}
            onchange={() => toggle(p.id)}
          />
        </td>
        <td>{$t(p.id)}</td>
        <td class="value">{selected.has(p.id) ? display(p.id) : ""}</td>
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
