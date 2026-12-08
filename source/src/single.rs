//! One Sunline at a time, and its own update: a `Sunline-new.exe` beside it takes its place.

use std::fs::File;
use std::path::Path;

/// Puts a waiting `Sunline-new.exe` in place of `Sunline.exe` (Windows lets a running program be
/// renamed, not overwritten). Returns true when this process should quit: it started the new
/// one. The old file is left as `Sunline-old.exe`, removed at the next start.
pub fn update_in_place() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let Some(dir) = me.parent() else { return false };
    let (main, new, old) = (dir.join("Sunline.exe"), dir.join("Sunline-new.exe"), dir.join("Sunline-old.exe"));
    let _ = std::fs::remove_file(&old);
    let name = me.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if name == "sunline-new.exe" {
        // Started as the new file: take the name (the old one may still be open, then stay as is).
        if !main.exists() || std::fs::rename(&main, &old).is_ok() {
            let _ = std::fs::rename(&me, &main);
        }
        return false;
    }
    if name == "sunline.exe" && new.is_file() && std::fs::rename(&me, &old).is_ok() {
        if std::fs::rename(&new, &main).is_ok() && std::process::Command::new(&main).current_dir(dir).spawn().is_ok() {
            return true;
        }
        // Put it back as it was.
        let _ = std::fs::rename(&old, &me);
    }
    false
}

/// Holds `sunline.lock` beside Sunline open with no sharing for as long as it runs: a second
/// Sunline cannot open it. Tries for a few seconds (a Sunline that just updated itself is closing).
pub fn lock(dir: &Path) -> Option<File> {
    for _ in 0..30 {
        let mut o = std::fs::OpenOptions::new();
        o.create(true).truncate(false).write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            o.share_mode(0);
        }
        if let Ok(f) = o.open(dir.join("sunline.lock")) {
            return Some(f);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    None
}
