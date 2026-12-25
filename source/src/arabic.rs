//! The Arabic translation (Kindiboy, enmaworld.com, GTA6-Arabic). Sunline takes its installer
//! and its translated videos from the project's own releases (git.gtahub.st/enma/gta6-arabic)
//! with Windows' curl (one version: VERSION), checks the installer against the release's CHECKSUMS.txt, and runs it
//! by its command line. The installer patches the game's own files and keeps the originals in
//! `arabic-mod-backup`; it checks the videos zip against its own hash.
//!
//! Its command line (1.0.3-beta): `--status <game>`, `--install <game> [--ui en] [--videos <zip>]`,
//! `--ui <game> en|ar`, `--add-videos <game> <zip>`, `--uninstall <game>`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

const API: &str = "https://git.gtahub.st/api/v1/repos/enma/gta6-arabic/releases";
/// The release that holds the videos, in parts (`GTA6-Arabic-Videos.zip.001`…): the 1.0.3-beta
/// installer's own link to one zip answers 404.
const VIDEOS_TAG: &str = "videos-1.0.0";
const VIDEOS_ZIP: &str = "GTA6-Arabic-Videos.zip";
/// The translation Sunline installs: the last that goes into the game's own files and that the engine knows
/// the EXE of. From 1.1.0 it is a mod for the launchers its installer names, and Sunline is not among them.
const VERSION: &str = "1.0.8-beta-2";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Unknown,
    NotInstalled,
    Installed,
    Broken,
    Unsupported,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub state: State,
    pub videos: bool,
    pub english_ui: bool,
}

/// What `--status` prints: `state: Installed (with videos) (English interface)`.
pub fn parse_status(out: &str) -> Status {
    let Some(line) = out.lines().find_map(|l| l.trim().strip_prefix("state: ")) else {
        return Status::default();
    };
    let state = match line.split_whitespace().next().unwrap_or("") {
        "NotInstalled" => State::NotInstalled,
        "Installed" => State::Installed,
        "Broken" => State::Broken,
        "Unsupported" => State::Unsupported,
        _ => State::Unknown,
    };
    Status { state, videos: line.contains("(with videos)"), english_ui: line.contains("(English interface)") }
}

/// The SHA-256 a CHECKSUMS.txt gives `name`.
pub fn checksum_for(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let mut w = l.split_whitespace();
        let (sum, file) = (w.next()?, w.next()?);
        (file.trim_start_matches('*') == name && sum.len() == 64).then(|| sum.to_ascii_lowercase())
    })
}

/// Sunline's own folder for the translation: `<Sunline>\arabic`.
pub fn folder() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default().join("arabic")
}

/// The version whose installer does the work: the one in the game when it is a newer one than ours (it alone
/// knows how to take itself out), else ours.
fn version_for(installed: Option<&str>) -> String {
    match installed {
        Some(v) if newer(v, VERSION) => v.to_owned(),
        _ => VERSION.to_owned(),
    }
}

/// Whether the translation in the game is one that does not work through Sunline (1.1.0 and later).
pub fn for_other_launchers(installed: &str) -> bool {
    newer(installed, "1.0.99")
}

/// That version's installer in [`folder`], when it is there.
fn local_installer(version: &str) -> Option<PathBuf> {
    Some(folder().join(format!("GTA6-Arabic-v{version}.exe"))).filter(|p| p.is_file())
}

/// Windows' own curl; plain curl elsewhere (the Linux test run).
const CURL: &str = if cfg!(windows) { "curl.exe" } else { "curl" };

pub(crate) fn hidden(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.stdin(Stdio::null())
}

