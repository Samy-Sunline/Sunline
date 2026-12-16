//! Sunline's own update, taken only from its GitHub releases (Samy-Sunline/Sunline).
//!
//! The release keeps its name; each upload carries its build number in the zip's name
//! (`Sunline-v3.0-b12.zip`) and in `release.txt` inside it, beside Sunline.exe. A larger
//! number on GitHub than in `release.txt` here is an update. The zip is checked against the
//! release's `sha256.txt` before anything here changes; then each file of it is copied over
//! (Sunline.exe as `Sunline-new.exe`, which takes its place at the next start) after the one it
//! replaces is kept aside, and put back if any copy fails. Nothing of the player's own is in the
//! zip (settings, logs, backups, the translation), so nothing of it is touched.

use crate::arabic::{assets, curl_file, curl_text, hidden, sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

const API: &str = "https://api.github.com/repos/Samy-Sunline/Sunline/releases/latest";

/// `SUNLINE_UPDATE_API` replaces the address in tests (a local server standing for GitHub).
fn api() -> String {
    std::env::var("SUNLINE_UPDATE_API").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| API.to_owned())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub build: u32,
    pub name: String,
    pub size: u64,
    pub url: String,
    pub sums: String,
}

#[derive(Clone, Debug, Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Latest(u32),
    Found(Found),
    Getting { got: u64, of: u64 },
    Installing,
    Ready,
    Failed(String),
}

pub type Job = Arc<Mutex<State>>;

fn here() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// This Sunline's build: `release.txt` beside it, 0 when there is none (before updates came).
pub fn installed() -> u32 {
    installed_in(&here())
}

fn installed_in(dir: &Path) -> u32 {
    std::fs::read_to_string(dir.join("release.txt")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}

/// `Sunline-v3.0-b12.zip` → 12.
fn build_of(name: &str) -> Option<u32> {
    let stem = name.strip_prefix("Sunline-")?.strip_suffix(".zip")?;
    stem.rsplit_once("-b")?.1.parse().ok()
}

/// The newest numbered zip of a release, with its `sha256.txt`.
fn pick(list: &[(String, u64, String)]) -> Option<Found> {
    let sums = list.iter().find(|(n, _, _)| n == "sha256.txt")?.2.clone();
    let (name, size, url) = list.iter().filter(|(n, _, _)| build_of(n).is_some()).max_by_key(|(n, _, _)| build_of(n))?;
    Some(Found { build: build_of(name)?, name: name.clone(), size: *size, url: url.clone(), sums })
}

/// The hash `sha256.txt` gives for `name` (lines of "hash  name").
fn sum_for(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        let (hash, file) = (w.next()?, w.next()?);
        (file.trim_start_matches('*') == name && hash.len() == 64).then(|| hash.to_ascii_lowercase())
    })
}

fn check(mine: u32) -> Result<State, String> {
    let json = curl_text(&api())?;
    let found = pick(&assets(&json)).ok_or("the release has no numbered Sunline zip with sha256.txt")?;
    Ok(if found.build > mine { State::Found(found) } else { State::Latest(mine) })
}

pub fn start_check(job: &Job) {
    *job.lock().unwrap() = State::Checking;
    let job = job.clone();
    std::thread::spawn(move || {
        let state = check(installed()).unwrap_or_else(State::Failed);
        *job.lock().unwrap() = state;
    });
}

pub fn start_install(job: &Job, found: Found) {
    *job.lock().unwrap() = State::Getting { got: 0, of: found.size };
    let job = job.clone();
    std::thread::spawn(move || {
        let tick = |got| *job.lock().unwrap() = State::Getting { got, of: found.size };
        let state = match install(&here(), &found, &tick, &|| *job.lock().unwrap() = State::Installing) {
            Ok(()) => State::Ready,
            Err(e) => State::Failed(e),
        };
        *job.lock().unwrap() = state;
    });
}

/// Downloads, checks and puts the release in `dir`. On an error nothing in `dir` is changed.
fn install(dir: &Path, f: &Found, tick: &dyn Fn(u64), installing: &dyn Fn()) -> Result<(), String> {
    let work = dir.join("update");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = get_and_put(dir, &work, f, tick, installing);
    let _ = std::fs::remove_dir_all(&work);
    result
}

