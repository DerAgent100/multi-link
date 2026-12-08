//! Hintergrund-Überwachung: erkennt laufende Spiele, erfasst Spielzeit,
//! aktualisiert Discord und blendet das Overlay ein/aus.

use crate::{db, discord::Presence, games::GAMES, overlay, state::AppState};
use std::collections::HashSet;
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};
use tauri::{AppHandle, Emitter, Manager};

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut sys = System::new_with_specifics(RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing()));
        let mut current: Option<(String, i64)> = None; // (Spiel, Session-ID)
        let mut last_touch = 0i64;
        let mut presence = Presence::default();

        loop {
            let st = app.state::<AppState>();
            sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
            let names: HashSet<String> = sys
                .processes()
                .values()
                .map(|p| p.name().to_string_lossy().to_lowercase())
                .collect();
            let settings = st.settings();
            let running = GAMES
                .iter()
                .filter(|g| settings.game_enabled(g.id))
                .find(|g| g.processes.iter().any(|p| names.contains(*p)))
                .map(|g| g.id.to_string())
                // Minecraft läuft als Java-Prozess – erkannt über die selbst gestarteten Instanzen
                .or_else(|| (settings.game_enabled("minecraft") && st.mc.any_running()).then(|| "minecraft".to_string()));

            let now = db::now();
            let changed = running.as_deref() != current.as_ref().map(|(g, _)| g.as_str());
            if changed {
                // Alte Sitzung abschließen
                if let Some((_, id)) = current.take() {
                    st.with_db(|c| db::session_touch(c, id, now)).ok();
                }
                if let Some(g) = &running {
                    if let Ok(id) = st.with_db(|c| db::session_start(c, g, now)) {
                        current = Some((g.clone(), id));
                        last_touch = now;
                    }
                }
                {
                    let mut live = st.live.write().unwrap();
                    live.running = running.clone();
                    live.since = now;
                }
                let _ = app.emit("game-status", st.live());
                overlay::on_game_changed(&app, running.as_deref());
            } else if let Some((_, id)) = &current {
                if now - last_touch >= 15 {
                    st.with_db(|c| db::session_touch(c, *id, now)).ok();
                    last_touch = now;
                }
            }

            let since = st.live().since;
            let game = running
                .as_deref()
                .and_then(crate::games::get)
                .map(|g| (g.name, since));
            presence.update(settings.discord_enabled, &settings.discord_app_id, game, &settings.language);

            std::thread::sleep(Duration::from_secs(3));
        }
    });
}
