//! Mojang-Versionen: Liste, Versions-JSON (mit Vererbung für Modloader),
//! Bibliotheken, Regeln, Assets.

use super::download::{self, Dl};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

const MANIFEST: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const LIBRARIES: &str = "https://libraries.minecraft.net/";
const RESOURCES: &str = "https://resources.download.minecraft.net/";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VersionEntry {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub sha1: String,
    #[serde(rename = "releaseTime", default)]
    pub release_time: String,
}

#[derive(Deserialize)]
struct Manifest {
    versions: Vec<VersionEntry>,
}

pub async fn list(http: &reqwest::Client) -> Result<Vec<VersionEntry>, String> {
    Ok(download::get_json::<Manifest>(http, MANIFEST).await?.versions)
}

pub fn json_path(root: &Path, id: &str) -> PathBuf {
    root.join("versions").join(id).join(format!("{id}.json"))
}

pub fn read_json(root: &Path, id: &str) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(json_path(root, id)).ok()?).ok()
}

/// Vanilla-Versions-JSON sicherstellen (lädt sie bei Bedarf über die Versionsliste).
pub async fn ensure_vanilla(http: &reqwest::Client, root: &Path, id: &str) -> Result<Value, String> {
    if let Some(v) = read_json(root, id) {
        return Ok(v);
    }
    let entry = list(http)
        .await?
        .into_iter()
        .find(|v| v.id == id)
        .ok_or_else(|| format!("Minecraft-Version {id} nicht gefunden"))?;
    let path = json_path(root, id);
    download::fetch_all(
        http,
        vec![Dl { url: entry.url, path: path.clone(), sha1: Some(entry.sha1).filter(|s| !s.is_empty()), size: None }],
        |_, _| {},
    )
    .await?;
    read_json(root, id).ok_or_else(|| format!("Versionsdatei {id} unlesbar"))
}

/// Versions-JSON mit allen Eltern (inheritsFrom) zu einem Objekt zusammenführen.
/// Kind-Werte haben Vorrang; Bibliotheken: Kind zuerst, doppelte Artefakte fallen weg.
pub fn merged(root: &Path, id: &str) -> Result<Value, String> {
    let mut chain = vec![];
    let mut cur = Some(id.to_string());
    while let Some(c) = cur {
        if chain.len() > 8 {
            return Err("Versionskette zu lang".into());
        }
        let v = read_json(root, &c).ok_or_else(|| format!("Versionsdatei {c} fehlt"))?;
        cur = v.get("inheritsFrom").and_then(Value::as_str).map(str::to_string);
        chain.push(v);
    }
    // vom Basis-Spiel zum Modloader hin zusammenführen
    let mut out = chain.pop().unwrap();
    while let Some(child) = chain.pop() {
        out = merge(out, child);
    }
    Ok(out)
}

pub fn merge(parent: Value, child: Value) -> Value {
    let mut out = parent.clone();
    let (Some(o), Some(c)) = (out.as_object_mut(), child.as_object()) else { return child };
    for (k, v) in c {
        match k.as_str() {
            "libraries" => {
                let mut libs: Vec<Value> = v.as_array().cloned().unwrap_or_default();
                let seen: std::collections::HashSet<String> = libs.iter().filter_map(lib_key).collect();
                for l in parent["libraries"].as_array().cloned().unwrap_or_default() {
                    if lib_key(&l).is_none_or(|k| !seen.contains(&k)) {
                        libs.push(l);
                    }
                }
                o.insert(k.clone(), Value::Array(libs));
            }
            "arguments" => {
                let mut args = parent.get("arguments").cloned().unwrap_or(Value::Object(Default::default()));
                for part in ["game", "jvm"] {
                    let mut list = args[part].as_array().cloned().unwrap_or_default();
                    list.extend(v[part].as_array().cloned().unwrap_or_default());
                    args[part] = Value::Array(list);
                }
                o.insert(k.clone(), args);
            }
            "inheritsFrom" => {}
            _ => {
                o.insert(k.clone(), v.clone());
            }
        }
    }
    o.remove("inheritsFrom");
    // jar-Datei kommt vom Basis-Spiel, wenn das Kind keine eigene hat
    if o.get("jar").is_none() {
        if let Some(pid) = parent.get("jar").or(parent.get("id")).cloned() {
            o.insert("jar".into(), pid);
        }
    }
    out
}

