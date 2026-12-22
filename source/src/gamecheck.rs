//! The game's files: whether all of them are in the player's folder, whole, and putting right what
//! can be put right from the player's own copies. Nothing is downloaded: Sunline has no game files.
//!
//! The names and sizes are those of Xbox Series 1.0.2.1. A file is told by its name, its size and
//! its first bytes (an unfinished download is often full-sized and empty); the EXE by its fingerprint.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const EXE: &str = "game_scarlett_master.exe";
const BACKUP: &str = "arabic-mod-backup";

/// Every file the game plays from, and its size (0: any).
const FILES: &[(&str, u64)] = &[
    (EXE, 120181760),
    ("MicrosoftGame.Config", 0),
    ("anim.rpf", 4407626384),
    ("appdata0.rpf", 8880),
    ("audio.rpf", 28543454672),
    ("common.rpf", 6642192),
    ("data.rpf", 481544304),
    ("levels.rpf", 76155065056),
    ("movies.rpf", 0),
    ("navmeshes.rpf", 6707512496),
    ("packs.rpf", 4798213264),
    ("script.rpf", 4358960),
    ("shaders.rpf", 411695600),
    ("textures.rpf", 192585024),
    ("data/ttdb/graphics/ttdb_graphics.ttpf", 34411776),
    ("data/ttdb/interiors/ttdb_interiors_0_3.ttpf", 883202048),
    ("data/ttdb/interiors/ttdb_interiors_1_3.ttpf", 898113536),
    ("data/ttdb/interiors/ttdb_interiors_2_3.ttpf", 881431552),
    ("data/ttdb/interiors/ttdb_interiors_3_3.ttpf", 900875008),
    ("data/ttdb/lighting/lighting.ttpf", 151531776),
    ("data/ttdb/maps/ttdb_maps_0_7.ttpf", 1765679616),
    ("data/ttdb/maps/ttdb_maps_1_7.ttpf", 1746187776),
    ("data/ttdb/maps/ttdb_maps_2_7.ttpf", 1818806528),
    ("data/ttdb/maps/ttdb_maps_3_7.ttpf", 1787349760),
    ("data/ttdb/maps/ttdb_maps_4_7.ttpf", 1791670784),
    ("data/ttdb/maps/ttdb_maps_5_7.ttpf", 1840029440),
    ("data/ttdb/maps/ttdb_maps_6_7.ttpf", 1745923072),
    ("data/ttdb/maps/ttdb_maps_7_7.ttpf", 1755748608),
    ("data/ttdb/peds/decorations_0_3.ttpf", 494316032),
    ("data/ttdb/peds/decorations_1_3.ttpf", 510001152),
    ("data/ttdb/peds/decorations_2_3.ttpf", 491507456),
    ("data/ttdb/peds/decorations_3_3.ttpf", 497391360),
    ("data/ttdb/peds/peds_loose.ttpf", 135676160),
    ("data/ttdb/peds/ttdb_peds_0_3.ttpf", 953116416),
    ("data/ttdb/peds/ttdb_peds_1_3.ttpf", 965556736),
    ("data/ttdb/peds/ttdb_peds_2_3.ttpf", 937699072),
    ("data/ttdb/peds/ttdb_peds_3_3.ttpf", 957291520),
    ("data/ttdb/props/octa_imposters.ttpf", 983620352),
    ("data/ttdb/props/ttdb_props_0_3.ttpf", 1304458240),
    ("data/ttdb/props/ttdb_props_1_3.ttpf", 1256908800),
    ("data/ttdb/props/ttdb_props_2_3.ttpf", 1239990784),
    ("data/ttdb/props/ttdb_props_3_3.ttpf", 1328911616),
    ("data/ttdb/terrain/ttdb_terrain_0_7.ttpf", 2775084288),
    ("data/ttdb/terrain/ttdb_terrain_1_7.ttpf", 2739444480),
    ("data/ttdb/terrain/ttdb_terrain_2_7.ttpf", 2780145920),
    ("data/ttdb/terrain/ttdb_terrain_3_7.ttpf", 2718679808),
    ("data/ttdb/terrain/ttdb_terrain_4_7.ttpf", 2741339648),
    ("data/ttdb/terrain/ttdb_terrain_5_7.ttpf", 2674379008),
    ("data/ttdb/terrain/ttdb_terrain_6_7.ttpf", 2688808960),
    ("data/ttdb/terrain/ttdb_terrain_7_7.ttpf", 2828296704),
    ("data/ttdb/terrain/ttdb_terrain_image_based_0_1.ttpf", 1946070528),
    ("data/ttdb/terrain/ttdb_terrain_image_based_1_1.ttpf", 1890978048),
    ("data/ttdb/ui/platform.ttpf", 222976),
    ("data/ttdb/ui/ttdb_ui.ttpf", 845115648),
    ("data/ttdb/vehicles/ttdb_vehicles.ttpf", 195418624),
    ("data/ttdb/vehicles/ttdb_vehicles_loose_0_1.ttpf", 838474496),
    ("data/ttdb/vehicles/ttdb_vehicles_loose_1_1.ttpf", 890206208),
    ("data/ttdb/vfx/ttdb_vfx.ttpf", 238897664),
    ("data/ttdb/weapons/ttdb_weapons.ttpf", 1421518080),
    ("data/ttdb/weapons/weapon_liveries.ttpf", 739758848),
    ("pack/core_bvh4/core_bvh4.rpf", 8297921520),
    ("pack/core_licenses/core_licenses_data.rpf", 13536),
    ("pack/core_restofworld/core_restofworld.rpf", 1295760752),
    ("pack/core_restofworld/data/ttdb/textures_loose.ttpf", 21081856),
    ("pack/core_restofworld/data/ttdb/peds/ttdb_peds.ttpf", 24529408),
    ("pack/core_restofworld/data/ttdb/props/ttdb_props.ttpf", 35286784),
    ("pack/core_restofworld/data/ttdb/ui/ttdb_ui.ttpf", 4729600),
    ("pack/core_restofworld/data/ttdb/vfx/ttdb_vfx.ttpf", 3129600),
    ("pack/core_restofworld001/core_restofworld001.rpf", 791984),
    ("pack/core_restofworld001/data/ttdb/ui/ttdb_ui.ttpf", 38656),
    ("pack/shared_minigame000/shared_minigame000.rpf", 810581008),
    ("pack/shared_minigame000/data/ttdb/maps/ttdb_maps.ttpf", 193522176),
    ("pack/shared_minigame000/data/ttdb/terrain/ttdb_terrain_image_based.ttpf", 1427712),
    ("pack/shared_minigame000_bvh4/shared_minigame000_bvh4.rpf", 61987040),
    ("pack/story000/story000.rpf", 20022508672),
    ("pack/story000/story000_script.rpf", 78023728),
    ("pack/story000/data/ttdb/maps/ttdb_maps.ttpf", 697378560),
    ("pack/story000/data/ttdb/terrain/ttdb_terrain_image_based.ttpf", 222333440),
    ("pack/story000/data/ttdb/vfx/ttdb_vfx.ttpf", 3357184),
    ("pack/story000_bvh4/story000_bvh4.rpf", 5632),
    ("pack/story000_restofworld/story000_restofworld.rpf", 198354992),
];

