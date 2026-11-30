# AI Search — user guide

A short, illustrated walkthrough of what AI Search does and how to use it. For build details, settings
reference and troubleshooting, see the [README](../README.md).

Google's AI Mode is good at the first pass of a research question — a synthesized answer, a handful of sources, and the option to keep asking follow-ups in the same thread. The weakness is everything that happens afterwards. The conversation lives in a browser tab, the tab gets closed, and the answer that was useful on Tuesday is gone by Friday unless it was copied somewhere by hand. Browser history keeps the query, not the answer, and nothing connects one search to the next.

AI Search is a small desktop app for macOS and Linux built to close that gap. It runs AI Mode searches and follow-ups, streams each answer into a native window, and files every conversation into a local library that can be organised into projects, searched in full text, and synced to a Git repository. A floating search bar on a global shortcut makes the same thing available from anywhere on the desktop.

![The AI Search home screen: a sidebar with recent searches grouped by date, and a large prompt box asking “What do you want to find out?”](guide/home.png)

## Searching as a reading activity

The motivation is the same one behind a Zettelkasten or an annotated PDF library: reading produces material worth keeping, and keeping it only pays off if it can be found and connected later. A search answer is a piece of reading like any other. It deserves a title, a place in a project, its sources attached, and a way back to it months later.

In practice this means each conversation in AI Search is a record with a question, an answer rendered as Markdown, and the list of sources Google cited. Follow-up questions continue the same AI Mode thread, so context carries over exactly as it does in the browser, and every turn is saved as it arrives.

![A conversation about the Zettelkasten method: the question as a heading, a formatted answer with a bulleted list of core ideas, and three numbered source cards underneath](guide/conversation.png)

Each answer ends with its sources as numbered cards that open in the regular browser. A follow-up appears as a new heading in the same conversation — here, moving from what a Zettelkasten is to how one would be started in Obsidian.

![The follow-up turn: “How would I start one in Obsidian?” with a numbered list of steps and two source cards](guide/follow-up.png)

## A small native shell around a web page

Google offers no public API for AI Mode, so the app does not pretend to have one. Instead it keeps a dedicated, hidden browser window pointed at Google's regular AI Mode page, with its own persistent cookies. That window behaves like any browser profile: it can be signed into a Google account, and when Google asks for cookie consent or a CAPTCHA, the window comes forward so the check can be completed, after which the search continues.

A short script injected into that window does the actual work. It hands the question to the page, watches the answer stream in, converts it to Markdown, collects the cited links, and reports back to the app. The script is the only part of Google's page allowed to talk to the app, and it can call exactly one command — passing results back — so the page has no access to the library, settings or sync tokens.

