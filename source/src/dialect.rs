//! The game in an Arabic dialect: a translation that goes in as a mod, in place of the one in Modern
//! Standard Arabic (arabic.rs). It changes nothing in the game folder, and works on the game's own
//! English texts: never beside the other one.
//!
//! - Saudi: DVR Launcher's (godfathermurphy/DVR-Launcher), release `arabic-2`.
//! - Egyptian: ERROR404's (ERROR404-OG/GTA6-Egyptian-Arabic), release `v2.3.0`.
//!
//! Each is taken from its author's own release when the player asks, one version only, checked against
//! the SHA-256 here; it is kept in `<Sunline>\\arabic\\<id>` and put into the engine's mods folder at Play.

use crate::arabic::{curl_file, folder, hidden, sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// A file of a release: its address, size and SHA-256.
type Get = (&'static str, u64, &'static str);

pub struct Dialect {
    /// Its name in Sunline's settings, and its folder.
    pub id: &'static str,
    pub by: &'static str,
    get: &'static [Get],
    /// What goes into the mods folder with its SHA-256, the DLL first (its settings file is written by [`place`]).
    files: &'static [(&'static str, &'static str)],
    ini: &'static str,
}

pub const ALL: [Dialect; 2] = [
    Dialect {
        id: "saudi",
        by: "DVR Launcher",
        get: &[
            ("https://github.com/godfathermurphy/DVR-Launcher/releases/download/arabic-2/dvr_arabic.dll", 861_696, "fc31fa8da2a1dae355df2ef33882d4b88c530b146388d58b9b93b73802d61e77"),
            ("https://github.com/godfathermurphy/DVR-Launcher/releases/download/arabic-2/dvr_arabic.pack", 44_942_178, "dc8d771053a05b52f8de3a70db01decfd2966826538b0d27dc6a238f14fd8dad"),
        ],
        files: &[
            ("dvr_arabic.dll", "fc31fa8da2a1dae355df2ef33882d4b88c530b146388d58b9b93b73802d61e77"),
            ("dvr_arabic.pack", "dc8d771053a05b52f8de3a70db01decfd2966826538b0d27dc6a238f14fd8dad"),
        ],
        ini: "dvr_arabic.ini",
    },
    Dialect {
        id: "egyptian",
        by: "ERROR404",
        get: &[("https://github.com/ERROR404-OG/GTA6-Egyptian-Arabic/releases/download/v2.3.0/GTA6-Egyptian-Arabic-v2.3.0-Golden.zip", 27_578_425, "cb78f3fcccaf0c94c14b2ff918871432dcfeeba5f1ca39bc9a8fa04e315bf943")],
        files: &[
            ("gta6_arabic_fr.dll", "02a121de887d09a163ddc74dd83f6e173425e85119fb23c2980668729180e130"),
            ("arabic_data/ar_strings_packed.bin", "44fd6616538e4063cc4d8597dbc480ec7ac815e8636810a17d326e6f98aae1fa"),
            ("arabic_data/ar_subtitles_only.bin", "3da0e186330bde1c5fc89f6f2114356173ed9562646b430a5f85529314b51d5c"),
            ("arabic_data/fonts/ar_font_cairo_comfort.bin", "ba8e387b243e0df93d4405d802c884eed939a2062be2bb1b401f878566c8a77e"),
            ("arabic_data/fonts/ar_font_tajawal_comfort.bin", "555c0c00ebc66ff47fe57c2b4ef7d5fbfe3d554ada2c1152af7034e5841095c3"),
        ],
        ini: "gta6_arabic_fr.ini",
    },
];

pub fn find(id: &str) -> Option<&'static Dialect> {
    ALL.iter().find(|d| d.id == id)
}

impl Dialect {
    /// What is downloaded, in bytes.
    pub fn size(&self) -> u64 {
        self.get.iter().map(|g| g.1).sum()
    }

    /// Downloaded and whole.
    pub fn ready(&self) -> bool {
        self.ready_in(&folder().join(self.id))
    }

    fn ready_in(&self, dir: &Path) -> bool {
        self.files.iter().all(|(f, _)| dir.join(f).metadata().is_ok_and(|m| m.len() > 0))
    }

