// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 K. Krampis

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ImportFileIn } from "./importer";
import type {
  Conversation,
  GoogleReport,
  LibraryPayload,
  Project,
  Settings,
  SyncOutcome,
  SyncReport,
} from "./types";

/** Typed wrappers around the Rust commands in src-tauri/src/lib.rs. */
export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<LibraryPayload>("save_settings", { settings }),
  defaultLibraryPath: () => invoke<string>("default_library_path"),

  loadLibrary: () => invoke<LibraryPayload>("load_library"),
  reloadLibrary: () => invoke<LibraryPayload>("reload_library"),
  saveProject: (project: Project) => invoke<Project>("save_project", { project }),
  deleteProject: (id: string, deleteConversations: boolean) =>
    invoke<LibraryPayload>("delete_project", { id, deleteConversations }),
  saveConversation: (conversation: Conversation) => invoke<Conversation>("save_conversation", { conversation }),
  deleteConversation: (id: string) => invoke<void>("delete_conversation", { id }),
  exportConversation: (id: string, path: string) => invoke<void>("export_conversation", { id, path }),
  revealLibrary: () => invoke<void>("reveal_library"),
  revealDebug: () => invoke<void>("reveal_debug"),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  saveDebugFile: (name: string, content: string) => invoke<string>("save_debug_file", { name, content }),
  readImportFiles: (paths: string[]) =>
    invoke<{ files: ImportFileIn[]; skipped: string[] }>("read_import_files", { paths }),

  googleAsk: (request: { jobId: string; prompt: string; mode: "new" | "followup"; convId: string }) =>
    invoke<void>("google_ask", { request }),
  googleCancel: () => invoke<void>("google_cancel"),
  googlePoll: () => invoke<void>("google_poll"),
  /** Conversation whose AI Mode thread is open in the Google window (shared across windows). */
  googleThread: () => invoke<string | null>("google_thread"),
  quickStatus: () => invoke<{ shortcut: string; pretty: string; error: string | null }>("quick_status"),
  quickHide: () => invoke<void>("quick_hide"),
  quickResize: (height: number) => invoke<void>("quick_resize", { height }),
  showMain: (convId?: string) => invoke<void>("show_main", { convId: convId ?? null }),
  googleShow: (visible: boolean) => invoke<void>("google_show", { visible }),
  googleHome: () => invoke<void>("google_home"),
  googleDebugDump: () => invoke<void>("google_debug_dump"),

  syncGithub: () => invoke<SyncReport>("sync_github"),
  syncJsonbin: () => invoke<SyncReport>("sync_jsonbin"),
  syncAll: () => invoke<SyncOutcome[]>("sync_all"),
};

export function onGoogleReport(cb: (r: GoogleReport) => void): Promise<UnlistenFn> {
  return listen<GoogleReport>("google-report", (e) => cb(e.payload));
}

export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}
