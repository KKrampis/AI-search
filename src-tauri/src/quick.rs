// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 K. Krampis
//! Quick search: a floating, Spotlight-style panel toggled by a global
//! keyboard shortcut (default ⌥Space), plus the menu bar / tray icon that
//! keeps the app reachable while its main window is closed.

use crate::error::{AppError, AppResult};
use crate::google::{MAIN_LABEL, QUICK_LABEL};
use std::sync::Mutex;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

pub const QUICK_WIDTH: f64 = 720.0;
pub const QUICK_MIN_HEIGHT: f64 = 76.0;
const TRAY_ID: &str = "ai-search";

#[cfg(target_os = "macos")]
const TRAY_ICON: &[u8] = include_bytes!("../icons/tray-template.png");
#[cfg(not(target_os = "macos"))]
const TRAY_ICON: &[u8] = include_bytes!("../icons/32x32.png");

#[derive(Default)]
pub struct QuickState {
    /// Shortcut currently registered ("" = none).
    pub shortcut: Mutex<String>,
    /// Why the shortcut couldn't be registered, if it couldn't.
    pub error: Mutex<Option<String>>,
    menu_item: Mutex<Option<MenuItem<Wry>>>,
    /// When the panel was last shown: focus changes right after showing it
    /// are ignored, so it can't hide itself while appearing.
    shown_at: Mutex<Option<std::time::Instant>>,
}

/// Hide on focus loss (Spotlight-style), except just after it was shown.
pub fn on_blur(app: &AppHandle) {
    let recent = app
        .state::<QuickState>()
        .shown_at
        .lock()
        .unwrap()
        .map(|t| t.elapsed() < std::time::Duration::from_millis(600))
        .unwrap_or(false);
    if !recent {
        hide(app);
    }
}

