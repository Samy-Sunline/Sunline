//! Mandy's voice for Protagonist Swap (Mandy Total Voice Replacement by JoJohanse, GPL-3.0): Lucia's
//! lines in Mandy's voice. Optional, from the Mods page, in two steps:
//!
//! 1. **Download** the 48,569 voice files (about 420 MB) from the mod's repository at a fixed
//!    commit, each checked against its SHA-256 in the mod's `checksums.sha256`. It pauses and
//!    resumes: a file checked once is listed in `verified.txt` and is not fetched again, also after
//!    Sunline is closed.
//! 2. **Prepare** the story archives with the voice in them (about 20 GB) with vicerpf, built from
//!    its source, into `rpf\`. The game folder is not changed: at Play, the mod's loader
//!    (mandy-voice.dll, built from its source) goes into the engine's mods folder, with `rpf` linked
//!    beside it, and the game reads the archives from there.
//!
//! Everything is in the `mandy-voice` folder beside Sunline.exe.

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};

use crate::arabic::hidden;

/// The mod's repository at the commit Sunline takes (2026-12-15).
const RAW: &str = "https://raw.githubusercontent.com/JoJohanse/mandy-total-replace/afe5953b47b27f98fe01b43fbdb20d5b021283db";
/// The checksums file's own SHA-256 at that commit, so the list itself is the right one.
const CHECKSUMS_SHA256: &str = "eff0139d5eea21c1e4b43ec7a1ac8ed50dbe3712374d3a67fc8021ba895541e6";
pub const FILES: usize = 48_569;
/// About the size of the voice files and of the archives made from them.
pub const DOWNLOAD_MB: u64 = 420;
pub const ARCHIVES_GB: u64 = 21;
const ARCHIVES: [&str; 2] = ["pack\\story000\\story000.rpf", "pack\\story000_restofworld\\story000_restofworld.rpf"];
/// Files per curl call: small enough that a pause stops soon, large enough to keep curl busy.
const BATCH: usize = 300;
const CURL: &str = if cfg!(windows) { "curl.exe" } else { "curl" };

pub fn home() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("mandy-voice"))).unwrap_or_else(|| PathBuf::from("mandy-voice"))
}
fn audio() -> PathBuf {
    home().join("audio")
}
fn rpf() -> PathBuf {
    home().join("rpf")
}
fn ready_mark() -> PathBuf {
    rpf().join("sunline-ready.txt")
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Stage {
    /// Nothing downloaded, or part of it (paused).
    #[default]
    Idle,
    Downloading,
    Preparing,
    /// The archives are made: the voice can be on.
    Ready,
}

#[derive(Default)]
pub struct Job {
    pub stage: Stage,
    /// Voice files checked so far, of [`FILES`].
    pub done: usize,
    pub bytes: u64,
    /// Preparing: the archives' size so far, of about [`ARCHIVES_GB`].
    pub made_bytes: u64,
    /// Bytes per second while downloading.
    pub speed: u64,
    pub note: String,
    pub failed: bool,
    /// Asked to stop (pause, or cancel the preparing).
    pub stop: bool,
    child: Option<Child>,
}

/// What is on disk now: the voice files checked, and whether the archives are made.
pub fn look(job: &Arc<Mutex<Job>>) {
    let done = verified().len();
    let mut j = job.lock().unwrap();
    if matches!(j.stage, Stage::Downloading | Stage::Preparing) {
        return;
    }
    j.done = done;
    j.stage = if ready() { Stage::Ready } else { Stage::Idle };
}

pub fn ready() -> bool {
    ready_mark().is_file() && ARCHIVES.iter().all(|a| rpf().join(a).is_file()) && home().join("mandy-voice.dll").is_file()
}

fn verified() -> HashSet<String> {
    std::fs::read_to_string(home().join("verified.txt")).unwrap_or_default().lines().map(str::to_owned).collect()
}

fn sha256(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    Some(format!("{:x}", Sha256::digest(&bytes)))
}

/// The voice files and their SHA-256, from the mod's checksums.sha256 (downloaded once).
fn list() -> Result<Vec<(String, String)>, String> {
    let file = home().join("checksums.sha256");
    if !file.is_file() {
        std::fs::create_dir_all(home()).map_err(|e| e.to_string())?;
        crate::arabic::curl_file(&format!("{RAW}/checksums.sha256"), &file, &|_| {})?;
    }
    if !CHECKSUMS_SHA256.is_empty() && sha256(&file).as_deref() != Some(CHECKSUMS_SHA256) {
        let _ = std::fs::remove_file(&file);
        return Err("checksums.sha256 is not the expected one".into());
    }
    let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    let list: Vec<(String, String)> = text
        .lines()
        .filter_map(|l| {
            let (hash, path) = l.split_once("  ")?;
            (path.starts_with("audio/") && path.ends_with(".opus") && hash.len() == 64).then(|| (path.trim().to_owned(), hash.to_ascii_lowercase()))
        })
        .collect();
    if list.len() != FILES {
        return Err(format!("the list has {} voice files, not {FILES}", list.len()));
    }
    Ok(list)
}

/// Runs curl, stopping it when asked to; true when it ended by itself.
fn run_curl(job: &Arc<Mutex<Job>>, args: &[String]) -> Result<std::process::ExitStatus, ()> {
    let _ = std::fs::create_dir_all(audio());
    let child = hidden(&mut Command::new(CURL)).args(args).current_dir(audio()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|_| ())?;
    job.lock().unwrap().child = Some(child);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(250));
        let mut j = job.lock().unwrap();
        if j.stop {
            if let Some(mut c) = j.child.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            return Err(());
        }
        if let Some(c) = j.child.as_mut() {
            if let Ok(Some(status)) = c.try_wait() {
                j.child = None;
                return Ok(status);
            }
        }
    }
}

