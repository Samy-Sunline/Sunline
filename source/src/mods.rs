//! Mods: each one is a folder in Sunline's `mods` folder with its files (a `.dll` or `.asi`, and
//! any settings file beside it). The Mods page turns each on or off; at Play, Sunline copies the
//! ones that are on into the engines' own mods folder (beside their EXEs), which they load before the game starts, and takes away the ones it
//! put there before. Files Sunline did not put there are left alone. After the game, a mod's
//! settings files come back to its folder, so a change made in its own menu is kept.
//!
//! Protagonist Swap (Sweet-Victory, GPL-3.0-or-later) comes with Sunline, built from its source.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Protagonist Swap's folder name, and its settings file.
pub const SWAP: &str = "protagonist-swap";
const SWAP_INI: &str = "protagonist-swap.ini";
/// Third-person FOV (Sunline's, after first_person_native's method, MIT): its folder name, its
/// settings file, and the widths offered (the lens scale; 1.0 is the game's own).
pub const TPFOV: &str = "third-person-fov";
const TPFOV_INI: &str = "third-person-fov.ini";
pub const TPFOV_SCALES: [(&str, &str, &str); 8] = [
    ("0.9", "Narrower (x0.9)", "أضيق (x0.9)"),
    ("1.0", "The game's own", "زاوية اللعبة الأصلية"),
    ("1.1", "Wider (x1.1)", "أوسع (x1.1)"),
    ("1.2", "Wider (x1.2)", "أوسع (x1.2)"),
    ("1.3", "Wider (x1.3)", "أوسع (x1.3)"),
    ("1.4", "Wider (x1.4)", "أوسع (x1.4)"),
    ("1.5", "Much wider (x1.5)", "أوسع بكثير (x1.5)"),
    ("1.7", "Widest (x1.7)", "الأوسع (x1.7)"),
];

/// The third-person width chosen (its settings file), "1.2" when none is.
pub fn tpfov_scale() -> String {
    let text = std::fs::read_to_string(home().join(TPFOV).join(TPFOV_INI)).unwrap_or_default();
    text.lines().find_map(|l| l.trim().strip_prefix("scale").map(|v| v.trim_start_matches([' ', '=']).trim().to_owned())).unwrap_or_else(|| "1.2".into())
}

pub fn set_tpfov_scale(v: &str) {
    let _ = std::fs::write(home().join(TPFOV).join(TPFOV_INI), format!("[fov]\r\nscale={v}\r\n"));
}

/// Better Speedometer (Yannam-Builds, GPL-3.0-or-later): an add-on of Kerosene, so it goes in only with
/// the cheats on. Its options are in Kerosene's menu.
pub const SPEEDO: &str = "better-speedometer";
/// Local Achievements (Kindeeer, GPL-3.0-or-later): achievements, the 100% checklist and a map, on F7.
/// What it keeps is in the engine's mods folder, in `Local-interactives`.
pub const GOALS: &str = "local-achievements";

/// What the mods that come with Sunline are called, in English and Arabic; the player's own keep their folder's name.
pub fn title(id: &str) -> (&str, &str) {
    match id {
        SWAP => ("Protagonist Swap", "تبديل الشخصية"),
        GOALS => ("Achievements, 100% and map", "الإنجازات وقائمة 100% والخريطة"),
        SPEEDO => ("Speedometer", "عدّاد السرعة"),
        TPFOV => ("Third-person FOV", "اتساع الكاميرا (FOV)"),
        CHEATS => ("Cheats (F4 / L1+R1+L3+R3)", "الغش (F4 / L1+R1+L3+R3)"),
        id => (id, id),
    }
}

/// The list of the files Sunline put into an engine's mods folder.
const PLACED: &str = "sunline-mods.txt";

/// The cheats (the Cheats page): Kerosene (ACDevkit, MIT) on ViceHook 0.38.0, both built from source, in
/// `mods\cheats` with Kerosene's data in `mods\cheats\Kerosene`. Not on the Mods page.
pub const CHEATS: &str = "cheats";
/// Kerosene's switches the Cheats page sets: its "Remember Options" keys in its settings.ini, which it
/// turns back on by itself 5 s after the player is in control.
pub struct Cheat {
    pub key: &'static str,
    pub en: &'static str,
    pub ar: &'static str,
    /// What its name does not say, shown when the mouse rests on it.
    pub about: (&'static str, &'static str),
    /// In the "Easy story" set: comfort, with the danger left in.
    pub story: bool,
}

