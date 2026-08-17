<script lang="ts">
  import { onMount } from "svelte";
  import { page } from "$app/stores";
  import { api } from "$lib/api";
  import { applySessionEvent, session } from "$lib/session";
  import { loadCatalog } from "$lib/catalog";
  import { t } from "$lib/i18n";
  import ReplayBar from "$lib/components/ReplayBar.svelte";

  let { children } = $props();

  import { initSelectionSync } from "$lib/selection";

  onMount(() => {
    let unlisten: (() => void) | undefined;
    api.onSessionEvent(applySessionEvent).then((fn) => (unlisten = fn));
    loadCatalog();
    const stopSelectionSync = initSelectionSync();
    return () => {
      unlisten?.();
      stopSelectionSync();
    };
  });

  const tabs = [
    { href: "/", key: "nav.connect" },
    { href: "/params", key: "nav.params" },
    { href: "/graphs", key: "nav.graphs" },
    { href: "/errors", key: "nav.errors" },
    { href: "/tests", key: "nav.tests" },
    { href: "/adjust", key: "nav.adjust" },
    { href: "/dashboard", key: "nav.dashboard" },
    { href: "/replay", key: "nav.replay" },
  ];
</script>

<div class="app">
  <ReplayBar />
  <nav>
    <span class="brand">{$t("app.title")}</span>
    {#each tabs as tab}
      <a href={tab.href} class:active={$page.url.pathname === tab.href}>
        {$t(tab.key)}
      </a>
    {/each}
    <span class="status" data-phase={$session.phase}>
      {$t(`state.${$session.phase}`)}
      {#if $session.recording.active}⏺{/if}
    </span>
  </nav>
  {#if $session.fault}
    <div class="fault">⚠ {$t(`fault.${$session.fault.code}`)}</div>
  {/if}
  <main>
    {@render children()}
  </main>
</div>

<style>
  :global(body) {
    margin: 0;
    font-family:
      -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    background: #14171c;
    color: #e6e8eb;
  }
  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }
  nav {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.5rem 1rem;
    background: #1d2229;
    border-bottom: 1px solid #2c333d;
  }
  .brand {
    font-weight: 700;
    margin-right: 1rem;
    color: #f0b429;
  }
  nav a {
    color: #aab2bd;
    text-decoration: none;
    padding: 0.35rem 0.75rem;
    border-radius: 6px;
  }
  nav a.active {
    background: #2c333d;
    color: #fff;
  }
  .status {
    margin-left: auto;
    font-size: 0.85rem;
    color: #8a939e;
  }
  .status[data-phase="passive_diag"] {
    color: #4cd07d;
  }
  .fault {
    background: #7a2d2d;
    color: #ffd9d9;
    padding: 0.5rem 1rem;
  }
  main {
    flex: 1;
    overflow: auto;
    padding: 1.25rem;
  }
  :global(button) {
    background: #2c6bed;
    border: none;
    color: white;
    padding: 0.45rem 1rem;
    border-radius: 6px;
    cursor: pointer;
    font-size: 0.95rem;
  }
  :global(button:disabled) {
    background: #3a4250;
    color: #7d8590;
    cursor: default;
  }
  :global(button.secondary) {
    background: #3a4250;
  }
  :global(table) {
    border-collapse: collapse;
    width: 100%;
  }
  :global(th),
  :global(td) {
    text-align: left;
    padding: 0.35rem 0.6rem;
    border-bottom: 1px solid #2c333d;
    font-variant-numeric: tabular-nums;
  }
  :global(th) {
    color: #8a939e;
    font-weight: 600;
    font-size: 0.85rem;
  }
</style>
