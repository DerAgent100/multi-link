//! Discord Rich Presence: zeigt in Discord an, was gerade gespielt wird.

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};

#[derive(Default)]
pub struct Presence {
    client: Option<DiscordIpcClient>,
    app_id: String,
    shown: Option<String>,
    retry_at: i64,
}

impl Presence {
    /// `game` = (Anzeigename, Startzeit). None = nichts anzeigen.
    pub fn update(&mut self, enabled: bool, app_id: &str, game: Option<(&str, i64)>, lang: &str) {
        if !enabled || app_id.is_empty() {
            self.disconnect();
            return;
        }
        if self.app_id != app_id {
            self.disconnect();
            self.app_id = app_id.to_string();
        }
        let key = game.map(|(n, s)| format!("{n}|{s}"));
        if key == self.shown && self.client.is_some() {
            return;
        }
        let now = crate::db::now();
        if self.client.is_none() {
            if now < self.retry_at {
                return;
            }
            match DiscordIpcClient::new(app_id) {
                Ok(mut c) => {
                    if c.connect().is_ok() {
                        self.client = Some(c);
                    } else {
                        self.retry_at = now + 30; // Discord läuft nicht -> später erneut
                        return;
                    }
                }
                Err(_) => return,
            }
        }
        let client = self.client.as_mut().unwrap();
        let result = match game {
            Some((name, start)) => {
                let state = if lang == "en" { "via Multi Link" } else { "über Multi Link" };
                client.set_activity(
                    activity::Activity::new()
                        .details(name)
                        .state(state)
                        .timestamps(activity::Timestamps::new().start(start)),
                )
            }
            None => client.clear_activity(),
        };
        if result.is_err() {
            self.disconnect();
            self.retry_at = now + 30;
        } else {
            self.shown = key;
        }
    }

    fn disconnect(&mut self) {
        if let Some(mut c) = self.client.take() {
            let _ = c.clear_activity();
            let _ = c.close();
        }
        self.shown = None;
    }
}