const fn cheat(key: &'static str, en: &'static str, ar: &'static str, about: (&'static str, &'static str), story: bool) -> Cheat {
    Cheat { key, en, ar, about, story }
}

pub const CHEATS_PLAYER: [Cheat; 6] = [
    cheat("remember.player.God Mode", "Never dies", "لا يموت", ("", ""), false),
    cheat("remember.player.Unlimited Stamina", "Never tires", "ركض بلا تعب", ("", ""), true),
    cheat("remember.player.Unlimited Focus", "Endless Focus", "تركيز لا ينتهي", ("Works once the story has given it to you.", "يعمل بعد أن تمنحك القصة هذه القدرة."), false),
    cheat("remember.player.Fast Health Regeneration", "Fast healing", "تعافٍ سريع", ("", ""), false),
    cheat("remember.player.No Ragdoll", "Never falls over", "لا يسقط أرضًا", ("", ""), false),
    cheat("remember.player.Super Jump", "Super jump", "قفزة عالية", ("Its height is in F4, under Movement.", "يُضبط ارتفاعها من F4 في صفحة الحركة."), false),
];
pub const CHEATS_VEHICLE: [Cheat; 5] = [
    cheat("remember.vehicle_options.Infinite Fuel", "Infinite fuel", "بنزين لا ينتهي", ("", ""), true),
    cheat("remember.vehicle_options.Indestructible", "Cannot be damaged", "لا تتضرر", ("", ""), false),
    cheat("remember.vehicle_options.Auto Repair", "Repairs itself", "تصليح تلقائي", ("", ""), false),
    cheat(NITROUS, "Endless nitrous", "نيترو لا ينتهي", ("", ""), false),
    cheat("remember.player.No Vehicle Ejection", "Stays on the bike", "لا يسقط من الدراجة", ("", ""), false),
];
pub const CHEATS_POLICE: [Cheat; 3] = [
    cheat("remember.wanted.Never Wanted", "No wanted stars", "لا مطلوبية", ("", ""), false),
    cheat("remember.player.Police Ignore You", "Police ignore you", "الشرطة تتجاهلك", ("", ""), false),
    cheat("remember.player.Everyone Ignores You", "Everyone ignores you", "الكل يتجاهلك", ("Some missions may not go on with it.", "قد تتعطل به بعض المهام."), false),
];
pub const CHEATS_WEAPONS: [Cheat; 2] = [
    cheat("remember.ammo.Infinite Ammo", "Infinite ammo", "ذخيرة لا تنتهي", ("", ""), true),
    cheat("remember.ammo.No Reload", "No reloading", "بلا إعادة تعبئة", ("", ""), false),
];
/// The money that stays: cash, then the bank.
pub const CHEATS_MONEY: [Cheat; 2] = [
    cheat("remember.Cash & Bank.Lock Cash", "Never goes down", "لا ينقص", ("Money you pick up is not added either.", "ولا يُضاف إليه ما تكسبه أيضًا."), false),
    cheat("remember.Cash & Bank.Lock BuckMe", "Never goes down", "لا ينقص", ("", ""), false),
];
const NITROUS: &str = "remember.vehicle_mods.Unlimited Nitrous";

/// The sets on the page. Easy story and Chaos leave the money as it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CheatSet {
    Story,
    Chaos,
    Off,
}

