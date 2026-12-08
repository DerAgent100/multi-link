//! Absturz-Hilfe: erkennt typische Ursachen im Log und schlägt eine Lösung vor.

use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Crash {
    /// missing_dep | java | memory | duplicate | mixin | graphics | unknown
    pub kind: String,
    /// Kurze Beschreibung der Ursache (deutsch)
    pub detail: String,
    /// Betroffene Mod (ID oder Name), falls erkennbar
    pub mod_id: Option<String>,
    /// Vorgeschlagene Aktion: raise_ram | disable_mod | update_drivers | fetch_mods | none
    pub action: String,
    /// Fehlende Mod-IDs (zum automatischen Nachladen)
    pub missing: Vec<String>,
}

fn crash(kind: &str, detail: String, mod_id: Option<String>, action: &str) -> Crash {
    Crash { kind: kind.into(), detail, mod_id, action: action.into(), missing: vec![] }
}

fn between<'a>(s: &'a str, a: &str, b: &str) -> Option<&'a str> {
    let i = s.find(a)? + a.len();
    let j = s[i..].find(b)? + i;
    Some(&s[i..j])
}

/// Alle fehlenden bzw. zu alten Mod-IDs aus dem Log (Fabric/Quilt und Forge/NeoForge).
pub fn missing_ids(lines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in lines {
        // Fabric: "… requires version 6.0.4 or later of mod 'Create' (create), but …"
        //         "… requires any version of mod 'Fabric API' (fabric-api), which is missing!"
        if l.contains(" requires ") && l.contains(" of mod '") {
            if let Some(rest) = l.split(" of mod '").nth(1) {
                if let Some(id) = between(rest, "' (", ")") {
                    out.push(id.to_lowercase());
                }
            }
        }
        // Forge/NeoForge: "Mod ID: 'create', Requested by: 'railways', …"
        if l.contains("Mod ID: '") && l.contains("Requested by: '") {
            if let Some(id) = between(l, "Mod ID: '", "'") {
                out.push(id.to_lowercase());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn analyze(lines: &[String]) -> Crash {
    let mut c = analyze_inner(lines);
    if c.kind == "missing_dep" {
        c.missing = missing_ids(lines);
        if !c.missing.is_empty() {
            c.action = "fetch_mods".into();
        }
    }
    c
}

fn analyze_inner(lines: &[String]) -> Crash {
    let text = lines.join("\n");

    if text.contains("java.lang.OutOfMemoryError") || text.contains("Could not reserve enough space for object heap") {
        return crash("memory", "Minecraft hatte nicht genug Arbeitsspeicher.".into(), None, "raise_ram");
    }

    if text.contains("UnsupportedClassVersionError") || text.contains("compiled by a more recent version of the Java Runtime") {
        let who = lines
            .iter()
            .find(|l| l.contains("UnsupportedClassVersionError"))
            .and_then(|l| l.split("UnsupportedClassVersionError: ").nth(1))
            .and_then(|s| s.split_whitespace().next())
            .map(str::to_string);
        return crash(
            "java",
            "Eine Mod braucht eine neuere Java-Version, als die Minecraft-Version vorsieht. Meist passt die Mod nicht zu dieser Minecraft-Version.".into(),
            who,
            "none",
        );
    }

    // Fabric/Quilt: "Mod 'A' (a) 1.0 requires version 6.0.4 or later of mod 'Create' (create), but only the wrong version is present: 6.0.1!"
    for l in lines {
        if (l.contains(" requires ") || l.contains(" depends on ")) && l.contains("Mod '") {
            // Name steht zwischen "Mod '" und "' (" (Namen dürfen Apostrophe enthalten)
            let who = between(l, "Mod '", "' (").or_else(|| between(l, "Mod '", "'")).map(str::to_string);
            let need = l.split(" requires ").nth(1).or_else(|| l.split(" depends on ").nth(1)).unwrap_or("");
            let need = need.split(", but").next().unwrap_or(need).trim().trim_end_matches(['!', '.']);
            let what = if l.contains("is missing") || l.contains("but no version") {
                "fehlt"
            } else {
                "ist in der falschen Version installiert"
            };
            return crash(
                "missing_dep",
                format!("„{}“ braucht {need} – das {what}.", who.clone().unwrap_or_else(|| "Eine Mod".into())),
                who,
                "none",
            );
        }
    }

    // Forge/NeoForge: "Mod ID: 'create', Requested by: 'railways', Expected range: '[6.0.4,)', Actual version: '[MISSING]'"
    if let Some(l) = lines.iter().find(|l| l.contains("Mod ID: '") && l.contains("Requested by: '")) {
        let dep = between(l, "Mod ID: '", "'").unwrap_or("?");
        let by = between(l, "Requested by: '", "'").map(str::to_string);
        let range = between(l, "Expected range: '", "'").unwrap_or("");
        let actual = between(l, "Actual version: '", "'").unwrap_or("");
        let state = if actual == "[MISSING]" { "fehlt".to_string() } else { format!("ist {actual}") };
        return crash(
            "missing_dep",
            format!("„{}“ braucht {dep} {range} – {dep} {state}.", by.clone().unwrap_or_default()),
            by,
            "none",
        );
    }

    if text.contains("DuplicateModsFoundException") || text.contains("Found duplicate mods") || text.contains("is provided by multiple") {
        let who = lines
            .iter()
            .find_map(|l| between(l, "Mod ID '", "'").or_else(|| between(l, "Mod ID: '", "'")))
            .map(str::to_string);
        return crash("duplicate", "Eine Mod ist doppelt installiert. Entferne eine der beiden Dateien.".into(), who, "none");
    }

    if let Some(l) = lines.iter().find(|l| l.contains("Mixin apply") && l.contains("failed")) {
        let who = between(l, "from mod ", "]").or_else(|| between(l, "mod '", "'")).map(|s| s.trim_matches(['[', ' ']).to_string());
        return crash(
            "mixin",
            "Eine Mod ist mit dieser Spielversion oder einer anderen Mod nicht verträglich.".into(),
            who,
            "disable_mod",
        );
    }

    if text.contains("Pixel format not accelerated") || text.contains("GLFW error 65542") || text.contains("WGL: The driver does not appear to support OpenGL") {
        return crash(
            "graphics",
            "Der Grafiktreiber unterstützt OpenGL nicht richtig. Bitte Grafiktreiber aktualisieren.".into(),
            None,
            "update_drivers",
        );
    }

    crash("unknown", "Die Ursache ließ sich nicht automatisch erkennen. Lade das Log hoch, um Hilfe zu bekommen.".into(), None, "none")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &str) -> Crash {
        analyze(&s.lines().map(str::to_string).collect::<Vec<_>>())
    }

    #[test]
    fn speicher() {
        assert_eq!(a("x\njava.lang.OutOfMemoryError: Java heap space").action, "raise_ram");
    }

    #[test]
    fn fabric_abhaengigkeit() {
        let c = a("[main/ERROR]: Incompatible mods found!\n - Mod 'Create: Steam 'n' Rails' (railways) 1.6 requires version 6.0.4 or later of mod 'Create' (create), but only the wrong version is present: 6.0.1!");
        assert_eq!(c.kind, "missing_dep");
        assert!(c.detail.contains("6.0.4"), "{}", c.detail);
        assert_eq!(c.mod_id.as_deref(), Some("Create: Steam 'n' Rails"));
        assert_eq!(c.missing, vec!["create"]);
    }

    #[test]
    fn forge_abhaengigkeit() {
        let c = a("Missing or unsupported mandatory dependencies:\n\tMod ID: 'create', Requested by: 'railways', Expected range: '[6.0.4,)', Actual version: '[MISSING]'");
        assert_eq!(c.kind, "missing_dep");
        assert_eq!(c.mod_id.as_deref(), Some("railways"));
        assert!(c.detail.contains("fehlt"));
        assert_eq!(c.missing, vec!["create"]);
        assert_eq!(c.action, "fetch_mods");
    }

    #[test]
    fn java_und_unbekannt() {
        assert_eq!(a("java.lang.UnsupportedClassVersionError: foo/Bar has been compiled by a more recent version").kind, "java");
        assert_eq!(a("irgendwas").kind, "unknown");
    }
}