/// Windows' own curl (Windows 10 1803 and later): text, or a file resumed where it stopped.
pub(crate) fn curl_text(url: &str) -> Result<String, String> {
    let out = hidden(&mut Command::new(CURL)).args(["-sSfL", "--retry", "3", "--max-time", "60", url]).output().map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("{url}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Downloads `url` to `to`, resumed where it stopped; `tick` gets the file's size as it grows.
pub(crate) fn curl_file(url: &str, to: &Path, tick: &dyn Fn(u64)) -> Result<(), String> {
    let mut child = hidden(&mut Command::new(CURL))
        .args(["-sSfL", "--retry", "5", "-C", "-", "-o"])
        .arg(to)
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl: {e}"))?;
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        tick(to.metadata().map_or(0, |m| m.len()));
        std::thread::sleep(std::time::Duration::from_millis(400));
    };
    tick(to.metadata().map_or(0, |m| m.len()));
    // 33: the server cannot resume, the file is whole already.
    if status.success() || status.code() == Some(33) {
        Ok(())
    } else {
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() {
            use std::io::Read;
            let _ = e.read_to_string(&mut err);
        }
        Err(format!("{url}: {}", err.trim()))
    }
}

/// The installer with its console in UTF-8: in Windows' own code page its Arabic lines, the reason of a failure
/// among them, came out as '?'.
#[cfg(windows)]
fn utf8(installer: &Path, args: &[String]) -> Command {
    use std::os::windows::process::CommandExt;
    let mut c = Command::new("cmd.exe");
    c.raw_arg(cmd_line(installer, args));
    hidden(&mut c);
    c
}

#[cfg(not(windows))]
fn utf8(installer: &Path, args: &[String]) -> Command {
    let mut c = Command::new(installer);
    hidden(c.args(args));
    c
}

/// What cmd.exe is given: each word in quotes (a folder's last `\\` would take its closing quote with it).
#[cfg_attr(not(windows), allow(dead_code))]
fn cmd_line(installer: &Path, args: &[String]) -> String {
    let words: Vec<String> = std::iter::once(installer.to_string_lossy().into_owned()).chain(args.iter().cloned()).map(|w| format!("\"{}\"", w.trim_end_matches('\\'))).collect();
    format!("/d /s /c \"chcp 65001>nul & {}\"", words.join(" "))
}

pub(crate) fn sha256(path: &Path) -> Result<String, String> {
    // certutil prints a line naming the file, the hash, and a line that it is done.
    let out = if cfg!(windows) {
        hidden(&mut Command::new("certutil")).arg("-hashfile").arg(path).arg("SHA256").output()
    } else {
        hidden(&mut Command::new("sha256sum")).arg(path).output()
    }
    .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout);
    // sha256sum: the hash, then the file's name on the same line.
    let text = if cfg!(windows) { text.into_owned() } else { text.split_whitespace().next().unwrap_or_default().to_owned() };
    hash_in(&text).ok_or_else(|| format!("certutil: {}", text.trim()))
}

/// The 64-digit hex line of certutil's answer (older Windows put spaces between the bytes).
fn hash_in(text: &str) -> Option<String> {
    text.lines().map(|l| l.replace(' ', "")).find(|l| l.len() == 64 && l.bytes().all(|b| b.is_ascii_hexdigit())).map(|l| l.to_ascii_lowercase())
}

/// A release's assets: (name, size, link).
/// A release file's address. On the translation's forge (Forgejo: its files have a `uuid`) the
/// file itself, `<host>/attachments/<uuid>`: its download address now sends to another host
/// (lucia.best) that does not exist, so every download failed with "Could not resolve host".
/// Elsewhere (GitHub) the download address as given.
fn download_url(x: &serde_json::Value) -> Option<String> {
    let given = x["browser_download_url"].as_str()?;
    if let Some(uuid) = x["uuid"].as_str().filter(|u| !u.is_empty()) {
        let host: Vec<&str> = given.splitn(4, '/').take(3).collect();
        if host.len() == 3 && host[0].starts_with("http") {
            return Some(format!("{}//{}/attachments/{uuid}", host[0], host[2]));
        }
    }
    Some(given.to_owned())
}

pub(crate) fn assets(json: &str) -> Vec<(String, u64, String)> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    v["assets"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| Some((x["name"].as_str()?.to_owned(), x["size"].as_u64()?, download_url(x)?)))
                .collect()
        })
        .unwrap_or_default()
}