    /// What is in its folder now: every file of the release, as its author made it, or not.
    fn look(&self, dir: &Path) -> Said {
        if !dir.exists() {
            Said::NotHere
        } else if self.files.iter().all(|(f, want)| dir.join(f).is_file() && sha256(&dir.join(f)).is_ok_and(|sum| sum == *want)) {
            Said::Whole
        } else {
            Said::Damaged
        }
    }

    /// Its settings file: the whole game in Arabic, or (Egyptian only) the dialogue alone.
    fn settings(&self, english_ui: bool) -> String {
        if self.id == "saudi" {
            "enabled=1\r\nlevel=18plus\r\nsubtitles=1\r\nalign=0\r\nlabels=1\r\nfont=1\r\nfont_probe=1\r\nsubtitle_line_em=25\r\nlog_movies=0\r\n".into()
        } else {
            format!("[arabic]\r\nenabled = true\r\ntarget_language = all\r\nsubtitles_only = {english_ui}\r\nfont = cairo_comfort\r\ngender_engine = auto\r\n")
        }
    }
}

/// What the last press found or did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said {
    Whole,
    Damaged,
    NotHere,
    Removed,
}

#[derive(Default)]
pub struct Job {
    /// Downloading, or (with nothing to get) checking.
    pub running: bool,
    pub said: Option<Said>,
    pub got: u64,
    pub of: u64,
    pub error: String,
}

pub fn start(d: &'static Dialect, job: &Arc<Mutex<Job>>, ctx: eframe::egui::Context) {
    {
        let mut j = job.lock().unwrap();
        if j.running {
            return;
        }
        *j = Job { running: true, of: d.size(), ..Job::default() };
    }
    let job = job.clone();
    std::thread::spawn(move || {
        let result = fetch(d, &folder().join(d.id), &|got| {
            job.lock().unwrap().got = got;
            ctx.request_repaint();
        });
        let mut j = job.lock().unwrap();
        j.running = false;
        j.error = result.err().unwrap_or_default();
        ctx.request_repaint();
    });
}

/// Reads the downloaded files again and says whether they are whole.
pub fn check(d: &'static Dialect, job: &Arc<Mutex<Job>>, ctx: eframe::egui::Context) {
    *job.lock().unwrap() = Job { running: true, ..Job::default() };
    let job = job.clone();
    std::thread::spawn(move || {
        let said = d.look(&folder().join(d.id));
        *job.lock().unwrap() = Job { said: Some(said), ..Job::default() };
        ctx.request_repaint();
    });
}

/// Takes a dialect out: its folder goes into Sunline's "old files", and the copy at the engine (`target`) goes with it.
pub fn remove(d: &Dialect, target: &Path) -> std::io::Result<()> {
    remove_from(&folder().join(d.id), target, d)
}

fn remove_from(dir: &Path, target: &Path, d: &Dialect) -> std::io::Result<()> {
    if dir.exists() {
        crate::mods::to_old_files(dir, "arabic")?;
    }
    for f in d.files.iter().map(|(f, _)| *f).chain([d.ini]) {
        let _ = std::fs::remove_file(target.join(f));
    }
    for empty in ["arabic_data/fonts", "arabic_data"] {
        let _ = std::fs::remove_dir(target.join(empty));
    }
    Ok(())
}

