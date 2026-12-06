//! Wunschlisten im DIM-Format (z. B. voltron): markiert gewünschte Perk-Kombinationen (God Rolls).
//! Zeilenformat: `dimwishlist:item=1234&perks=111,222,333#notes:...`
//! `item=-69420` gilt für jede Waffe; `item=-1234` schließt eine Waffe aus (Trash-Liste).

use std::collections::{HashMap, HashSet};

#[derive(Default, Clone)]
pub struct Wishlist {
    /// Item-Hash → Liste gewünschter Perk-Kombinationen
    pub rolls: HashMap<u32, Vec<Vec<u32>>>,
    /// Für alle Items gültige Kombinationen
    pub any: Vec<Vec<u32>>,
    pub sources: usize,
}

impl Wishlist {
    pub fn parse_into(&mut self, text: &str) {
        self.sources += 1;
        for line in text.lines() {
            let Some(rest) = line.trim().strip_prefix("dimwishlist:") else { continue };
            let rest = rest.split('#').next().unwrap_or("");
            let mut item: Option<i64> = None;
            let mut perks: Vec<u32> = vec![];
            for part in rest.split('&') {
                if let Some(v) = part.strip_prefix("item=") {
                    item = v.trim().parse().ok();
                } else if let Some(v) = part.strip_prefix("perks=") {
                    perks = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                }
            }
            match item {
                Some(-69420) => self.any.push(perks),
                Some(h) if h > 0 => self.rolls.entry(h as u32).or_default().push(perks),
                _ => {} // Ausschlüsse werden ignoriert
            }
        }
    }

    /// Prüft, ob die Perks eines Items eine gewünschte Kombination enthalten.
    /// Gibt die passenden Perk-Hashes zurück (zum Hervorheben), sonst None.
    pub fn matches(&self, item: u32, plugs: &HashSet<u32>) -> Option<Vec<u32>> {
        let candidates = self.rolls.get(&item).into_iter().flatten().chain(self.any.iter());
        for roll in candidates {
            if roll.is_empty() {
                // Ganze Waffe ist gewünscht
                return Some(vec![]);
            }
            if roll.iter().all(|p| plugs.contains(p)) {
                return Some(roll.clone());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wunschliste_erkennt_god_roll() {
        let mut w = Wishlist::default();
        w.parse_into("title:Test\ndimwishlist:item=100&perks=1,2#notes:PvP\ndimwishlist:item=-100&perks=9\n// Kommentar\ndimwishlist:item=200\n");
        let plugs: HashSet<u32> = [1, 2, 3].into();
        assert_eq!(w.matches(100, &plugs), Some(vec![1, 2]));
        assert_eq!(w.matches(100, &[1, 3].into()), None);
        assert_eq!(w.matches(200, &HashSet::new()), Some(vec![]));
        assert_eq!(w.matches(300, &plugs), None);
    }
}