/// What a set makes of every switch it touches. Chaos: all but the police and the people, who still come for you.
fn cheat_set(set: CheatSet) -> Vec<(&'static str, bool)> {
    let mut out: Vec<(&'static str, bool)> = Vec::new();
    for c in CHEATS_PLAYER.iter().chain(&CHEATS_VEHICLE).chain(&CHEATS_WEAPONS) {
        out.push((c.key, set == CheatSet::Chaos || set == CheatSet::Story && c.story));
    }
    out.extend(CHEATS_POLICE.iter().map(|c| (c.key, false)));
    if set == CheatSet::Off {
        out.extend(CHEATS_MONEY.iter().map(|c| (c.key, false)));
    }
    out
}

/// Whether the switches are as `set` makes them.
pub fn cheat_set_on(set: CheatSet, on: impl Fn(&str) -> bool) -> bool {
    cheat_set(set).into_iter().all(|(k, v)| on(k) == v)
}

pub fn choose_cheat_set(target: &Path, set: CheatSet) {
    set_cheats(target, &cheat_set(set));
}
/// Kerosene's amounts (its Cash Amount and BuckMe Amount lists): pocket cash stops at $20,000.
pub const CASH_STEPS: [i64; 6] = [1000, 2500, 5000, 10000, 15000, 20000];
pub const BANK_STEPS: [i64; 10] = [1000, 5000, 15000, 50000, 100000, 500000, 1000000, 10000000, 100000000, 999999999];
const CASH_KEY: &str = "remember.Cash & Bank.Cash Amount";
const BANK_KEY: &str = "remember.Cash & Bank.BuckMe Amount";

/// Kerosene's way of writing an amount: $20,000.
pub fn money(v: i64) -> String {
    let d = v.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("${out}")
}

/// Kerosene's settings in an engine's mods folder (it keeps them beside itself, in Kerosene\).
fn cheats_ini(target: &Path) -> PathBuf {
    target.join("Kerosene").join("settings.ini")
}

fn ini_read(path: &Path) -> Vec<(String, String)> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('=').map(|(k, v)| (k.to_owned(), v.trim().to_owned())))
        .collect()
}

/// Sets keys in Kerosene's settings.ini (the game is closed: Kerosene writes it while it runs).
fn ini_set(path: &Path, values: &[(&str, String)]) {
    let mut kv = ini_read(path);
    for (k, v) in values {
        match kv.iter_mut().find(|(x, _)| x == k) {
            Some(e) => e.1 = v.clone(),
            None => kv.push(((*k).to_owned(), v.clone())),
        }
    }
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let mut out = String::from("# Kerosene settings (written by the menu; safe to edit while the game is closed)\n");
    for (k, v) in kv {
        out += &format!("{k}={v}\n");
    }
    let _ = std::fs::write(path, out);
}

/// The cheats that are on in Kerosene's settings of that mods folder.
pub fn cheats_on(target: &Path) -> std::collections::BTreeSet<String> {
    ini_read(&cheats_ini(target)).into_iter().filter(|(k, v)| k.starts_with("remember.") && v == "1").map(|(k, _)| k).collect()
}

pub fn set_cheats(target: &Path, cheats: &[(&str, bool)]) {
    let mut v: Vec<(&str, String)> = cheats.iter().map(|(k, on)| (*k, if *on { "1" } else { "0" }.to_owned())).collect();
    // The money and nitrous rows are Kerosene's "experimental" ones: restored only with Experimental Options on.
    if cheats.iter().any(|(k, on)| *on && (k.contains("Cash & Bank") || *k == NITROUS)) {
        v.push(("experimental", "1".to_owned()));
    }
    ini_set(&cheats_ini(target), &v);
}

/// The amount picked in Kerosene's Cash Amount (`bank` false) or BuckMe Amount list: its index.
pub fn cheat_amount(target: &Path, bank: bool) -> usize {
    let key = if bank { BANK_KEY } else { CASH_KEY };
    ini_read(&cheats_ini(target)).iter().find(|(k, _)| k == key).and_then(|(_, v)| v.split('|').next()?.parse().ok()).unwrap_or(0)
}

pub fn set_cheat_amount(target: &Path, bank: bool, i: usize) {
    let (key, steps): (&str, &[i64]) = if bank { (BANK_KEY, &BANK_STEPS) } else { (CASH_KEY, &CASH_STEPS) };
    let Some(&a) = steps.get(i) else { return };
    ini_set(&cheats_ini(target), &[(key, format!("{i}|{}", money(a))), ("experimental", "1".to_owned())]);
}

