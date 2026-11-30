<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- Copyright (C) 2026 K. Krampis -->
<script lang="ts">
  // The floating quick search panel (its own window, label "quick").
  // Type, press Enter, and the AI Mode answer streams in right here; the
  // search is saved to the library like any other (tagged "quick").
  import { listen } from "@tauri-apps/api/event";
  import { onMount, tick } from "svelte";
  import Icon from "./Icon.svelte";
  import { api } from "../lib/api";
  import { renderMarkdown } from "../lib/markdown";
  import { app, toast } from "../lib/state.svelte";
  import { ask, startConversation, stop } from "../lib/google.svelte";
  import { domainOf, isMac } from "../lib/util";

  const MAX_HEIGHT = 620;
  const FRESH_AFTER_MS = 5 * 60_000; // start a new quick search after 5 idle minutes

  let convId = $state<string | null>(null);
  let text = $state("");
  let input: HTMLTextAreaElement;
  let panel: HTMLDivElement;
  let lastUsed = Date.now();

  const conv = $derived(app.conv(convId));
  const busyHere = $derived(!!app.busy && app.busy.convId === convId);
  const turns = $derived.by(() => {
    const out: { q: string; a: (typeof app.conversations)[number]["messages"][number] | undefined }[] = [];
    const msgs = conv?.messages ?? [];
    for (let i = 0; i < msgs.length; i++) {
      if (msgs[i].role === "user") out.push({ q: msgs[i].content, a: msgs[i + 1]?.role === "assistant" ? msgs[i + 1] : undefined });
    }
    return out;
  });
  const mod = isMac ? "⌘" : "Ctrl+";

  function focusInput() {
    input?.focus();
    input?.select();
  }

  function reset() {
    convId = null;
    text = "";
    queueMicrotask(focusInput);
  }

  async function submit(openAfter = false) {
    const t = text.trim();
    if (!t) return;
    if (app.busy) {
      toast("A search is still running.", "warn", undefined, 2000);
      return;
    }
    text = "";
    lastUsed = Date.now();
    if (conv && turns.length) {
      void ask(conv, t);
    } else {
      const c = await startConversation(t, null, { tags: ["quick"], navigate: false });
      convId = c.id;
    }
    if (openAfter && convId) void openInApp();
  }

  async function openInApp() {
    if (convId) await api.showMain(convId);
    else await api.showMain();
  }

  async function copyAnswer() {
    const a = turns[turns.length - 1]?.a;
    if (!a?.content) return;
    await navigator.clipboard.writeText(a.content);
    toast("Copied", "success", undefined, 1200);
  }

  function onkeydown(e: KeyboardEvent) {
    const modKey = e.metaKey || e.ctrlKey;
    if (e.key === "Escape") {
      e.preventDefault();
      void api.quickHide();
    } else if (e.key === "Enter" && !e.shiftKey && !e.isComposing && e.target === input) {
      e.preventDefault();
      void submit(modKey);
    } else if (modKey && e.key.toLowerCase() === "n") {
      e.preventDefault();
      reset();
    } else if (modKey && e.key.toLowerCase() === "o") {
      e.preventDefault();
      void openInApp();
    } else if (modKey && e.key.toLowerCase() === "c" && !window.getSelection()?.toString() && e.target !== input) {
      e.preventDefault();
      void copyAnswer();
    }
  }

  function onAnswerClick(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute("href") ?? "";
    if (/^https?:/i.test(href)) void api.openUrl(href);
  }

  function autosize() {
    if (!input) return;
    input.style.height = "auto";
    input.style.height = Math.min(input.scrollHeight, 140) + "px";
  }

  onMount(() => {
    document.documentElement.classList.add("quick-window");
    focusInput();
    // Size the window to the panel's content.
    const ro = new ResizeObserver(() => {
      const h = Math.min(panel.scrollHeight, MAX_HEIGHT);
      void api.quickResize(h + 2);
    });
    ro.observe(panel);
    const un = listen("quick-shown", () => {
      if (!app.busy && Date.now() - lastUsed > FRESH_AFTER_MS) reset();
      else queueMicrotask(focusInput);
    });
    return () => {
      ro.disconnect();
      void un.then((f) => f());
    };
  });

  // Keep the newest text in view while the answer streams.
  let scroller: HTMLDivElement | undefined = $state();
  $effect(() => {
    void turns[turns.length - 1]?.a?.content;
    void tick().then(() => scroller && (scroller.scrollTop = scroller.scrollHeight));
  });
</script>

<svelte:window {onkeydown} />