/// "gruppe:artefakt[:klassifikator]" – ohne Version, für das Entfernen doppelter Bibliotheken.
fn lib_key(l: &Value) -> Option<String> {
    let name = l["name"].as_str()?;
    let p: Vec<&str> = name.split('@').next()?.split(':').collect();
    Some(match p.len() {
        n if n >= 4 => format!("{}:{}:{}", p[0], p[1], p[3]),
        n if n >= 2 => format!("{}:{}", p[0], p[1]),
        _ => name.to_string(),
    })
}

/// Maven-Koordinate → relativer Pfad, z. B. `org.ow2.asm:asm:9.6` → `org/ow2/asm/asm/9.6/asm-9.6.jar`.
pub fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = match name.split_once('@') {
        Some((c, e)) => (c, e),
        None => (name, "jar"),
    };
    let p: Vec<&str> = coords.split(':').collect();
    if p.len() < 3 {
        return None;
    }
    let (group, art, ver) = (p[0].replace('.', "/"), p[1], p[2]);
    let file = match p.get(3) {
        Some(cls) => format!("{art}-{ver}-{cls}.{ext}"),
        None => format!("{art}-{ver}.{ext}"),
    };
    Some(format!("{group}/{art}/{ver}/{file}"))
}

/// Regeln (os/features) für Windows x64 auswerten.
pub fn rules_allow(rules: Option<&Value>) -> bool {
    let Some(rules) = rules.and_then(Value::as_array) else { return true };
    let mut allow = false;
    for r in rules {
        let action = r["action"].as_str() == Some("allow");
        let mut matches = true;
        if let Some(os) = r.get("os") {
            if let Some(name) = os["name"].as_str() {
                matches &= name == "windows";
            }
            if let Some(arch) = os["arch"].as_str() {
                matches &= arch != "x86";
            }
        }
        if let Some(f) = r.get("features").and_then(Value::as_object) {
            // keine Demo, keine eigene Auflösung, kein Quick Play
            matches &= f.values().all(|v| v.as_bool() == Some(false));
        }
        if matches {
            allow = action;
        }
    }
    allow
}

#[derive(Clone, Debug)]
pub struct Lib {
    pub dl: Dl,
    /// Native Bibliothek, die entpackt werden muss
    pub native: bool,
    /// Gehört auf den Klassenpfad
    pub classpath: bool,
}

pub fn libraries(root: &Path, merged: &Value) -> Vec<Lib> {
    let libdir = root.join("libraries");
    let mut out = vec![];
    for l in merged["libraries"].as_array().into_iter().flatten() {
        if !rules_allow(l.get("rules")) {
            continue;
        }
        let name = l["name"].as_str().unwrap_or_default();
        let cls = name.split('@').next().unwrap_or_default().split(':').nth(3).unwrap_or_default();
        let new_native = cls.starts_with("natives-windows") && !cls.contains("arm64") && !cls.contains("x86");
        if cls.starts_with("natives-") && !new_native {
            continue; // Natives für andere Systeme
        }
        let art = &l["downloads"]["artifact"];
        let rel = art["path"].as_str().map(str::to_string).or_else(|| maven_path(name));
        if let Some(rel) = rel {
            let has_art = art.is_object() || l.get("downloads").is_none();
            if has_art {
                let url = match art["url"].as_str() {
                    Some(u) => u.to_string(),
                    None if l.get("downloads").is_some() => String::new(),
                    None => format!("{}{rel}", l["url"].as_str().unwrap_or(LIBRARIES).trim_end_matches('/').to_string() + "/"),
                };
                out.push(Lib {
                    dl: Dl {
                        url,
                        path: libdir.join(&rel),
                        sha1: art["sha1"].as_str().or(l["sha1"].as_str()).map(str::to_string),
                        size: art["size"].as_u64().or(l["size"].as_u64()),
                    },
                    native: new_native,
                    classpath: true,
                });
            }
        }
        // Natives im alten Format (bis 1.18)
        if let Some(key) = l["natives"]["windows"].as_str() {
            let key = key.replace("${arch}", "64");
            let c = &l["downloads"]["classifiers"][&key];
            if let (Some(path), Some(url)) = (c["path"].as_str(), c["url"].as_str()) {
                out.push(Lib {
                    dl: Dl {
                        url: url.into(),
                        path: libdir.join(path),
                        sha1: c["sha1"].as_str().map(str::to_string),
                        size: c["size"].as_u64(),
                    },
                    native: true,
                    classpath: false,
                });
            }
        }
    }
    out
}

