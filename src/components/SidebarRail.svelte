<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- Copyright (C) 2026 K. Krampis -->
<script lang="ts">
  // Collapsed sidebar: a slim strip of icon buttons.
  import Icon from "./Icon.svelte";
  import { app, go, newSearch, runSync, toggleSidebar } from "../lib/state.svelte";
  import { setGoogleVisible } from "../lib/google.svelte";
  import { shortcut } from "../lib/util";

  const r = $derived(app.route);
</script>

<nav class="rail" aria-label="Navigation">
  <button class="rb" onclick={toggleSidebar} title="Show sidebar ({shortcut('\\')})"><Icon name="sidebar" size={18} /></button>
  <button class="rb new" onclick={() => newSearch(null)} title="New search ({shortcut('N')})"><Icon name="plus" size={17} stroke={2.4} /></button>
  <button class="rb" class:active={r.name === "search" && !r.starred} onclick={() => go({ name: "search" })} title="Search library ({shortcut('K')})"><Icon name="search" size={17} /></button>
  <button class="rb" class:active={r.name === "projects" || r.name === "project"} onclick={() => go({ name: "projects" })} title="Projects"><Icon name="folder" size={17} /></button>
  <button class="rb" class:active={r.name === "search" && r.starred} onclick={() => go({ name: "search", starred: true })} title="Starred"><Icon name="star" size={17} /></button>
  <button class="rb" onclick={() => (app.importer = { paths: [] })} title="Import…"><Icon name="download" size={17} /></button>
  {#if app.busy}
    <button class="rb" onclick={() => go({ name: "chat", id: app.busy!.convId })} title="Search in progress"><span class="spinner"></span></button>
  {/if}
  <span class="grow"></span>
  <button class="rb" class:active={app.googleVisible} onclick={() => setGoogleVisible(!app.googleVisible)} title="Google window"><Icon name="globe" size={17} /></button>
  <button class="rb" class:err={!!app.sync.error} onclick={() => runSync()} title={app.sync.error || "Sync"}>
    {#if app.sync.running}<span class="spinner"></span>{:else}<Icon name={app.sync.error ? "alert" : "cloud"} size={17} />{/if}
  </button>
  <button class="rb" onclick={() => { app.settingsTab = "general"; app.showSettings = true; }} title="Settings"><Icon name="settings" size={17} /></button>
</nav>

<style>
  .rail {
    width: 52px; flex: none; height: 100%; display: flex; flex-direction: column; align-items: center; gap: 4px;
    padding: 12px 0; background: var(--bg-sidebar); border-right: 1px solid var(--border);
  }
  .rb { width: 36px; height: 36px; border-radius: var(--radius-sm); border: none; background: none; color: var(--text-2); display: grid; place-items: center; }
  .rb:hover { background: var(--bg-hover); color: var(--text); }
  .rb.active { background: var(--bg-active); color: var(--accent); }
  .rb.new { background: var(--accent); color: var(--accent-text); margin: 4px 0 6px; box-shadow: 0 1px 3px var(--accent-glow); }
  .rb.new:hover { background: var(--accent-hover); }
  .rb.err { color: var(--danger); }
  .grow { flex: 1; }
  .rb .spinner { width: 14px; height: 14px; }
</style>