/// Kerosene's data beside it in the engine's mods folder (catalogues, pictures): Sunline's copy over it,
/// its own files (settings, saved outfits...) left alone; and no update check (Sunline downloads only its
/// own things).
fn place_cheats_data(target: &Path) {
    // (A copy keeps the file's time: one that was updated has another, also when its size is the same.)
    fn state(p: &Path) -> Option<(u64, std::time::SystemTime)> {
        p.metadata().ok().and_then(|m| Some((m.len(), m.modified().ok()?)))
    }
    fn copy_tree(from: &Path, to: &Path) {
        let _ = std::fs::create_dir_all(to);
        for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
            let (f, t) = (e.path(), to.join(e.file_name()));
            if f.is_dir() {
                copy_tree(&f, &t);
            } else if state(&t) != state(&f) {
                let _ = std::fs::copy(&f, &t);
            }
        }
    }
    // Sunline's own theme for the menu: chosen once, when it first arrives (a theme picked later in the game stays).
    let new_theme = !target.join("Kerosene").join("themes").join("sunline.ini").is_file();
    copy_tree(&home().join(CHEATS).join("Kerosene"), &target.join("Kerosene"));
    ini_set(&cheats_ini(target), &[("update_check", "0".to_owned()), ("remember_options", "1".to_owned())]);
    if new_theme && target.join("Kerosene").join("themes").join("sunline.ini").is_file() {
        ini_set(&cheats_ini(target), &[("theme_file", "sunline.ini".to_owned()), ("holiday_2026", "1".to_owned())]);
    }
}

/// The cheat menu's language follows Sunline's: Arabic gives ar-SA; English puts back English only if it was Arabic.
pub fn cheats_language(target: &Path, arabic: bool) {
    let ini = cheats_ini(target);
    if arabic {
        ini_set(&ini, &[("language", "ar-SA".to_owned())]);
    } else if ini_read(&ini).iter().any(|(k, v)| k == "language" && v == "ar-SA") {
        ini_set(&ini, &[("language", "en-US".to_owned())]);
    }
}

/// A mod: its folder's name (also its name on the page) and its files.
pub struct Mod {
    pub id: String,
    pub files: Vec<PathBuf>,
}

/// Sunline's mods folder, beside Sunline.exe.
pub fn home() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("mods"))).unwrap_or_else(|| PathBuf::from("mods"))
}

fn is_code(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("dll") || e.eq_ignore_ascii_case("asi"))
}

fn is_setting(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["ini", "json", "cfg", "toml", "txt"].iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// The mods in Sunline's mods folder: each folder with a `.dll` or `.asi` in it, Protagonist
/// Swap first, then by name.
pub fn list() -> Vec<Mod> {
    let mut mods: Vec<Mod> = std::fs::read_dir(home())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let files: Vec<PathBuf> = std::fs::read_dir(e.path()).ok()?.flatten().map(|f| f.path()).filter(|p| p.is_file()).collect();
            files.iter().any(|p| is_code(p)).then(|| Mod { id: e.file_name().to_string_lossy().into_owned(), files })
        })
        .collect();
    mods.sort_by_key(|m| ([SWAP, GOALS, SPEEDO, TPFOV].iter().position(|x| *x == m.id).unwrap_or(9), m.id.to_lowercase()));
    mods
}

/// Adds a mod the player picked: its files, and the settings file of the same name beside it, are copied into a folder
/// of its own, named after its .dll or .asi. One already there is replaced. Returns the mod's folder name.
pub fn add(files: &[PathBuf]) -> std::io::Result<String> {
    add_to(&home(), files)
}

fn add_to(home: &Path, files: &[PathBuf]) -> std::io::Result<String> {
    let Some(code) = files.iter().find(|f| is_code(f)) else {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "no .dll or .asi file"));
    };
    let stem = code.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "mod".into());
    let id: String = stem.chars().map(|c| if c.is_alphanumeric() || "-_ .".contains(c) { c } else { '_' }).collect();
    let beside = std::fs::read_dir(code.parent().unwrap_or(Path::new("."))).into_iter().flatten().flatten().map(|e| e.path());
    let own = beside.filter(|p| is_setting(p) && p.file_stem() == code.file_stem());
    let dir = home.join(&id);
    std::fs::create_dir_all(&dir)?;
    for f in files.iter().cloned().chain(own) {
        std::fs::copy(&f, dir.join(f.file_name().unwrap_or_default()))?;
    }
    Ok(id)
}

/// Removes an added mod: its folder goes into Sunline's "old files" (nothing is deleted).
pub fn remove(id: &str) -> std::io::Result<()> {
    to_old_files(&home().join(id), "mods")
}

