//! Durchsichtiges Overlay-Fenster über dem Spiel.
//! Es greift nicht ins Spiel ein und funktioniert im randlosen Fenstermodus.

use crate::state::AppState;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// Overlay-Fenster holen oder erst jetzt erzeugen. Ausgeblendet wird es ganz freigegeben,
/// damit kein Anzeige-Prozess im Hintergrund Arbeitsspeicher belegt.
/// WebView2-Startargumente – müssen für alle Fenster gleich sein.
/// Enthält die Tauri-Standardwerte; ohne Grafikbeschleunigung zeichnet die CPU (weniger RAM).
pub fn browser_args(app: &AppHandle) -> String {
    let mut args = String::from("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection");
    if !app.state::<AppState>().settings().hardware_acceleration {
        args.push_str(" --disable-gpu --disable-gpu-compositing");
    }
    args
}

fn ensure(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    if let Some(w) = app.get_webview_window("overlay") {
        return Some(w);
    }
    let win = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
        .title("Multi Link Overlay")
        .additional_browser_args(&browser_args(app))
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .visible(false)
        .build()
        .ok()?;
    fit_to_monitor(&win);
    let _ = win.set_ignore_cursor_events(true);
    Some(win)
}

fn fit_to_monitor(win: &tauri::WebviewWindow) {
    if let Ok(Some(m)) = win.primary_monitor() {
        let _ = win.set_position(*m.position());
        let _ = win.set_size(*m.size());
    }
}

/// Hauptfenster zeigen – wurde es beim Schließen in den Infobereich freigegeben, neu erzeugen.
pub fn show_main(app: &AppHandle) {
    let win = app.get_webview_window("main").or_else(|| {
        let cfg = app.config().app.windows.iter().find(|w| w.label == "main")?.clone();
        let w = WebviewWindowBuilder::from_config(app, &cfg).ok()?.additional_browser_args(&browser_args(app)).build().ok()?;
        crate::adblock::install(&w);
        Some(w)
    });
    if let Some(w) = win {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn set_visible(app: &AppHandle, visible: bool) {
    let st = app.state::<AppState>();
    if visible {
        let Some(win) = ensure(app) else { return };
        fit_to_monitor(&win);
        let _ = win.show();
        let _ = win.set_always_on_top(true);
    } else {
        st.overlay_edit.store(false, Ordering::SeqCst);
        if let Some(win) = app.get_webview_window("overlay") {
            let _ = win.destroy();
        }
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
    let win = if on { ensure(app) } else { app.get_webview_window("overlay") };
    let Some(win) = win else {
        st.overlay_edit.store(false, Ordering::SeqCst);
        return;
    };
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

// ---------- Inventar-Panel (Destiny, im Spiel) ----------

pub const PANEL_WIDTH: f64 = 400.0;
pub const PANEL_COLLAPSED: f64 = 44.0;

fn place_panel(win: &tauri::WebviewWindow, width: f64) {
    if let Ok(Some(m)) = win.primary_monitor() {
        let scale = m.scale_factor();
        let size = m.size().to_logical::<f64>(scale);
        let pos = m.position().to_logical::<f64>(scale);
        let height = size.height - 120.0;
        let _ = win.set_size(tauri::LogicalSize::new(width, height));
        let _ = win.set_position(tauri::LogicalPosition::new(pos.x + size.width - width - 12.0, pos.y + 60.0));
    }
}

fn invpanel(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    if let Some(w) = app.get_webview_window("invpanel") {
        return Some(w);
    }
    let win = WebviewWindowBuilder::new(app, "invpanel", WebviewUrl::App("invpanel.html".into()))
        .title("Multi Link Inventar")
        .additional_browser_args(&browser_args(app))
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .visible(false)
        .build()
        .ok()?;
    place_panel(&win, PANEL_WIDTH);
    Some(win)
}

pub fn toggle_invpanel(app: &AppHandle) {
    let Some(win) = invpanel(app) else { return };
    if win.is_visible().unwrap_or(false) {
        // Ganz freigeben statt nur verstecken
        let _ = win.destroy();
    } else {
        place_panel(&win, PANEL_WIDTH);
        let _ = win.show();
        let _ = win.set_always_on_top(true);
        let _ = win.set_focus();
        let _ = app.emit_to("invpanel", "invpanel-shown", true);
    }
}

pub fn collapse_invpanel(app: &AppHandle, collapsed: bool) {
    if let Some(win) = app.get_webview_window("invpanel") {
        place_panel(&win, if collapsed { PANEL_COLLAPSED } else { PANEL_WIDTH });
    }
}
