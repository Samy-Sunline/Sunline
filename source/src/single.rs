//! One Sunline at a time, and its own update: a `Sunline-new.exe` beside it takes its place. So does a
//! `NewSunline.exe` when it is opened (a new build sent by itself); the one before goes into `old files`.

use std::fs::File;
use std::path::{Path, PathBuf};

/// Puts a waiting `Sunline-new.exe` in place of `Sunline.exe` (Windows lets a running program be
/// renamed, not overwritten). Returns true when this process should quit: it started the new
/// one. The old file is left as `Sunline-old.exe`, removed at the next start.
pub fn update_in_place() -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let Some(dir) = me.parent() else { return false };
    let (main, new, old) = (dir.join("Sunline.exe"), dir.join("Sunline-new.exe"), dir.join("Sunline-old.exe"));
    let _ = std::fs::remove_file(&old);
    let name = me.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if name == "sunline-new.exe" || name == "newsunline.exe" {
        let aside = if name == "newsunline.exe" { old_file(dir) } else { old };
        // Started again under its name: the hidden Sunline for Steam is started from this file, which has just moved.
        return take_place(&me, &main, &aside) && std::process::Command::new(&main).current_dir(dir).spawn().is_ok();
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

/// `new` takes the name `main`, and the file that had it becomes `aside`. False: nothing changed.
fn take_place(new: &Path, main: &Path, aside: &Path) -> bool {
    if main.exists() && std::fs::rename(main, aside).is_err() {
        return false;
    }
    let done = std::fs::rename(new, main).is_ok();
    if !done {
        let _ = std::fs::rename(aside, main);
    }
    done
}

/// A free name in `old files` for the Sunline being replaced: OldSunline.exe, OldSunline 2.exe...
fn old_file(dir: &Path) -> PathBuf {
    let to = dir.join("old files");
    let _ = std::fs::create_dir_all(&to);
    let mut names = (2..).map(|n| to.join(format!("OldSunline {n}.exe")));
    Some(to.join("OldSunline.exe")).filter(|p| !p.exists()).or_else(|| names.find(|p| !p.exists())).unwrap_or(to)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_sunline_takes_the_place_and_every_old_one_is_kept() {
        let d = std::env::temp_dir().join(format!("sunline-new-exe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (main, new) = (d.join("Sunline.exe"), d.join("NewSunline.exe"));
        std::fs::write(&main, "1").unwrap();
        for n in ["2", "3"] {
            std::fs::write(&new, n).unwrap();
            assert!(take_place(&new, &main, &old_file(&d)));
            assert!(!new.exists());
        }
        let read = |p: &str| std::fs::read_to_string(d.join(p)).unwrap();
        assert_eq!((read("Sunline.exe"), read("old files/OldSunline.exe"), read("old files/OldSunline 2.exe")), ("3".into(), "1".into(), "2".into()));
        // Nothing to put there: the old one stays where it is.
        assert!(!take_place(&new, &main, &old_file(&d)));
        assert_eq!(read("Sunline.exe"), "3");
        std::fs::remove_dir_all(d).unwrap();
    }
}