The app itself is built with [Tauri](https://v2.tauri.app) and Svelte rather than Electron. Tauri uses the operating system's own web engine (WebKit on macOS and Linux) with a small Rust core, which keeps the Linux packages around 3.4 MB and the universal macOS build around 6 MB, where an Electron app typically ships 80–150 MB of bundled Chromium.

Because the app drives Google's normal web page, Google's terms of service apply. It is a tool for personal research at a human pace, one search at a time — not a scraper.

## Conversations as files

Everything is stored as plain files in a library folder (by default `~/Documents/AI Search`). Each conversation is one JSON file, with an optional Markdown copy beside it that reads well in any editor or on GitHub:

```
AI Search/
├── searches/                      searches not in a project
│   ├── 2026-11-29-how-does-obsidian-store-notes--d0b1e2f3.json
│   └── 2026-11-29-how-does-obsidian-store-notes--d0b1e2f3.md
└── projects/
    └── second-brain--5b2c9e10/
        ├── project.json
        └── 2026-11-29-what-is-the-zettelkasten-method--c3a1f2d4.json
```

The file names are only there for readability; records are identified by the ID inside each file, so renaming a search or moving it between projects simply moves the file. Nothing is locked into a database, and the folder can be backed up, grepped, or opened in Obsidian like any other collection of Markdown.

## Projects, stars and full-text search

Projects group related searches the same way a folder of notes groups a topic. A project can also carry short instructions — for example "prefer primary sources and papers" — that are added to the first question of every new search started inside it, so a whole line of inquiry shares the same framing.

![The Projects view with two project cards, “Second brain” and “Interpretability reading”, each showing a description, a search count and when it was last updated](guide/projects.png)

The library search covers titles, questions, answers, tags and project names, with fuzzy and prefix matching so that partial words still find their target. Results show the matching passage with the terms highlighted, and can be filtered by project or limited to starred searches.

![Library search for “linking notes”: five results with highlighted matches in their snippets, project labels, and filters for project, sort order and starred items](guide/search.png)

## A search bar that appears anywhere

The second half of the app is a quick search panel in the style of Spotlight or the ChatGPT and Claude launchers. Pressing **⌥Space** anywhere on the desktop brings up a floating search bar over whatever is on screen. The answer streams straight into the panel with its sources; pressing Return again asks a follow-up in the same thread.

![The quick search panel floating over a blurred app window: a question about structure notes in a Zettelkasten, a formatted answer, two source chips, and shortcuts to open the result in AI Search or copy it](guide/quick-panel.png)

The panel is deliberately lightweight. **Esc** or a click elsewhere hides it, and a running search keeps going in the background. **⌘Return** searches and opens the result in the main window at the same time, **⌘O** opens the current result there, and **⌘N** clears the panel for a new question. Every quick search is saved to the library with the tag `quick`, so a question asked in passing is still there later.

A menu bar icon keeps the app reachable when its main window is closed, and an *Open at login* option starts it in the background so the shortcut is always available. The shortcut itself can be changed in the settings by clicking the field and pressing the new key combination — useful if another launcher already claims ⌥Space.

## Bringing older searches in

Searches that already exist as exports can be pulled into the library by dropping files or whole folders onto the window. Markdown works best: the first heading becomes the title, the body becomes the answer, and a trailing *References* or *Sources* list is turned into source cards. JSON exports of any shape are accepted too, and a `.md` and `.json` with the same name are merged into a single search — the Markdown for the full wording, the JSON for the sources and date. A preview lists everything before it is saved, and anything already in the library is flagged.

## Sync to a repository or a bin

Two optional sync targets keep the library on more than one machine. The first is a GitHub repository: the library is mirrored into a folder of the repo with one commit per sync, through the GitHub API, so git does not need to be installed. The second is [JSONBin.io](https://jsonbin.io), where the library is split into small chunks to fit the free plan's 100 KB record limit, and only changed chunks are uploaded.

Sync is two-way. When the same conversation gained new turns on two machines, both sets of turns are kept; deletions are recorded and propagate as well. With automatic sync turned on, the app syncs at start-up and shortly after each change.

## Appearance

The interface comes with a light theme and four dark ones — Lagoon Dark, Tokyo Night, Slate and Muted Gray — plus a setting that follows the system. Answer text size and overall interface zoom can be adjusted separately, and the sidebar collapses to a narrow strip of icons (⌘\\) when the reading area needs the room.

![A conversation about mechanistic interpretability shown in the Tokyo Night theme](guide/tokyo-night.png)

![The appearance settings: six theme swatches, a text size slider with a live sample, and an interface zoom slider](guide/settings-appearance.png)

## Installing it

Prebuilt installers for macOS (`.dmg`) and Linux (`.deb`, `.rpm`, `.AppImage`) are produced by the repository's GitHub Actions builds. The macOS build is not signed with an Apple developer certificate, so macOS blocks the first launch; clearing the quarantine flag once allows it to open:

```bash
xattr -cr "/Applications/AI Search.app"
```

Building from source needs Rust and Node.js (plus the WebKitGTK development packages on Linux):

```bash
npm install
npm run app:build
```

The installers end up under `src-tauri/target/release/bundle/`.

## Why this shape works

The pieces individually are ordinary — a web view, a folder of JSON, a search index, a global shortcut. What makes them useful together is that the moment of asking and the act of keeping are no longer separate steps. A question asked from the quick panel at the end of a reading session lands in the same library as a long, multi-turn investigation inside a project, with its sources attached, in files that remain readable without the app.

*Tools mentioned: [AI Search](https://github.com/KKrampis/AI-search), [Google AI Mode](https://www.google.com/search?udm=50), [Tauri](https://v2.tauri.app), [Svelte](https://svelte.dev), [JSONBin.io](https://jsonbin.io), [Obsidian](https://obsidian.md).*

A search worth asking is usually worth keeping — and keeping it should cost nothing.

---

**License and disclaimer.** AI Search is free software under the [GNU GPL v3](../LICENSE). It is provided "as is",
without warranty of any kind, for educational and hobbyist purposes only. It is not affiliated with or endorsed by
Google, and Google AI Mode answers can be wrong, so check the sources. You are responsible for using it in line with
Google's Terms of Service. The full disclaimer is in the [README](../README.md#license-and-disclaimer).
