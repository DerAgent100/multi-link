//! Fortschritt: Saison-Rang, Meilensteine, Ränge und Wochen-Reset.
//! Bounties und Quests kommen als Items (mit Zielen) aus dem Inventar.

use super::api;
use super::manifest::Manifest;
use chrono::{Datelike, Duration, TimeZone, Utc, Weekday};
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone, Default)]
pub struct Bar {
    pub name: String,
    pub desc: String,
    pub icon: String,
    pub level: i64,
    pub progress: i64,
    pub total: i64,
    pub step: String,
}

#[derive(Serialize, Clone, Default)]
pub struct CharProgress {
    pub character: String,
    pub milestones: Vec<Bar>,
    pub ranks: Vec<Bar>,
}

#[derive(Serialize, Clone, Default)]
pub struct Progress {
    pub season: Option<Bar>,
    pub characters: Vec<CharProgress>,
    pub weekly_reset: i64,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Nächster Dienstag 17:00 UTC
pub fn next_weekly_reset(now: chrono::DateTime<Utc>) -> i64 {
    let mut d = Utc.with_ymd_and_hms(now.year(), now.month(), now.day(), 17, 0, 0).unwrap();
    while d.weekday() != Weekday::Tue || d <= now {
        d += Duration::days(1);
    }
    d.timestamp()
}

fn milestone(m: &Manifest, hash: u32, data: &Value) -> Option<Bar> {
    let def = m.def("DestinyMilestoneDefinition", hash)?;
    let name = s(&def["displayProperties"]["name"]);
    if name.is_empty() {
        return None;
    }
    let (mut progress, mut total) = (0, 0);
    // Fortschritt aus Quest-Schritten, Aktivitäts-Herausforderungen oder Belohnungen
    for q in data["availableQuests"].as_array().into_iter().flatten() {
        for o in q["status"]["stepObjectives"].as_array().into_iter().flatten() {
            progress += o["progress"].as_i64().unwrap_or(0).min(o["completionValue"].as_i64().unwrap_or(1));
            total += o["completionValue"].as_i64().unwrap_or(1);
        }
    }
    if total == 0 {
        for a in data["activities"].as_array().into_iter().flatten() {
            for c in a["challenges"].as_array().into_iter().flatten() {
                let o = &c["objective"];
                progress += o["progress"].as_i64().unwrap_or(0).min(o["completionValue"].as_i64().unwrap_or(1));
                total += o["completionValue"].as_i64().unwrap_or(1);
            }
        }
    }
    if total == 0 {
        for r in data["rewards"].as_array().into_iter().flatten() {
            for e in r["entries"].as_array().into_iter().flatten() {
                total += 1;
                if e["earned"].as_bool().unwrap_or(false) {
                    progress += 1;
                }
            }
        }
    }
    Some(Bar {
        name,
        desc: s(&def["displayProperties"]["description"]),
        icon: api::icon(def["displayProperties"]["icon"].as_str().unwrap_or("")),
        progress,
        total: total.max(1),
        ..Default::default()
    })
}

fn rank(m: &Manifest, hash: u32, p: &Value) -> Option<Bar> {
    let def = m.def("DestinyProgressionDefinition", hash)?;
    let icon = def["rankIcon"]["foregroundImagePath"].as_str().or(def["rankIcon"].as_str()).unwrap_or("");
    let name = s(&def["displayProperties"]["name"]);
    if icon.is_empty() || name.is_empty() || def["steps"].as_array().map_or(0, |a| a.len()) < 2 {
        return None;
    }
    let step_idx = p["stepIndex"].as_u64().unwrap_or(0) as usize;
    Some(Bar {
        name,
        icon: api::icon(icon),
        level: p["level"].as_i64().unwrap_or(0),
        progress: p["progressToNextLevel"].as_i64().unwrap_or(0),
        total: p["nextLevelAt"].as_i64().unwrap_or(1).max(1),
        step: def["steps"][step_idx]["stepName"].as_str().unwrap_or("").to_string(),
        ..Default::default()
    })
}

pub fn parse(r: &Value, m: &Manifest, characters: &[String]) -> Progress {
    let mut out = Progress { weekly_reset: next_weekly_reset(Utc::now()), ..Default::default() };

    // Saison-Pass
    if let Some(season_hash) = r["profile"]["data"]["currentSeasonHash"].as_u64() {
        if let Some(sdef) = m.def("DestinySeasonDefinition", season_hash as u32) {
            let pass_hash = sdef["seasonPassHash"]
                .as_u64()
                .or_else(|| sdef["seasonPassList"].as_array().and_then(|l| l.last()).and_then(|p| p["seasonPassHash"].as_u64()));
            if let Some(pdef) = pass_hash.and_then(|h| m.def("DestinySeasonPassDefinition", h as u32)) {
                let reward = pdef["rewardProgressionHash"].as_u64().unwrap_or(0).to_string();
                let prestige = pdef["prestigeProgressionHash"].as_u64().unwrap_or(0).to_string();
                if let Some(cid) = characters.first() {
                    let progs = &r["characterProgressions"]["data"][cid]["progressions"];
                    let rp = &progs[&reward];
                    let pp = &progs[&prestige];
                    let level = rp["level"].as_i64().unwrap_or(0) + pp["level"].as_i64().unwrap_or(0);
                    let at_cap = rp["level"].as_i64() == rp["levelCap"].as_i64();
                    let cur = if at_cap { pp } else { rp };
                    out.season = Some(Bar {
                        name: s(&sdef["displayProperties"]["name"]),
                        level,
                        progress: cur["progressToNextLevel"].as_i64().unwrap_or(0),
                        total: cur["nextLevelAt"].as_i64().unwrap_or(1).max(1),
                        ..Default::default()
                    });
                }
            }
        }
    }

    for cid in characters {
        let cp = &r["characterProgressions"]["data"][cid];
        let mut c = CharProgress { character: cid.clone(), ..Default::default() };
        if let Some(ms) = cp["milestones"].as_object() {
            c.milestones = ms.iter().filter_map(|(h, v)| milestone(m, h.parse().ok()?, v)).collect();
            c.milestones.sort_by(|a, b| a.name.cmp(&b.name));
        }
        if let Some(ps) = cp["progressions"].as_object() {
            c.ranks = ps.iter().filter_map(|(h, v)| rank(m, h.parse().ok()?, v)).collect();
            c.ranks.sort_by(|a, b| a.name.cmp(&b.name));
            c.ranks.dedup_by(|a, b| a.name == b.name);
        }
        out.characters.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wochen_reset_ist_dienstag_17_uhr_utc() {
        // Montag, 7.12.2026 12:00 UTC -> Dienstag 8.12.2026 17:00
        let now = Utc.with_ymd_and_hms(2026, 12, 7, 12, 0, 0).unwrap();
        assert_eq!(next_weekly_reset(now), Utc.with_ymd_and_hms(2026, 12, 8, 17, 0, 0).unwrap().timestamp());
        // Dienstag 18:00 -> nächster Dienstag
        let now = Utc.with_ymd_and_hms(2026, 12, 8, 18, 0, 0).unwrap();
        assert_eq!(next_weekly_reset(now), Utc.with_ymd_and_hms(2026, 12, 15, 17, 0, 0).unwrap().timestamp());
    }
}
