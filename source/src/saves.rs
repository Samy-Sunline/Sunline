//! The Saves page's work: which saves the game plays. Sunline has its own, and it can play on with the ones of Vodka
//! or Tequila: its copy of them is brought up to date before the game and given back after it, so the player goes on
//! in either program. Sunline always has the whole of them, also when the other program is removed.
//!
//! The ones played are in the engine's `data`; the others wait in `%LOCALAPPDATA%\vodka\backup\<name>`, on the same
//! drive, so changing them is two renames. What anything here replaces is kept first in `backup\older`.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Instant, SystemTime};

/// The game's number: the folder of its saves in the engine's data folder.
const TITLE: &str = "7952987A";
/// The one profile and place the game shows saves from, and the older place it moves them over from by itself.
const PROFILE: &str = "0009000000000001";
const PLACE: &str = "00000000-0000-0000-0000-00007952987a";
const OLD_PLACE: &str = "00000000-0000-0000-0000-000000000000";
/// The game's settings (language, controls, picture): not progress.
const SETTINGS: &str = "SettingsProfileSettings";

/// How many earlier sets of saves are kept, and how many more of the ones made around each game.
const KEEP: usize = 10;
const KEEP_PLAYS: usize = 5;
/// The programs of this family that run the game and write its saves.
#[cfg(windows)]
const ENGINES: [&str; 6] = ["vodka.exe", "vodka-continued.exe", "tequila.exe", "whiskey.exe", "larp.exe", "darner.exe"];

/// Whose saves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    Sunline,
    Vodka,
    Tequila,
}

impl Slot {
    pub const ALL: [Slot; 3] = [Slot::Sunline, Slot::Vodka, Slot::Tequila];

    pub fn name(self) -> &'static str {
        ["Sunline", "Vodka", "Tequila"][self as usize]
    }

    /// Whose launcher is in this folder, by its name or by what is in it.
    fn of(root: &Path) -> Option<Slot> {
        let n = name(root).to_lowercase();
        let has = |files: &[&str]| files.iter().any(|f| root.join(f).is_file());
        if n.contains("tequila") || has(&["tequila.exe", "tequila-launcher.exe", "tequila-portable.txt"]) {
            Some(Slot::Tequila)
        } else if n.contains("vodka") || has(&["vodka.exe", "vodka-continued.exe", "vodka-launcher.exe", "vodka-portable.txt"]) {
            Some(Slot::Vodka)
        } else {
            None
        }
    }
}

/// A `saves` folder with something in it to play.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub saves: PathBuf,
    pub slots: usize,
    pub newest: SystemTime,
}

fn dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(all) = std::fs::read_dir(dir) else { return Vec::new() };
    // A link is not followed: it could lead anywhere, also back.
    all.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink())).map(|e| e.path()).collect()
}

fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn newest_file(dir: &Path) -> Option<SystemTime> {
    let here = std::fs::read_dir(dir).ok()?.flatten().filter_map(|e| {
        let m = e.metadata().ok()?;
        (m.is_file() && m.len() > 0).then(|| m.modified().ok())?
    });
    here.chain(dirs(dir).iter().filter_map(|d| newest_file(d))).max()
}

/// The folder the game would read in these saves.
fn place(saves: &Path) -> Option<PathBuf> {
    [PLACE, OLD_PLACE].iter().map(|p| saves.join(PROFILE).join(p)).find(|p| std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_some()))
}

/// What there is to play in a `saves` folder.
pub fn look(saves: &Path) -> Option<Found> {
    let slots: Vec<SystemTime> = dirs(&place(saves)?).iter().filter(|d| name(d).starts_with("SARC")).filter_map(|d| newest_file(d)).collect();
    Some(Found { saves: saves.to_path_buf(), slots: slots.len(), newest: slots.into_iter().max()? })
}

/// The saves in a folder a player points at: the launcher's own, its `data`, the game's number or `saves` itself.
pub fn inside(dir: &Path) -> Option<Found> {
    let t = Path::new(TITLE).join("saves");
    [dir.join("data").join(&t), dir.join(&t), dir.join("saves"), dir.to_path_buf()].iter().find_map(|p| look(p))
}

/// The data folder chosen in the settings a launcher keeps in `root`.
fn configured(root: &Path) -> Option<PathBuf> {
    let file = root.join("launcher-config.json");
    if std::fs::metadata(&file).ok()?.len() > 4 << 20 {
        return None;
    }
    data_dir(&std::fs::read_to_string(file).ok()?).map(|d| root.join(d))
}

