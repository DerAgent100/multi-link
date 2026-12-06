//! Durchsichtiges Overlay-Fenster über dem Spiel.
//! Es greift nicht ins Spiel ein und funktioniert im randlosen Fenstermodus.

use crate::state::AppState;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let win = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("Multi Link Overlay")
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .visible(false)
        .build()?;
    fit_to_monitor(&win);
    let _ = win.set_ignore_cursor_events(true);
    Ok(())
}

fn fit_to_monitor(win: &tauri::WebviewWindow) {
    if let Ok(Some(m)) = win.primary_monitor() {
        let _ = win.set_position(*m.position());
        let _ = win.set_size(*m.size());
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn set_visible(app: &AppHandle, visible: bool) {
    let st = app.state::<AppState>();
    let Some(win) = app.get_webview_window("overlay") else { return };
    if visible {
        fit_to_monitor(&win);
        let _ = win.show();
        let _ = win.set_always_on_top(true);
    } else {
        set_edit(app, false);
        let _ = win.hide();
    }
    st.overlay_visible.store(visible, Ordering::SeqCst);
    let _ = app.emit("overlay-visible", visible);
}

/// Hotkey / Tray: Overlay umschalten. Gilt bis zum nächsten Spielwechsel.
pub fn toggle(app: &AppHandle) {
    let st = app.state::<AppState>();
    let live = st.live();
    if let Some(g) = &live.running {
        if st.settings().overlay_mode_for(g) == "off" {
            return;
        }
    }
    let now = !st.overlay_visible.load(Ordering::SeqCst);
    *st.overlay_manual.lock().unwrap() = Some(now);
    set_visible(app, now);
}

/// Bearbeitungsmodus: Widgets lassen sich mit der Maus verschieben.
pub fn set_edit(app: &AppHandle, on: bool) {
    let st = app.state::<AppState>();
    let Some(win) = app.get_webview_window("overlay") else { return };
    if on && !st.overlay_visible.load(Ordering::SeqCst) {
        fit_to_monitor(&win);
        let _ = win.show();
        st.overlay_visible.store(true, Ordering::SeqCst);
        let _ = app.emit("overlay-visible", true);
    }
    let _ = win.set_ignore_cursor_events(!on);
    if on {
        let _ = win.set_focus();
    }
    st.overlay_edit.store(on, Ordering::SeqCst);
    let _ = app.emit("overlay-edit", on);
}

pub fn toggle_edit(app: &AppHandle) {
    let st = app.state::<AppState>();
    let on = !st.overlay_edit.load(Ordering::SeqCst);
    set_edit(app, on);
}

/// Wird vom Spiel-Monitor aufgerufen, wenn sich das laufende Spiel ändert.
pub fn on_game_changed(app: &AppHandle, running: Option<&str>) {
    let st = app.state::<AppState>();
    *st.overlay_manual.lock().unwrap() = None;
    let show = match running {
        Some(g) => st.settings().overlay_mode_for(g) == "auto",
        None => false,
    };
    set_visible(app, show);
}
