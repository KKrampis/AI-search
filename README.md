# AI Search

A lightweight desktop app for **Google AI Mode** on macOS and Linux. Ask questions with back-and-forth
follow-ups, and every conversation is saved to a local, Claude-style library: projects, starred items and
full-text search. The library can optionally sync to **GitHub** and **JSONBin.io**.

> **New to AI Search?** Start with the **[User guide](docs/USER-GUIDE.md)**: a short, illustrated walkthrough
> of the app, covering searches and follow-ups, the library and projects, the ⌥Space quick panel, importing,
> sync and themes.

Free software under the [GNU GPL v3](LICENSE), provided as-is for educational and hobbyist use. See
[License and disclaimer](#license-and-disclaimer).

![Home](docs/screenshots/home.png)

| Conversation | Library search (dark theme) |
| --- | --- |
| ![Conversation](docs/screenshots/chat.png) | ![Search](docs/screenshots/search.png) |

## Why Tauri (and not Electron)

AI Search is built with [Tauri 2](https://v2.tauri.app) and Svelte 5. Instead of bundling Chromium, it uses the
web engine the OS already has (WebKit on macOS, WebKitGTK on Linux), with a small Rust core.

| | AI Search (Tauri) | Typical Electron app |
| --- | --- | --- |
| Installer | ~3.4 MB (.deb / .rpm, measured) | 80–150 MB |
| Idle memory | ~40–80 MB | 150–300 MB |
| Frontend JS | ~80 KB gzipped | — |

## Features

- **Google AI Mode search and follow-ups.** Answers stream in as they're written. Follow-ups continue the same
  Google AI Mode thread. If that thread is gone (for example after a restart), the app opens a new one and
  includes your earlier questions as context, so nothing is lost.
- **A Claude-style library.** You get a "New search" home, recents grouped by date, **projects** (with
  descriptions and optional *instructions* added to the first question of each new search), stars, renaming,
  moving searches between projects, and Markdown export.
- **Full-text search** across titles, questions, answers, tags and project names. It's fuzzy and
  prefix-matching, with highlighted snippets (⌘/Ctrl K).
- **Import** existing searches from `.md` / `.json` exports (drag and drop or file picker).
- **Sources** are captured for every answer and open in your normal browser.
- **Plain files you own.** Each conversation is a JSON file with a readable `.md` copy next to it.
- **Sync** to a GitHub repository (one commit per sync through the API, so git doesn't need to be installed)
  and/or JSONBin.io. Sync works in both directions: conversations are merged per message, and deletions
  propagate.
- **Quick search panel** on a global shortcut (⌥Space), with a menu bar icon.
- Collapsible sidebar (⌘/Ctrl \\) that shrinks to a slim icon strip.
- Adjustable **text size** for answers and questions, and **interface zoom** (⌘/Ctrl + / −).
- Themes: Light, Lagoon Dark, Tokyo Night, Slate and Muted Gray (or match the system), plus keyboard shortcuts: ⌘/Ctrl N (new search), ⌘/Ctrl K (search),
  ⌘/Ctrl , (settings), Shift ⏎ (new line).

## Quick search (global shortcut)

Press **⌥Space** (Alt+Space on Linux) anywhere to open a small floating search bar over whatever you're doing,
like the ChatGPT and Claude launchers.

- Type a question and press **↵**. The AI Mode answer streams into the panel, with sources. Press ↵ again to ask
  a follow-up in the same thread.
- **⌘↵** searches and opens the result in the main window. **⌘O** opens the current result there, **⌘N** starts
  a fresh quick search, and **Esc** (or clicking elsewhere) closes the panel. A search keeps running if you close
  the panel.
- Quick searches are saved to your library like any other, tagged `quick`.
- Change the shortcut, or turn it off, in **Settings → General → Quick search shortcut**: click the box and
  press the keys you want. If another app already uses ⌥Space, the app tells you and keeps your previous shortcut.
- With **Keep running in the menu bar** on (the default), closing the main window leaves AI Search in the menu
  bar (the system tray on Linux), so the shortcut keeps working. **Open at login** starts it in the background
  when you log in.

There's one Google window, so one search runs at a time, whichever window started it. The app checks on a running
search from its Rust core, so a search keeps going with every window hidden.

## How the Google part works

Google has no public AI Mode API, so AI Search drives the **normal AI Mode web page** in a dedicated, persistent
Google window inside the app:

```
 ┌──────────── main window (Svelte UI) ────────────┐        ┌────── "google" window ───────┐
 │ you type a question                             │ invoke │ https://www.google.com/      │
 │   → google_ask (Rust) ──────────────────────────┼───────►│   search?udm=50&q=…          │
 │                                                 │        │ + injected bridge script:    │
 │ ◄── "google-report" events: partial / done ─────┼────────┤   watches the answer,        │
 │     (answer as Markdown + sources)              │ bridge_│   converts it to Markdown,   │
 │                                                 │ report │   types follow-ups           │
 └─────────────────────────────────────────────────┘        └──────────────────────────────┘
```

- The Google window has its own cookie store, which is kept between runs. It's **hidden** by default. It
  **pops up by itself** when Google needs you (cookie consent, a CAPTCHA), and the search carries on once
  you've dealt with it. Open it from the sidebar (**Google window**) to sign in to your Google account or
  watch a search.
- Security: Google's page can call **exactly one** app command (`bridge_report`, which only passes results to
  the UI). That limit is enforced by Tauri's capability system
  ([`src-tauri/capabilities/google.json`](src-tauri/capabilities/google.json)). The page can't read or write
  your files or tokens.
- The bridge script is [`src-tauri/src/bridge/google_bridge.js`](src-tauri/src/bridge/google_bridge.js). It
  finds the answer through CSS selectors that you can edit in **Settings → Google → Advanced** (the default
  is `div[data-subtree="aimc"]`), and falls back to a generic method if they stop matching. Google changes its
  markup from time to time. When it does, you can usually fix the app by changing the selectors, without
  rebuilding. **Save page snapshot** writes the current Google page to `<library>/.aisearch/debug/` so you can
  inspect it.

> AI Search is not affiliated with Google. It automates Google's regular web page in your own session, so
> Google's Terms of Service apply. Use it for personal research, at a human pace.

## The library on disk

The default location is `~/Documents/AI Search`. You can change it in **Settings → General**.

```
AI Search/
├── .aisearch/
│   ├── library.json                 format marker
│   └── deleted.json                 deletion records (so deletions sync)
├── searches/                        searches that aren't in a project
│   ├── 2026-11-26-how-do-jwts-get-revoked--3f2a9c1d.json
│   └── 2026-11-26-how-do-jwts-get-revoked--3f2a9c1d.md
└── projects/
    └── rust-desktop-apps--7a1c2e90/
        ├── project.json
        ├── README.md
        ├── 2026-11-26-compare-tauri-electron--c0ffee01.json
        └── 2026-11-26-compare-tauri-electron--c0ffee01.md
```

Records are identified by the `id` inside each file. File names are only there to make the folder readable,
so renaming a search or moving it to another project just moves the file. The `.md` copies are generated and
never read back. **Reload from disk** (Settings → General) picks up any edits you make outside the app.

## Importing searches you already have

Choose **Import…** in the sidebar, or drop files or folders anywhere on the window. You get a preview of what
will be created, and you can choose a project to put the searches in.

| Input | How it's read |
| --- | --- |
| **`.md`** (recommended) | The first `#` heading becomes the title and question. The rest becomes the answer, with formatting kept. A trailing **References** / **Sources** list becomes source cards. YAML front matter (`title`, `date`) is used if present. |
| **`.json`** | Any shape. The title comes from `topic`/`title`/`query`, and `answer`/`content`/`markdown` is used as-is. Otherwise `summary` plus the remaining keys are turned into Markdown sections. `sources` become source cards. A JSON list imports several searches. |
| **`.md` + `.json` with the same name** | Combined into one search: the Markdown answer (full wording) plus sources and date from the JSON. |
| This app's own files | `.json` conversations and Markdown exports are restored with every turn. |
| `.txt` | The first line is the title, the rest is the answer. |

Imported searches get the tag `imported`, so you can find them with a library search for "imported".
Files that are already in your library are flagged and unticked by default. You can ask follow-ups on an
imported search: it continues in a new Google thread, with the earlier question included as context.

## Sync

| | GitHub | JSONBin.io |
| --- | --- | --- |
| Setup | Fine-grained token with **Contents: Read and write** on one repo, plus owner, repo, branch and folder | Your **X-Master-Key** |
| Layout | The library folder mirrored under `library/` (browsable on github.com) | A manifest bin plus ~90 KB chunk bins (the free plan caps records at 100 KB) |
| Efficiency | Only files whose git blob hash changed are downloaded or uploaded; one commit per sync | Only changed chunks are downloaded or uploaded (JSONBin bills per request) |
| Second computer | Same repo settings | Paste the **manifest bin ID** shown in Settings |

How merging works:

- **Projects:** the newest edit wins.
- **Conversations:** title, project and star come from the newest copy. Messages are the **union** of both
  copies, so turns added on two machines are all kept.
- **Deletions:** stored as tombstones. A record is removed when its tombstone is newer than its last edit.

Turn on **Sync automatically** to sync at start-up and about 20 seconds after each change. Tokens are stored
only in the app's settings file (`~/.config/io.github.kkrampis.aisearch/settings.json` on Linux,
`~/Library/Application Support/io.github.kkrampis.aisearch/` on macOS), with permissions set so only your user
can read it.

## Install and build

Prebuilt installers (`.dmg`, `.deb`, `.rpm`, `.AppImage`) are produced by GitHub Actions for every push. Look
under the run's artifacts, or under Releases for `v*` tags.

To build it yourself:

**Prerequisites**

- [Rust](https://rustup.rs) (stable) and Node.js 20+.
- **macOS:** Xcode Command Line Tools (`xcode-select --install`).
- **Debian/Ubuntu:**
  ```sh
  sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev \
                   libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```
- **Fedora:** `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel`
- **Arch:** `sudo pacman -S webkit2gtk-4.1 base-devel curl wget file openssl appmenu-gtk-module libappindicator-gtk3 librsvg`

**Run and build**

```sh
npm install
npm run app:dev        # development, with hot reload
npm run app:build      # release installers in src-tauri/target/release/bundle/
```

**Tests**

```sh
npm test                                        # search, utilities, and the Google bridge (run in jsdom)
npm run check                                   # Svelte / TypeScript type check
cargo test --manifest-path src-tauri/Cargo.toml # library storage, merge, sync packing
```

## Troubleshooting

- **A search fails, or nothing is captured**: the error under the answer now says what the app saw on Google's page (which page it was, how much text it had, whether an answer container was found). A copy of the page is saved automatically in the library's `.aisearch/debug/` folder. Open the Google window to check what Google is showing, and attach that page file when you report a capture problem.
- **"The Google window never reported back"**: the page didn't load, or the app's script couldn't run on it. Open the Google window; it may be waiting for cookie consent, a CAPTCHA or a sign-in.
- **Answers are cut off**: increase *Answer is final after it stops changing for (ms)* in Settings → Google.
- **Answers stall while the window is hidden**: some systems slow down hidden web views. Turn on *Keep the
  Google window visible while searching*.
- **Nothing gets captured, or the note says "generic fallback"**: Google probably changed its page. Save a page
  snapshot and update the selectors in Settings → Google → Advanced.
- **AI Mode isn't available**: AI Mode isn't offered for every account, country or language yet. Try another
  `hl` value, or sign in through the Google window.

## Project layout

```
src/                      Svelte 5 UI
  lib/state.svelte.ts     app state and library actions
  lib/google.svelte.ts    search jobs, follow-ups, recovery
  lib/search.ts           MiniSearch full-text index and snippets
  components/             sidebar, chat, projects, search, settings…
src-tauri/
  src/library.rs          on-disk library (JSON + Markdown mirrors)
  src/merge.rs            conflict resolution
  src/sync/github.rs      GitHub Git Data API sync
  src/sync/jsonbin.rs     JSONBin chunked sync
  src/google.rs           Google window management
  src/bridge/google_bridge.js   script injected into the Google window
  capabilities/           what each window may call
```

## License and disclaimer

Copyright (C) 2026 K. Krampis

This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public
License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later
version. The full text is in [LICENSE](LICENSE). This applies to the whole project: the desktop app, its quick
search panel, and the Google bridge script.

AI Search is an independent hobby project, provided **for educational and hobbyist purposes only**.

- **No warranty.** The software is provided "as is", without warranty of any kind, express or implied, including
  but not limited to the warranties of merchantability, fitness for a particular purpose and non-infringement. In
  no event shall the authors be liable for any claim, damages or other liability arising from, out of or in
  connection with the software or its use. This includes lost or corrupted data and restrictions placed on your
  accounts. See sections 15 and 16 of the [GNU GPL](LICENSE).
- **Not affiliated with Google.** AI Search is not affiliated with, endorsed by or sponsored by Google. It
  automates Google's regular web page in your own browser session. You are responsible for using it in line with
  Google's Terms of Service and the laws that apply to you.
- **Answers may be wrong.** Answers come from Google AI Mode and can be inaccurate, incomplete or out of date.
  Check the sources before relying on them, and don't use the app for medical, legal, financial or other
  professional advice.
- **Your data and credentials.** Sync tokens and keys are stored unencrypted in a settings file readable only by
  your user account. Keep backups of your library, and use sync targets and tokens you control.
