//! Welt-Backups als ZIP: anlegen, auflisten, wiederherstellen, alte löschen.

use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize)]
pub struct Backup {
    pub file: String,
    pub size: u64,
    pub created: i64,
}

pub fn dir(root: &Path, id: &str) -> PathBuf {
    super::path(root, id).join("backups")
}

fn add_dir(zip: &mut zip::ZipWriter<std::fs::File>, base: &Path, rel: &Path) -> Result<(), String> {
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for e in std::fs::read_dir(base.join(rel)).map_err(|e| e.to_string())?.flatten() {
        let r = rel.join(e.file_name());
        let name = r.to_string_lossy().replace('\\', "/");
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            add_dir(zip, base, &r)?;
        } else if e.file_name() != "session.lock" {
            let mut data = vec![];
            if std::fs::File::open(e.path()).and_then(|mut f| f.read_to_end(&mut data)).is_err() {
                continue; // gerade gesperrt – überspringen
            }
            zip.start_file(name, opts).map_err(|e| e.to_string())?;
            zip.write_all(&data).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Welt sichern. `label` landet im Dateinamen (z. B. "auto", "manuell", "vor-wiederherstellung").
pub fn create(root: &Path, id: &str, world: &str, label: &str, keep: u32) -> Result<Backup, String> {
    let sd = super::dir(root, id);
    if !sd.join(world).exists() {
        return Err("Die Welt existiert noch nicht (Server einmal starten).".into());
    }
    let bd = dir(root, id);
    std::fs::create_dir_all(&bd).map_err(|e| e.to_string())?;
    let file = format!("{}_{}_{}.zip", chrono::Local::now().format("%Y-%m-%d_%H-%M-%S"), world, label);
    let path = bd.join(&file);
    let f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(f);
    add_dir(&mut zip, &sd, Path::new(world))?;
    zip.finish().map_err(|e| e.to_string())?;
    prune(root, id, keep);
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok(Backup { file, size, created: chrono::Utc::now().timestamp() })
}

pub fn list(root: &Path, id: &str) -> Vec<Backup> {
    let mut v: Vec<Backup> = std::fs::read_dir(dir(root, id))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".zip"))
        .map(|e| {
            let m = e.metadata().ok();
            Backup {
                file: e.file_name().to_string_lossy().to_string(),
                size: m.as_ref().map(|m| m.len()).unwrap_or(0),
                created: m
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0),
            }
        })
        .collect();
    v.sort_by(|a, b| b.file.cmp(&a.file));
    v
}

/// Nur die neuesten `keep` automatischen Backups behalten (manuelle bleiben).
pub fn prune(root: &Path, id: &str, keep: u32) {
    let autos: Vec<Backup> = list(root, id).into_iter().filter(|b| b.file.ends_with("_auto.zip")).collect();
    for b in autos.into_iter().skip(keep.max(1) as usize) {
        let _ = std::fs::remove_file(dir(root, id).join(b.file));
    }
}

/// Backup einspielen (Server muss gestoppt sein). Vorher wird die aktuelle Welt gesichert.
pub fn restore(root: &Path, id: &str, file: &str, world: &str) -> Result<(), String> {
    if file.contains(['/', '\\']) || file.contains("..") || !file.ends_with(".zip") {
        return Err("Ungültige Datei".into());
    }
    let zpath = dir(root, id).join(file);
    if !zpath.exists() {
        return Err("Backup nicht gefunden".into());
    }
    let sd = super::dir(root, id);
    if sd.join(world).exists() {
        create(root, id, world, "vor-wiederherstellung", u32::MAX)?;
        std::fs::remove_dir_all(sd.join(world)).map_err(|e| e.to_string())?;
    }
    let f = std::fs::File::open(&zpath).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        if e.is_dir() {
            continue;
        }
        let Some(rel) = super::super::modpacks::safe_rel(&e.name().replace('\\', "/")) else { continue };
        // Backup enthält "<welt>/…" – in die aktive Welt schreiben
        let mut comps = rel.components();
        comps.next();
        let out = sd.join(world).join(comps.as_path());
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut buf = vec![];
        e.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        std::fs::write(&out, buf).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sichern_und_einspielen() {
        let root = std::env::temp_dir().join(format!("ml-bak-{}", std::process::id()));
        let w = super::super::dir(&root, "s").join("world");
        std::fs::create_dir_all(w.join("region")).unwrap();
        std::fs::write(w.join("level.dat"), b"alt").unwrap();
        std::fs::write(w.join("region").join("r.0.0.mca"), b"daten").unwrap();
        let b = create(&root, "s", "world", "manuell", 10).unwrap();
        std::fs::write(w.join("level.dat"), b"neu").unwrap();
        restore(&root, "s", &b.file, "world").unwrap();
        assert_eq!(std::fs::read(w.join("level.dat")).unwrap(), b"alt");
        assert_eq!(std::fs::read(w.join("region").join("r.0.0.mca")).unwrap(), b"daten");
        assert!(list(&root, "s").iter().any(|x| x.file.contains("vor-wiederherstellung")));
        assert!(restore(&root, "s", "../x.zip", "world").is_err());
        let _ = std::fs::remove_dir_all(root);
    }
}
