//! World of Tanks über die offizielle Wargaming-API (kostenlose Application-ID).

use super::{fmt_int, fmt_num, stats};
use serde_json::{json, Value};

fn host(region: &str) -> &'static str {
    match region {
        "na" | "com" => "https://api.worldoftanks.com",
        "asia" => "https://api.worldoftanks.asia",
        _ => "https://api.worldoftanks.eu",
    }
}

async fn get(http: &reqwest::Client, url: String) -> Result<Value, String> {
    let v: Value = http.get(url).send().await.map_err(|e| e.to_string())?.json().await.map_err(|e| e.to_string())?;
    if v["status"] != "ok" {
        return Err(v["error"]["message"].as_str().unwrap_or("Wargaming-API-Fehler").to_string());
    }
    Ok(v["data"].clone())
}

/// `account_id` > 0: Konto aus dem Wargaming-Login (keine Namenssuche nötig).
pub async fn wot_stats(http: &reqwest::Client, app_id: &str, nickname: &str, region: &str, account_id: i64) -> Result<Value, String> {
    let h = host(region);
    let account_id = if account_id > 0 {
        account_id
    } else {
        let list = get(http, format!("{h}/wot/account/list/?application_id={app_id}&search={nickname}&type=exact")).await?;
        list.as_array()
            .and_then(|a| a.first())
            .and_then(|a| a["account_id"].as_i64())
            .ok_or("Spieler nicht gefunden")?
    };
    let info = get(http, format!("{h}/wot/account/info/?application_id={app_id}&account_id={account_id}")).await?;
    let acc = &info[account_id.to_string()];
    let all = &acc["statistics"]["all"];
    let f = |k: &str| all[k].as_f64().unwrap_or(0.0);
    let battles = f("battles");
    let winrate = if battles > 0.0 { f("wins") / battles * 100.0 } else { 0.0 };
    let avg_dmg = if battles > 0.0 { f("damage_dealt") / battles } else { 0.0 };
    let avg_frags = if battles > 0.0 { f("frags") / battles } else { 0.0 };
    let rating = acc["global_rating"].as_f64().unwrap_or(0.0);

    Ok(stats(
        "wot",
        nickname,
        vec![
            ("global_rating", fmt_int(rating)),
            ("winrate", format!("{} %", fmt_num(winrate, 2))),
            ("battles", fmt_int(battles)),
            ("avg_damage", fmt_int(avg_dmg)),
            ("avg_frags", fmt_num(avg_frags, 2)),
            ("hit_rate", format!("{} %", fmt_int(f("hits_percents")))),
            ("max_frags", fmt_int(f("max_frags"))),
        ],
        json!({"winrate": winrate, "rating": rating, "avg_damage": avg_dmg, "battles": battles}),
    ))
}
