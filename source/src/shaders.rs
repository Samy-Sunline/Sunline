//! Every engine's shader cache, where the engine itself keeps it (%LOCALAPPDATA%), with
//! Sunline's buttons to see its size, open it and delete it. Saves are not in it.

use std::path::{Path, PathBuf};

/// The engine's own cache folder: `darner`, `cnf`, `vodka`, or `native` for its other renderer.
pub fn dir(engine: &str) -> PathBuf {
    let local = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default());
    match engine {
        "darner" => local.join("darner").join("cache-sunline"),
        "cnf" => local.join("larp").join("cache"),
        "native" => local.join("vodka").join("native"),
        // 5.0's Native keeps its converted shaders beside itself, and what it builds of them in the cache of 5.0.
        "native5" => PathBuf::from(super::here("Vodka2")).join("target").join("release").join("native"),
        "sunline5" => local.join("vodka").join("cache5"),
        _ => local.join("vodka").join("cache"),
    }
}

/// Where an earlier Sunline put the caches: `<Sunline>\shaders\<engine>`.
fn beside_sunline(engine: &str) -> PathBuf {
    PathBuf::from(super::here("shaders")).join(engine)
}

/// Moves a cache an earlier Sunline put beside it back to the engine's own folder, once, so
/// nothing is built again: a rename on the same drive, else a copy and then the old one
/// removed. `Some(true)` when something was moved.
pub fn adopt(engine: &str) -> Option<bool> {
    let new = dir(engine);
    let old = beside_sunline(engine);
    if new.exists() || !old.is_dir() {
        return Some(false);
    }
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent).ok()?;
    }
    if std::fs::rename(&old, &new).is_err() {
        copy(&old, &new).ok()?;
        let _ = std::fs::remove_dir_all(&old);
    }
    // The shaders folder beside Sunline goes once it is empty.
    if let Some(parent) = old.parent() {
        let _ = std::fs::remove_dir(parent);
    }
    Some(true)
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// What an engine's shaders take, in MB.
pub fn used_mb(engine: &str) -> u64 {
    if engine != "native5" {
        return size_mb(&dir(engine));
    }
    converted().iter().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum::<u64>() >> 20
}

/// Deletes them: the next start builds them again.
pub fn delete(engine: &str) {
    if engine == "native5" {
        converted().iter().for_each(|f| _ = std::fs::remove_file(f));
    } else {
        let _ = std::fs::remove_dir_all(dir(engine));
    }
}

/// 5.0's Native has its shaders beside the programs of both engines' Native: only these files are shaders.
fn converted() -> Vec<PathBuf> {
    let all = std::fs::read_dir(dir("native5")).into_iter().flatten().flatten().map(|e| e.path());
    all.filter(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("render.pack"))).collect()
}

/// The folder's size in MB, for the delete button.
pub fn size_mb(path: &Path) -> u64 {
    fn walk(p: &Path) -> u64 {
        std::fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| match e.file_type() {
                Ok(t) if t.is_dir() => walk(&e.path()),
                _ => e.metadata().map(|m| m.len()).unwrap_or(0),
            })
            .sum()
    }
    walk(path) >> 20
}

/// The shaders are the card's: built on another make of card than this one (a mark in the cache
/// folder says which), they are deleted, once, and built again for this card. `true` when deleted.
pub fn fit_card(engine: &str, card: &str) -> bool {
    let dir = dir(engine);
    let mark = dir.join("sunline-card.txt");
    let before = std::fs::read_to_string(&mark).unwrap_or_default();
    let other = !before.trim().is_empty() && before.trim() != card;
    if other {
        let _ = std::fs::remove_dir_all(&dir);
    }
    if before.trim() != card {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&mark, card);
    }
    other
}
