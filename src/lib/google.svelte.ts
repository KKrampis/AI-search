// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 K. Krampis

// Orchestrates searches in the Google AI Mode window: one job at a time,
// streaming partial answers into the conversation, follow-ups in the same
// Google thread when possible, and recovery when it isn't.

import { api, errorText, onGoogleReport } from "./api";
import { addConversation, app, go, isQuick, persistConversation, toast } from "./state.svelte";
import type { BridgeDiag, Conversation, GoogleReport, Message } from "./types";
import { makeTitle, truncate, uid } from "./util";

interface Job {
  jobId: string;
  convId: string;
  msgId: string;
  mode: "new" | "followup";
  prompt: string; // what the user typed
  startedAt: number;
  lastEventAt: number;
  gotContent: boolean;
  autoShown: boolean;
  fellBack: boolean;
  /** Any report received from the bridge for this job. */
  heard: boolean;
  lastDiag: BridgeDiag | null;
}

/** One line describing what the bridge last saw, for error notes. */
function describeDiag(d: BridgeDiag | null | undefined): string {
  if (!d) return "";
  const parts: string[] = [];
  if (d.url) {
    try {
      const u = new URL(d.url);
      parts.push(`page ${u.hostname}${u.pathname}`);
    } catch {
      /* ignore */
    }
  }
  if (d.pageChars !== undefined) parts.push(`${d.pageChars.toLocaleString()} characters of text`);
  if (d.selectorMatches !== undefined) parts.push(`${d.selectorMatches} answer container(s)`);
  if (d.method) parts.push(`reader: ${d.method}`);
  if (d.basic) parts.push("basic Google page");
  if (d.blocked) parts.push(`blocked: ${d.blocked}`);
  if (d.error) parts.push(`script error: ${d.error}`);
  return parts.length ? ` (Diagnostics: ${parts.join(" · ")}.)` : "";
}

let job: Job | null = null;
let watchdog: ReturnType<typeof setInterval> | null = null;

export function isBusy(convId?: string): boolean {
  return !!app.busy && (convId === undefined || app.busy.convId === convId);
}

function findMsg(c: Conversation | undefined, id: string): Message | undefined {
  return c?.messages.find((m) => m.id === id);
}

function setBusy(j: Job | null) {
  job = j;
  app.busy = j ? { convId: j.convId, msgId: j.msgId, jobId: j.jobId } : null;
  if (watchdog) clearInterval(watchdog);
  watchdog = null;
  // The bridge is polled from Rust while a job runs (works with every window hidden).
  if (j) watchdog = setInterval(checkWatchdog, 2000);
}

function checkWatchdog() {
  if (!job) return;
  const now = Date.now();
  const timeout = (app.settings?.google.timeoutSecs ?? 120) * 1000;
  // The bridge reports at least every 3 s while it works on a job.
  if (now - job.lastEventAt > 35_000 && job.gotContent) {
    // The answer already arrived: keep it rather than failing the search.
    void finishWithWhatWeHave(job);
  } else if (now - job.lastEventAt > 35_000) {
    const msg = job.heard
      ? "The Google window stopped responding. It may have navigated away from Google — open it to check."
      : "The Google window never reported back: the page didn't load, or the app's script couldn't run on it. Open the Google window to check what it shows.";
    void fail(job, msg + describeDiag(job.lastDiag), "stopped", true);
  } else if (now - job.startedAt > timeout + 30_000) {
    void fail(job, "The search took too long and was stopped.", "stopped");
  }
}

/** Build the text actually sent to Google. */
function composePrompt(c: Conversation, prompt: string, mode: "new" | "followup", userMsgId: string): string {
  if (mode === "followup") return prompt;
  const earlier = c.messages.filter((m) => m.role === "user" && m.id !== userMsgId);
  if (earlier.length === 0) {
    const instr = app.project(c.projectId)?.instructions?.trim();
    return instr ? `${instr}\n\n${prompt}` : prompt;
  }
  // Continuing an old conversation in a fresh Google thread: carry the earlier questions along.
  const ctx = earlier.slice(-3).map((m) => `“${truncate(m.content, 200)}”`).join("; ");
  return `${prompt}\n\n(Context: earlier in this conversation I asked ${ctx}.)`;
}

