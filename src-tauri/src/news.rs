//! News und Patchnotes über die kostenlose Steam-News-Schnittstelle.

use crate::{db, db::NewsItem, games::GAMES, notify, state::AppState};
use serde_json::Value;
use std::time::Duration;
use tauri::{AppHandle, Manager};

fn strip(text: &str) -> String {
    // HTML/BBCode grob entfernen und kürzen
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '<' | '[' => depth += 1,
            '>' | ']' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    out.chars().take(220).collect()
}

pub async fn refresh(app: &AppHandle) -> Result<usize, String> {
    let st = app.state::<AppState>();
    let settings = st.settings();
    let mut new_items = vec![];
    for g in GAMES.iter().filter(|g| settings.game_enabled(g.id)) {
        let Some(appid) = g.steam_appid else { continue };
        let url = format!(
            "https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={appid}&count=6&maxlength=400&format=json"
        );
        let Ok(resp) = st.http.get(url).send().await else { continue };
        let Ok(v) = resp.json::<Value>().await else { continue };
        let first_time = st.with_db(|c| db::news_count(c, g.id)) == 0;
        for n in v["appnews"]["newsitems"].as_array().cloned().unwrap_or_default() {
            let item = NewsItem {
                gid: n["gid"].as_str().unwrap_or_default().to_string(),
                game: g.id.to_string(),
                title: n["title"].as_str().unwrap_or_default().to_string(),
                url: n["url"].as_str().unwrap_or_default().to_string(),
                date: n["date"].as_i64().unwrap_or(0),
                feed: n["feedlabel"].as_str().unwrap_or_default().to_string(),
                summary: strip(n["contents"].as_str().unwrap_or_default()),
            };
            if item.gid.is_empty() {
                continue;
            }
            if st.with_db(|c| db::news_insert(c, &item)) && !first_time {
                new_items.push((g.name, item.title.clone()));
            }
        }
    }
    if settings.notify_news {
        for (game, title) in new_items.iter().take(3) {
            notify::send(app, &format!("{game}: News"), title);
        }
    }
    Ok(new_items.len())
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        loop {
            let _ = refresh(&app).await;
            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn html_wird_entfernt() {
        assert_eq!(super::strip("<p>Hallo [b]Welt[/b]</p>"), "Hallo Welt");
    }
}