/// The value of `"dataDir"` in a launcher's settings, with its JSON escapes undone.
fn data_dir(json: &str) -> Option<PathBuf> {
    let rest = json.split_once("\"dataDir\"")?.1.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let (mut out, mut it) = (String::new(), rest.chars());
    loop {
        match it.next()? {
            '"' => break,
            '\\' => match it.next()? {
                'u' => out.push(char::from_u32(u32::from_str_radix(&it.by_ref().take(4).collect::<String>(), 16).ok()?)?),
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    (!out.trim().is_empty()).then(|| PathBuf::from(out))
}

/// Goes through the folders under `root`, `deep` levels down at most, without Windows' own: `see` says whether to go
/// into the one it is shown.
pub(crate) fn walk(root: &Path, deep: usize, until: Instant, see: &mut dyn FnMut(&Path) -> bool) {
    if Instant::now() > until || !see(root) || deep == 0 {
        return;
    }
    const NOT: [&str; 8] = ["windows", "program files", "program files (x86)", "programdata", "$recycle.bin", "system volume information", "users", "node_modules"];
    for d in dirs(root) {
        if !NOT.contains(&name(&d).to_lowercase().as_str()) {
            walk(&d, deep - 1, until, see);
        }
    }
}

/// Where a player keeps things: where downloads are unpacked, and the PC's drives.
pub(crate) fn near() -> Vec<PathBuf> {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    home.iter().flat_map(|h| ["Desktop", "Downloads", "Documents"].map(|d| h.join(d))).chain(drives()).collect()
}

/// The newest saves of Vodka and of Tequila on this PC. `drives` also looks near the top of each drive and where
/// downloads are unpacked, for copies that were never installed (a few seconds).
pub fn search(store: &Store, drives: bool) -> [Option<Found>; 3] {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let near = if drives { near() } else { Vec::new() };
    search_in(store, &[env("APPDATA"), env("LOCALAPPDATA")].into_iter().flatten().collect::<Vec<_>>(), &near, Instant::now() + std::time::Duration::from_secs(10))
}

fn search_in(store: &Store, appdata: &[PathBuf], near: &[PathBuf], until: Instant) -> [Option<Found>; 3] {
    let mut roots = Vec::new();
    // Folders with a launcher's saves or settings; Sunline's are left out.
    let mut see = |d: &Path| {
        if d.join("Sunline.exe").is_file() {
            return false;
        }
        if d.join("data").join(TITLE).join("saves").is_dir() || d.join("launcher-config.json").is_file() {
            roots.push(d.to_path_buf());
        }
        true
    };
    for d in appdata.iter().flat_map(|base| dirs(base)).filter(|d| *d != store.0 && Slot::of(d).is_some()) {
        walk(&d, 2, until, &mut see);
    }
    for d in near {
        walk(d, 3, until, &mut see);
    }
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let own = real(&store.0);
    let mut found = [None, None, None];
    for root in &roots {
        let Some(slot) = Slot::of(root).or_else(|| Slot::of(root.parent()?)) else { continue };
        for f in configured(root).iter().chain([root]).filter_map(|d| inside(d)) {
            let best: &mut Option<Found> = &mut found[slot as usize];
            // Sunline's own folder may be chosen in the other launcher too: nothing to bring then.
            if !real(&f.saves).starts_with(&own) && best.as_ref().is_none_or(|b| f.newest > b.newest) {
                *best = Some(f);
            }
        }
    }
    found
}

/// Copies a folder and reads every file back: what is there is what was there.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (path, target, kind) = (e.path(), to.join(e.file_name()), e.file_type()?);
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            copy(&path, &target)?;
        } else {
            std::fs::copy(&path, &target)?;
            if std::fs::read(&path)? != std::fs::read(&target)? {
                return Err(std::io::Error::other(format!("{} was not copied whole", path.display())));
            }
            // The game lists its saves by the time of their files, and goes on from the latest.
            let time = e.metadata()?.modified()?;
            if std::fs::metadata(&target)?.modified()? != time {
                std::fs::File::options().write(true).open(&target)?.set_modified(time)?;
            }
        }
    }
    Ok(())
}

/// A set of saves from before a change, to go back to.
#[derive(Clone, Debug, PartialEq)]
pub struct Past {
    dir: PathBuf,
    saves: PathBuf,
    pub slot: Slot,
    /// Why it was made: manual, engine, build, arabic, restore, link, play, choice.
    pub why: String,
    /// When, on this PC's clock, as `stamp` writes it.
    pub when: String,
}

/// What bringing two copies of the same saves together did.
#[derive(Debug, PartialEq)]
pub enum Step {
    Nothing,
    /// Sunline's copy was brought up to date.
    Pulled,
    /// The other program was given Sunline's.
    Pushed,
    /// Both were played apart from each other (Sunline's, theirs): the player chooses. Nothing was changed.
    Choose(Found, Found),
}

/// One thing at a time: the page, the game's start and its end come here from threads of their own.
static ONE: Mutex<()> = Mutex::new(());

fn one() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

fn text(e: std::io::Error) -> String {
    e.to_string()
}

/// Sunline's saves: the engine's folder in AppData, with the main ones in its `data` and the others in its `backup`.
#[derive(Clone)]
pub struct Store(PathBuf);

impl Store {
    pub fn new() -> Store {
        Store(PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("vodka"))
    }

    fn live(&self) -> PathBuf {
        self.0.join("data").join(TITLE).join("saves")
    }

    fn backup(&self) -> PathBuf {
        self.0.join("backup")
    }

    fn mark(&self) -> PathBuf {
        self.backup().join("main.txt")
    }

    /// Whose saves the game plays. A change that was stopped between its two moves is finished first.
    fn main(&self) -> Slot {
        let text = std::fs::read_to_string(self.mark()).unwrap_or_default();
        let slot = |t: &str| Slot::ALL.into_iter().find(|s| s.name() == t.trim()).unwrap_or(Slot::Sunline);
        let Some((old, new)) = text.split_once('>') else { return slot(&text) };
        let (old, new) = (slot(old), slot(new));
        let main = match (self.live().exists(), self.backup().join(new.name()).exists()) {
            (true, true) => old,
            (true, false) => new,
            (false, _) if rename(self.backup().join(new.name()), self.live()).is_ok() => new,
            _ => {
                let _ = rename(self.backup().join(old.name()), self.live());
                old
            }
        };
        let _ = std::fs::write(self.mark(), main.name());
        main
    }

