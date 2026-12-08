//! Fehlende Mods erkennen und automatisch nachladen.
//! Liest aus jeder Mod-Datei, welche Mods sie liefert und welche sie zwingend braucht
//! (fabric.mod.json / quilt.mod.json / META-INF/mods.toml / META-INF/neoforge.mods.toml,
//! auch für eingebettete Mods), und sucht Fehlendes auf Modrinth bzw. CurseForge.

use super::content::{self, Target};
use super::{curseforge, modrinth};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};
use std::io::{Cursor, Read, Seek};

/// Kennungen, die der Loader oder das Spiel selbst liefert
const BUILTIN: &[&str] = &[
    "minecraft", "java", "fabricloader", "fabric-loader", "quilt_loader", "quilt_base", "forge", "neoforge",
    "javafml", "lowcodefml", "mixinextras", "fml", "mcp",
];

#[derive(Debug, Default, Clone)]
pub struct ModMeta {
    pub provides: Vec<String>,
    pub requires: Vec<String>,
}

fn norm(id: &str) -> String {
    id.trim().to_lowercase()
}

fn read_entry<R: Read + Seek>(z: &mut zip::ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    let mut e = z.by_name(name).ok()?;
    let mut b = vec![];
    e.read_to_end(&mut b).ok()?;
    Some(b)
}

fn fabric_meta(v: &Value, out: &mut ModMeta) {
    if let Some(id) = v["id"].as_str() {
        out.provides.push(norm(id));
    }
    for p in v["provides"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        out.provides.push(norm(p));
    }
    for k in v["depends"].as_object().into_iter().flatten().map(|(k, _)| k) {
        out.requires.push(norm(k));
    }
}

fn quilt_meta(v: &Value, out: &mut ModMeta) {
    let q = &v["quilt_loader"];
    if let Some(id) = q["id"].as_str() {
        out.provides.push(norm(id));
    }
    for p in q["provides"].as_array().into_iter().flatten() {
        if let Some(id) = p.as_str().or(p["id"].as_str()) {
            out.provides.push(norm(id));
        }
    }
    for d in q["depends"].as_array().into_iter().flatten() {
        let optional = d["optional"].as_bool().unwrap_or(false);
        if let Some(id) = d.as_str().or(d["id"].as_str()) {
            if !optional {
                out.requires.push(norm(id));
            }
        }
    }
}

fn forge_meta(text: &str, out: &mut ModMeta) {
    let Ok(t) = text.parse::<toml::Table>() else { return };
    for m in t.get("mods").and_then(|m| m.as_array()).into_iter().flatten() {
        if let Some(id) = m.get("modId").and_then(|x| x.as_str()) {
            out.provides.push(norm(id));
        }
    }
    let Some(deps) = t.get("dependencies").and_then(|d| d.as_table()) else { return };
    for list in deps.values().filter_map(|v| v.as_array()) {
        for d in list {
            let Some(id) = d.get("modId").and_then(|x| x.as_str()) else { continue };
            // Forge: mandatory=true; NeoForge: type="required"; nur Client-/Server-Seite egal
            let mandatory = d.get("mandatory").and_then(|x| x.as_bool());
            let kind = d.get("type").and_then(|x| x.as_str()).map(|s| s.to_lowercase());
            let required = match (mandatory, kind.as_deref()) {
                (Some(m), _) => m,
                (None, Some(k)) => k == "required",
                (None, None) => true,
            };
            if required {
                out.requires.push(norm(id));
            }
        }
    }
}

/// Metadaten eines JAR (samt eingebetteter JARs, eine Ebene tief).
pub fn read_jar<R: Read + Seek>(z: &mut zip::ZipArchive<R>, depth: u8) -> ModMeta {
    let mut out = ModMeta::default();
    if let Some(b) = read_entry(z, "fabric.mod.json") {
        // manche Dateien enthalten Zeilenumbrüche in Zeichenketten – tolerant lesen
        let text = String::from_utf8_lossy(&b).replace(['\n', '\r', '\t'], " ");
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            fabric_meta(&v, &mut out);
        }
    }
    if let Some(b) = read_entry(z, "quilt.mod.json") {
        if let Ok(v) = serde_json::from_slice::<Value>(&b) {
            quilt_meta(&v, &mut out);
        }
    }
    for name in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(b) = read_entry(z, name) {
            forge_meta(&String::from_utf8_lossy(&b), &mut out);
        }
    }
    if depth > 0 {
        let nested: Vec<String> = (0..z.len())
            .filter_map(|i| z.by_index(i).ok().map(|e| e.name().to_string()))
            .filter(|n| n.ends_with(".jar") && (n.starts_with("META-INF/jars/") || n.starts_with("META-INF/jarjar/")))
            .collect();
        for n in nested {
            if let Some(b) = read_entry(z, &n) {
                if let Ok(mut inner) = zip::ZipArchive::new(Cursor::new(b)) {
                    // eingebettete Mods liefern etwas, ihre Anforderungen deckt die äußere Mod ab
                    out.provides.extend(read_jar(&mut inner, depth - 1).provides);
                }
            }
        }
    }
    out
}

