<script lang="ts">
  import { onMount } from "svelte";
  import { api, type PortInfo } from "$lib/api";
  import { session } from "$lib/session";
  import { t } from "$lib/i18n";

  let ports = $state<PortInfo[]>([]);
  let selectedPort = $state<string>("");
  let simulation = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function refreshPorts() {
    ports = await api.listSerialPorts();
    const ftdi = ports.find((p) => p.is_ftdi);
    if (!selectedPort && ftdi) selectedPort = ftdi.name;
    else if (!selectedPort && ports.length > 0) selectedPort = ports[0].name;
  }

  onMount(refreshPorts);

  async function connect() {
    error = null;
    busy = true;
    try {
      await api.connect(
        simulation
          ? { kind: "simulation" }
          : { kind: "serial", port: selectedPort },
      );
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function disconnect() {
    busy = true;
    try {
      await api.disconnect();
    } finally {
      busy = false;
    }
  }

  const connectedInfo = $derived($session.ecu);
  const isIdle = $derived($session.phase === "disconnected");
</script>

<h1>{$t("connect.title")}</h1>

{#if isIdle}
  <section class="card">
    <label class="sim">
      <input type="checkbox" bind:checked={simulation} />
      {$t("connect.simulation")}
    </label>

    {#if !simulation}
      <div class="port-row">
        <label for="port">{$t("connect.port")}</label>
        <select id="port" bind:value={selectedPort}>
          {#if ports.length === 0}
            <option value="" disabled>{$t("connect.no_ports")}</option>
          {/if}
          {#each ports as p}
            <option value={p.name}>
              {p.name}{p.is_ftdi ? " ✓ FTDI" : ""}
            </option>
          {/each}
        </select>
        <button class="secondary" onclick={refreshPorts}>
          {$t("connect.refresh")}
        </button>
      </div>
      <p class="hint">{$t("connect.hint_ignition")}</p>
    {/if}

    <button
      onclick={connect}
      disabled={busy || (!simulation && !selectedPort)}
    >
      {$t("connect.connect")}
    </button>
    {#if error}<p class="error">{error}</p>{/if}
  </section>
{:else}
  <section class="card">
    {#if connectedInfo}
      <table class="identity">
        <tbody>
          <tr>
            <th>{$t("connect.ecu")}</th>
            <td>{connectedInfo.ecu} — {connectedInfo.ecuLong}</td>
          </tr>
          <tr>
            <th>{$t("connect.car")}</th>
            <td>{connectedInfo.carModel ?? "—"}</td>
          </tr>
          <tr>
            <th>{$t("connect.iso")}</th>
            <td>{connectedInfo.iso ?? "—"}</td>
          </tr>
          <tr>
            <th>{$t("connect.codric")}</th>
            <td>{connectedInfo.codric ?? "—"}</td>
          </tr>
          <tr>
            <th>{$t("connect.immo")}</th>
            <td>
              {connectedInfo.hasImmo
                ? $t("connect.immo_present")
                : $t("connect.immo_absent")}
            </td>
          </tr>
        </tbody>
      </table>
    {/if}
    <button class="secondary" onclick={disconnect} disabled={busy}>
      {$t("connect.disconnect")}
    </button>
  </section>
{/if}

<style>
  .card {
    background: #1d2229;
    border: 1px solid #2c333d;
    border-radius: 10px;
    padding: 1.25rem;
    max-width: 34rem;
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }
  .port-row {
    display: flex;
    align-items: center;
    gap: 0.6rem;
  }
  select {
    flex: 1;
    background: #14171c;
    color: #e6e8eb;
    border: 1px solid #2c333d;
    border-radius: 6px;
    padding: 0.4rem;
  }
  .hint {
    color: #8a939e;
    font-size: 0.9rem;
    margin: 0;
  }
  .error {
    color: #ff8484;
    margin: 0;
  }
  .identity th {
    width: 12rem;
  }
</style>