/// What the Arabic translation writes into: with it installed their size is its own, and only it
/// can put them right (its installer keeps the originals).
const TRANSLATED: [&str; 6] = [EXE, "data.rpf", "textures.rpf", "movies.rpf", "pack/shared_minigame000/shared_minigame000.rpf", "pack/story000/story000.rpf"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fault {
    Missing,
    /// Smaller than it is, or empty inside: a copy or download that did not finish.
    Unfinished,
    /// Not the original: a mod, a patch, another version.
    Changed,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Bad {
    pub file: &'static str,
    pub fault: Fault,
    /// One of the translation's files, with the translation installed.
    pub translation: bool,
}

/// How many files the check goes through.
pub fn count() -> usize {
    FILES.len()
}

fn starts_right(path: &Path) -> bool {
    let want: &[u8] = match path.extension().and_then(|e| e.to_str()) {
        Some("rpf") => b"9FPR",
        Some("ttpf") => b"RDS5",
        Some("exe") => b"MZ",
        _ => return true,
    };
    let mut head = vec![0; want.len()];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head)).is_ok() && head == want
}

fn fault(path: &Path, size: u64, translated: bool) -> Option<Fault> {
    let Ok(there) = std::fs::metadata(path) else { return Some(Fault::Missing) };
    if !there.is_file() {
        return Some(Fault::Missing);
    }
    if there.len() < size || there.len() == 0 || !starts_right(path) {
        return Some(Fault::Unfinished);
    }
    (size != 0 && there.len() != size && !translated).then_some(Fault::Changed)
}

/// The files that are not as they should be. `arabic`: the Arabic translation is installed.
/// `exe_fine`: the EXE is one the engine takes (its fingerprint, read by the caller).
pub fn check(dir: &Path, arabic: bool, exe_fine: bool) -> Vec<Bad> {
    FILES
        .iter()
        .filter_map(|(file, size)| {
            let translation = arabic && TRANSLATED.contains(file);
            // The EXE is told by its fingerprint, which also knows the translation's own.
            let own_size = translation || (*file == EXE && exe_fine);
            let mut fault = fault(&dir.join(file), if own_size && *file == EXE { 0 } else { *size }, own_size);
            if *file == EXE && fault.is_none() && !exe_fine {
                fault = Some(Fault::Changed);
            }
            fault.map(|fault| Bad { file, fault, translation })
        })
        .collect()
}