/// Moves a folder of Sunline's into its "old files", under `kind`, beside any earlier one of that name.
pub(crate) fn to_old_files(from: &Path, kind: &str) -> std::io::Result<()> {
    let id = from.file_name().unwrap_or_default().to_string_lossy();
    let old = home().parent().map(|d| d.join("old files").join(kind)).unwrap_or_else(|| PathBuf::from("old files"));
    std::fs::create_dir_all(&old)?;
    let mut to = old.join(&*id);
    let mut n = 2;
    while to.exists() {
        to = old.join(format!("{id} ({n})"));
        n += 1;
    }
    std::fs::rename(from, to)
}

/// Whether a mod is loaded this time: on, or Protagonist Swap after it was used (it is loaded
/// with `mod = off` then, which gives the leads their own looks back in the save).
fn loaded(id: &str, on: &BTreeMap<String, bool>) -> bool {
    if id == SPEEDO && !on.get(CHEATS).copied().unwrap_or(false) {
        return false;
    }
    on.get(id).copied().unwrap_or(false) || (id == SWAP && home().join(SWAP).join(SWAP_INI).is_file())
}

/// Before Play: takes out of the engine's mods folder what Sunline put there before, then puts in
/// the mods that load this time. Returns the names of the mods put in.
pub fn place(target: &Path, on: &BTreeMap<String, bool>) -> Vec<String> {
    let listed = target.join(PLACED);
    for name in std::fs::read_to_string(&listed).unwrap_or_default().lines().map(str::trim).filter(|n| !n.is_empty()) {
        let _ = std::fs::remove_file(target.join(name));
    }
    let _ = std::fs::remove_file(&listed);
    if loaded(SWAP, on) && home().join(SWAP).is_dir() {
        set_swap(&[("mod", if on.get(SWAP).copied().unwrap_or(false) { "on" } else { "off" })]);
    }
    let mods: Vec<Mod> = list().into_iter().filter(|m| loaded(&m.id, on)).collect();
    if mods.is_empty() {
        return Vec::new();
    }
    if std::fs::create_dir_all(target).is_err() {
        return Vec::new();
    }
    let mut placed = Vec::new();
    let mut names = Vec::new();
    for m in &mods {
        let mut any = false;
        for f in &m.files {
            let Some(name) = f.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            if std::fs::copy(f, target.join(&name)).is_ok() {
                any |= is_code(Path::new(&name));
                placed.push(name);
            }
        }
        if any {
            names.push(m.id.clone());
        }
    }
    let _ = std::fs::write(&listed, placed.join("\r\n"));
    if names.iter().any(|n| n == CHEATS) {
        place_cheats_data(target);
    }
    names
}

/// After the game: the settings files of the mods that were in, back to their folders (a change
/// made in a mod's own menu is kept for the next time, on every engine).
pub fn take_back(target: &Path) {
    let placed = std::fs::read_to_string(target.join(PLACED)).unwrap_or_default();
    let placed: Vec<&str> = placed.lines().map(str::trim).collect();
    for m in list() {
        for f in m.files.iter().filter(|f| is_setting(f)) {
            let Some(name) = f.file_name().and_then(|n| n.to_str()) else { continue };
            let there = target.join(name);
            if placed.contains(&name) && there.is_file() {
                let _ = std::fs::copy(&there, f);
            }
        }
        // A settings file the mod made in the engine's folder this time (its first start).
        if m.id == SWAP && !home().join(SWAP).join(SWAP_INI).is_file() && target.join(SWAP_INI).is_file() && placed.iter().any(|p| p.eq_ignore_ascii_case("protagonist-swap.dll")) {
            let _ = std::fs::copy(target.join(SWAP_INI), home().join(SWAP).join(SWAP_INI));
        }
    }
}

/// The characters Lucia and Jason can be played as from Sunline (the main cast of Protagonist
/// Swap's own lists; everyone else is in its in-game menu): the id in its file, English, Arabic.
pub const LUCIA_AS: [(&str, &str, &str); 6] = [
    ("lucia", "Lucia (herself)", "لوسيا (نفسها)"),
    ("mandy", "Mandy", "ماندي"),
    ("vicki", "Vicki", "فيكي"),
    ("baelux", "Bae-Luxe", "باي-لوكس"),
    ("roxy", "Roxy", "روكسي"),
    ("jason", "Jason", "جيسون"),
];
pub const JASON_AS: [(&str, &str, &str); 7] = [
    ("jason", "Jason (himself)", "جيسون (نفسه)"),
    ("cal", "Cal", "كال"),
    ("boobie", "Boobie", "بوبي"),
    ("drequan", "Dre'Quan", "دريكوان"),
    ("raul", "Raul", "راؤول"),
    ("brian", "Brian", "براين"),
    ("lucia", "Lucia", "لوسيا"),
];

