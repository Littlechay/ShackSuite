<!--
  Which Hamlib the server uses: the rigctld programs found on this computer (Hamlib's own,
  the copy WSJT-X and WS carry, ones the Shack Suite installed), and on Windows, installing a
  Hamlib release from GitHub.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import type { HamlibInfo, HamlibRelease, RigctldInfo } from "@shacksuite/ui";
  import { app } from "./state.svelte";

  let {
    chosen,
    onUse,
    onInstalled,
  }: {
    /** The rigctld path in the settings being edited. */
    chosen: string;
    /** Puts a found rigctld in the settings (saved with the rest). */
    onUse: (path: string) => void;
    /** A release was installed: the server has already switched to it and saved. */
    onInstalled: () => void;
  } = $props();

  let info = $state<HamlibInfo | null>(null);
  let problem = $state<string | null>(null);
  let releases = $state<HamlibRelease[] | null>(null);
  let version = $state("");
  let working = $state<"releases" | "install" | null>(null);

  async function load() {
    try {
      info = await app.api.getHamlib();
      problem = null;
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    if (app.connected) untrack(() => void load());
  });

  async function loadReleases() {
    working = "releases";
    problem = null;
    try {
      releases = (await app.api.getHamlibReleases()).filter((r) => r.download);
      version = releases.find((r) => !r.prerelease)?.version ?? releases[0]?.version ?? "";
      if (releases.length === 0) problem = "GitHub lists no Hamlib builds for this computer.";
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      working = null;
    }
  }

  async function install() {
    if (!version) return;
    working = "install";
    problem = null;
    try {
      info = await app.api.installHamlib(version);
      releases = null;
      app.showNotice(`Hamlib ${version} is installed, and the radio now uses it.`);
      onInstalled();
    } catch (e) {
      problem = e instanceof Error ? e.message : String(e);
    } finally {
      working = null;
    }
  }

  const SOURCES: Record<RigctldInfo["source"], string> = {
    configured: "Chosen in the settings",
    installed: "Installed by the Shack Suite",
    path: "On the PATH",
    hamlib: "Hamlib's own install",
    wsjtx: "WSJT-X's or WS's copy",
  };

  const megabytes = (bytes: number) => `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  const picked = $derived(releases?.find((r) => r.version === version) ?? null);
</script>

<fieldset class="hamlib">
  <legend>Hamlib</legend>
  {#if info}
    <p>
      {#if info.in_use}
        Using <strong>Hamlib {info.in_use.version ?? "(version unknown)"}</strong>:
        <span class="mono path">{info.in_use.path}</span>
      {:else}
        <span class="error-text">No Hamlib rigctld was found.</span>
      {/if}
    </p>
    {#if info.found.length > 0}
      <table class="hamlib-found">
        <thead><tr><th>Version</th><th>Where</th><th>Found</th><th></th></tr></thead>
        <tbody>
          {#each info.found as r (r.path)}
            <tr>
              <td class="mono">{r.version ?? "?"}</td>
              <td class="mono path">{r.path}</td>
              <td>{SOURCES[r.source]}</td>
              <td>
                {#if r.in_use}
                  <span class="muted">In use</span>
                {:else if chosen === r.path}
                  <span class="muted">Chosen: Save to use</span>
                {:else}
                  <button type="button" onclick={() => onUse(r.path)}>Use this one</button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}

    {#if info.can_install}
      <div class="row-actions">
        {#if releases && releases.length > 0}
          <label>
            Release
            <select bind:value={version} disabled={working !== null}>
              {#each releases as r (r.version)}
                <option value={r.version}
                  >{r.version}{r.prerelease ? " (test release)" : ""}{r.installed ? " (installed)" : ""}</option
                >
              {/each}
            </select>
          </label>
          <button type="button" class="primary" disabled={!version || working !== null} onclick={() => void install()}>
            {working === "install" ? "Downloading and installing…" : "Install and use"}
          </button>
          {#if picked?.download}
            <span class="muted">{picked.download.name}, {megabytes(picked.download.size)}</span>
          {/if}
        {:else}
          <button type="button" disabled={working !== null} onclick={() => void loadReleases()}>
            {working === "releases" ? "Asking GitHub…" : "Install a Hamlib release…"}
          </button>
        {/if}
      </div>
      <p class="muted note">
        Releases come from Hamlib's own page on GitHub and are checked against the checksum published with them. They are
        kept in {info.install_dir ?? "the Shack Suite's data folder"}, apart from any other Hamlib on this computer, so
        WS and other programs are not affected.
      </p>
    {:else if info.note}
      <p class="muted note">{info.note}</p>
    {/if}
  {:else if !problem}
    <p class="muted">Looking for Hamlib…</p>
  {/if}
  {#if problem}<p class="error-text">{problem}</p>{/if}
</fieldset>
