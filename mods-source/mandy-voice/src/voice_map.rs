//! The voice map: a table from an audio hash to a replacement file. This is a stub for the real
//! stream mapping described in `docs/design.md`: nothing plays these files yet.
//!
//! File format, one entry a line, `;` or `#` starts a comment:
//!
//! ```text
//! # 29-bit AWC stream hash (hex, as in the AWC header) = file beside the DLL
//! 1a2b3c4d = lines/lucia_0001.opus
//! 0x1a2b3c4d = lines/lucia_0001.opus
//! 1a2b3c4d<TAB>lines/lucia_0001.opus
//! ```
//!
//! Written from scratch for mandy-voice (GPL-3.0-or-later).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

#[allow(dead_code)]
struct Loaded {
    path: PathBuf,
    stamp: Option<SystemTime>,
    by_hash: HashMap<u64, PathBuf>,
}

static MAP: Mutex<Option<Loaded>> = Mutex::new(None);

fn parse_key(s: &str) -> Option<u64> {
    let s = s.trim();
    let hex = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    u64::from_str_radix(hex, 16).ok()
}

/// Reads the map file. Returns `(entries, skipped lines)`, or `None` when the file is absent.
pub fn load(path: &Path) -> Option<(usize, usize)> {
    let Ok(text) = std::fs::read_to_string(path) else {
        // Remember the miss so that reload_if_changed does not log it every second.
        *MAP.lock().unwrap_or_else(|e| e.into_inner()) =
            Some(Loaded { path: path.to_path_buf(), stamp: None, by_hash: HashMap::new() });
        return None;
    };
    let mut by_hash = HashMap::new();
    let mut skipped = 0usize;
    for line in text.lines() {
        let line = line.split([';', '#']).next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (key, value) = if let Some((k, v)) = line.split_once('=') {
            (k, v)
        } else if let Some((k, v)) = line.split_once('\t') {
            (k, v)
        } else {
            skipped += 1;
            continue;
        };
        let Some(key) = parse_key(key) else {
            skipped += 1;
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            skipped += 1;
            continue;
        }
        by_hash.insert(key, PathBuf::from(value));
    }
    let stamp = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let n = by_hash.len();
    *MAP.lock().unwrap_or_else(|e| e.into_inner()) = Some(Loaded { path: path.to_path_buf(), stamp, by_hash });
    Some((n, skipped))
}

/// Reads the map again when the file's timestamp changed. Returns a line for the log then.
pub fn reload_if_changed(path: &Path) -> Option<String> {
    let now = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    {
        let guard = MAP.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(l) = guard.as_ref() {
            if l.path == path && l.stamp == now {
                return None;
            }
        }
    }
    match load(path) {
        Some((n, skipped)) => Some(format!(
            "voice map: {n} entries from {} ({skipped} lines skipped)",
            path.display()
        )),
        None => Some(format!("voice map: {} not readable (the map is empty)", path.display())),
    }
}

#[allow(dead_code)] // the decode hook will call this; see docs/design.md
pub fn lookup(hash: u64) -> Option<PathBuf> {
    MAP.lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|l| l.by_hash.get(&hash).cloned())
}

#[allow(dead_code)]
pub fn len() -> usize {
    MAP.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |l| l.by_hash.len())
}

/// Resolves a map entry beside the DLL when it is relative.
#[allow(dead_code)]
pub fn resolve(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        crate::dll_dir().join(path)
    }
}