/// A value from Protagonist Swap's settings file (in Sunline's mods folder).
pub fn swap_value(key: &str) -> Option<String> {
    let text = std::fs::read_to_string(home().join(SWAP).join(SWAP_INI)).ok()?;
    text.lines().filter(|l| !l.trim_start().starts_with(';')).find_map(|l| {
        let (k, v) = l.split_once('=')?;
        (k.trim().eq_ignore_ascii_case(key)).then(|| v.trim().to_owned())
    })
}

/// Sets values in Protagonist Swap's settings file, keeping the rest of it (its notes, the
/// values its menu wrote). A character changed here starts at its first look.
pub fn set_swap(values: &[(&str, &str)]) {
    let path = home().join(SWAP).join(SWAP_INI);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut set = |key: &str, value: &str| {
        let line = format!("{key} = {value}");
        match lines.iter().position(|l| !l.trim_start().starts_with(';') && l.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))) {
            Some(i) => lines[i] = line,
            None => lines.push(line),
        }
    };
    for (k, v) in values {
        if (*k == "lucia" || *k == "jason") && swap_value(k).as_deref() != Some(*v) {
            set(&format!("{k}_look"), "0");
        }
        set(k, v);
    }
    let _ = std::fs::create_dir_all(home().join(SWAP));
    let _ = std::fs::write(&path, lines.join("\r\n") + "\r\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_of_the_players_comes_with_its_files() {
        let root = std::env::temp_dir().join(format!("sunline-add-mod-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (from, home) = (root.join("from"), root.join("mods"));
        std::fs::create_dir_all(&from).unwrap();
        for f in ["cool.asi", "cool.ini", "names.json", "other.ini"] {
            std::fs::write(from.join(f), f).unwrap();
        }
        assert_eq!(add_to(&home, &[from.join("names.json"), from.join("cool.asi")]).unwrap(), "cool");
        let mut got: Vec<String> = std::fs::read_dir(home.join("cool")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        got.sort();
        assert_eq!(got, ["cool.asi", "cool.ini", "names.json"]);
        assert_eq!(add_to(&home, &[from.join("cool.ini")]).unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_set_of_cheats_is_written_and_seen() {
        let dir = std::env::temp_dir().join(format!("sunline-cheats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let is = |set| {
            let on = cheats_on(&dir);
            cheat_set_on(set, |k| on.contains(k))
        };
        assert!(is(CheatSet::Off));
        set_cheats(&dir, &[(CHEATS_MONEY[0].key, true)]);
        choose_cheat_set(&dir, CheatSet::Story);
        assert!(is(CheatSet::Story) && !is(CheatSet::Chaos) && !is(CheatSet::Off));
        assert_eq!(cheats_on(&dir).len(), 4, "stamina, fuel, ammo, and the cash lock left as it was");
        choose_cheat_set(&dir, CheatSet::Chaos);
        assert!(is(CheatSet::Chaos) && !cheats_on(&dir).contains(CHEATS_POLICE[0].key));
        choose_cheat_set(&dir, CheatSet::Off);
        assert!(is(CheatSet::Off) && cheats_on(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_speedometer_needs_the_cheats() {
        let mut on = BTreeMap::from([(SPEEDO.to_owned(), true), (GOALS.to_owned(), true)]);
        assert!(!loaded(SPEEDO, &on) && loaded(GOALS, &on));
        on.insert(CHEATS.to_owned(), true);
        assert!(loaded(SPEEDO, &on));
    }

    #[test]
    fn code_and_settings_are_told_apart() {
        assert!(is_code(Path::new("a.DLL")) && is_code(Path::new("b.asi")) && !is_code(Path::new("c.ini")));
        assert!(is_setting(Path::new("protagonist-swap.ini")) && !is_setting(Path::new("x.dll")));
    }
}
