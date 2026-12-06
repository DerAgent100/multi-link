//! Destiny 1 und 2 über die offizielle Bungie-API (kostenloser API-Schlüssel).

use super::{fmt_int, fmt_num, stats};
use serde_json::{json, Value};

const BASE: &str = "https://www.bungie.net/Platform";

async fn call(http: &reqwest::Client, key: &str, req: reqwest::RequestBuilder) -> Result<Value, String> {
    let _ = http;
    let resp = req.header("X-API-Key", key).send().await.map_err(|e| e.to_string())?;
    let v: Value = resp.json().await.map_err(|e| e.to_string())?;
    if v["ErrorCode"].as_i64().unwrap_or(1) != 1 {
        return Err(v["Message"].as_str().unwrap_or("Bungie-API-Fehler").to_string());
    }
    Ok(v["Response"].clone())
}

/// "Name#1234" -> (membershipType, membershipId)
async fn find_player(http: &reqwest::Client, key: &str, bungie_name: &str) -> Result<(i64, String), String> {
    let (name, code) = bungie_name
        .rsplit_once('#')
        .ok_or("Bungie-Name im Format Name#1234 angeben")?;
    let code: i64 = code.trim().parse().map_err(|_| "Ungültiger Bungie-Code")?;
    let res = call(
        http,
        key,
        http.post(format!("{BASE}/Destiny2/SearchDestinyPlayerByBungieName/-1/"))
            .json(&json!({"displayName": name.trim(), "displayNameCode": code})),
    )
    .await?;
    let list = res.as_array().ok_or("Spieler nicht gefunden")?;
    let pick = list
        .iter()
        .find(|m| m["crossSaveOverride"].as_i64() == m["membershipType"].as_i64())
        .or_else(|| list.first())
        .ok_or("Spieler nicht gefunden")?;
    Ok((
        pick["membershipType"].as_i64().unwrap_or(3),
        pick["membershipId"].as_str().unwrap_or_default().to_string(),
    ))
}

fn basic(v: &Value) -> f64 {
    v["basic"]["value"].as_f64().unwrap_or(0.0)
}

pub async fn destiny2_stats(http: &reqwest::Client, key: &str, bungie_name: &str) -> Result<Value, String> {
    let (mtype, mid) = find_player(http, key, bungie_name).await?;
    let profile = call(
        http,
        key,
        http.get(format!("{BASE}/Destiny2/{mtype}/Profile/{mid}/?components=100,200")),
    )
    .await?;
    let chars = profile["characters"]["data"].as_object().cloned().unwrap_or_default();
    let power = chars.values().filter_map(|c| c["light"].as_i64()).max().unwrap_or(0);
    let minutes: i64 = chars
        .values()
        .filter_map(|c| c["minutesPlayedTotal"].as_str().and_then(|s| s.parse::<i64>().ok()))
        .sum();

    let account = call(http, key, http.get(format!("{BASE}/Destiny2/{mtype}/Account/{mid}/Stats/"))).await?;
    let pvp = &account["mergedAllCharacters"]["results"]["allPvP"]["allTime"];
    let pve = &account["mergedAllCharacters"]["results"]["allPvE"]["allTime"];
    let kd = basic(&pvp["killsDeathsRatio"]);
    let matches = basic(&pvp["activitiesEntered"]);
    let wins = basic(&pvp["activitiesWon"]);
    let winrate = if matches > 0.0 { wins / matches * 100.0 } else { 0.0 };
    let raids = basic(&pve["raidsCompleted"]); // nicht immer vorhanden
    let strikes = basic(&pve["publicEventsCompleted"]);

    Ok(stats(
        "destiny2",
        bungie_name,
        vec![
            ("power", power.to_string()),
            ("kd_pvp", fmt_num(kd, 2)),
            ("winrate", format!("{} %", fmt_num(winrate, 1))),
            ("playtime_h", format!("{} h", fmt_int(minutes as f64 / 60.0))),
            ("matches_pvp", fmt_int(matches)),
            ("public_events", fmt_int(strikes)),
            ("raids", fmt_int(raids)),
        ],
        json!({"kd": kd, "winrate": winrate, "power": power,
               "membershipType": mtype, "membershipId": mid,
               "characters": chars.keys().cloned().collect::<Vec<_>>() }),
    ))
}

/// Letzte Aktivitäten (Match-Liste) des zuletzt gespielten Charakters.
pub async fn destiny2_matches(http: &reqwest::Client, key: &str, bungie_name: &str) -> Result<Vec<Value>, String> {
    let (mtype, mid) = find_player(http, key, bungie_name).await?;
    let profile = call(http, key, http.get(format!("{BASE}/Destiny2/{mtype}/Profile/{mid}/?components=200"))).await?;
    let chars = profile["characters"]["data"].as_object().cloned().unwrap_or_default();
    let char_id = chars
        .values()
        .max_by_key(|c| c["dateLastPlayed"].as_str().unwrap_or("").to_string())
        .and_then(|c| c["characterId"].as_str())
        .ok_or("Kein Charakter gefunden")?
        .to_string();
    let res = call(
        http,
        key,
        http.get(format!(
            "{BASE}/Destiny2/{mtype}/Account/{mid}/Character/{char_id}/Stats/Activities/?count=20&mode=0"
        )),
    )
    .await?;
    let list = res["activities"].as_array().cloned().unwrap_or_default();
    Ok(list
        .iter()
        .map(|a| {
            let v = &a["values"];
            let standing = basic(&v["standing"]);
            let completed = basic(&v["completed"]);
            json!({
                "date": a["period"],
                "mode": a["activityDetails"]["mode"],
                "win": if v["standing"].is_null() { completed > 0.0 } else { standing == 0.0 },
                "kills": basic(&v["kills"]),
                "deaths": basic(&v["deaths"]),
                "assists": basic(&v["assists"]),
                "kd": basic(&v["killsDeathsRatio"]),
                "duration": basic(&v["activityDurationSeconds"]),
            })
        })
        .collect())
}

/// Destiny 1 (Konsole): Suche über PSN-/Xbox-Namen.
pub async fn destiny1_stats(http: &reqwest::Client, key: &str, name: &str, platform: u8) -> Result<Value, String> {
    let base = "https://www.bungie.net/d1/Platform/Destiny";
    let res = call(
        http,
        key,
        http.get(format!("{base}/SearchDestinyPlayer/{platform}/{}/", urlencode(name))),
    )
    .await?;
    let mid = res
        .as_array()
        .and_then(|a| a.first())
        .and_then(|m| m["membershipId"].as_str())
        .ok_or("Destiny-1-Spieler nicht gefunden")?
        .to_string();
    let acc = call(http, key, http.get(format!("{base}/Stats/Account/{platform}/{mid}/"))).await?;
    let pvp = &acc["mergedAllCharacters"]["results"]["allPvP"]["allTime"];
    let pve = &acc["mergedAllCharacters"]["results"]["allPvE"]["allTime"];
    let kd = basic(&pvp["killsDeathsRatio"]);
    let secs = basic(&acc["mergedAllCharacters"]["merged"]["allTime"]["secondsPlayed"]);
    Ok(stats(
        "destiny1",
        name,
        vec![
            ("kd_pvp", fmt_num(kd, 2)),
            ("playtime_h", format!("{} h", fmt_int(secs / 3600.0))),
            ("matches_pvp", fmt_int(basic(&pvp["activitiesEntered"]))),
            ("pve_kills", fmt_int(basic(&pve["kills"]))),
        ],
        json!({"kd": kd}),
    ))
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