/// "Alt+Space" -> "⌥Space" on macOS, "Alt+Space" elsewhere.
pub fn pretty_shortcut(s: &str) -> String {
    if !cfg!(target_os = "macos") {
        return s.to_string();
    }
    s.split('+')
        .map(|p| match p.trim().to_ascii_lowercase().as_str() {
            "alt" | "option" => "⌥".to_string(),
            "shift" => "⇧".to_string(),
            "control" | "ctrl" => "⌃".to_string(),
            "command" | "cmd" | "super" | "meta" | "commandorcontrol" | "cmdorctrl" => "⌘".to_string(),
            other => {
                let mut c = other.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        })
        .collect()
}

pub fn create_window(app: &AppHandle) -> AppResult<WebviewWindow> {
    if let Some(w) = app.get_webview_window(QUICK_LABEL) {
        return Ok(w);
    }
    // Same frontend bundle as the main window; it renders the panel when its
    // window label is "quick".
    let b = WebviewWindowBuilder::new(app, QUICK_LABEL, WebviewUrl::App("index.html".into()))
        .title("AI Search — Quick search")
        .inner_size(QUICK_WIDTH, QUICK_MIN_HEIGHT)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .shadow(true)
        .visible(false)
        .center();
    Ok(b.build()?)
}

/// Show the panel (centred, focused) or hide it if it is already in front.
pub fn toggle(app: &AppHandle) {
    let Ok(w) = create_window(app) else { return };
    let visible = w.is_visible().unwrap_or(false);
    let focused = w.is_focused().unwrap_or(false);
    let just_shown = app
        .state::<QuickState>()
        .shown_at
        .lock()
        .unwrap()
        .map(|t| t.elapsed() < std::time::Duration::from_millis(600))
        .unwrap_or(false);
    if visible && (focused || just_shown) {
        let _ = w.hide();
    } else {
        show(app, &w);
    }
}

pub fn show(app: &AppHandle, w: &WebviewWindow) {
    *app.state::<QuickState>().shown_at.lock().unwrap() = Some(std::time::Instant::now());
    // Re-centre on whichever screen is current.
    let _ = w.center();
    let _ = w.show();
    let _ = w.set_focus();
    let _ = app.emit_to(QUICK_LABEL, "quick-shown", ());
}

pub fn hide(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(QUICK_LABEL) {
        let _ = w.hide();
    }
}

/// The panel grows with its content (answer area) up to a cap set by the UI.
pub fn resize(app: &AppHandle, height: f64) -> AppResult<()> {
    if let Some(w) = app.get_webview_window(QUICK_LABEL) {
        let h = height.clamp(QUICK_MIN_HEIGHT, 900.0);
        w.set_size(LogicalSize::new(QUICK_WIDTH, h))?;
    }
    Ok(())
}

/// Register the global shortcut, replacing the previous one. On failure the
/// previous shortcut is restored and the error is returned.
pub fn register_shortcut(app: &AppHandle, accel: &str) -> AppResult<()> {
    let state = app.state::<QuickState>();
    let gs = app.global_shortcut();
    let previous = state.shortcut.lock().unwrap().clone();
    let accel = accel.trim().to_string();

    let install = |a: &str| -> Result<(), String> {
        if a.is_empty() {
            return Ok(());
        }
        let sc: Shortcut = a.parse().map_err(|e| format!("“{a}” isn't a valid shortcut ({e})"))?;
        gs.on_shortcut(sc, |app, _sc, ev| {
            if ev.state == ShortcutState::Pressed {
                toggle(app);
            }
        })
        .map_err(|e| format!("Couldn't register {}: {e}. Another app may already use it.", pretty_shortcut(a)))
    };

    let _ = gs.unregister_all();
    match install(&accel) {
        Ok(()) => {
            *state.shortcut.lock().unwrap() = accel.clone();
            *state.error.lock().unwrap() = None;
            update_menu_label(app, &accel);
            Ok(())
        }
        Err(e) => {
            let _ = gs.unregister_all();
            if previous != accel {
                let _ = install(&previous);
            }
            *state.error.lock().unwrap() = Some(e.clone());
            Err(AppError::msg(e))
        }
    }
}

fn quick_label(accel: &str) -> String {
    if accel.trim().is_empty() {
        "Quick search".into()
    } else {
        format!("Quick search    {}", pretty_shortcut(accel))
    }
}

fn update_menu_label(app: &AppHandle, accel: &str) {
    if let Some(item) = app.state::<QuickState>().menu_item.lock().unwrap().as_ref() {
        let _ = item.set_text(quick_label(accel));
    }
}

/// Bring the main window back (it may be hidden), optionally opening a conversation.
pub fn show_main(app: &AppHandle, conv_id: Option<String>) {
    if let Some(w) = app.get_webview_window(MAIN_LABEL) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    if let Some(id) = conv_id {
        let _ = app.emit_to(MAIN_LABEL, "navigate", serde_json::json!({ "convId": id }));
    }
}

pub fn create_tray(app: &AppHandle, accel: &str, visible: bool) -> AppResult<()> {
    let quick = MenuItem::with_id(app, "quick", quick_label(accel), true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open AI Search", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit AI Search", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&quick, &open, &sep, &quit])?;
    *app.state::<QuickState>().menu_item.lock().unwrap() = Some(quick);

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::from_bytes(TRAY_ICON)?)
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip("AI Search")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "quick" => toggle(app),
            "open" => show_main(app, None),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    tray.set_visible(visible)?;
    Ok(())
}

pub fn set_tray_visible(app: &AppHandle, visible: bool) {
    if let Some(t) = app.tray_by_id(TRAY_ID) {
        let _ = t.set_visible(visible);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pretty() {
        let p = super::pretty_shortcut("Alt+Shift+Space");
        if cfg!(target_os = "macos") {
            assert_eq!(p, "⌥⇧Space");
        } else {
            assert_eq!(p, "Alt+Shift+Space");
        }
    }
}