/// A version's installer, taken from its release when it is not here yet, and checked.
fn ensure_installer(version: &str, bar: &dyn Fn(Phase, u64, u64)) -> Result<PathBuf, String> {
    let dir = folder();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let latest = match curl_text(&format!("{API}/tags/v{version}")) {
        Ok(j) => assets(&j),
        // Offline: the one here, if any.
        Err(e) => return local_installer(version).ok_or(e),
    };
    let (name, size, url) = latest
        .iter()
        .find(|(n, _, _)| n.starts_with("GTA6-Arabic-") && n.ends_with(".exe"))
        .cloned()
        .ok_or("no installer in the release")?;
    let sums = latest.iter().find(|(n, _, _)| n == "CHECKSUMS.txt").map(|(_, _, u)| curl_text(u)).transpose()?;
    let want = sums.as_deref().and_then(|t| checksum_for(t, &name)).ok_or("no checksum for the installer")?;
    let path = dir.join(&name);
    if path.is_file() && sha256(&path)? == want {
        return Ok(path);
    }
    let part = dir.join(format!("{name}.part"));
    curl_file(&url, &part, &|got| bar(Phase::Installer, got, size))?;
    let got = sha256(&part)?;
    if got != want {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{name}: SHA-256 {got}, expected {want}"));
    }
    std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

/// The videos zip, made from its parts (the installer checks its hash).
fn ensure_videos(bar: &dyn Fn(Phase, u64, u64)) -> Result<PathBuf, String> {
    let dir = folder();
    let zip = dir.join(VIDEOS_ZIP);
    let parts = assets(&curl_text(&format!("{API}/tags/{VIDEOS_TAG}"))?);
    let mut parts: Vec<_> = parts.into_iter().filter(|(n, _, _)| n.starts_with(VIDEOS_ZIP)).collect();
    parts.sort();
    let total: u64 = parts.iter().map(|(_, s, _)| s).sum();
    if parts.is_empty() {
        return Err("no video parts in the release".into());
    }
    if zip.metadata().is_ok_and(|m| m.len() == total) {
        return Ok(zip);
    }
    let pieces = dir.join("videos");
    std::fs::create_dir_all(&pieces).map_err(|e| e.to_string())?;
    let mut before = 0u64;
    for (name, size, url) in &parts {
        let to = pieces.join(name);
        if to.metadata().is_ok_and(|m| m.len() == *size) {
            before += size;
            bar(Phase::Videos, before, total);
            continue;
        }
        curl_file(url, &to, &|got| bar(Phase::Videos, before + got, total))?;
        before += size;
        if !to.metadata().is_ok_and(|m| m.len() == *size) {
            let _ = std::fs::remove_file(&to);
            return Err(format!("{name}: incomplete"));
        }
    }
    let mut out = std::fs::File::create(&zip).map_err(|e| e.to_string())?;
    for (name, _, _) in &parts {
        let mut f = std::fs::File::open(pieces.join(name)).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut out).map_err(|e| e.to_string())?;
    }
    drop(out);
    let _ = std::fs::remove_dir_all(&pieces);
    Ok(zip)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Status,
    Install { english_ui: bool, videos: bool },
    Ui { english_ui: bool },
    AddVideos,
    Uninstall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The installer's download.
    Installer,
    /// The videos' download.
    Videos,
    /// The installer at work: no measure of it, only the time.
    Install,
}

/// The line under the translation: what is being done, how far, since when.
#[derive(Clone, Debug)]
pub struct Bar {
    pub phase: Phase,
    pub done: u64,
    pub total: u64,
    pub since: std::time::Instant,
    /// `done` when this phase began (a resumed download had it already).
    pub from: u64,
}

impl Bar {
    pub fn fraction(&self) -> Option<f32> {
        (self.total > 0).then(|| (self.done as f32 / self.total as f32).min(1.0))
    }

    /// Bytes a second, and the seconds left at that speed.
    pub fn rate_and_left(&self) -> Option<(f64, u64)> {
        let secs = self.since.elapsed().as_secs_f64();
        let got = self.done.saturating_sub(self.from) as f64;
        if self.total == 0 || secs < 2.0 || got <= 0.0 {
            return None;
        }
        let rate = got / secs;
        Some((rate, (self.total.saturating_sub(self.done) as f64 / rate) as u64))
    }
}

/// `m:ss`, or `h:mm:ss` from an hour.
pub fn clock(secs: u64) -> String {
    if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) } else { format!("{}:{:02}", secs / 60, secs % 60) }
}

#[derive(Default)]
pub struct Job {
    pub running: bool,
    pub bar: Option<Bar>,
    pub status: Status,
    /// What is being done, the installer's last line, or its error.
    pub note: String,
    pub failed: bool,
    /// The last action that ended, for Sunline's own words about it.
    pub done: Option<Action>,
    /// The version in the game (its `arabic-mod-backup\state.json`) and the latest release's,
    /// asked with the status.
    pub installed_version: Option<String>,
    pub latest_version: Option<String>,
}

