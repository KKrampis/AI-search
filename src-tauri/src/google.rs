// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 K. Krampis
//! The Google AI Mode window.
//!
//! A real, persistent webview pointed at google.com — so it carries your own
//! cookies / sign-in, and you can solve a CAPTCHA in it when Google asks.
//! A small bridge script (bridge/google_bridge.js) is injected into it; that
//! script is the only thing on the page allowed to talk to the app, and only
//! through the `bridge_report` command (see capabilities/google.json).

use crate::error::{AppError, AppResult};
use crate::settings::GoogleSettings;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const GOOGLE_LABEL: &str = "google";
pub const MAIN_LABEL: &str = "main";
pub const QUICK_LABEL: &str = "quick";
/// Windows showing the app's own UI. Events never go to the Google window,
/// so Google's page can't observe your library.
pub const UI_LABELS: [&str; 2] = [MAIN_LABEL, QUICK_LABEL];

/// Send an event to the app's own windows only.
pub fn emit_ui<S: Serialize + Clone>(app: &AppHandle, event: &str, payload: S) {
    for label in UI_LABELS {
        if app.get_webview_window(label).is_some() {
            let _ = app.emit_to(label, event, payload.clone());
        }
    }
}

struct ActiveJob {
    job_id: String,
    conv_id: String,
    started: Instant,
    limit: Duration,
}

/// Search state shared by every window: there is one Google window, so one
/// search at a time, and one Google AI Mode thread on screen.
#[derive(Default)]
pub struct GoogleState {
    active: Mutex<Option<ActiveJob>>,
    /// Conversation whose AI Mode thread is currently open in the Google window.
    thread: Mutex<Option<String>>,
}

impl GoogleState {
    fn busy(&self) -> Option<String> {
        let mut a = self.active.lock().unwrap();
        if let Some(j) = a.as_ref() {
            if j.started.elapsed() > j.limit {
                *a = None; // stale: the window that started it never finished it
            }
        }
        a.as_ref().map(|j| j.conv_id.clone())
    }

    pub fn thread(&self) -> Option<String> {
        self.thread.lock().unwrap().clone()
    }

    pub fn clear_active(&self) {
        *self.active.lock().unwrap() = None;
    }
}
const BRIDGE_JS: &str = include_str!("bridge/google_bridge.js");

/// Embedded WebKit does not identify as Safari: macOS WKWebView sends
/// "…AppleWebKit/605.1.15 (KHTML, like Gecko)" with no "Version/… Safari/…"
/// token, and WebKitGTK sends its own string. Google treats both as unknown
/// browsers and serves its stripped-down "heirloom" pages, which have no AI
/// Mode. A Safari UA matches the real engine (WebKit) on both platforms.
const DEFAULT_UA: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AskRequest {
    pub job_id: String,
    pub prompt: String,
    /// "new" starts a fresh AI Mode thread; "followup" continues the one on screen.
    pub mode: String,
    /// Conversation the answer belongs to (tracks which thread is on screen).
    #[serde(default)]
    pub conv_id: String,
}

fn hl(s: &GoogleSettings) -> String {
    let h = s.hl.trim();
    urlencoding::encode(if h.is_empty() { "en" } else { h }).into_owned()
}

fn parse_url(u: &str) -> AppResult<Url> {
    u.parse::<Url>().map_err(|e| AppError::msg(format!("bad url {u}: {e}")))
}

pub fn ensure_window(app: &AppHandle, s: &GoogleSettings) -> AppResult<WebviewWindow> {
    if let Some(w) = app.get_webview_window(GOOGLE_LABEL) {
        return Ok(w);
    }
    let start = parse_url(&format!("https://www.google.com/search?udm=50&hl={}", hl(s)))?;
    let mut b = WebviewWindowBuilder::new(app, GOOGLE_LABEL, WebviewUrl::External(start))
        .title("Google AI Mode — AI Search")
        .inner_size(1100.0, 820.0)
        .min_inner_size(480.0, 400.0)
        .visible(s.show_window)
        .initialization_script(BRIDGE_JS);
    let custom = s.user_agent.trim();
    b = b.user_agent(if custom.is_empty() { DEFAULT_UA } else { custom });
    Ok(b.build()?)
}