/// Downloads the voice files that are not checked yet (all of them, or the rest after a pause),
/// then prepares the archives. Stops between two batches when `stop` is set.
pub fn download(job: Arc<Mutex<Job>>, game_exe: String, ctx: eframe::egui::Context) {
    {
        let mut j = job.lock().unwrap();
        if matches!(j.stage, Stage::Downloading | Stage::Preparing) {
            return;
        }
        j.stage = Stage::Downloading;
        j.stop = false;
        j.failed = false;
        j.note.clear();
    }
    std::thread::spawn(move || {
        let end = |job: &Arc<Mutex<Job>>, note: String, failed: bool| {
            let mut j = job.lock().unwrap();
            j.stage = Stage::Idle;
            j.note = note;
            j.failed = failed;
            j.speed = 0;
        };
        let list = match list() {
            Ok(l) => l,
            Err(e) => return end(&job, e, true),
        };
        let mut seen = verified();
        let mut log = match std::fs::OpenOptions::new().create(true).append(true).open(home().join("verified.txt")) {
            Ok(f) => f,
            Err(e) => return end(&job, e.to_string(), true),
        };
        let todo: Vec<&(String, String)> = list.iter().filter(|(p, _)| !seen.contains(p)).collect();
        {
            let mut j = job.lock().unwrap();
            j.done = list.len() - todo.len();
        }
        // A pass over what is left, then one more for any file a pass could not get.
        for _ in 0..2 {
            let todo: Vec<&(String, String)> = list.iter().filter(|(p, _)| !seen.contains(p)).collect();
            for chunk in todo.chunks(BATCH) {
                let cfg = home().join("batch.txt");
                let mut text = String::new();
                for (path, _) in chunk {
                    // Relative to the audio folder (curl runs there): a full path with letters
                    // outside the system's code page (an Arabic folder name) would not open.
                    text.push_str(&format!("url = \"{RAW}/{path}\"\noutput = \"{}\"\n", path.trim_start_matches("audio/")));
                }
                if std::fs::write(&cfg, text).is_err() {
                    return end(&job, "could not write the download list".into(), true);
                }
                let started = std::time::Instant::now();
                let base = ["-sSL", "--retry", "3", "--create-dirs", "--fail", "-K"];
                let mut args: Vec<String> = ["-Z", "--parallel-max", "12"].iter().chain(base.iter()).map(|s| s.to_string()).collect();
                args.push("../batch.txt".into());
                match run_curl(&job, &args) {
                    // 2: this curl has no --parallel (an old Windows): one at a time.
                    Ok(s) if s.code() == Some(2) => {
                        let mut one: Vec<String> = base.iter().map(|s| s.to_string()).collect();
                        one.push("../batch.txt".into());
                        if run_curl(&job, &one).is_err() {
                            return end(&job, String::new(), false);
                        }
                    }
                    Ok(_) => {}
                    Err(()) => return end(&job, String::new(), false),
                }
                let mut got = 0u64;
                for (path, hash) in chunk {
                    let out = audio().join(path.trim_start_matches("audio/").replace('/', "\\"));
                    if sha256(&out).as_deref() == Some(hash.as_str()) {
                        got += out.metadata().map_or(0, |m| m.len());
                        seen.insert(path.clone());
                        let _ = writeln!(log, "{path}");
                    } else {
                        let _ = std::fs::remove_file(&out);
                    }
                }
                {
                    let mut j = job.lock().unwrap();
                    j.done = seen.len();
                    j.bytes += got;
                    j.speed = (got as f64 / started.elapsed().as_secs_f64().max(0.1)) as u64;
                    if j.stop {
                        drop(j);
                        return end(&job, String::new(), false);
                    }
                }
                ctx.request_repaint();
            }
            if seen.len() == FILES {
                break;
            }
        }
        let _ = std::fs::remove_file(home().join("batch.txt"));
        if seen.len() < FILES {
            return end(&job, format!("{} voice files could not be downloaded: press Continue to try them again", FILES - seen.len()), true);
        }
        prepare(&job, &game_exe, &ctx);
    });
}