    /// Where the saves of `slot` are now.
    fn at(&self, slot: Slot) -> PathBuf {
        if self.main() == slot { self.live() } else { self.backup().join(slot.name()) }
    }

    /// Whose saves are the main ones, what Sunline has of each, and the earlier ones; None while a change is being made.
    pub fn glance(&self) -> Option<(Slot, [Option<Found>; 3], Vec<Past>)> {
        let _one = ONE.try_lock().ok()?;
        Some((self.main(), Slot::ALL.map(|s| look(&self.at(s))), self.past()))
    }

    pub fn main_now(&self) -> Slot {
        let _one = one();
        self.main()
    }

    /// The other program's saves as they were when both sides were last the same: where they are, and their sum.
    pub fn link(&self, slot: Slot) -> Option<(PathBuf, String)> {
        let text = std::fs::read_to_string(self.backup().join(format!("{}.txt", slot.name()))).ok()?;
        let (path, sum) = text.trim().split_once('\n')?;
        Some((PathBuf::from(path.trim()), sum.trim().to_owned()))
    }

    /// Brings Sunline's copy of `slot` and the other program's saves together: the side that was played since they
    /// were last the same goes to the other, whole. Saves that are gone there are never taken away here.
    pub fn sync(&self, slot: Slot, theirs: &Path) -> Result<Step, String> {
        let _one = one();
        let ours = self.at(slot);
        heal(&ours);
        heal(theirs);
        let last = self.link(slot).map(|(_, sum)| sum);
        let (o, t) = (sum(&ours).map_err(text)?, sum(theirs).map_err(text)?);
        let step = match (&o, &t) {
            (None, None) => return Ok(Step::Nothing),
            (None, Some(_)) => Step::Pulled,
            // A program put in again gets its saves back; for one that was removed (no `data` folder) nothing is made.
            (Some(_), None) if self.main() == slot && last.is_some() && theirs.ancestors().nth(2).is_some_and(Path::is_dir) => Step::Pushed,
            (Some(_), None) => return Ok(Step::Nothing),
            _ if o == t => Step::Nothing,
            _ if last == t && grew(theirs, &ours) => Step::Pushed,
            _ if last == o && grew(&ours, theirs) => Step::Pulled,
            _ => {
                let (Some(o), Some(t)) = (look(&ours), look(theirs)) else { return Ok(Step::Nothing) };
                return Ok(Step::Choose(o, t));
            }
        };
        match step {
            Step::Pulled => self.pull(slot, theirs, "link")?,
            Step::Pushed => self.push(slot, theirs, "play")?,
            _ => self.record(slot, theirs)?,
        }
        Ok(step)
    }

    /// The player's answer to `Step::Choose`: both sides go on with Sunline's, or with theirs. The other is kept.
    pub fn choose(&self, slot: Slot, theirs: &Path, ours: bool) -> Result<(), String> {
        let _one = one();
        if ours { self.push(slot, theirs, "choice") } else { self.pull(slot, theirs, "choice") }
    }

    /// The other program gets the saves the player went back to.
    pub fn give(&self, slot: Slot, theirs: &Path) -> Result<(), String> {
        let _one = one();
        if theirs.ancestors().nth(2).is_some_and(Path::is_dir) { self.push(slot, theirs, "restore") } else { Ok(()) }
    }

    fn pull(&self, slot: Slot, theirs: &Path, why: &str) -> Result<(), String> {
        let ours = self.at(slot);
        self.remember(&ours, slot, why)?;
        put(theirs, &ours, &self.live())?;
        self.record(slot, theirs)
    }

    fn push(&self, slot: Slot, theirs: &Path, why: &str) -> Result<(), String> {
        self.remember(theirs, slot, why)?;
        put(&self.at(slot), theirs, theirs)?;
        self.record(slot, theirs)
    }

    fn record(&self, slot: Slot, theirs: &Path) -> Result<(), String> {
        let sum = sum(&self.at(slot)).map_err(text)?.unwrap_or_default();
        std::fs::create_dir_all(self.backup()).map_err(text)?;
        std::fs::write(self.backup().join(format!("{}.txt", slot.name())), format!("{}\n{sum}\n", theirs.display())).map_err(text)
    }

    /// The saves of `new` take the main place, and the ones there go to `backup` whole.
    pub fn make_main(&self, new: Slot) -> Result<(), String> {
        let _one = one();
        let old = self.main();
        if new == old {
            return Ok(());
        }
        let (live, from, to) = (self.live(), self.at(new), self.backup().join(old.name()));
        if look(&from).is_none() {
            return Err("there are no saves there".into());
        }
        settings(&live, &from).map_err(text)?;
        if to.exists() {
            // Never so while main.txt is right: kept, not written over.
            rename(&to, self.name_past(old, "restore")?).map_err(text)?;
        }
        let mark = |t: &str| std::fs::write(self.mark(), t).map_err(text);
        for d in [self.backup(), self.0.join("data").join(TITLE)] {
            std::fs::create_dir_all(d).map_err(text)?;
        }
        mark(&format!("{}>{}", old.name(), new.name()))?;
        let moved = if live.exists() { rename(&live, &to) } else { Ok(()) };
        if let Err(e) = moved.and_then(|()| rename(&from, &live)) {
            if !live.exists() {
                let _ = rename(&to, &live);
            }
            mark(old.name())?;
            return Err(text(e));
        }
        mark(new.name())
    }

