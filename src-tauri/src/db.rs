//! SQLite-Datenbank: Einstellungen, Spielzeit, Statistik-Verlauf, News, Freunde.

use crate::settings::Settings;
use chrono::{Duration, Local, TimeZone};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sessions (
    id INTEGER PRIMARY KEY, game TEXT NOT NULL, start INTEGER NOT NULL, end INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS idx_sessions_game ON sessions(game);
CREATE TABLE IF NOT EXISTS snapshots (
    id INTEGER PRIMARY KEY, game TEXT NOT NULL, ts INTEGER NOT NULL, data TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS idx_snapshots_game ON snapshots(game, ts);
CREATE TABLE IF NOT EXISTS news (
    gid TEXT PRIMARY KEY, game TEXT NOT NULL, title TEXT NOT NULL, url TEXT NOT NULL,
    date INTEGER NOT NULL, feed TEXT NOT NULL DEFAULT '', summary TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS idx_news_date ON news(date);
CREATE TABLE IF NOT EXISTS friends (
    id INTEGER PRIMARY KEY, name TEXT NOT NULL, steamid TEXT NOT NULL DEFAULT '',
    note TEXT NOT NULL DEFAULT '', squad TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS d_tags (
    item_id TEXT PRIMARY KEY, tag TEXT NOT NULL DEFAULT '', notes TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS d_loadouts (
    id INTEGER PRIMARY KEY, version INTEGER NOT NULL DEFAULT 2, name TEXT NOT NULL,
    class_type INTEGER NOT NULL, items TEXT NOT NULL, created INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS installed (
    game TEXT PRIMARY KEY, source TEXT NOT NULL, launch TEXT NOT NULL);
"#;

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
    conn.execute_batch(SCHEMA)?;
    Ok(conn)
}

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

// ---------- Einstellungen ----------

pub fn load_settings(c: &Connection) -> Settings {
    c.query_row("SELECT value FROM kv WHERE key='settings'", [], |r| r.get::<_, String>(0))
        .optional()
        .ok()
        .flatten()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(c: &Connection, s: &Settings) -> rusqlite::Result<()> {
    let json = serde_json::to_string(s).unwrap_or_default();
    c.execute(
        "INSERT INTO kv(key,value) VALUES('settings',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        params![json],
    )?;
    Ok(())
}

// ---------- Spielzeit ----------

pub fn session_start(c: &Connection, game: &str, ts: i64) -> rusqlite::Result<i64> {
    c.execute("INSERT INTO sessions(game,start,end) VALUES(?1,?2,?2)", params![game, ts])?;
    Ok(c.last_insert_rowid())
}

pub fn session_touch(c: &Connection, id: i64, ts: i64) -> rusqlite::Result<()> {
    c.execute("UPDATE sessions SET end=?2 WHERE id=?1", params![id, ts])?;
    Ok(())
}

/// Gespielte Sekunden im Zeitraum [from, to], optional nur für ein Spiel.
pub fn playtime(c: &Connection, game: Option<&str>, from: i64, to: i64) -> i64 {
    c.query_row(
        "SELECT COALESCE(SUM(MIN(end, ?2) - MAX(start, ?1)), 0) FROM sessions
         WHERE end > ?1 AND start < ?2 AND (?3 IS NULL OR game = ?3)",
        params![from, to, game],
        |r| r.get(0),
    )
    .unwrap_or(0)
}

pub fn local_day_start(days_ago: i64) -> i64 {
    let day = Local::now().date_naive() - Duration::days(days_ago);
    let midnight = day.and_hms_opt(0, 0, 0).unwrap();
    Local
        .from_local_datetime(&midnight)
        .earliest()
        .map(|d| d.timestamp())
        .unwrap_or_else(now)
}

#[derive(Serialize)]
pub struct DayPlay {
    pub date: String,
    pub seconds: i64,
}

pub fn playtime_days(c: &Connection, days: i64) -> Vec<DayPlay> {
    (0..days)
        .rev()
        .map(|i| {
            let start = local_day_start(i);
            let end = if i == 0 { now() } else { local_day_start(i - 1) };
            let date = Local
                .timestamp_opt(start, 0)
                .single()
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_default();
            DayPlay { date, seconds: playtime(c, None, start, end) }
        })
        .collect()
}

// ---------- Statistik-Verlauf ----------

pub fn snapshot_add(c: &Connection, game: &str, data: &Value) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO snapshots(game,ts,data) VALUES(?1,?2,?3)",
        params![game, now(), data.to_string()],
    )?;
    Ok(())
}

pub fn snapshot_latest(c: &Connection, game: &str) -> Option<Value> {
    c.query_row(
        "SELECT data FROM snapshots WHERE game=?1 ORDER BY ts DESC LIMIT 1",
        params![game],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
    .and_then(|s| serde_json::from_str(&s).ok())
}

pub fn snapshot_history(c: &Connection, game: &str, limit: i64) -> Vec<Value> {
    let mut stmt = match c.prepare(
        "SELECT data FROM (SELECT data, ts FROM snapshots WHERE game=?1 ORDER BY ts DESC LIMIT ?2) ORDER BY ts ASC",
    ) {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    stmt.query_map(params![game, limit], |r| r.get::<_, String>(0))
        .map(|rows| rows.flatten().filter_map(|s| serde_json::from_str(&s).ok()).collect())
        .unwrap_or_default()
}

/// Löscht Statistik-Verlauf und News, die älter als `days` Tage sind (0 = nichts löschen).
pub fn cleanup(c: &Connection, days: u32) {
    if days == 0 {
        return;
    }
    let cutoff = now() - days as i64 * 86400;
    let _ = c.execute("DELETE FROM snapshots WHERE ts < ?1", params![cutoff]);
    let _ = c.execute("DELETE FROM news WHERE date < ?1", params![cutoff]);
}

// ---------- Installierte Spiele ----------

pub struct Installed {
    pub game: String,
    pub source: String,
    pub launch: String,
}

pub fn installed_replace(c: &Connection, list: &[Installed]) -> rusqlite::Result<()> {
    c.execute("DELETE FROM installed", [])?;
    for i in list {
        c.execute(
            "INSERT OR REPLACE INTO installed(game,source,launch) VALUES(?1,?2,?3)",
            params![i.game, i.source, i.launch],
        )?;
    }
    Ok(())
}

pub fn installed_all(c: &Connection) -> Vec<Installed> {
    let mut stmt = match c.prepare("SELECT game,source,launch FROM installed") {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    stmt.query_map([], |r| {
        Ok(Installed { game: r.get(0)?, source: r.get(1)?, launch: r.get(2)? })
    })
    .map(|rows| rows.flatten().collect())
    .unwrap_or_default()
}

// ---------- News ----------

#[derive(Serialize, Clone)]
pub struct NewsItem {
    pub gid: String,
    pub game: String,
    pub title: String,
    pub url: String,
    pub date: i64,
    pub feed: String,
    pub summary: String,
}

/// Fügt eine News ein. Gibt true zurück, wenn sie neu war.
pub fn news_insert(c: &Connection, n: &NewsItem) -> bool {
    c.execute(
        "INSERT OR IGNORE INTO news(gid,game,title,url,date,feed,summary) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![n.gid, n.game, n.title, n.url, n.date, n.feed, n.summary],
    )
    .map(|n| n > 0)
    .unwrap_or(false)
}

pub fn news_count(c: &Connection, game: &str) -> i64 {
    c.query_row("SELECT COUNT(*) FROM news WHERE game=?1", params![game], |r| r.get(0))
        .unwrap_or(0)
}

pub fn news_list(c: &Connection, game: Option<&str>, limit: i64) -> Vec<NewsItem> {
    let mut stmt = match c.prepare(
        "SELECT gid,game,title,url,date,feed,summary FROM news
         WHERE (?1 IS NULL OR game=?1) ORDER BY date DESC LIMIT ?2",
    ) {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    stmt.query_map(params![game, limit], |r| {
        Ok(NewsItem {
            gid: r.get(0)?,
            game: r.get(1)?,
            title: r.get(2)?,
            url: r.get(3)?,
            date: r.get(4)?,
            feed: r.get(5)?,
            summary: r.get(6)?,
        })
    })
    .map(|rows| rows.flatten().collect())
    .unwrap_or_default()
}

// ---------- Freunde ----------

#[derive(Serialize, serde::Deserialize, Clone, Default)]
#[serde(default)]
pub struct Friend {
    pub id: i64,
    pub name: String,
    pub steamid: String,
    pub note: String,
    pub squad: String,
}

pub fn friends_all(c: &Connection) -> Vec<Friend> {
    let mut stmt = match c.prepare("SELECT id,name,steamid,note,squad FROM friends ORDER BY squad, name") {
        Ok(s) => s,
        Err(_) => return vec![],
    };
    stmt.query_map([], |r| {
        Ok(Friend {
            id: r.get(0)?,
            name: r.get(1)?,
            steamid: r.get(2)?,
            note: r.get(3)?,
            squad: r.get(4)?,
        })
    })
    .map(|rows| rows.flatten().collect())
    .unwrap_or_default()
}

pub fn friend_save(c: &Connection, f: &Friend) -> rusqlite::Result<i64> {
    if f.id > 0 {
        c.execute(
            "UPDATE friends SET name=?2, steamid=?3, note=?4, squad=?5 WHERE id=?1",
            params![f.id, f.name, f.steamid, f.note, f.squad],
        )?;
        Ok(f.id)
    } else {
        c.execute(
            "INSERT INTO friends(name,steamid,note,squad) VALUES(?1,?2,?3,?4)",
            params![f.name, f.steamid, f.note, f.squad],
        )?;
        Ok(c.last_insert_rowid())
    }
}

pub fn friend_delete(c: &Connection, id: i64) -> rusqlite::Result<()> {
    c.execute("DELETE FROM friends WHERE id=?1", params![id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(SCHEMA).unwrap();
        c
    }

    #[test]
    fn spielzeit_wird_im_zeitraum_gezaehlt() {
        let c = mem();
        let id = session_start(&c, "destiny2", 1000).unwrap();
        session_touch(&c, id, 4600).unwrap();
        assert_eq!(playtime(&c, Some("destiny2"), 0, 10_000), 3600);
        assert_eq!(playtime(&c, Some("destiny2"), 2000, 3000), 1000);
        assert_eq!(playtime(&c, Some("wot"), 0, 10_000), 0);
        assert_eq!(playtime(&c, None, 0, 10_000), 3600);
    }

    #[test]
    fn einstellungen_speichern_und_laden() {
        let c = mem();
        let mut s = Settings::default();
        s.language = "en".into();
        s.history_days = 90;
        save_settings(&c, &s).unwrap();
        let l = load_settings(&c);
        assert_eq!(l.language, "en");
        assert_eq!(l.history_days, 90);
    }

    #[test]
    fn aufraeumen_loescht_alte_snapshots() {
        let c = mem();
        c.execute(
            "INSERT INTO snapshots(game,ts,data) VALUES('wot',?1,'{}')",
            params![now() - 400 * 86400],
        )
        .unwrap();
        snapshot_add(&c, "wot", &serde_json::json!({"a":1})).unwrap();
        cleanup(&c, 365);
        assert_eq!(snapshot_history(&c, "wot", 10).len(), 1);
    }

    #[test]
    fn news_nur_einmal_neu() {
        let c = mem();
        let n = NewsItem {
            gid: "1".into(),
            game: "wot".into(),
            title: "t".into(),
            url: "u".into(),
            date: now(),
            feed: String::new(),
            summary: String::new(),
        };
        assert!(news_insert(&c, &n));
        assert!(!news_insert(&c, &n));
    }
}