/// Downloads beside, checks, and only then puts the files in `dir`.
fn fetch(d: &Dialect, dir: &Path, tick: &dyn Fn(u64)) -> Result<(), String> {
    let part = dir.join("part");
    std::fs::create_dir_all(&part).map_err(|e| e.to_string())?;
    let mut before = 0;
    for (url, size, want) in d.get {
        let name = url.rsplit('/').next().unwrap_or_default();
        let to = part.join(name);
        curl_file(url, &to, &|got| tick(before + got))?;
        if sha256(&to)? != *want {
            let _ = std::fs::remove_file(&to);
            return Err(format!("{name}: the download is not the expected file; try again"));
        }
        before += size;
    }
    let mut from = part.clone();
    if let Some(zip) = d.get.iter().filter_map(|g| g.0.rsplit('/').next()).find(|n| n.ends_with(".zip")) {
        // Names relative to the folder: Windows' tar cannot open a path with Arabic letters in it.
        let out = hidden(&mut Command::new("tar")).args(["-xf", zip]).current_dir(&part).output().map_err(|e| format!("tar: {e}"))?;
        if !out.status.success() {
            return Err(format!("tar: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        from = part.join("mods");
    }
    if !d.ready_in(&from) {
        return Err("files are missing in the download".into());
    }
    for (f, _) in d.files {
        let to = dir.join(f);
        std::fs::create_dir_all(to.parent().unwrap_or(dir)).map_err(|e| e.to_string())?;
        std::fs::rename(from.join(f), &to).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_dir_all(&part);
    Ok(())
}

/// Before Play, after `mods::place` (which took the last one's DLL out): the dialect into the engine's
/// mods folder. Its big files stay there, and are copied again only when they differ.
pub fn place(target: &Path, d: &Dialect, english_ui: bool) -> bool {
    place_from(&folder().join(d.id), target, d, english_ui).is_ok()
}

fn place_from(dir: &Path, target: &Path, d: &Dialect, english_ui: bool) -> std::io::Result<()> {
    if !d.ready_in(dir) {
        return Err(std::io::Error::other("not downloaded"));
    }
    let size = |p: &Path| p.metadata().map(|m| m.len()).ok();
    for (f, _) in d.files.iter().rev() {
        let (from, to): (PathBuf, PathBuf) = (dir.join(f), target.join(f));
        std::fs::create_dir_all(to.parent().unwrap_or(target))?;
        if f.ends_with(".dll") || size(&from) != size(&to) {
            std::fs::copy(&from, &to)?;
        }
    }
    std::fs::write(target.join(d.ini), d.settings(english_ui))?;
    // mods::place takes these two out before the next game.
    let list = target.join("sunline-mods.txt");
    let before = std::fs::read_to_string(&list).unwrap_or_default();
    std::fs::write(&list, before.lines().chain([d.files[0].0, d.ini]).collect::<Vec<_>>().join("\r\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialect_goes_in_whole_and_its_dll_comes_out() {
        let root = std::env::temp_dir().join(format!("sunline-dialect-{}", std::process::id()));
        let (dir, target) = (root.join("a"), root.join("mods"));
        for d in &ALL {
            assert!(place_from(&dir, &target, d, false).is_err());
            for (f, _) in d.files {
                std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
                std::fs::write(dir.join(f), f).unwrap();
            }
            place_from(&dir, &target, d, true).unwrap();
            assert!(d.files.iter().all(|(f, _)| target.join(f).is_file()));
        }
        assert!(std::fs::read_to_string(target.join("gta6_arabic_fr.ini")).unwrap().contains("subtitles_only = true"));
        // The next Play without a dialect: neither DLL is left to load.
        crate::mods::place(&target, &Default::default(), false);
        assert!(!target.join("dvr_arabic.dll").exists() && !target.join("gta6_arabic_fr.dll").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_dialect_is_checked_and_taken_out_of_both_places() {
        let root = std::env::temp_dir().join(format!("sunline-dialect-out-{}", std::process::id()));
        let target = root.join("mods");
        for d in &ALL {
            let dir = root.join(d.id);
            assert_eq!(d.look(&dir), Said::NotHere);
            for (f, _) in d.files {
                std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
                std::fs::write(dir.join(f), "not the author's").unwrap();
            }
            assert_eq!(d.look(&dir), Said::Damaged);
            place_from(&dir, &target, d, false).unwrap();
            std::fs::write(target.join("another mod.dll"), "stays").unwrap();
            remove_from(&dir, &target, d).unwrap();
            assert!(!dir.exists() && !d.ready_in(&dir));
            let left: Vec<_> = std::fs::read_dir(&target).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n != "sunline-mods.txt").collect();
            assert_eq!(left, ["another mod.dll"]);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The real downloads: `cargo test -- --ignored dialect`.
    #[test]
    #[ignore]
    fn the_real_releases_download_and_check() {
        let root = std::env::temp_dir().join(format!("sunline-dialect-real-{}", std::process::id()));
        for d in &ALL {
            fetch(d, &root.join(d.id), &|_| {}).unwrap();
            assert_eq!(d.look(&root.join(d.id)), Said::Whole);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
