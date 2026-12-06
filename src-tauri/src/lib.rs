mod commands;
mod db;
mod detect;
mod discord;
mod friends;
mod games;
mod hotkeys;
mod integrations;
mod monitor;
mod news;
mod notify;
mod overlay;
mod secrets;
mod settings;
mod state;
mod sysstats;
mod tray;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| overlay::show_main(app)))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(hotkeys::plugin())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let state = state::AppState::init()?;
            let settings = state.settings();
            let vrc = state.vrc.clone();
            app.manage(state);

            // Installierte Spiele beim Start suchen
            {
                let st = handle.state::<state::AppState>();
                let found = detect::scan(&settings);
                st.with_db(|c| db::installed_replace(c, &found)).ok();
            }

            tray::create(&handle, &settings.language)?;
            overlay::create(&handle)?;
            hotkeys::register_from_settings(&handle);
            {
                use tauri_plugin_autostart::ManagerExt;
                let auto = handle.autolaunch();
                let _ = if settings.autostart { auto.enable() } else { auto.disable() };
            }

            monitor::start(handle.clone());
            sysstats::start(handle.clone());
            integrations::warthunder::start(handle.clone());
            news::start(handle.clone());
            friends::start(handle.clone());
            if settings.vrchat_osc {
                integrations::vrchat::start(handle.clone(), vrc);
            }

            // Beim Autostart nur im Infobereich starten
            if std::env::args().any(|a| a == "--minimized") {
                if let Some(w) = handle.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let st = window.state::<state::AppState>();
                    if st.settings().close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        window.app_handle().exit(0);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::set_secret,
            commands::secret_status,
            commands::list_games,
            commands::scan_games,
            commands::launch_game,
            commands::live_status,
            commands::playtime_days,
            commands::get_stats,
            commands::stats_history,
            commands::refresh_stats,
            commands::get_matches,
            commands::get_news,
            commands::refresh_news,
            commands::open_url,
            commands::list_friends,
            commands::save_friend,
            commands::delete_friend,
            commands::refresh_steam_friends,
            commands::overlay_toggle,
            commands::overlay_set_edit,
            commands::save_widget,
            commands::vrchat_status,
            commands::vrchat_chatbox,
            commands::data_info,
            commands::cleanup_now,
            commands::check_update,
            commands::install_update,
        ])
        .run(tauri::generate_context!())
        .expect("Multi Link konnte nicht gestartet werden");
}