pub fn ask(app: &AppHandle, s: &GoogleSettings, req: AskRequest) -> AppResult<()> {
    if req.prompt.trim().is_empty() {
        return Err(AppError::msg("empty prompt"));
    }
    let state = app.state::<GoogleState>();
    if state.busy().is_some() {
        return Err(AppError::msg("Another search is still running — wait for it to finish or stop it first."));
    }
    let w = ensure_window(app, s)?;
    *state.active.lock().unwrap() = Some(ActiveJob {
        job_id: req.job_id.clone(),
        conv_id: req.conv_id.clone(),
        started: Instant::now(),
        limit: Duration::from_secs(s.timeout_secs as u64 + 90),
    });
    if req.mode != "followup" {
        *state.thread.lock().unwrap() = None; // navigating away from the old thread
    }
    start_poller(app.clone());
    let job = serde_json::json!({
        "jobId": req.job_id,
        "prompt": req.prompt,
        "timeoutSecs": s.timeout_secs,
        "stableMs": s.stable_ms,
        "selectors": s.answer_selectors,
        "inputSelectors": s.input_selectors,
    });
    if req.mode == "followup" {
        let js = format!(
            "(function(){{var j={job};\
             if(window.__aisBridge){{window.__aisBridge.followUp(j);}}\
             else if(window.__TAURI_INTERNALS__){{window.__TAURI_INTERNALS__.invoke('bridge_report',{{report:{{jobId:j.jobId,kind:'error',code:'no_bridge',message:'The Google page is not ready.'}}}});}}}})();"
        );
        w.eval(&js)?;
    } else {
        let fragment = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&job)?);
        let url = format!(
            "https://www.google.com/search?udm=50&hl={}&q={}#__ais={}",
            hl(s),
            urlencoding::encode(&req.prompt),
            fragment
        );
        if let Err(e) = w.navigate(parse_url(&url)?) {
            state.clear_active();
            return Err(e.into());
        }
    }
    if s.show_window {
        let _ = w.show();
    }
    Ok(())
}

/// Close the Google window for good (it is recreated on the next search),
/// e.g. so a new user agent takes effect. Cookies are kept on disk.
pub fn reset(app: &AppHandle) -> AppResult<()> {
    if let Some(w) = app.get_webview_window(GOOGLE_LABEL) {
        w.destroy()?;
    }
    Ok(())
}

/// Drive the bridge from outside: page timers in hidden windows are throttled.
pub fn poll(app: &AppHandle) -> AppResult<()> {
    if let Some(w) = app.get_webview_window(GOOGLE_LABEL) {
        w.eval("window.__aisBridge && window.__aisBridge.poll && window.__aisBridge.poll();")?;
    }
    Ok(())
}

/// Poll the bridge from Rust while a search runs. Unlike a timer in any of
/// the app's windows, this keeps going when every window is hidden.
fn start_poller(app: AppHandle) {
    static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering;
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(800)).await;
            if app.state::<GoogleState>().busy().is_none() {
                break;
            }
            let _ = poll(&app);
        }
        RUNNING.store(false, Ordering::SeqCst);
        // A job may have started between the check and the store.
        if app.state::<GoogleState>().busy().is_some() {
            start_poller(app);
        }
    });
}

pub fn cancel(app: &AppHandle) -> AppResult<()> {
    app.state::<GoogleState>().clear_active();
    if let Some(w) = app.get_webview_window(GOOGLE_LABEL) {
        w.eval("window.__aisBridge && window.__aisBridge.cancel();")?;
    }
    Ok(())
}

pub fn show(app: &AppHandle, s: &GoogleSettings, visible: bool) -> AppResult<()> {
    if visible {
        let w = ensure_window(app, s)?;
        w.show()?;
        let _ = w.unminimize();
        let _ = w.set_focus();
    } else if let Some(w) = app.get_webview_window(GOOGLE_LABEL) {
        w.hide()?;
    }
    Ok(())
}

pub fn home(app: &AppHandle, s: &GoogleSettings) -> AppResult<()> {
    let w = ensure_window(app, s)?;
    w.navigate(parse_url(&format!("https://www.google.com/search?udm=50&hl={}", hl(s)))?)?;
    Ok(())
}

pub fn debug_dump(app: &AppHandle) -> AppResult<()> {
    match app.get_webview_window(GOOGLE_LABEL) {
        Some(w) => Ok(w.eval("window.__aisBridge && window.__aisBridge.debugDump();")?),
        None => Err(AppError::msg("The Google window isn't open yet — run a search first.")),
    }
}

/// Forward a report from the bridge script to the app UI, keeping the shared
/// job / thread state in step with it.
pub fn forward_report(app: &AppHandle, from_label: &str, report: serde_json::Value) -> AppResult<()> {
    if from_label != GOOGLE_LABEL {
        return Err(AppError::msg("bridge_report is only accepted from the Google window"));
    }
    let state = app.state::<GoogleState>();
    let kind = report.get("kind").and_then(|k| k.as_str()).unwrap_or("");
    let job_id = report.get("jobId").and_then(|k| k.as_str());
    match (kind, job_id) {
        ("done" | "error", Some(id)) => {
            let mut a = state.active.lock().unwrap();
            if a.as_ref().map(|j| j.job_id == id).unwrap_or(false) {
                let job = a.take().unwrap();
                if kind == "done" {
                    *state.thread.lock().unwrap() = Some(job.conv_id);
                }
            }
        }
        // A page load without a job: you navigated the Google window yourself.
        ("ready", None) => *state.thread.lock().unwrap() = None,
        _ => {}
    }
    emit_ui(app, "google-report", report);
    Ok(())
}