fn get_and_put(dir: &Path, work: &Path, f: &Found, tick: &dyn Fn(u64), installing: &dyn Fn()) -> Result<(), String> {
    let want = sum_for(&curl_text(&f.sums)?, &f.name).ok_or("sha256.txt does not name the zip")?;
    let zip = work.join(&f.name);
    curl_file(&f.url, &zip, tick)?;
    if sha256(&zip)? != want {
        return Err("the download does not match sha256.txt: nothing was changed".into());
    }
    installing();
    let unpacked = work.join("unpacked");
    std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
    // Names relative to the update folder: Windows' tar turns letters outside the system's code
    // page (an Arabic folder name on the way) into "?" and then cannot open the zip.
    let out = hidden(&mut Command::new("tar")).arg("-xf").arg(&f.name).args(["-C", "unpacked"]).current_dir(work).output().map_err(|e| format!("tar: {e}"))?;
    if !out.status.success() {
        return Err(format!("tar: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let root = unpacked.join("Sunline");
    let mut files = Vec::new();
    list(&root, &root, &mut files).map_err(|e| e.to_string())?;
    if !files.iter().any(|r| r == Path::new("release.txt")) || !files.iter().any(|r| r == Path::new("Sunline.exe")) {
        return Err("the zip is not a Sunline release".into());
    }
    put(dir, &root, &work.join("old"), &files)
}

fn list(root: &Path, at: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for e in std::fs::read_dir(at)? {
        let p = e?.path();
        if p.is_dir() {
            list(root, &p, out)?;
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_path_buf());
        }
    }
    Ok(())
}

/// Where a file of the release goes: Sunline.exe waits as Sunline-new.exe (the running one
/// cannot be overwritten).
fn target(dir: &Path, rel: &Path) -> PathBuf {
    if rel == Path::new("Sunline.exe") { dir.join("Sunline-new.exe") } else { dir.join(rel) }
}

/// Copies every file over, keeping what it replaces in `old`; on a failure puts all back.
fn put(dir: &Path, root: &Path, old: &Path, files: &[PathBuf]) -> Result<(), String> {
    let mut done: Vec<(PathBuf, bool)> = Vec::new();
    let mut step = |rel: &PathBuf| -> std::io::Result<()> {
        let to = target(dir, rel);
        let existed = to.is_file();
        // The same file already there: nothing to do (steam_api64.dll is in use while Sunline runs).
        if existed && std::fs::read(&to).ok() == std::fs::read(root.join(rel)).ok() {
            return Ok(());
        }
        if existed {
            let keep = old.join(rel);
            std::fs::create_dir_all(keep.parent().unwrap_or(old))?;
            std::fs::copy(&to, &keep)?;
        }
        done.push((rel.clone(), existed));
        std::fs::create_dir_all(to.parent().unwrap_or(dir))?;
        if std::fs::copy(root.join(rel), &to).is_err() {
            // In use (a DLL Sunline has loaded): Windows lets it be renamed aside, then the new one goes in.
            let aside = to.with_extension("in-use");
            let _ = std::fs::remove_file(&aside);
            std::fs::rename(&to, &aside)?;
            std::fs::copy(root.join(rel), &to)?;
        }
        Ok(())
    };
    // release.txt last: a Sunline stopped halfway still sees its old number.
    let order = files.iter().filter(|r| *r != Path::new("release.txt")).chain(files.iter().filter(|r| *r == Path::new("release.txt")));
    for rel in order {
        if let Err(e) = step(rel) {
            for (rel, existed) in done.iter().rev() {
                let to = target(dir, rel);
                if *existed {
                    let _ = std::fs::copy(old.join(rel), &to);
                } else {
                    let _ = std::fs::remove_file(&to);
                }
            }
            return Err(format!("{}: {e} (the old files were put back)", rel.display()));
        }
    }
    Ok(())
}

/// Starts the new Sunline once this one has closed (it waits for the lock a few seconds; the
/// pause before it gives this one time to save and go).
pub fn restart() {
    let dir = here();
    let new = dir.join("Sunline-new.exe");
    let _ = &new;
    // By its name in Sunline's folder (the current one): no full path for cmd to read. The line goes to
    // cmd as it is (raw_arg): passed as an argument its quotes came out as \" and start opened "\".
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let line = "/c ping -n 3 127.0.0.1 >nul & start \"\" \"Sunline-new.exe\"";
        let _ = hidden(&mut Command::new("cmd")).raw_arg(line).current_dir(&dir).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(n: &str) -> (String, u64, String) {
        (n.to_owned(), 7, format!("http://x/{n}"))
    }

    #[test]
    fn build_numbers_come_from_the_zip_name() {
        assert_eq!(build_of("Sunline-v3.0-b12.zip"), Some(12));
        assert_eq!(build_of("Sunline-v3.0.zip"), None);
        assert_eq!(build_of("sha256.txt"), None);
    }

    #[test]
    fn the_newest_numbered_zip_is_picked_and_needs_its_sums() {
        let list = [a("Sunline-v3.0.zip"), a("Sunline-v3.0-b3.zip"), a("Sunline-v3.0-b12.zip"), a("sha256.txt")];
        let f = pick(&list).unwrap();
        assert_eq!((f.build, f.name.as_str()), (12, "Sunline-v3.0-b12.zip"));
        assert_eq!(pick(&list[..3]), None);
        assert_eq!(pick(&[a("Sunline-v3.0.zip"), a("sha256.txt")]), None);
    }

    #[test]
    fn the_sum_is_read_for_the_right_file() {
        let h = "ab".repeat(32);
        let text = format!("{h}  Sunline-v3.0-b12.zip\r\n");
        assert_eq!(sum_for(&text, "Sunline-v3.0-b12.zip"), Some(h));
        assert_eq!(sum_for(&text, "Sunline-v3.0-b11.zip"), None);
    }

    #[test]
    fn a_failed_copy_puts_the_old_files_back() {
        let t = std::env::temp_dir().join(format!("sunline-put-{}", std::process::id()));
        let (dir, root, old) = (t.join("dir"), t.join("root"), t.join("old"));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(dir.join("CNF")).unwrap();
        std::fs::create_dir_all(root.join("CNF")).unwrap();
        std::fs::write(dir.join("CNF/a.txt"), "old").unwrap();
        std::fs::write(root.join("CNF/a.txt"), "new").unwrap();
        std::fs::write(root.join("b.txt"), "new").unwrap();
        // The third file is not in the release folder: its copy fails.
        let files = [PathBuf::from("CNF/a.txt"), PathBuf::from("b.txt"), PathBuf::from("missing.txt")];
        assert!(put(&dir, &root, &old, &files).is_err());
        assert_eq!(std::fs::read_to_string(dir.join("CNF/a.txt")).unwrap(), "old");
        assert!(!dir.join("b.txt").exists());
        assert!(put(&dir, &root, &old, &files[..2]).is_ok());
        assert_eq!(std::fs::read_to_string(dir.join("CNF/a.txt")).unwrap(), "new");
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn no_release_file_is_build_zero() {
        assert_eq!(installed_in(Path::new("/nowhere/at/all")), 0);
    }
}

/// The whole way, against a server standing for GitHub: runs only with `SUNLINE_UPDATE_API` set
/// (`cargo test -- --ignored`), and `SUNLINE_TEST_DIR` the folder to update.
#[cfg(test)]
#[test]
#[ignore]
fn end_to_end_against_a_test_server() {
    let dir = PathBuf::from(std::env::var("SUNLINE_TEST_DIR").expect("SUNLINE_TEST_DIR"));
    let mine = installed_in(&dir);
    let state = check(mine).unwrap();
    println!("before: build {mine}, check: {state:?}");
    if let State::Found(f) = state {
        let r = install(&dir, &f, &|_| {}, &|| {});
        println!("install: {r:?}");
        println!("after: build {}", installed_in(&dir));
    }
}
