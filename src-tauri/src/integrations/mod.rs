pub mod bungie;
pub mod vrchat;
pub mod wargaming;
pub mod wargaming_auth;
pub mod warthunder;

use serde_json::{json, Value};

/// Einheitliches Statistik-Format für die Oberfläche.
/// `kpis`: Kennzahlen (Schlüssel wird in der Oberfläche übersetzt)
/// `series`: Zahlen für Verlaufsdiagramme
pub fn stats(game: &str, player: &str, kpis: Vec<(&str, String)>, series: Value) -> Value {
    json!({
        "game": game,
        "ts": crate::db::now(),
        "player": player,
        "kpis": kpis.into_iter().map(|(k, v)| json!({"key": k, "value": v})).collect::<Vec<_>>(),
        "series": series,
    })
}

pub fn fmt_num(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}")
}

pub fn fmt_int(v: f64) -> String {
    // Tausenderpunkte (deutsche Schreibweise, auch fürs Englische gut lesbar)
    let n = v.round() as i64;
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zahlen_formatieren() {
        assert_eq!(fmt_int(1874.0), "1.874");
        assert_eq!(fmt_int(1234567.0), "1.234.567");
        assert_eq!(fmt_int(12.0), "12");
        assert_eq!(fmt_num(1.4234, 2), "1.42");
    }
}
