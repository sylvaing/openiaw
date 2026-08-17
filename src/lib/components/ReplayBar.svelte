<script lang="ts">
  // Barre de transport du replay, affichée au-dessus des onglets et
  // visible en permanence pendant un replay : navigation temporelle et
  // pause accessibles depuis n'importe quel écran.
  import { api } from "$lib/api";
  import { session } from "$lib/session";
  import { t } from "$lib/i18n";
  import { formatClock } from "$lib/format";

  const replay = $derived($session.replay);
  const speeds = [0.5, 1, 2, 4, 10];

  function togglePlay() {
    api.replayCtl($session.replay?.playing ? "pause" : "play");
  }

  function seek(event: Event) {
    api.replayCtl("seek", Number((event.target as HTMLInputElement).value));
  }

  function setSpeed(event: Event) {
    api.replayCtl("speed", Number((event.target as HTMLSelectElement).value));
  }
</script>

{#if replay && $session.phase === "replay"}
  <div class="replay-bar">
    <span class="tag">▶ {$t("nav.replay")}</span>
    <button onclick={togglePlay}>
      {replay.playing ? "⏸" : "▶"}
    </button>
    <span class="time">{formatClock(replay.tMs)}</span>
    <input
      type="range"
      min="0"
      max={replay.totalMs}
      value={replay.tMs}
      oninput={seek}
    />
    <span class="time">{formatClock(replay.totalMs)}</span>
    <select value={String(replay.speed)} onchange={setSpeed}>
      {#each speeds as s}
        <option value={String(s)}>×{s}</option>
      {/each}
    </select>
  </div>
{/if}

<style>
  .replay-bar {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0.45rem 1rem;
    background: #23202c;
    border-bottom: 1px solid #4a3f63;
  }
  .tag {
    color: #b9a7e8;
    font-size: 0.85rem;
    font-weight: 600;
    white-space: nowrap;
  }
  button {
    padding: 0.25rem 0.7rem;
    background: #6a51b2;
  }
  input[type="range"] {
    flex: 1;
    accent-color: #b9a7e8;
  }
  .time {
    font-variant-numeric: tabular-nums;
    color: #aab2bd;
    min-width: 3rem;
    text-align: center;
    font-size: 0.9rem;
  }
  select {
    background: #14171c;
    color: #e6e8eb;
    border: 1px solid #4a3f63;
    border-radius: 6px;
    padding: 0.25rem;
  }
</style>