/// Client-JAR des Basis-Spiels.
pub fn client_jar(root: &Path, merged: &Value) -> (Dl, String) {
    let jar_id = merged["jar"].as_str().or(merged["id"].as_str()).unwrap_or_default().to_string();
    let c = &merged["downloads"]["client"];
    (
        Dl {
            url: c["url"].as_str().unwrap_or_default().into(),
            path: root.join("versions").join(&jar_id).join(format!("{jar_id}.jar")),
            sha1: c["sha1"].as_str().map(str::to_string),
            size: c["size"].as_u64(),
        },
        jar_id,
    )
}

/// Asset-Index laden und Liste der Objekt-Downloads liefern.
/// Rückgabe: (Index-Name, Objekte, Index-JSON)
pub async fn assets(http: &reqwest::Client, root: &Path, merged: &Value) -> Result<(String, Vec<Dl>, Value), String> {
    let ai = &merged["assetIndex"];
    let id = ai["id"].as_str().unwrap_or("legacy").to_string();
    let path = root.join("assets").join("indexes").join(format!("{id}.json"));
    if let Some(url) = ai["url"].as_str() {
        download::fetch_all(
            http,
            vec![Dl { url: url.into(), path: path.clone(), sha1: ai["sha1"].as_str().map(str::to_string), size: None }],
            |_, _| {},
        )
        .await?;
    }
    let index: Value = serde_json::from_str(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let objects = root.join("assets").join("objects");
    let list = index["objects"]
        .as_object()
        .map(|o| {
            o.values()
                .filter_map(|v| {
                    let h = v["hash"].as_str()?;
                    Some(Dl {
                        url: format!("{RESOURCES}{}/{h}", &h[..2]),
                        path: objects.join(&h[..2]).join(h),
                        sha1: Some(h.to_string()),
                        size: v["size"].as_u64(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok((id, list, index))
}

/// Alte Versionen erwarten die Assets unter ihrem Namen statt als Hash-Objekte.
pub fn materialize_legacy_assets(root: &Path, index_id: &str, index: &Value, game_dir: &Path) -> Option<PathBuf> {
    let virt = index["virtual"].as_bool() == Some(true);
    let res = index["map_to_resources"].as_bool() == Some(true);
    if !virt && !res {
        return None;
    }
    let target = if res { game_dir.join("resources") } else { root.join("assets").join("virtual").join(index_id) };
    let objects = root.join("assets").join("objects");
    for (name, v) in index["objects"].as_object().into_iter().flatten() {
        let Some(h) = v["hash"].as_str() else { continue };
        let dst = target.join(name);
        if dst.exists() {
            continue;
        }
        if let Some(p) = dst.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::copy(objects.join(&h[..2]).join(h), &dst);
    }
    Some(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maven() {
        assert_eq!(maven_path("org.ow2.asm:asm:9.6").unwrap(), "org/ow2/asm/asm/9.6/asm-9.6.jar");
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.3:natives-windows").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar"
        );
        assert_eq!(maven_path("a.b:c:1@zip").unwrap(), "a/b/c/1/c-1.zip");
    }

    #[test]
    fn regeln() {
        assert!(rules_allow(None));
        assert!(rules_allow(Some(&json!([{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]))));
        assert!(!rules_allow(Some(&json!([{"action":"allow","os":{"name":"osx"}}]))));
        assert!(!rules_allow(Some(&json!([{"action":"allow","features":{"is_demo_user":true}}]))));
    }

    #[test]
    fn zusammenfuehren() {
        let parent = json!({"id":"1.21","mainClass":"net.minecraft.client.main.Main",
            "libraries":[{"name":"org.ow2.asm:asm:9.3"},{"name":"com.google:gson:2.10"}],
            "arguments":{"game":["--a"],"jvm":["-Dx"]},"assetIndex":{"id":"17"}});
        let child = json!({"id":"fabric-1.21","inheritsFrom":"1.21","mainClass":"net.fabricmc.loader.Knot",
            "libraries":[{"name":"org.ow2.asm:asm:9.6","url":"https://maven.fabricmc.net/"}],
            "arguments":{"game":[],"jvm":["-Dfabric"]}});
        let m = merge(parent, child);
        assert_eq!(m["mainClass"], "net.fabricmc.loader.Knot");
        assert_eq!(m["jar"], "1.21");
        assert_eq!(m["assetIndex"]["id"], "17");
        let libs: Vec<&str> = m["libraries"].as_array().unwrap().iter().map(|l| l["name"].as_str().unwrap()).collect();
        assert_eq!(libs, vec!["org.ow2.asm:asm:9.6", "com.google:gson:2.10"]);
        assert_eq!(m["arguments"]["jvm"], json!(["-Dx", "-Dfabric"]));
        assert!(m.get("inheritsFrom").is_none());
    }
}
