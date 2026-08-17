<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import uPlot from "uplot";
  import "uplot/dist/uPlot.min.css";
  import { catalog } from "$lib/catalog";
  import { session } from "$lib/session";
  import { graphSelection } from "$lib/selection";
  import { t, tr } from "$lib/i18n";
  import { RingBuffer } from "$lib/ring";

  const COLORS = ["#f0b429", "#4cd07d", "#5aa9ff", "#ff7a7a"];
  const CAPACITY = 6000; // ~10 min à 10 Hz

  const graphable = $derived(
    ($catalog[0]?.params ?? []).filter((p) => p.graphable),
  );

  let channels = $state<string[]>(["PERIODE", "", "", ""]);
  let container: HTMLDivElement;
  let plot: uPlot | null = null;
  let buffers: Map<string, RingBuffer> = new Map();
  let raf = 0;
  let dirty = false;

  function activeChannels(): string[] {
    return channels.filter((c) => c !== "");
  }

  function rebuildPlot() {
    plot?.destroy();
    buffers = new Map(activeChannels().map((id) => [id, new RingBuffer(CAPACITY)]));
    const series: uPlot.Series[] = [
      {},
      ...activeChannels().map((id, i) => ({
        label: tr(id),
        stroke: COLORS[i % COLORS.length],
        width: 2,
        scale: id,
      })),
    ];
    const scales: uPlot.Scales = {};
    for (const id of activeChannels()) {
      scales[id] = { auto: true };
    }
    plot = new uPlot(
      {
        width: container.clientWidth,
        height: 420,
        series,
        scales,
        axes: [{ stroke: "#8a939e" }, { stroke: "#8a939e" }],
        legend: { show: true },
      },
      [[], ...activeChannels().map(() => [])],
      container,
    );
    // Déclare les canaux au gestionnaire central de sélection (union
    // avec les cases de l'écran Paramètres et le dashboard).
    graphSelection.set(new Set(activeChannels()));
  }

  function redraw() {
    raf = 0;
    if (!plot || !dirty) return;
    dirty = false;
    const ids = activeChannels();
    if (ids.length === 0) return;
    const first = buffers.get(ids[0]);
    if (!first) return;
    const [times] = first.toArrays();
    const data: uPlot.AlignedData = [
      times,
      ...ids.map((id) => buffers.get(id)?.toArrays()[1] ?? []),
    ];
    plot.setData(data);
  }

  const unsubscribe = session.subscribe((s) => {
    if (!plot) return;
    let touched = false;
    for (const [id, buf] of buffers) {
      const v = s.values[id];
      if (v?.valid) {
        buf.push(s.lastTms / 1000, v.value);
        touched = true;
      }
    }
    if (touched) {
      dirty = true;
      if (!raf) raf = requestAnimationFrame(redraw);
    }
  });

  onMount(() => {
    rebuildPlot();
    const observer = new ResizeObserver(() => {
      plot?.setSize({ width: container.clientWidth, height: 420 });
    });
    observer.observe(container);
    return () => observer.disconnect();
  });

  onDestroy(() => {
    unsubscribe();
    if (raf) cancelAnimationFrame(raf);
    plot?.destroy();
  });
</script>

<h1>{$t("graphs.title")}</h1>

<div class="channels">
  {#each channels as _, i}
    <label>
      {$t("graphs.channel")} {i + 1}
      <select
        bind:value={channels[i]}
        onchange={rebuildPlot}
        style:border-color={channels[i] ? COLORS[i % COLORS.length] : undefined}
      >
        <option value="">{$t("graphs.none")}</option>
        {#each graphable as p (p.id)}
          <option value={p.id}>{$t(p.id)}</option>
        {/each}
      </select>
    </label>
  {/each}
</div>

<div class="plot" bind:this={container}></div>

<style>
  .channels {
    display: flex;
    gap: 1rem;
    margin-bottom: 1rem;
    flex-wrap: wrap;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    font-size: 0.85rem;
    color: #8a939e;
  }
  select {
    background: #14171c;
    color: #e6e8eb;
    border: 1px solid #2c333d;
    border-radius: 6px;
    padding: 0.35rem;
    min-width: 12rem;
  }
  .plot {
    background: #1d2229;
    border: 1px solid #2c333d;
    border-radius: 10px;
    padding: 0.5rem;
  }
  :global(.u-legend) {
    color: #e6e8eb;
  }
</style>