/// The game's folder at or under the chosen one (two levels): a player often picks the folder above.
pub fn find(dir: &Path) -> Option<PathBuf> {
    fn under(dir: &Path, deep: u8) -> Option<PathBuf> {
        if dir.join(EXE).is_file() || (dir.join("levels.rpf").is_file() && dir.join("common.rpf").is_file()) {
            return Some(dir.to_owned());
        }
        if deep == 0 {
            return None;
        }
        std::fs::read_dir(dir).ok()?.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).find_map(|e| under(&e.path(), deep - 1))
    }
    under(dir, 2)
}

/// Where a whole copy of `bad` is: the other folder the player showed, or the originals the
/// translation left behind when it is no longer installed.
fn source(bad: &Bad, dir: &Path, other: Option<&Path>, exe_is_original: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    if bad.translation {
        return None;
    }
    let size = FILES.iter().find(|(f, _)| *f == bad.file)?.1;
    [other.map(|o| o.join(bad.file)), Some(dir.join(BACKUP).join(bad.file))]
        .into_iter()
        .flatten()
        .filter(|from| *from != dir.join(bad.file))
        .find(|from| fault(from, size, false).is_none() && (bad.file != EXE || exe_is_original(from)))
}

#[derive(Default)]
pub struct Job {
    pub running: bool,
    /// The file being copied, and the bytes copied of all to copy.
    pub file: String,
    pub done: u64,
    pub total: u64,
    /// The last check's answer; `None` before the first.
    pub bad: Option<Vec<Bad>>,
    /// How many files the last repair put right.
    pub repaired: usize,
    pub error: Option<Trouble>,
    pub stop: Arc<AtomicBool>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Trouble {
    /// The other folder has no whole copy of any file that is wrong here.
    NothingThere,
    /// Megabytes short on the game's drive.
    NoRoom(u64),
    Copy(String),
}

/// Copies one file beside its place and puts it there only when it is whole: what is in the game's
/// folder stays as it was until then.
fn put(from: &Path, to: &Path, stop: &AtomicBool, tick: &dyn Fn(u64)) -> std::io::Result<bool> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let part = to.with_extension("sunline-part");
    let result = (|| {
        let (mut read, mut write) = (std::fs::File::open(from)?, std::fs::File::create(&part)?);
        let mut buffer = vec![0; 4 << 20];
        loop {
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let n = read.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            write.write_all(&buffer[..n])?;
            tick(n as u64);
        }
        write.sync_all()?;
        if write.metadata()?.len() != std::fs::metadata(from)?.len() {
            return Err(std::io::Error::other("the copy came out shorter"));
        }
        drop(write);
        std::fs::rename(&part, to)?;
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// Checks, and first repairs when asked (`repair`: with the other folder the player showed, if any).
pub fn start(job: &Arc<Mutex<Job>>, dir: String, lang: String, repair: Option<Option<PathBuf>>, ctx: eframe::egui::Context) {
    {
        let mut j = job.lock().unwrap();
        if j.running {
            return;
        }
        *j = Job { running: true, bad: j.bad.take(), ..Job::default() };
    }
    let job = job.clone();
    std::thread::spawn(move || {
        let dir = PathBuf::from(dir.trim());
        let look = || {
            let arabic = crate::run::arabic_installed(&dir.to_string_lossy());
            let exe = dir.join(EXE);
            check(&dir, arabic, exe.is_file() && crate::run::exe_problem(&lang, &exe.to_string_lossy(), &dir.to_string_lossy()).is_none())
        };
        let mut bad = look();
        if let Some(other) = repair {
            let other = other.map(|o| find(&o).unwrap_or(o));
            let original = |p: &Path| crate::run::exe_is_original(&p.to_string_lossy());
            let work: Vec<(PathBuf, PathBuf, u64)> = bad
                .iter()
                .filter_map(|b| source(b, &dir, other.as_deref(), &original).map(|from| (from, b)))
                .map(|(from, b)| {
                    let size = std::fs::metadata(&from).map(|m| m.len()).unwrap_or(0);
                    (from, dir.join(b.file), size)
                })
                .collect();
            let total: u64 = work.iter().map(|w| w.2).sum();
            // The most room needed at once: each copy is whole beside the old file before it takes its place.
            let (mut grown, mut peak) = (0i64, 0i64);
            for (_, to, size) in &work {
                peak = peak.max(grown + *size as i64);
                grown += *size as i64 - std::fs::metadata(to).map(|m| m.len()).unwrap_or(0) as i64;
            }
            let need = peak as u64 + (1 << 30);
            let room = crate::voice::free_bytes(&dir).unwrap_or(u64::MAX);
            let stop = {
                let mut j = job.lock().unwrap();
                j.total = total;
                j.stop.clone()
            };
            let mut error = None;
            if work.is_empty() {
                error = Some(Trouble::NothingThere);
            } else if room < need {
                error = Some(Trouble::NoRoom((need - room) >> 20));
            } else {
                for (from, to, _) in &work {
                    job.lock().unwrap().file = to.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let tick = |n: u64| {
                        job.lock().unwrap().done += n;
                        ctx.request_repaint();
                    };
                    match put(from, to, &stop, &tick) {
                        Ok(true) => job.lock().unwrap().repaired += 1,
                        Ok(false) => break,
                        Err(e) => {
                            error = Some(Trouble::Copy(format!("{}: {e}", to.file_name().unwrap_or_default().to_string_lossy())));
                            break;
                        }
                    }
                }
            }
            job.lock().unwrap().error = error;
            bad = look();
        }
        let mut j = job.lock().unwrap();
        j.running = false;
        j.bad = Some(bad);
        ctx.request_repaint();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sunline-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A file of the right size and first bytes, without its room on the disk.
    fn make(dir: &Path, file: &str, size: u64) {
        let p = dir.join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let mut f = std::fs::File::create(&p).unwrap();
        f.write_all(if file.ends_with(".rpf") { b"9FPR" } else if file.ends_with(".ttpf") { b"RDS5" } else { b"MZ.." }).unwrap();
        f.set_len(size.max(4)).unwrap();
    }

    fn whole(name: &str) -> PathBuf {
        let d = folder(name);
        for (f, size) in FILES {
            make(&d, f, *size);
        }
        d
    }

    #[test]
    fn a_whole_game_passes_and_each_fault_is_told() {
        let d = whole("check");
        assert_eq!(check(&d, false, true), vec![]);
        std::fs::remove_file(d.join("audio.rpf")).unwrap();
        make(&d, "levels.rpf", 1000);
        make(&d, "common.rpf", 6642192 + 16);
        std::fs::write(d.join("script.rpf"), vec![0; 4358960]).unwrap();
        let got: Vec<(&str, Fault)> = check(&d, false, false).iter().map(|b| (b.file, b.fault)).collect();
        assert_eq!(got, vec![(EXE, Fault::Changed), ("audio.rpf", Fault::Missing), ("common.rpf", Fault::Changed), ("levels.rpf", Fault::Unfinished), ("script.rpf", Fault::Unfinished)]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_translation_may_change_its_own_files_only() {
        let d = whole("arabic");
        make(&d, EXE, 123802624);
        make(&d, "data.rpf", 524081264);
        make(&d, "anim.rpf", 5000000000);
        assert_eq!(check(&d, true, true), vec![Bad { file: "anim.rpf", fault: Fault::Changed, translation: false }]);
        std::fs::remove_file(d.join("data.rpf")).unwrap();
        make(&d, "arabic-mod-backup/data.rpf", 481544304);
        let bad = check(&d, true, true).into_iter().find(|b| b.file == "data.rpf").unwrap();
        assert!(bad.translation);
        assert_eq!(source(&bad, &d, None, &|_| true), None, "only the translation puts its files right");
        let bad = Bad { translation: false, ..bad };
        assert!(source(&bad, &d, None, &|_| true).is_some(), "its kept original serves once it is gone");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_repair_takes_only_whole_files_and_leaves_no_part() {
        let (d, other) = (whole("repair"), folder("other"));
        std::fs::remove_file(d.join("script.rpf")).unwrap();
        let bad = check(&d, false, true).remove(0);
        make(&other, "script.rpf", 999);
        assert_eq!(source(&bad, &d, Some(&other), &|_| true), None);
        make(&other, "script.rpf", 4358960);
        let from = source(&bad, &d, Some(&other), &|_| true).unwrap();
        assert!(!put(&from, &d.join("script.rpf"), &AtomicBool::new(true), &|_| ()).unwrap());
        assert_eq!(check(&d, false, true).len(), 1);
        assert!(put(&from, &d.join("script.rpf"), &AtomicBool::new(false), &|_| ()).unwrap());
        assert_eq!(check(&d, false, true), vec![]);
        assert!(!d.join("script.sunline-part").exists());
        for p in [&d, &other] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    #[test]
    fn the_game_is_found_under_the_chosen_folder() {
        let d = folder("find");
        make(&d, "a/GTA6/game_scarlett_master.exe", 4);
        assert_eq!(find(&d), Some(d.join("a").join("GTA6")));
        assert_eq!(find(&d.join("a").join("GTA6")), Some(d.join("a").join("GTA6")));
        assert_eq!(find(&d.join("nothing")), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