    /// Keeps the main saves as they are now. False: there are none yet.
    pub fn keep(&self, why: &str) -> Result<bool, String> {
        let _one = one();
        self.remember(&self.live(), self.main(), why)
    }

    /// Before a new engine's first start: the saves, once. `mark` names the engine that last ran. True: they were kept.
    pub fn before_engine(&self, mark: &Path, engine: &str) -> bool {
        if std::fs::read_to_string(mark).is_ok_and(|t| t.trim() == engine) {
            return false;
        }
        let Ok(kept) = self.keep("engine") else { return false }; // Tried again at the next start.
        if let Some(dir) = mark.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(mark, engine);
        kept
    }

    /// Whose saves they were goes back to them, wherever they are now. What was there is kept first.
    pub fn go_back(&self, past: &Past) -> Result<(), String> {
        let _one = one();
        let at = self.at(past.slot);
        // In a place of its own first: keeping what is there now may take the oldest one away, and this may be it.
        let held = self.backup().join("past.tmp");
        let _ = std::fs::remove_dir_all(&held);
        let done = copy(&past.saves, &held).map_err(text).and_then(|()| self.remember(&at, past.slot, "restore")).and_then(|_| put(&held, &at, &self.live()));
        let _ = std::fs::remove_dir_all(&held);
        done
    }

    fn name_past(&self, slot: Slot, why: &str) -> Result<PathBuf, String> {
        let older = self.backup().join("older");
        std::fs::create_dir_all(&older).map_err(text)?;
        let mut to = older.join(format!("{} {} {why}", stamp(SystemTime::now()), slot.name()));
        while to.exists() {
            to = beside(&to, "+");
        }
        Ok(to)
    }

    fn remember(&self, saves: &Path, slot: Slot, why: &str) -> Result<bool, String> {
        if look(saves).is_none() {
            return Ok(false);
        }
        // Kept already by the step before this one: once is enough, unless the player asks.
        let same = |p: &Past| matches!((sum(&p.saves), sum(saves)), (Ok(a), Ok(b)) if a == b);
        if why != "manual" && self.past().iter().find(|p| p.slot == slot).is_some_and(same) {
            return Ok(true);
        }
        let to = self.name_past(slot, why)?;
        if let Err(e) = copy(saves, &to) {
            let _ = std::fs::remove_dir_all(&to);
            return Err(text(e));
        }
        let (mut plays, mut others) = (0, 0);
        for p in self.past() {
            let (n, most) = if p.why == "play" || p.why == "link" { (&mut plays, KEEP_PLAYS) } else { (&mut others, KEEP) };
            *n += 1;
            if *n > most {
                let _ = std::fs::remove_dir_all(p.dir);
            }
        }
        Ok(true)
    }

    /// The earlier saves, the newest first: `backup\older`, and what Sunline kept beside itself before that.
    fn past(&self) -> Vec<Past> {
        let before = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("backups")));
        let mut all: Vec<Past> = [Some(self.backup().join("older")), before].into_iter().flatten().flat_map(|d| dirs(&d)).filter_map(|dir| {
            let name = name(&dir);
            let (when, rest) = (name.get(..19)?.to_owned(), name.get(19..)?);
            let rest: Vec<&str> = rest.trim_end_matches('+').split_whitespace().collect();
            let slot = Slot::ALL.into_iter().find(|s| rest.contains(&s.name())).unwrap_or(Slot::Sunline);
            let why = rest.iter().find(|w| **w != slot.name()).copied().unwrap_or("").to_owned();
            let saves = Some(dir.join("vodka").join("saves")).filter(|s| s.is_dir()).unwrap_or_else(|| dir.clone());
            place(&saves)?;
            Some(Past { dir, saves, slot, why, when })
        }).collect();
        // Two of one second: as they were made.
        all.sort_by_cached_key(|p| std::cmp::Reverse((p.when.clone(), std::fs::metadata(&p.dir).and_then(|m| m.modified()).ok())));
        all
    }
}

/// The version the game opens of a save: the highest one that is whole. The engine takes the older ones away when it
/// next reads them, so they say nothing about what was played.
fn opened(save: &Path) -> Option<(u64, PathBuf)> {
    let whole = |v: PathBuf| Some((name(&v).strip_prefix('v')?.parse::<u64>().ok()?, v)).filter(|(_, v)| v.join("manifest").is_file());
    dirs(save).into_iter().filter_map(whole).max()
}

/// The saves the game shows from here, without its settings.
fn progress(saves: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = place(saves).iter().flat_map(|p| dirs(p)).filter(|d| !name(d).starts_with(SETTINGS)).collect();
    all.sort();
    all
}

/// Whether `new` goes on from `old`: the save written most often is there, and not at an older version (they only
/// count up). A game started over in a program that was put in again is not the going on of anything.
fn grew(old: &Path, new: &Path) -> bool {
    let most = progress(old).iter().filter_map(|d| Some((opened(d)?.0, name(d)))).max();
    most.is_none_or(|(v, save)| progress(new).iter().any(|d| name(d) == save && opened(d).is_some_and(|(n, _)| n >= v)))
}