/// Welche Mod-IDs fehlen in diesem Mods-Ordner? (nur eingeschaltete Dateien)
pub fn missing(mods_dir: &std::path::Path) -> Vec<String> {
    let mut provided: HashSet<String> = BUILTIN.iter().map(|s| s.to_string()).collect();
    let mut required: BTreeSet<String> = BTreeSet::new();
    for e in std::fs::read_dir(mods_dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.ends_with(".jar") {
            continue;
        }
        let Ok(f) = std::fs::File::open(e.path()) else { continue };
        let Ok(mut z) = zip::ZipArchive::new(f) else { continue };
        let m = read_jar(&mut z, 1);
        provided.extend(m.provides);
        required.extend(m.requires);
    }
    // Fabric API heißt in älteren Mods noch "fabric"
    if provided.contains("fabric-api") {
        provided.insert("fabric".into());
    }
    required.into_iter().filter(|r| !provided.contains(r)).collect()
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DepReport {
    /// Nachgeladene Mods (Titel)
    pub installed: Vec<String>,
    /// Nicht gefunden (Mod-IDs)
    pub not_found: Vec<String>,
    /// Nur über die Webseite ladbar
    pub manual: Vec<content::Manual>,
}

/// Modrinth-/CurseForge-Projekt zu einer Mod-ID finden.
async fn find_project(http: &reqwest::Client, cf_key: Option<&str>, t: &Target, id: &str) -> Option<(String, String)> {
    // Teile der Fabric API (fabric-…-v1) kommen alle aus „fabric-api“
    let id = if id == "fabric" || (id.starts_with("fabric-") && id.ends_with(|c: char| c.is_ascii_digit()) && id.contains("-v")) {
        "fabric-api"
    } else {
        id
    };
    let alt = id.replace('_', "-");
    let loaders: Vec<String> = match t.loader.as_str() {
        "quilt" => vec!["quilt".into(), "fabric".into()],
        "" | "vanilla" => vec![],
        l => vec![l.into()],
    };
    // 1) Direkt über den Slug (meist gleich der Mod-ID)
    for slug in [id.to_string(), alt.clone()] {
        if let Ok(p) = modrinth::project(http, &slug).await {
            if p["project_type"].as_str() == Some("mod") {
                if let Ok(v) = modrinth::versions(http, &slug, &loaders, &t.mc).await {
                    if !v.is_empty() {
                        return Some(("modrinth".into(), p["id"].as_str().unwrap_or(&slug).to_string()));
                    }
                }
            }
        }
    }
    // 2) Suche auf Modrinth
    let q = content::Query {
        query: id.replace(['_', '-'], " "),
        kind: "mods".into(),
        loaders: loaders.clone(),
        version: t.mc.clone(),
        limit: 10,
        ..Default::default()
    };
    if let Ok((hits, _)) = modrinth::search(http, &q).await {
        let simple = |s: &str| s.to_lowercase().replace(['-', '_', ' ', '\''], "");
        if let Some(h) = hits.iter().find(|h| simple(&h.slug) == simple(id) || simple(&h.title) == simple(id)) {
            return Some(("modrinth".into(), h.id.clone()));
        }
    }
    // 3) CurseForge (mit Schlüssel)
    if let Some(key) = cf_key {
        let q = content::Query { query: id.replace(['_', '-'], " "), kind: "mods".into(), loaders, version: t.mc.clone(), limit: 10, ..Default::default() };
        if let Ok((hits, _)) = curseforge::search(http, key, &q).await {
            let simple = |s: &str| s.to_lowercase().replace(['-', '_', ' ', '\''], "");
            if let Some(h) = hits.iter().find(|h| simple(&h.slug) == simple(id) || simple(&h.title) == simple(id)) {
                return Some(("curseforge".into(), h.id.clone()));
            }
        }
    }
    None
}

/// Fehlende Mods eines Ziels suchen und installieren (mehrere Runden, falls Nachgeladenes
/// selbst etwas braucht). `extra`: zusätzlich gemeldete IDs (z. B. aus einem Absturz).
pub async fn ensure(http: &reqwest::Client, cf_key: Option<&str>, t: &Target, extra: &[String]) -> DepReport {
    let mut rep = DepReport::default();
    if t.loader == "vanilla" || t.loader.is_empty() {
        return rep;
    }
    let mods_dir = t.dir.join("mods");
    let mut tried: HashSet<String> = HashSet::new();
    let mut wanted: Vec<String> = extra.iter().map(|s| norm(s)).filter(|s| !BUILTIN.contains(&s.as_str())).collect();
    for _round in 0..4 {
        wanted.extend(missing(&mods_dir));
        wanted.retain(|w| !tried.contains(w));
        wanted.sort();
        wanted.dedup();
        if wanted.is_empty() {
            break;
        }
        for id in std::mem::take(&mut wanted) {
            tried.insert(id.clone());
            match find_project(http, cf_key, t, &id).await {
                Some((source, project)) => match content::install(http, cf_key, t, &source, &project, "mods").await {
                    Ok(r) => {
                        rep.installed.extend(r.installed);
                        rep.manual.extend(r.manual);
                    }
                    Err(_) => rep.not_found.push(id),
                },
                None => rep.not_found.push(id),
            }
        }
    }
    rep.installed.sort();
    rep.installed.dedup();
    rep
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn jar(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(vec![]);
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for (n, d) in files {
                z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(d).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn fabric_und_eingebettet() {
        let inner = jar(&[("fabric.mod.json", br#"{"id":"cloth-config","depends":{}}"#)]);
        let outer = jar(&[
            ("fabric.mod.json", br#"{"id":"modmenu","depends":{"fabricloader":"*","minecraft":"1.21.4","fabric-api":"*","placeholder-api":"*"},"jars":[{"file":"META-INF/jars/cc.jar"}]}"#),
            ("META-INF/jars/cc.jar", &inner),
        ]);
        let m = read_jar(&mut zip::ZipArchive::new(Cursor::new(outer)).unwrap(), 1);
        assert!(m.provides.contains(&"modmenu".to_string()));
        assert!(m.provides.contains(&"cloth-config".to_string()));
        assert!(m.requires.contains(&"placeholder-api".to_string()));
    }

    #[test]
    fn neoforge_toml() {
        let toml = r#"
modLoader="javafml"
[[mods]]
modId="railways"
[[dependencies.railways]]
modId="create"
type="required"
[[dependencies.railways]]
modId="jei"
type="optional"
[[dependencies.railways]]
modId="neoforge"
type="required"
"#;
        let j = jar(&[("META-INF/neoforge.mods.toml", toml.as_bytes())]);
        let m = read_jar(&mut zip::ZipArchive::new(Cursor::new(j)).unwrap(), 1);
        assert_eq!(m.provides, vec!["railways"]);
        assert!(m.requires.contains(&"create".to_string()));
        assert!(!m.requires.contains(&"jei".to_string()));
    }

    #[test]
    fn fehlende_im_ordner() {
        let d = std::env::temp_dir().join(format!("ml-deps-{}", std::process::id()));
        let mods = d.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("a.jar"), jar(&[("fabric.mod.json", br#"{"id":"a","depends":{"b":"*","fabricloader":"*","java":">=21"}}"#)])).unwrap();
        std::fs::write(mods.join("c.jar.disabled"), jar(&[("fabric.mod.json", br#"{"id":"b"}"#)])).unwrap();
        assert_eq!(missing(&mods), vec!["b"]);
        std::fs::write(mods.join("b.jar"), jar(&[("fabric.mod.json", br#"{"id":"b"}"#)])).unwrap();
        assert!(missing(&mods).is_empty());
        let _ = std::fs::remove_dir_all(d);
    }

    /// Manuell (Internet): Mod ohne Abhängigkeit hinlegen und automatisch ergänzen lassen
    #[test]
    #[ignore]
    fn echtes_nachladen() {
        let dir = std::env::temp_dir().join("ml-deps-real");
        let _ = std::fs::remove_dir_all(&dir);
        let t = Target { dir: dir.clone(), meta: dir.join("content.json"), mc: "1.21.4".into(), loader: "fabric".into(), server: false };
        let http = reqwest::Client::builder().user_agent("MultiLink-Test").build().unwrap();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        // Iris installieren, dann Sodium wieder löschen
        rt.block_on(content::install(&http, None, &t, "modrinth", "iris", "mods")).unwrap();
        for e in std::fs::read_dir(dir.join("mods")).unwrap().flatten() {
            if !e.file_name().to_string_lossy().starts_with("iris") {
                std::fs::remove_file(e.path()).unwrap();
            }
        }
        let vorher = missing(&dir.join("mods"));
        println!("fehlt: {vorher:?}");
        assert!(vorher.contains(&"sodium".to_string()));
        let r = rt.block_on(ensure(&http, None, &t, &[]));
        println!("{r:?}");
        assert!(missing(&dir.join("mods")).is_empty(), "noch fehlend: {:?}", missing(&dir.join("mods")));
    }
}
