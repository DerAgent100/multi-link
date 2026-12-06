use crate::overlay;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

pub fn create(app: &AppHandle, lang: &str) -> tauri::Result<()> {
    let en = lang == "en";
    let open = MenuItem::with_id(app, "open", if en { "Open Multi Link" } else { "Multi Link öffnen" }, true, None::<&str>)?;
    let ov = MenuItem::with_id(app, "overlay", if en { "Toggle overlay" } else { "Overlay an/aus" }, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", if en { "Quit" } else { "Beenden" }, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &ov, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Multi Link")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => overlay::show_main(app),
            "overlay" => overlay::toggle(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                overlay::show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
