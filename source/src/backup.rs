//! Save backups for every engine. Taken before a build, an engine switch, a new engine's first
//! start and a translation change, kept in <Sunline>\backups\<time> <reason>\{vodka,darner,cnf},
//! the last 10 only. A restore first backs up what is there now.

use std::path::{Path, PathBuf};

const KEEP: usize = 10;

/// The save folders: (name in the backup, folder).
pub fn sources() -> [(&'static str, PathBuf); 3] {
    let local = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default());
    [
        ("vodka", local.join("vodka").join("data").join("7952987A")),
        ("darner", super::darner_home().join("data").join("7952987A")),
        ("cnf", local.join("larp").join("data").join("7952987A")),
    ]
}

pub fn root() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("backups"))).unwrap_or_else(|| "backups".into())
}

fn now() -> String {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime {
            year: u16,
            month: u16,
            weekday: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            ms: u16,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(t: *mut SystemTime);
        }
        let mut t = SystemTime::default();
        unsafe { GetLocalTime(&mut t) };
        format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second)
    }
    #[cfg(not(windows))]
    {
        let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        s.to_string()
    }
}

/// Before a new engine's first start: the saves, once. `mark` names the engine that last ran.
pub fn before_engine(mark: &Path, engine: &str) -> Option<PathBuf> {
    if std::fs::read_to_string(mark).is_ok_and(|t| t.trim() == engine) {
        return None;
    }
    let made = take("engine");
    if made.is_none() && sources().iter().any(|(_, d)| has_files(d)) {
        return None; // The copy failed: tried again at the next start.
    }
    if let Some(dir) = mark.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(mark, engine);
    made
}

fn has_files(dir: &Path) -> bool {
    std::fs::read_dir(dir).map(|mut d| d.next().is_some()).unwrap_or(false)
}

/// Copies the save folders. `reason` is a short ASCII word: build, engine, arabic, restore.
pub fn take(reason: &str) -> Option<PathBuf> {
    let present: Vec<_> = sources().into_iter().filter(|(_, d)| has_files(d)).collect();
    if present.is_empty() {
        return None;
    }
    let to = root().join(format!("{} {reason}", now()));
    for (name, from) in present {
        // settings.ini is the engine's menu, not a save: leave it out.
        copy_saves(&from, &to.join(name)).ok()?;
    }
    prune();
    Some(to)
}

fn copy_saves(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        if e.file_name() == "settings.ini" {
            continue;
        }
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_saves(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Backups, newest first.
pub fn list() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v.reverse();
    v
}

fn prune() {
    for old in list().into_iter().skip(KEEP) {
        let _ = std::fs::remove_dir_all(old);
    }
}

/// Puts a backup back: what is there now is backed up first, then each engine's
/// save files are replaced by the ones in the backup.
pub fn restore(from: &Path) -> std::io::Result<()> {
    take("restore");
    for (name, dir) in sources() {
        let saved = from.join(name);
        if saved.is_dir() {
            copy_saves(&saved, &dir)?;
        }
    }
    Ok(())
}