/// What there is to play in these saves, as one number: the game's settings and the files' times are left out.
fn sum(saves: &Path) -> std::io::Result<Option<String>> {
    if look(saves).is_none() {
        return Ok(None);
    }
    let mut hash = blake3::Hasher::new();
    for save in progress(saves) {
        let Some((_, version)) = opened(&save) else { continue };
        let mut files: Vec<PathBuf> = std::fs::read_dir(&version)?.map(|e| Ok(e?.path())).collect::<std::io::Result<_>>()?;
        files.sort();
        for f in files {
            let bytes = std::fs::read(&f)?;
            hash.update(format!("{}/{} {}\n", name(&save), name(&f), bytes.len()).as_bytes()).update(&bytes);
        }
    }
    Ok(Some(hash.finalize().to_hex().to_string()))
}

/// A copy of the saves `from` in the place of `to`, whole, with the game's settings that are in `ours`.
fn put(from: &Path, to: &Path, ours: &Path) -> Result<(), String> {
    let new = beside(to, ".new");
    if new.exists() {
        std::fs::remove_dir_all(&new).map_err(text)?;
    }
    let done = copy(from, &new).map_err(text).and_then(|()| {
        if look(&new).map(|f| f.slots) != look(from).map(|f| f.slots) {
            return Err("not all the saves arrived".into());
        }
        settings(ours, &new).and_then(|()| swap(&new, to)).map_err(text)
    });
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&new);
    }
    done
}

/// The game's settings (the language among them) in the saves `from` go into the saves `to`.
fn settings(from: &Path, to: &Path) -> std::io::Result<()> {
    let read = Path::new(PROFILE).join(PLACE);
    // Saves still in the older place have none, and a folder in the new one would keep the game from moving them over.
    if dirs(&to.join(&read)).is_empty() {
        return Ok(());
    }
    dirs(&from.join(&read)).into_iter().filter(|d| name(d).starts_with(SETTINGS)).try_for_each(|d| {
        let now = to.join(&read).join(name(&d));
        let new = beside(&to.join(PROFILE), ".settings");
        let _ = std::fs::remove_dir_all(&new);
        copy(&d, &new)?;
        if now.exists() {
            std::fs::remove_dir_all(&now)?;
        }
        rename(&new, &now)
    })
}

/// Windows refuses to rename a folder while any file in it is open, and a virus scanner opens new files as soon as
/// they are there: such a refusal passes, so it is tried again for a while.
fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> std::io::Result<()> {
    let since = Instant::now();
    loop {
        match std::fs::rename(&from, &to) {
            // Access denied, or in use.
            Err(e) if matches!(e.raw_os_error(), Some(5 | 32 | 33)) && since.elapsed().as_secs() < 5 => std::thread::sleep(std::time::Duration::from_millis(50)),
            done => return done,
        }
    }
}

fn beside(dir: &Path, end: &str) -> PathBuf {
    dir.with_file_name(format!("{}{end}", name(dir)))
}