/** Start a brand-new conversation from the home screen. */
export async function startConversation(prompt: string, projectId: string | null, opts: { tags?: string[]; navigate?: boolean } = {}): Promise<Conversation> {
  const now = Date.now();
  const c = addConversation({
    id: uid(),
    title: makeTitle(prompt),
    projectId,
    createdAt: now,
    updatedAt: now,
    starred: false,
    tags: opts.tags ?? [],
    googleUrl: null,
    messages: [],
  });
  if (opts.navigate !== false) go({ name: "chat", id: c.id });
  await ask(c, prompt);
  return c;
}

/** Ask (or follow up) in an existing conversation. */
export async function ask(c: Conversation, prompt: string, opts: { retryMsgId?: string } = {}) {
  const text = prompt.trim();
  if (!text) return;
  if (job) {
    toast("Another search is still running — wait for it or stop it first.", "warn");
    return;
  }
  const now = Date.now();
  let userMsg: Message | undefined;
  let botMsg: Message | undefined;

  if (opts.retryMsgId) {
    botMsg = findMsg(c, opts.retryMsgId);
    const i = c.messages.findIndex((m) => m.id === opts.retryMsgId);
    userMsg = i > 0 ? c.messages[i - 1] : undefined;
    if (!botMsg || !userMsg) return;
    Object.assign(botMsg, { content: "", sources: [], status: "pending", note: null });
  } else {
    c.messages.push({ id: uid(), role: "user", content: text, createdAt: now });
    c.messages.push({ id: uid(), role: "assistant", content: "", sources: [], createdAt: now + 1, status: "pending" });
    userMsg = c.messages[c.messages.length - 2];
    botMsg = c.messages[c.messages.length - 1];
  }

  // Follow up in Google's own thread when it is still the one on screen,
  // and only when this is the latest turn (retrying an old turn starts fresh).
  const isLatest = c.messages[c.messages.length - 1]?.id === botMsg.id;
  const hasEarlier = c.messages.some((m) => m.role === "assistant" && m.id !== botMsg!.id && m.status !== "error");
  // Which conversation's thread is on screen is tracked in Rust, shared by all windows.
  const thread = await api.googleThread().catch(() => null);
  const mode: "new" | "followup" = thread === c.id && hasEarlier && isLatest ? "followup" : "new";
  await launch(c, userMsg, botMsg, mode, false);
}

async function launch(c: Conversation, userMsg: Message, botMsg: Message, mode: "new" | "followup", fellBack: boolean) {
  const sent = composePrompt(c, userMsg.content, mode, userMsg.id);
  userMsg.sent = sent !== userMsg.content ? sent : null;
  if (mode === "new" && c.messages.filter((m) => m.role === "user").length > 1) {
    botMsg.note = "Started a new Google thread; your earlier questions were included as context.";
  }
  await persistConversation(c);

  const j: Job = {
    jobId: uid(),
    convId: c.id,
    msgId: botMsg.id,
    mode,
    prompt: userMsg.content,
    startedAt: Date.now(),
    lastEventAt: Date.now(),
    gotContent: false,
    autoShown: false,
    fellBack,
    heard: false,
    lastDiag: null,
  };
  setBusy(j);
  try {
    await api.googleAsk({ jobId: j.jobId, prompt: sent, mode, convId: c.id });
  } catch (e) {
    const msg = errorText(e);
    await fail(j, /another search/i.test(msg) ? msg : "Couldn't reach the Google window: " + msg, "error", false, false);
  }
}

async function fail(j: Job, message: string, status: "error" | "stopped", snapshot = false, release = true) {
  if (job?.jobId !== j.jobId) return;
  const c = app.conv(j.convId);
  const m = findMsg(c, j.msgId);
  setBusy(null);
  // Free the shared (Rust-side) search slot — unless it was never ours.
  if (release) await api.googleCancel().catch(() => {});
  if (snapshot) {
    // Keep a copy of what Google showed, so capture problems can be fixed.
    try {
      await api.googleDebugDump();
      message += " A snapshot of the Google page was saved to your library's .aisearch/debug folder.";
    } catch {
      /* no window */
    }
  }
  if (c && m) {
    m.status = m.content ? "partial" : status;
    m.note = message;
    await persistConversation(c);
  }
  // Leave the window up after a failure so the user can see what happened.
  if (!snapshot) await maybeHide(j);
}