/// The installed translation's version: `"version"` in `arabic-mod-backup\state.json`.
pub fn installed_version(game: &str) -> Option<String> {
    let text = std::fs::read_to_string(Path::new(game).join("arabic-mod-backup").join("state.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    v.get("version")?.as_str().map(str::to_owned)
}

/// Whether `latest` is a newer translation than `installed`: by their numbers (1.0.8 > 1.0.3).
/// A release of the installer alone (`1.0.8-beta-2`) keeps the translation's number, and the
/// game says `1.0.8-beta` for it: no update.
pub fn newer(latest: &str, installed: &str) -> bool {
    let nums = |v: &str| -> Vec<u32> { v.split(|c: char| c == '-').next().unwrap_or("").split('.').map(|n| n.parse().unwrap_or(0)).collect() };
    nums(latest) > nums(installed)
}

/// Does `action` on a thread, then asks the status again.
pub fn run(game: String, action: Action, job: Arc<Mutex<Job>>, ctx: eframe::egui::Context) {
    {
        let mut j = job.lock().unwrap();
        if j.running {
            return;
        }
        *j = Job { running: true, status: j.status.clone(), ..Job::default() };
    }
    std::thread::spawn(move || {
        let bar = |phase: Phase, done: u64, total: u64| {
            let mut j = job.lock().unwrap();
            match &mut j.bar {
                Some(b) if b.phase == phase => {
                    b.done = done;
                    b.total = total;
                }
                _ => j.bar = Some(Bar { phase, done, total, since: std::time::Instant::now(), from: done }),
            }
            drop(j);
            ctx.request_repaint();
        };
        let call = |installer: &Path, args: &[String]| -> Result<String, String> {
            let out = utf8(installer, args).output().map_err(|e| e.to_string())?;
            let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            match text.lines().find_map(|l| l.trim().trim_start_matches('\u{feff}').strip_prefix("error:")) {
                Some(e) => Err(e.trim().to_owned()),
                None => Ok(text),
            }
        };
        let ui = |en: bool| if en { "en" } else { "ar" }.to_owned();
        let version = version_for(installed_version(&game).as_deref());
        let result = (|| -> Result<(PathBuf, String), String> {
            // The status needs the installer; with none here yet, nothing is installed by it
            // unless its backup folder says so.
            let backed_up = Path::new(&game).join("arabic-mod-backup").is_dir();
            if action == Action::Status && local_installer(&version).is_none() && !backed_up {
                return Err(String::new());
            }
            let installer = match local_installer(&version) {
                Some(here) if action == Action::Status => here,
                _ => ensure_installer(&version, &bar)?,
            };
            let args: Vec<String> = match &action {
                Action::Status => return Ok((installer, String::new())),
                Action::Install { english_ui, videos } => {
                    let mut a = vec!["--install".into(), game.clone(), "--ui".into(), ui(*english_ui)];
                    if *videos {
                        a.extend(["--videos".into(), ensure_videos(&bar)?.to_string_lossy().into_owned()]);
                    }
                    a
                }
                Action::Ui { english_ui } => vec!["--ui".into(), game.clone(), ui(*english_ui)],
                Action::AddVideos => vec!["--add-videos".into(), game.clone(), ensure_videos(&bar)?.to_string_lossy().into_owned()],
                Action::Uninstall => vec!["--uninstall".into(), game.clone()],
            };
            bar(Phase::Install, 0, 0);
            let text = call(&installer, &args)?;
            // The videos are in the game now (their originals backed up): the zip is not needed.
            if args.iter().any(|a| a == "--videos" || a == "--add-videos") {
                let _ = std::fs::remove_file(folder().join(VIDEOS_ZIP));
            }
            Ok((installer, text))
        })();
        let (installed_version, latest_version) = (installed_version(&game), Some(VERSION.to_owned()));
        let status = match &result {
            Ok((installer, _)) => call(installer, &["--status".into(), game.clone()]).map(|t| parse_status(&t)),
            Err(_) => Ok(Status {
                state: if Path::new(&game).join("arabic-mod-backup").is_dir() { State::Unknown } else { State::NotInstalled },
                ..Status::default()
            }),
        };
        let mut j = job.lock().unwrap();
        j.note.clear();
        match &result {
            Ok(_) => {}
            Err(e) if !e.is_empty() => {
                j.note = if readable(e) { e.clone() } else { String::new() };
                j.failed = true;
            }
            Err(_) => {}
        }
        match status {
            Ok(s) => j.status = s,
            Err(e) => {
                j.note = e;
                j.failed = true;
            }
        }
        j.installed_version = installed_version;
        if latest_version.is_some() {
            j.latest_version = latest_version;
        }
        j.running = false;
        j.bar = None;
        j.done = Some(action);
        ctx.request_repaint();
    });
}

/// Whether text is more than the '?' a lost code page leaves.
fn readable(text: &str) -> bool {
    text.chars().filter(|c| c.is_alphanumeric()).count() * 2 > text.chars().filter(|c| !c.is_whitespace()).count()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_installer_is_ours_or_the_one_in_the_game() {
        use super::{cmd_line, for_other_launchers, version_for, VERSION};
        assert_eq!(version_for(None), VERSION);
        assert_eq!(version_for(Some("1.0.3-beta")), VERSION);
        assert_eq!(version_for(Some("1.0.9-beta")), "1.0.9-beta");
        assert_eq!(version_for(Some("1.1.0-beta")), "1.1.0-beta");
        assert!(for_other_launchers("1.1.0-beta") && !for_other_launchers("1.0.9-beta"));
        assert_eq!(
            cmd_line(std::path::Path::new(r"O:\GTA VI\a.exe"), &["--uninstall".into(), r"O:\GTA VI\game\".into()]),
            r#"/d /s /c "chcp 65001>nul & "O:\GTA VI\a.exe" "--uninstall" "O:\GTA VI\game"""#
        );
    }

    #[test]
    fn a_newer_translation_is_by_its_numbers() {
        assert!(super::newer("1.0.8-beta-2", "1.0.3-beta"));
        assert!(super::newer("1.0.10-beta", "1.0.9-beta"));
        assert!(!super::newer("1.0.8-beta-2", "1.0.8-beta"));
        assert!(!super::newer("1.0.3-beta", "1.0.3-beta"));
        assert!(!super::newer("1.0.7-beta", "1.0.8-beta"));
    }

    use super::*;

    #[test]
    fn the_status_line_is_read() {
        assert_eq!(parse_status("state: NotInstalled (no videos)\n").state, State::NotInstalled);
        let s = parse_status("state: Installed (with videos) (English interface)");
        assert_eq!(s, Status { state: State::Installed, videos: true, english_ui: true });
        let s = parse_status("x\nstate: Installed (no videos)");
        assert_eq!(s, Status { state: State::Installed, videos: false, english_ui: false });
        assert_eq!(parse_status("nothing").state, State::Unknown);
    }

    #[test]
    fn the_checksum_is_found_by_name() {
        let t = "32DBA1D16E2D6F63D3C9E9C6E2318AD60872FA5141DB251C644FA035D911F324  GTA6-Arabic-v1.0.3-beta.exe\n";
        assert_eq!(
            checksum_for(t, "GTA6-Arabic-v1.0.3-beta.exe").as_deref(),
            Some("32dba1d16e2d6f63d3c9e9c6e2318ad60872fa5141db251c644fa035d911f324")
        );
        assert_eq!(checksum_for(t, "other.exe"), None);
    }

    #[test]
    fn certutil_hash_is_read() {
        let t = "SHA256 hash of C:\\x.exe:\r\n32dba1d16e2d6f63d3c9e9c6e2318ad60872fa5141db251c644fa035d911f324\r\nCertUtil: -hashfile command completed successfully.\r\n";
        assert_eq!(hash_in(t).as_deref(), Some("32dba1d16e2d6f63d3c9e9c6e2318ad60872fa5141db251c644fa035d911f324"));
        assert_eq!(hash_in("32 db a1 d1 6e 2d 6f 63 d3 c9 e9 c6 e2 31 8a d6 08 72 fa 51 41 db 25 1c 64 4f a0 35 d9 11 f3 24").as_deref().map(|h| &h[..4]), Some("32db"));
        assert_eq!(hash_in("error"), None);
    }

    #[test]
    fn question_marks_are_not_readable() {
        assert!(!readable("?? ??????? ????? ?"));
        assert!(readable("GTA6-Arabic-v1.0.3-beta.exe: SHA-256 abc"));
    }

    #[test]
    fn time_is_shown_as_a_clock() {
        assert_eq!(clock(5), "0:05");
        assert_eq!(clock(200), "3:20");
        assert_eq!(clock(3725), "1:02:05");
    }

    #[test]
    fn assets_are_read() {
        let j = r#"{"assets":[{"name":"a.exe","size":5,"browser_download_url":"https://x/a.exe"}]}"#;
        assert_eq!(assets(j), vec![("a.exe".to_owned(), 5, "https://x/a.exe".to_owned())]);
        let j = r#"{"assets":[{"name":"b.exe","size":7,"uuid":"0f71","browser_download_url":"https://git.gtahub.st/enma/gta6-arabic/releases/download/v1/b.exe"}]}"#;
        assert_eq!(assets(j), vec![("b.exe".to_owned(), 7, "https://git.gtahub.st/attachments/0f71".to_owned())]);
    }
}