/// Free space on the drive of `path`, in bytes (asked through PowerShell; none when it cannot tell).
pub(crate) fn free_bytes(path: &Path) -> Option<u64> {
    let arg = format!("(Get-Item -LiteralPath '{}').PSDrive.Free", path.display().to_string().replace('\'', "''"));
    let out = hidden(&mut Command::new("powershell")).args(["-NoProfile", "-Command", &arg]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Whether every problem `verify --json` found is an archive's signature: a nested archive the Arabic
/// translation changed keeps its old signature, which no longer matches. The game checks none of them with
/// the translation's executable or Mandy's loader, so the made archives are good.
fn only_signatures(json_lines: &str) -> bool {
    let problems: Vec<String> = json_lines
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
        .filter_map(|v| v.get("problem").and_then(|p| p.as_str()).map(str::to_owned))
        .collect();
    !problems.is_empty() && problems.iter().all(|p| p == "signature does not match the archive")
}

/// Makes the story archives with Mandy's voice (vicerpf `mod pack`), into rpf\ through a staging
/// folder, each checked (`verify`) before it is put in place.
fn prepare(job: &Arc<Mutex<Job>>, game_exe: &str, ctx: &eframe::egui::Context) {
    let end = |note: String, failed: bool| {
        let mut j = job.lock().unwrap();
        j.stage = if failed || !ready() { Stage::Idle } else { Stage::Ready };
        j.note = note;
        j.failed = failed;
    };
    {
        let mut j = job.lock().unwrap();
        j.stage = Stage::Preparing;
        j.made_bytes = 0;
        j.note.clear();
    }
    let vicerpf = home().join("vicerpf.exe");
    let exe = PathBuf::from(game_exe);
    let Some(game) = exe.parent().map(Path::to_path_buf) else { return end("the game folder is not set".into(), true) };
    if !vicerpf.is_file() || !exe.is_file() {
        return end("vicerpf.exe or the game is missing".into(), true);
    }
    if free_bytes(&home()).is_some_and(|f| f < (ARCHIVES_GB + 2) * 1_000_000_000) {
        return end(format!("Not enough free space: about {} GB are needed on Sunline's drive", ARCHIVES_GB + 2), true);
    }
    let stage = rpf().join("stage");
    let _ = std::fs::remove_dir_all(&stage);
    let _ = std::fs::remove_file(ready_mark());
    if std::fs::create_dir_all(&stage).is_err() {
        return end("could not make the rpf folder".into(), true);
    }
    let packlog = home().join("pack.log");
    let log = std::fs::File::create(&packlog).ok();
    let child = hidden(&mut Command::new(&vicerpf))
        .arg("--exe")
        .arg(&exe)
        .args(["mod", "pack"])
        .arg(&game)
        .arg(audio())
        .arg("-o")
        .arg(&stage)
        .stdout(log.as_ref().and_then(|f| f.try_clone().ok()).map_or(Stdio::null(), Stdio::from))
        .stderr(log.map_or(Stdio::null(), Stdio::from))
        .spawn();
    let Ok(child) = child else { return end("vicerpf could not start".into(), true) };
    job.lock().unwrap().child = Some(child);
    let status = loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let made: u64 = ARCHIVES.iter().map(|a| stage.join(a).metadata().map_or(0, |m| m.len())).sum();
        let mut j = job.lock().unwrap();
        j.made_bytes = made;
        if j.stop {
            if let Some(mut c) = j.child.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            drop(j);
            let _ = std::fs::remove_dir_all(&stage);
            return end(String::new(), false);
        }
        if let Some(c) = j.child.as_mut() {
            if let Ok(Some(s)) = c.try_wait() {
                j.child = None;
                break s;
            }
        }
        drop(j);
        ctx.request_repaint();
    };
    if !status.success() {
        return end(format!("vicerpf could not make the archives: see {}", packlog.display()), true);
    }
    for a in ARCHIVES {
        let made = stage.join(a);
        let out = hidden(&mut Command::new(&vicerpf)).arg("--json").arg("--exe").arg(&exe).arg("verify").arg(&made).output();
        let Ok(out) = out else { return end("vicerpf could not start".into(), true) };
        let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
        let verifylog = home().join("verify.log");
        let _ = std::fs::write(&verifylog, &text);
        if !out.status.success() && !only_signatures(&String::from_utf8_lossy(&out.stdout)) {
            return end(format!("vicerpf could not verify {a}: see {}", verifylog.display()), true);
        }
        let to = rpf().join(a);
        let _ = std::fs::create_dir_all(to.parent().unwrap_or(&rpf()));
        let _ = std::fs::remove_file(&to);
        if std::fs::rename(&made, &to).is_err() {
            return end(format!("could not put {a} in place"), true);
        }
    }
    let _ = std::fs::remove_dir_all(&stage);
    let game_name = game.display().to_string();
    let _ = std::fs::write(ready_mark(), format!("made from {game_name}\r\n"));
    end(String::new(), false);
    ctx.request_repaint();
}

/// Pauses the download, or stops the preparing (made again from the start next time).
pub fn stop(job: &Arc<Mutex<Job>>) {
    job.lock().unwrap().stop = true;
}

/// Prepares again (after a stopped preparing, or a new translation of the game's story archive).
pub fn prepare_again(job: Arc<Mutex<Job>>, game_exe: String, ctx: eframe::egui::Context) {
    {
        let mut j = job.lock().unwrap();
        if matches!(j.stage, Stage::Downloading | Stage::Preparing) {
            return;
        }
        j.stop = false;
        j.failed = false;
    }
    std::thread::spawn(move || prepare(&job, &game_exe, &ctx));
}

/// Removes the downloaded voice and the archives: they go into Sunline's "old files" (nothing is
/// deleted). The loader and vicerpf stay.
pub fn remove() -> std::io::Result<()> {
    let old = home().parent().map(|d| d.join("old files").join("mandy-voice")).unwrap_or_else(|| PathBuf::from("old files"));
    std::fs::create_dir_all(&old)?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    for name in ["audio", "rpf", "verified.txt", "checksums.sha256", "pack.log"] {
        let from = home().join(name);
        if from.exists() {
            std::fs::rename(&from, old.join(format!("{stamp}-{name}")))?;
        }
    }
    Ok(())
}

/// At Play on the engine: the loader and its settings into the mods folder (listed for removal next
/// time with the other mods), and `rpf` there linked to the archives. With the voice off, the link
/// Sunline made is taken away (a real folder of that name is left alone).
pub fn place(target: &Path, on: bool) -> bool {
    let link = target.join("rpf");
    let mark = target.join("sunline-voice.txt");
    if mark.is_file() {
        let _ = std::fs::remove_dir(&link);
        let _ = std::fs::remove_file(&mark);
    }
    if !on || !ready() {
        return false;
    }
    if std::fs::create_dir_all(target).is_err() {
        return false;
    }
    let mut placed = Vec::new();
    for name in ["mandy-voice.dll", "mandy-voice.ini"] {
        if std::fs::copy(home().join(name), target.join(name)).is_ok() {
            placed.push(name);
        }
    }
    let list = target.join("sunline-mods.txt");
    let before = std::fs::read_to_string(&list).unwrap_or_default();
    let _ = std::fs::write(&list, before.lines().chain(placed.iter().copied()).collect::<Vec<_>>().join("\r\n"));
    if link.exists() {
        return placed.len() == 2;
    }
    let made = hidden(&mut Command::new("cmd"))
        .args(["/c", "mklink", "/J"])
        .arg(&link)
        .arg(rpf())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if made {
        let _ = std::fs::write(&mark, "rpf\r\n");
    }
    made && placed.len() == 2
}