async function finishWithWhatWeHave(j: Job) {
  if (job?.jobId !== j.jobId) return;
  const c = app.conv(j.convId);
  const m = findMsg(c, j.msgId);
  setBusy(null);
  await api.googleCancel().catch(() => {});
  if (c && m) {
    m.status = "partial";
    m.note = "The Google window stopped sending updates, so the answer captured up to that point was saved (sources may be missing). Open the Google window to see the full page.";
    await persistConversation(c);
  }
  await maybeHide(j);
}

async function maybeHide(j: Job) {
  if (j.autoShown && !app.settings?.google.showWindow) {
    try {
      await api.googleShow(false);
      app.googleVisible = false;
    } catch {
      /* window may be gone */
    }
  }
}

export async function stop() {
  if (!job) return;
  const j = job;
  try {
    await api.googleCancel();
  } catch {
    /* ignore */
  }
  await fail(j, "Stopped.", "stopped");
}

/** Save the Google page's HTML to <library>/.aisearch/debug for selector tuning. */
export async function saveGoogleSnapshot() {
  try {
    await api.googleDebugDump(); // the bridge replies with a "debug" report, saved in handle()
  } catch (e) {
    toast(errorText(e), "error");
  }
}

export function openSelectorSettings() {
  app.settingsTab = "google";
  app.settingsAdvanced = true;
  app.showSettings = true;
}

export async function setGoogleVisible(visible: boolean) {
  try {
    await api.googleShow(visible);
    app.googleVisible = visible;
  } catch (e) {
    toast("Google window: " + errorText(e), "error");
  }
}

async function handle(r: GoogleReport) {
  // Page snapshots are saved once, by the main window.
  if (r.kind === "debug" && isQuick) return;
  if (r.kind === "debug") {
    try {
      const path = await api.saveDebugFile(`google-page-${new Date().toISOString().replace(/[:.]/g, "-")}.html`, r.html ?? "");
      toast(`Saved the Google page to ${path}`, "success", { label: "Open folder", run: () => void api.revealDebug() }, 12000);
    } catch (e) {
      toast("Couldn't save snapshot: " + errorText(e), "error");
    }
    return;
  }
  // Reports for jobs started in the other window are theirs to handle.
  if (!job || r.jobId !== job.jobId) return;
  const j = job;
  j.lastEventAt = Date.now();
  j.heard = true;
  if (r.diag) j.lastDiag = r.diag;
  const c = app.conv(j.convId);
  const m = findMsg(c, j.msgId);
  if (!c || !m) {
    setBusy(null);
    return;
  }

  switch (r.kind) {
    case "status":
      if (m.status === "needs_user" && !r.diag?.blocked) {
        m.status = "pending";
        m.note = null;
      }
      return;
    case "ready":
    case "submitted":
      if (m.status === "needs_user") {
        m.status = "pending";
        m.note = null;
      }
      return;
    case "partial":
      j.gotContent = true;
      m.status = "pending";
      m.note = null;
      m.content = r.markdown ?? m.content;
      return;
    case "needs_user":
      m.status = "needs_user";
      m.note = r.message ?? "Google needs your attention in the Google window.";
      if (!app.googleVisible) {
        j.autoShown = true;
        await setGoogleVisible(true);
      }
      // Give the user time: restart the clocks.
      j.startedAt = Date.now();
      return;
    case "done": {
      m.content = r.markdown ?? m.content;
      m.sources = r.sources ?? [];
      m.status = r.partial ? "partial" : "complete";
      m.note = [m.note && m.note.startsWith("Started a new Google thread") ? m.note : null, r.note].filter(Boolean).join(" ") || null;
      if (r.url) c.googleUrl = r.url;
      setBusy(null);
      await persistConversation(c);
      await maybeHide(j);
      return;
    }
    case "error": {
      // The follow-up box wasn't usable: retry once as a fresh thread with context.
      if (j.mode === "followup" && !j.fellBack && (r.code === "no_input" || r.code === "no_bridge")) {
        setBusy(null);
        const i = c.messages.findIndex((x) => x.id === m.id);
        const userMsg = c.messages[i - 1];
        if (userMsg) {
          await launch(c, userMsg, m, "new", true);
          return;
        }
      }
      await fail(j, (r.message ?? "Google search failed.") + describeDiag(r.diag ?? j.lastDiag), "error", r.code === "timeout");
      return;
    }
  }
}

let listening = false;
export async function initGoogle() {
  if (listening) return;
  listening = true;
  await onGoogleReport((r) => void handle(r));
}