<div class="panel" bind:this={panel}>
  <div class="bar">
    <div class="mark brand-tile"><Icon name="lens" size={16} stroke={2.2} /></div>
    <textarea
      bind:this={input}
      bind:value={text}
      rows="1"
      oninput={autosize}
      placeholder={turns.length ? "Ask a follow-up…" : "Ask Google AI Mode…"}
      spellcheck="true"
    ></textarea>
    {#if busyHere}
      <button class="icon-btn" onclick={stop} title="Stop"><Icon name="stop" size={13} filled /></button>
    {:else if turns.length}
      <button class="icon-btn" onclick={reset} title="New quick search ({mod}N)"><Icon name="plus" size={16} /></button>
    {/if}
  </div>

  {#if turns.length}
    <div class="answer" bind:this={scroller}>
      {#each turns as t, i (i)}
        <div class="q"><Icon name="search" size={13} /> {t.q}</div>
        {#if t.a?.content}
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="prose" onclick={onAnswerClick}>{@html renderMarkdown(t.a.content)}</div>
        {/if}
        {#if t.a && (t.a.status === "pending" || (busyHere && i === turns.length - 1))}
          <div class="status"><span class="spinner"></span><span class="dots">{t.a.content ? "Writing" : "Searching Google AI Mode"}</span></div>
        {:else if t.a && t.a.status === "needs_user"}
          <div class="status warn"><Icon name="alert" size={14} /> {t.a.note}</div>
        {:else if t.a && (t.a.status === "error" || t.a.status === "stopped") && t.a.note}
          <div class="status err"><Icon name="alert" size={14} /> {t.a.note}</div>
        {/if}
        {#if t.a?.sources?.length}
          <div class="sources">
            {#each t.a.sources.slice(0, 6) as s, n (s.url + n)}
              <button class="src" onclick={() => api.openUrl(s.url)} title={s.title}><span class="n">{n + 1}</span>{domainOf(s.url)}</button>
            {/each}
            {#if t.a.sources.length > 6}<span class="more">+{t.a.sources.length - 6}</span>{/if}
          </div>
        {/if}
      {/each}
    </div>
    <div class="foot">
      <button class="link" onclick={openInApp}><Icon name="external" size={12} /> Open in AI Search <span class="kbd">{mod}O</span></button>
      <button class="link" onclick={copyAnswer}><Icon name="copy" size={12} /> Copy</button>
      <span class="grow"></span>
      <span class="hint"><span class="kbd">↵</span> {turns.length ? "follow up" : "search"} · <span class="kbd">esc</span> close</span>
    </div>
  {:else}
    <div class="foot idle">
      <span class="hint"><span class="kbd">↵</span> search · <span class="kbd">{mod}↵</span> search &amp; open in AI Search · <span class="kbd">esc</span> close</span>
    </div>
  {/if}
</div>

<style>
  :global(html.quick-window), :global(html.quick-window body), :global(html.quick-window #app) { background: transparent !important; }
  .panel {
    width: 100%; max-height: 620px; display: flex; flex-direction: column; overflow: hidden;
    background: var(--bg-elev); border: 1px solid var(--border-strong); border-radius: 14px;
  }
  .bar { display: flex; align-items: center; gap: 12px; padding: 14px 14px 12px 16px; }
  .mark { width: 30px; height: 30px; border-radius: 9px; flex: none; }
  textarea {
    flex: 1; border: none; outline: none; resize: none; background: transparent; color: var(--text);
    font-family: var(--font-display); font-size: calc(20px * var(--text-scale, 1)); font-weight: 500; letter-spacing: -0.01em;
    line-height: 1.35; padding: 3px 0; max-height: 140px;
  }
  textarea::placeholder { color: var(--text-3); }
  .answer { overflow-y: auto; padding: 4px 22px 12px 58px; border-top: 1px solid var(--border); flex: 1; min-height: 0; }
  .answer .prose { font-size: calc(14.5px * var(--text-scale, 1)); margin-top: 12px; }
  .q { display: flex; align-items: center; gap: 7px; margin-top: 16px; font-weight: 650; color: var(--text); }
  .q :global(.icon) { color: var(--accent); }
  .status { display: flex; align-items: center; gap: 8px; margin-top: 12px; color: var(--text-2); font-size: 13px; }
  .status.warn { color: var(--warn); }
  .status.err { color: var(--danger); }
  .sources { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 12px; }
  .src { display: inline-flex; align-items: center; gap: 6px; height: 24px; padding: 0 8px; border-radius: 6px; border: 1px solid var(--border); background: var(--bg); color: var(--text-2); font-size: 12px; }
  .src:hover { border-color: var(--accent); color: var(--accent); }
  .src .n { font-size: 10.5px; font-weight: 650; color: var(--accent); }
  .more { font-size: 12px; color: var(--text-3); align-self: center; }
  .foot { display: flex; align-items: center; gap: 12px; padding: 8px 16px 10px 58px; border-top: 1px solid var(--border); font-size: 12px; }
  .foot.idle { border-top: none; padding-top: 0; }
  .link { display: inline-flex; align-items: center; gap: 5px; border: none; background: none; padding: 3px 4px; border-radius: 5px; color: var(--text-2); font-size: 12px; }
  .link:hover { color: var(--accent); background: var(--bg-hover); }
  .hint { color: var(--text-3); white-space: nowrap; }
  .grow { flex: 1; }
</style>
