<script lang="ts">
  import { arcPath, needleAngle, polar } from "$lib/gauge";

  interface Props {
    label: string;
    unit: string;
    value: number | null;
    min: number;
    max: number;
    decimals?: number;
    /** Début de la zone rouge (optionnel). */
    redFrom?: number;
  }

  let { label, unit, value, min, max, decimals = 0, redFrom }: Props = $props();

  const CX = 70;
  const CY = 74;
  const R = 56;

  const angle = $derived(needleAngle(value ?? min, min, max));
  const tip = $derived(polar(CX, CY, R - 12, angle));
  const redStart = $derived(
    redFrom !== undefined ? needleAngle(redFrom, min, max) : null,
  );
</script>

<div class="gauge">
  <svg viewBox="0 0 140 120">
    <path d={arcPath(CX, CY, R, -210, 30)} class="track" />
    {#if redStart !== null}
      <path d={arcPath(CX, CY, R, redStart, 30)} class="red" />
    {/if}
    <line x1={CX} y1={CY} x2={tip.x} y2={tip.y} class="needle" />
    <circle cx={CX} cy={CY} r="4" class="hub" />
    <text x={CX} y={CY + 24} class="value">
      {value === null ? "—" : value.toFixed(decimals)}
    </text>
    <text x={CX} y={CY + 38} class="unit">{unit}</text>
  </svg>
  <div class="label">{label}</div>
</div>

<style>
  .gauge {
    display: flex;
    flex-direction: column;
    align-items: center;
    background: #1d2229;
    border: 1px solid #2c333d;
    border-radius: 10px;
    padding: 0.6rem;
  }
  svg {
    width: 100%;
    max-width: 190px;
  }
  .track {
    fill: none;
    stroke: #2c333d;
    stroke-width: 8;
    stroke-linecap: round;
  }
  .red {
    fill: none;
    stroke: #b33636;
    stroke-width: 8;
    stroke-linecap: round;
  }
  .needle {
    stroke: #f0b429;
    stroke-width: 3;
    stroke-linecap: round;
  }
  .hub {
    fill: #f0b429;
  }
  .value {
    fill: #e6e8eb;
    font-size: 18px;
    font-weight: 700;
    text-anchor: middle;
    font-variant-numeric: tabular-nums;
  }
  .unit {
    fill: #8a939e;
    font-size: 10px;
    text-anchor: middle;
  }
  .label {
    color: #aab2bd;
    font-size: 0.85rem;
    margin-top: 0.25rem;
    text-align: center;
  }
</style>
