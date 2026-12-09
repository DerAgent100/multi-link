mod commands;
mod db;
mod destiny;
mod detect;
mod discord;
mod friends;
mod games;
mod hotkeys;
mod integrations;
mod minecraft;
mod monitor;
mod news;
mod notify;
mod overlay;
mod secrets;
mod settings;
mod adblock;
mod state;
mod sysstats;
mod tray;

use tauri::Manager;
use tauri_plugin_deep_link::DeepLinkExt;

/// Verarbeitet `multilink://auth?code=...` aus dem Browser
fn handle_link(app: &tauri::AppHandle, link: &str) {
    if !link.starts_with("multilink://auth") {
        return;
    }
    if let Some((code, state)) = destiny::auth::parse_callback(link) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = destiny::commands::finish_login(&app, &code, state.as_deref()).await;
            overlay::show_main(&app);
        });
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| overlay::show_main(app)))
        .plugin(tauri_plugin_deep_link::init())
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

            // multilink://-Links (Bungie-Anmeldung)
            #[cfg(any(windows, target_os = "linux"))]
            {
                let _ = app.deep_link().register_all();
            }
            {
                let h = handle.clone();
                app.deep_link().on_open_url(move |event| {
                    for url in event.urls() {
                        handle_link(&h, url.as_str());
                    }
                });
            }
            let state = state::AppState::init()?;
            let settings = state.settings();
            let vrc = state.vrc.clone();
            app.manage(state);
            // Kaltstart über einen Anmelde-Link: erst nach dem Zustand verarbeiten
            if let Ok(Some(urls)) = app.deep_link().get_current() {
                for url in urls {
                    handle_link(&handle, url.as_str());
                }
            }

            // Installierte Spiele beim Start suchen
            {
                let st = handle.state::<state::AppState>();
                let found = detect::scan(&settings);
                st.with_db(|c| db::installed_replace(c, &found)).ok();
            }

            tray::create(&handle, &settings.language)?;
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
            destiny::commands::start_background(handle.clone());
            if settings.vrchat_osc {
                integrations::vrchat::start(handle.clone(), vrc);
            }

            // Reste früherer Sitzungen aus dem offiziellen Minecraft Launcher entfernen
            {
                let root = minecraft::root(&handle.state::<state::AppState>().settings());
                std::thread::spawn(move || minecraft::official::cleanup_on_start(&root));
                // Auto-Start-Wächter der eigenen Server
                minecraft::srv_commands::arm_all(&handle);
            }

            // Hauptfenster selbst erzeugen (mit den passenden WebView2-Argumenten);
            // beim Autostart nur im Infobereich starten
            if !std::env::args().any(|a| a == "--minimized") {
                overlay::show_main(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let st = window.state::<state::AppState>();
                    if st.settings().close_to_tray {
                        // Fenster schließen (gibt die Oberfläche frei), App läuft im Infobereich weiter
                        let _ = api;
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
            commands::open_tool_window,
            commands::wot_account,
            commands::wot_login,
            commands::wot_logout,
            minecraft::commands::mc_overview,
            minecraft::commands::mc_versions,
            minecraft::commands::mc_loader_versions,
            minecraft::commands::mc_create_instance,
            minecraft::commands::mc_install,
            minecraft::commands::mc_update_instance,
            minecraft::commands::mc_delete_instance,
            minecraft::commands::mc_content,
            minecraft::commands::mc_toggle_content,
            minecraft::commands::mc_open_folder,
            minecraft::commands::mc_launch,
            minecraft::commands::mc_kill,
            minecraft::commands::mc_cancel_wait,
            minecraft::commands::mc_log,
            minecraft::commands::mc_open_log_window,
            minecraft::commands::mc_show_in_app,
            minecraft::commands::mc_upload_log,
            minecraft::commands::mc_login_start,
            minecraft::commands::mc_login_cancel,
            minecraft::commands::mc_remove_account,
            minecraft::commands::mc_set_active,
            minecraft::commands::mc_search,
            minecraft::commands::mc_tracked,
            minecraft::commands::mc_install_content,
            minecraft::commands::mc_check_updates,
            minecraft::commands::mc_apply_updates,
            minecraft::commands::mc_remove_content,
            minecraft::commands::mc_install_modpack,
            minecraft::commands::mc_manual_list,
            minecraft::commands::mc_importable,
            minecraft::commands::mc_import,
            minecraft::commands::mc_fetch_missing,
            minecraft::srv_commands::srv_list,
            minecraft::srv_commands::srv_create,
            minecraft::srv_commands::srv_create_from_pack,
            minecraft::srv_commands::srv_update,
            minecraft::srv_commands::srv_delete,
            minecraft::srv_commands::srv_reinstall,
            minecraft::srv_commands::srv_accept_eula,
            minecraft::srv_commands::srv_start,
            minecraft::srv_commands::srv_stop,
            minecraft::srv_commands::srv_kill,
            minecraft::srv_commands::srv_send,
            minecraft::srv_commands::srv_log,
            minecraft::srv_commands::srv_properties,
            minecraft::srv_commands::srv_save_properties,
            minecraft::srv_commands::srv_players,
            minecraft::srv_commands::srv_stats,
            minecraft::srv_commands::srv_worlds,
            minecraft::srv_commands::srv_set_world,
            minecraft::srv_commands::srv_delete_world,
            minecraft::srv_commands::srv_import_world,
            minecraft::srv_commands::srv_backups,
            minecraft::srv_commands::srv_backup_now,
            minecraft::srv_commands::srv_restore,
            minecraft::srv_commands::srv_delete_backup,
            minecraft::srv_commands::srv_net,
            minecraft::srv_commands::srv_upnp,
            minecraft::srv_commands::srv_open_folder,
            minecraft::srv_commands::srv_loader_versions,
            commands::list_friends,
            commands::save_friend,
            commands::delete_friend,
            commands::refresh_steam_friends,
            commands::overlay_toggle,
            commands::overlay_set_edit,
            commands::overlay_is_edit,
            commands::restart_app,
            commands::save_widget,
            commands::vrchat_status,
            commands::vrchat_chatbox,
            commands::data_info,
            commands::cleanup_now,
            commands::check_update,
            commands::install_update,
            destiny::commands::destiny_status,
            destiny::commands::destiny_login,
            destiny::commands::destiny_login_code,
            destiny::commands::destiny_logout,
            destiny::commands::destiny_inventory,
            destiny::commands::destiny_tags,
            destiny::commands::destiny_set_tag,
            destiny::commands::destiny_move,
            destiny::commands::destiny_lock,
            destiny::commands::destiny_loadouts,
            destiny::commands::destiny_save_loadout,
            destiny::commands::destiny_delete_loadout,
            destiny::commands::destiny_loadout_from_equipped,
            destiny::commands::destiny_apply_loadout,
            destiny::commands::destiny_import_dim,
            destiny::commands::destiny_reload_wishlists,
            destiny::commands::destiny_optimize,
            destiny::commands::destiny_progress,
            destiny::commands::destiny_vendors,
            destiny::commands::destiny_vault_unneeded,
            destiny::commands::destiny_pull_postmaster,
            destiny::commands::invpanel_toggle,
            destiny::commands::invpanel_collapse,
        ])
        .build(tauri::generate_context!())
        .expect("Multi Link konnte nicht gestartet werden")
        .run(|_app, event| {
            // Ohne offene Fenster weiterlaufen (Infobereich); nur „Beenden“ (exit mit Code) beendet
            if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}
