<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import Gauge from "$lib/components/Gauge.svelte";
  import { session } from "$lib/session";
  import { DASHBOARD_PARAM_IDS, dashboardSelection } from "$lib/selection";
  import { t } from "$lib/i18n";

  // Tant que le dashboard est affiché, ses paramètres sont interrogés
  // (union avec les autres écrans, sans écraser leur sélection).
  onMount(() => dashboardSelection.set(new Set(DASHBOARD_PARAM_IDS)));
  onDestroy(() => dashboardSelection.set(new Set()));

  function val(id: string): number | null {
    const v = $session.values[id];
    return v?.valid ? v.value : null;
  }

  const lamps = [
    { id: "StaEngRun" },
    { id: "StaClLoop" },
    { id: "StaAirCoON" },
    { id: "StaMixACOK" },
  ];

  const throttle = $derived(val("ANG_PAP0"));
</script>

<h1>{$t("dashboard.title")}</h1>

<div class="grid">
  <Gauge label={$t("PERIODE")} unit={$t("unit.rpm")} value={val("PERIODE")} min={0} max={7000} redFrom={6000} />
  <Gauge label={$t("MT_EAU_L")} unit={$t("unit.celsius")} value={val("MT_EAU_L")} min={-40} max={130} redFrom={105} />
  <Gauge label={$t("MT_AIR_L")} unit={$t("unit.celsius")} value={val("MT_AIR_L")} min={-40} max={110} />
  <Gauge label={$t("V_BATT")} unit={$t("unit.volt")} value={val("V_BATT")} min={8} max={16} decimals={1} redFrom={15} />
  <Gauge label={$t("MP2_MP8")} unit={$t("unit.h_pa")} value={val("MP2_MP8")} min={0} max={1050} />
  <Gauge label={$t("K_O2")} unit="" value={val("K_O2")} min={0.6} max={1.4} decimals={2} />
</div>

<div class="bar-row">
  <span class="bar-label">{$t("ANG_PAP0")}</span>
  <div class="bar">
    <div
      class="fill"
      style:width="{Math.min(100, Math.max(0, ((throttle ?? 0) / 90) * 100))}%"
    ></div>
  </div>
  <span class="bar-value">
    {throttle === null ? "—" : throttle.toFixed(1)}{$t("unit.deg")}
  </span>
</div>

<div class="lamps">
  {#each lamps as lamp (lamp.id)}
    <div class="lamp" class:on={val(lamp.id) === 1}>
      {$t(lamp.id)}
    </div>
  {/each}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 0.9rem;
    max-width: 64rem;
  }
  .bar-row {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    margin-top: 1.2rem;
    max-width: 64rem;
  }
  .bar-label {
    color: #aab2bd;
    min-width: 9rem;
  }
  .bar {
    flex: 1;
    height: 14px;
    background: #2c333d;
    border-radius: 999px;
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: #f0b429;
    transition: width 120ms linear;
  }
  .bar-value {
    min-width: 4.5rem;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .lamps {
    display: flex;
    gap: 0.7rem;
    margin-top: 1.2rem;
    flex-wrap: wrap;
  }
  .lamp {
    padding: 0.35rem 0.9rem;
    border-radius: 999px;
    background: #2c333d;
    color: #6b737e;
    font-size: 0.85rem;
  }
  .lamp.on {
    background: #1e4d2e;
    color: #4cd07d;
  }
</style>