/// `new` takes the place of `now`, whole or not at all: the game opens the highest version of a save, so one left
/// behind there would be played instead.
fn swap(new: &Path, now: &Path) -> std::io::Result<()> {
    heal(now);
    let old = beside(now, ".old");
    if old.exists() {
        std::fs::remove_dir_all(&old)?;
    }
    if let Some(dir) = now.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if now.exists() {
        rename(now, &old)?;
    }
    if let Err(e) = rename(new, now) {
        let _ = rename(&old, now);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// A `swap` that was cut off between its two renames left the folder under its other name: it is put back.
fn heal(dir: &Path) {
    if !dir.exists() {
        let _ = rename(beside(dir, ".old"), dir);
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    pub struct Time {
        pub year: u16,
        pub month: u16,
        pub weekday: u16,
        pub day: u16,
        pub hour: u16,
        pub minute: u16,
        pub second: u16,
        pub ms: u16,
    }
    #[repr(C)]
    pub struct Process {
        pub size: u32,
        pub usage: u32,
        pub pid: u32,
        pub heap: usize,
        pub module: u32,
        pub threads: u32,
        pub parent: u32,
        pub priority: i32,
        pub flags: u32,
        pub exe: [u16; 260],
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetLogicalDrives() -> u32;
        pub fn GetDriveTypeW(root: *const u16) -> u32;
        pub fn FileTimeToSystemTime(f: *const u64, s: *mut Time) -> i32;
        pub fn SystemTimeToTzSpecificLocalTime(zone: *mut c_void, utc: *const Time, local: *mut Time) -> i32;
        pub fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> *mut c_void;
        pub fn Process32FirstW(s: *mut c_void, e: *mut Process) -> i32;
        pub fn Process32NextW(s: *mut c_void, e: *mut Process) -> i32;
        pub fn CloseHandle(h: *mut c_void) -> i32;
    }
}

/// The PC's own drives: no network, no USB sticks.
#[cfg(windows)]
fn drives() -> Vec<PathBuf> {
    let bits = unsafe { windows::GetLogicalDrives() };
    let own = |r: &String| unsafe { windows::GetDriveTypeW(r.encode_utf16().chain([0]).collect::<Vec<_>>().as_ptr()) == 3 };
    (0..26u8).filter(|i| bits & (1 << i) != 0).map(|i| format!("{}:\\", (b'A' + i) as char)).filter(own).map(PathBuf::from).collect()
}
#[cfg(not(windows))]
fn drives() -> Vec<PathBuf> {
    Vec::new()
}

/// Whether the game runs, under Sunline or another launcher: it writes to its saves then.
#[cfg(windows)]
pub fn game_running() -> bool {
    unsafe {
        let s = windows::CreateToolhelp32Snapshot(2, 0);
        if s as isize == -1 {
            return false;
        }
        let mut e: windows::Process = std::mem::zeroed();
        e.size = std::mem::size_of::<windows::Process>() as u32;
        let (mut more, mut yes) = (windows::Process32FirstW(s, &mut e), false);
        while more != 0 && !yes {
            let n = e.exe.iter().position(|c| *c == 0).unwrap_or(260);
            // (What 5.0's Native makes ready behind a game that has closed runs at the lowest priority: that is no game.)
            yes = e.priority > 4 && ENGINES.contains(&String::from_utf16_lossy(&e.exe[..n]).to_lowercase().as_str());
            more = windows::Process32NextW(s, &mut e);
        }
        windows::CloseHandle(s);
        yes
    }
}
#[cfg(not(windows))]
pub fn game_running() -> bool {
    false
}

/// A time on this PC's clock: 2026-12-26 21-05-09, as backups are named.
#[cfg(windows)]
pub fn stamp(t: SystemTime) -> String {
    let ticks = t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos() / 100 + 116_444_736_000_000_000;
    let (mut utc, mut t) = (windows::Time::default(), windows::Time::default());
    unsafe {
        windows::FileTimeToSystemTime(&(ticks as u64), &mut utc);
        windows::SystemTimeToTzSpecificLocalTime(std::ptr::null_mut(), &utc, &mut t);
    }
    format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second)
}
#[cfg(not(windows))]
pub fn stamp(t: SystemTime) -> String {
    t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(n: &str) -> (PathBuf, Store) {
        let d = std::env::temp_dir().join(format!("sunline-saves-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let store = Store(d.join("Local/vodka"));
        (d, store)
    }
    /// The game saves: a version more of one save.
    fn play(saves: &Path, save: &str, text: &str) {
        let d = saves.join(PROFILE).join(PLACE).join(save);
        let v = dirs(&d).iter().filter_map(|v| name(v)[1..].parse::<u32>().ok()).max().unwrap_or(0) + 1;
        put_in(saves, PLACE, save, v, text);
    }
    fn put_in(saves: &Path, place: &str, save: &str, v: u32, text: &str) {
        let d = saves.join(PROFILE).join(place).join(save).join(format!("v{v}"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("0"), text).unwrap();
        std::fs::write(d.join("manifest"), "m").unwrap();
    }
    fn put(saves: &Path, place: &str, save: &str, text: &str) {
        put_in(saves, place, save, 3, text);
    }
    /// What the game would open: the highest version.
    fn now(saves: &Path, save: &str) -> String {
        let d = saves.join(PROFILE).join(PLACE).join(save);
        let v = dirs(&d).iter().filter_map(|v| name(v)[1..].parse::<u32>().ok()).max().unwrap_or(0);
        std::fs::read_to_string(d.join(format!("v{v}")).join("0")).unwrap_or_default()
    }
    fn text(saves: &Path, save: &str) -> Option<String> {
        Some(now(saves, save)).filter(|t| !t.is_empty())
    }
    const SET: &str = "SettingsProfileSettings~cc";

    #[test]
    fn played_here_then_there_then_here_again() {
        let (t, s) = temp("turns");
        let theirs = t.join("Vodka/data").join(TITLE).join("saves");
        play(&theirs, "SARC01", "20");
        play(&theirs, SET, "english");
        play(&s.live(), "SARC01", "Sunline's own");
        play(&s.live(), SET, "arabic");
        // "Play with it" on Vodka: brought, then the main one.
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Pulled));
        assert_eq!((s.main(), now(&s.live(), "SARC01").as_str()), (Slot::Sunline, "Sunline's own"));
        s.make_main(Slot::Vodka).unwrap();
        assert_eq!((now(&s.live(), "SARC01").as_str(), now(&s.live(), SET).as_str()), ("20", "arabic"));
        // Played in Sunline: Vodka gets it, and keeps its own language.
        play(&s.live(), "SARC01", "30");
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Pushed));
        assert_eq!((now(&theirs, "SARC01").as_str(), now(&theirs, SET).as_str()), ("30", "english"));
        // On in Vodka for a while, then Sunline again.
        for p in ["40", "45", "50"] {
            play(&theirs, "SARC01", p);
        }
        play(&theirs, "SARC02", "another");
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Pulled));
        assert_eq!((now(&s.live(), "SARC01").as_str(), now(&s.live(), "SARC02").as_str(), now(&s.live(), SET).as_str()), ("50", "another", "arabic"));
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Nothing));
        // What the engine tidies up when the game is only opened is not progress either: older versions, a deleted save.
        put_in(&theirs, PLACE, "SARC01", 1, "older");
        std::fs::create_dir_all(theirs.join(PROFILE).join(PLACE).join("SARC03.gone")).unwrap();
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Nothing));
        // A save deleted in the game is no reason to ask: the one played most went on.
        std::fs::remove_dir_all(theirs.join(PROFILE).join(PLACE).join("SARC02")).unwrap();
        play(&theirs, "SARC01", "55");
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Pulled));
        assert_eq!((now(&s.live(), "SARC01").as_str(), text(&s.live(), "SARC02")), ("55", None));
        // Settings alone are not progress.
        play(&s.live(), SET, "arabic, louder");
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Nothing));
        // Sunline's own waited all the while.
        s.make_main(Slot::Sunline).unwrap();
        assert_eq!(now(&s.live(), "SARC01"), "Sunline's own");
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn played_on_both_sides_the_player_chooses_and_the_other_is_kept() {
        for ours in [true, false] {
            let (t, s) = temp(if ours { "ours" } else { "theirs" });
            let theirs = t.join("Tequila/data").join(TITLE).join("saves");
            play(&theirs, "SARC01", "20");
            s.sync(Slot::Tequila, &theirs).unwrap();
            s.make_main(Slot::Tequila).unwrap();
            // The PC went off before Tequila was given this, and then it was played from the old one.
            play(&s.live(), "SARC01", "30 here");
            play(&theirs, "SARC01", "25 there");
            assert!(matches!(s.sync(Slot::Tequila, &theirs), Ok(Step::Choose(..))));
            assert_eq!((now(&s.live(), "SARC01").as_str(), now(&theirs, "SARC01").as_str()), ("30 here", "25 there"), "nothing is touched before the answer");
            s.choose(Slot::Tequila, &theirs, ours).unwrap();
            let (kept, other) = if ours { ("30 here", "25 there") } else { ("25 there", "30 here") };
            assert_eq!((now(&s.live(), "SARC01").as_str(), now(&theirs, "SARC01").as_str()), (kept, kept));
            assert_eq!(s.sync(Slot::Tequila, &theirs), Ok(Step::Nothing));
            // Regretted: back to the other one, on both sides.
            let past = s.past().into_iter().find(|p| p.why == "choice").unwrap();
            assert_eq!((past.slot, now(&past.saves, "SARC01").as_str()), (Slot::Tequila, other));
            s.go_back(&past).unwrap();
            s.give(Slot::Tequila, &theirs).unwrap();
            assert_eq!((now(&s.live(), "SARC01").as_str(), now(&theirs, "SARC01").as_str()), (other, other));
            assert_eq!(s.sync(Slot::Tequila, &theirs), Ok(Step::Nothing));
            std::fs::remove_dir_all(t).unwrap();
        }
    }

    #[test]
    fn the_other_program_is_removed_and_put_in_again() {
        let (t, s) = temp("removed");
        let theirs = t.join("Vodka/data").join(TITLE).join("saves");
        play(&theirs, "SARC01", "20");
        s.sync(Slot::Vodka, &theirs).unwrap();
        s.make_main(Slot::Vodka).unwrap();
        std::fs::remove_dir_all(t.join("Vodka")).unwrap();
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Nothing));
        play(&s.live(), "SARC01", "30");
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Nothing));
        assert!(now(&s.live(), "SARC01") == "30" && !t.join("Vodka").exists());
        // Put in again, empty: it gets them back.
        std::fs::create_dir_all(t.join("Vodka/data")).unwrap();
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Pushed));
        assert_eq!(now(&theirs, "SARC01"), "30");
        // Put in again and a game started over in it: that does not quietly take the place of the long one.
        std::fs::remove_dir_all(t.join("Vodka")).unwrap();
        play(&theirs, "SARC01", "1");
        assert!(matches!(s.sync(Slot::Vodka, &theirs), Ok(Step::Choose(..))));
        assert_eq!(now(&s.live(), "SARC01"), "30");
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn one_kept_goes_back_to_whose_it_was() {
        let (t, s) = temp("back");
        play(&s.live(), "SARC01", "Sunline 1");
        assert_eq!(s.keep("manual"), Ok(true));
        play(&s.live(), "SARC01", "Sunline 2");
        play(&s.backup().join("Tequila"), "SARC01", "Tequila");
        s.make_main(Slot::Tequila).unwrap();
        let past = s.past().remove(0);
        assert_eq!((past.slot, past.why.as_str(), past.when.len()), (Slot::Sunline, "manual", stamp(SystemTime::now()).len()));
        s.go_back(&past).unwrap();
        // Tequila's stay the main ones; Sunline's went back, and only the version of then is there.
        assert_eq!((s.main(), now(&s.live(), "SARC01").as_str()), (Slot::Tequila, "Tequila"));
        assert_eq!(now(&s.backup().join("Sunline"), "SARC01"), "Sunline 1");
        assert!(s.past().iter().any(|p| p.why == "restore" && now(&p.saves, "SARC01") == "Sunline 2"));
        // The last ten only, and going back to the oldest of them still works.
        for n in 0..12 {
            play(&s.live(), "SARC01", &format!("Tequila {n}"));
            s.keep("manual").unwrap();
            s.keep("engine").unwrap(); // The same again: not kept twice.
            play(&s.live(), "SARC02", &format!("more {n}"));
            s.keep("play").unwrap();
        }
        let past = s.past();
        assert_eq!((past.iter().filter(|p| p.why == "play").count(), past.len()), (KEEP_PLAYS, KEEP_PLAYS + KEEP));
        let oldest = past.iter().rfind(|p| p.why == "manual").unwrap();
        assert_eq!((oldest.slot, now(&oldest.saves, "SARC01").as_str()), (Slot::Tequila, "Tequila 2"));
        s.go_back(oldest).unwrap();
        assert_eq!(now(&s.live(), "SARC01"), "Tequila 2");
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn what_was_cut_off_is_put_right() {
        let (t, s) = temp("halfway");
        play(&s.live(), "SARC01", "mine");
        play(&s.backup().join("Vodka"), "SARC01", "vodka");
        let stop = |main: Slot| {
            std::fs::write(s.mark(), "Sunline>Vodka").unwrap();
            assert_eq!(s.main(), main);
            assert_eq!(std::fs::read_to_string(s.mark()).unwrap(), main.name());
        };
        stop(Slot::Sunline); // Before the first move.
        std::fs::rename(s.live(), s.backup().join("Sunline")).unwrap();
        stop(Slot::Vodka); // Between the two: finished.
        assert_eq!(now(&s.live(), "SARC01"), "vodka");
        stop(Slot::Vodka); // After the second.
        assert_eq!(now(&s.backup().join("Sunline"), "SARC01"), "mine");
        // The other program's folder, cut off while it was given Sunline's: its saves come back first.
        let theirs = t.join("Vodka/data").join(TITLE).join("saves");
        play(&beside(&theirs, ".old"), "SARC01", "vodka");
        assert_eq!(s.sync(Slot::Vodka, &theirs), Ok(Step::Nothing));
        assert_eq!(now(&theirs, "SARC01"), "vodka");
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn a_copy_keeps_the_time_the_game_lists_a_save_by() {
        let (t, s) = temp("time");
        let theirs = t.join("Vodka/data").join(TITLE).join("saves");
        play(&theirs, "SARC01", "20");
        let of = |saves: &Path| saves.join(PROFILE).join(PLACE).join("SARC01/v1/manifest");
        let then = SystemTime::now() - std::time::Duration::from_secs(500_000);
        std::fs::File::options().write(true).open(of(&theirs)).unwrap().set_modified(then).unwrap();
        s.sync(Slot::Vodka, &theirs).unwrap();
        s.make_main(Slot::Vodka).unwrap();
        let time = |p: PathBuf| std::fs::metadata(p).unwrap().modified().unwrap();
        assert_eq!(time(of(&s.live())), time(of(&theirs)));
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn a_new_player_and_the_older_place() {
        let (t, s) = temp("older");
        let theirs = t.join("other/data").join(TITLE).join("saves");
        put(&theirs, OLD_PLACE, "SARC01", "x");
        s.sync(Slot::Vodka, &theirs).unwrap();
        // The settings in use are not put where they would hide the older place's saves.
        play(&s.live(), SET, "arabic");
        s.make_main(Slot::Vodka).unwrap();
        assert!(dirs(&s.live().join(PROFILE).join(PLACE)).is_empty());
        assert_eq!(look(&s.live()).map(|f| f.slots), Some(1));
        assert!(s.make_main(Slot::Sunline).is_err(), "nothing was ever saved in it");
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn empty_saves_and_settings_alone_are_not_saves() {
        let (t, _) = temp("none");
        assert_eq!(inside(&t), None);
        put(&t.join("saves"), PLACE, "SettingsProfileSettings~cc", "a");
        assert_eq!(inside(&t), None);
        std::fs::create_dir_all(t.join("saves").join(PROFILE).join(PLACE).join("SARC01~aa/v1")).unwrap();
        assert_eq!(inside(&t), None);
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn the_folder_in_a_launchers_settings() {
        assert_eq!(data_dir(r#"{"paths":{"gameDir":"D:\\G","dataDir" : "D:\\My \"games\"\\data\u0627"}}"#), Some(PathBuf::from("D:\\My \"games\"\\data\u{627}")));
        assert_eq!(data_dir(r#"{"paths":{"dataDir":""}}"#), None);
        assert_eq!(data_dir("{}"), None);
    }

    #[test]
    fn both_launchers_are_found_and_nothing_of_sunlines() {
        let (t, s) = temp("search");
        let (roaming, local, drive) = (t.join("Roaming"), t.join("Local"), t.join("D"));
        let at = |d: PathBuf, text: &str| put(&d.join(TITLE).join("saves"), PLACE, "SARC01~aa", text);
        let found = |near: &[PathBuf]| {
            let found = search_in(&s, &[roaming.clone(), local.clone()], near, Instant::now() + std::time::Duration::from_secs(20));
            assert_eq!(found[0], None);
            found.map(|f| f.and_then(|f| text(&f.saves, "SARC01~aa")))
        };
        at(local.join("vodka/data"), "sunline");
        at(local.join("vodka/online-saves/room"), "sunline online");
        at(local.join("larp/data"), "another");
        at(drive.join("Games/Sunline/data"), "in Sunline's folder");
        std::fs::write(drive.join("Games/Sunline/Sunline.exe"), "").unwrap();
        assert_eq!(found(&[drive.clone()]), [None, None, None]);
        at(roaming.join("app.skuza.vodka/data"), "vodka");
        at(roaming.join("app.tequila.launcher/data"), "tequila");
        assert_eq!(found(&[]), [None, Some("vodka".into()), Some("tequila".into())]);
        // One that was only unpacked, with its data elsewhere, played later than the installed one.
        std::thread::sleep(std::time::Duration::from_millis(50));
        at(t.join("Saves here"), "tequila, unpacked");
        std::fs::create_dir_all(drive.join("T2")).unwrap();
        std::fs::write(drive.join("T2/tequila-launcher.exe"), "").unwrap();
        std::fs::write(drive.join("T2/launcher-config.json"), format!(r#"{{"paths":{{"dataDir":"{}"}}}}"#, t.join("Saves here").to_string_lossy().replace('\\', "\\\\"))).unwrap();
        assert_eq!(found(&[drive.clone()]), [None, Some("vodka".into()), Some("tequila, unpacked".into())]);
        std::fs::remove_dir_all(t).unwrap();
    }

}
