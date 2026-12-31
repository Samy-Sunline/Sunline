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
/// A cheat of the Cheats page: a row of Kerosene's menu, kept by its "Remember Options" in its settings.ini, which it puts
/// back by itself 5 s after the player is in control.
pub struct Cheat {
    /// The row in Kerosene: its page and its name.
    pub key: &'static str,
    /// Its names, as the menu in the game writes it.
    pub en: &'static str,
    pub ar: &'static str,
    /// What it does.
    pub about: (&'static str, &'static str),
    /// More than on and off: what Kerosene writes for each value, and its names. The first is off.
    pub values: &'static [(&'static str, &'static str, &'static str)],
    /// Its value in the "Easy story" set (comfort, with the danger left in) and in Chaos.
    story: usize,
    chaos: usize,
}

const fn cheat(key: &'static str, en: &'static str, ar: &'static str, about: (&'static str, &'static str), story: usize, chaos: usize) -> Cheat {
    Cheat { key, en, ar, about, values: &[("0", "Off", ""), ("1", "On", "")], story, chaos }
}

pub const GOD: &str = "player.God Mode";
pub const HEAL: &str = "player.Fast Health Regeneration";
pub const POLICE: &str = "player.Police Ignore You";
pub const EVERYONE: &str = "player.Everyone Ignores You";
/// The jump is two rows of the menu: its switch, and how high.
const JUMP: &str = "player.Super Jump";
const JUMP_HEIGHT: &str = "player.Jump Height";

pub const CHEATS_PLAYER: [Cheat; 10] = [
    cheat(GOD, "God Mode", "God Mode", ("Nothing hurts you, and you never die.", "لا يؤذيك شيء، ولا تموت."), 0, 1),
    cheat(HEAL, "Fast healing", "تعافٍ سريع", ("Your health fills up in about 13 seconds after the last hit.", "تمتلئ صحتك في نحو 13 ثانية إذا لم تُصب من جديد."), 0, 0),
    cheat("player.Unlimited Stamina", "Unlimited stamina", "ركض بلا تعب", ("You sprint and never stop to breathe.", "تركض ولا تقف لتلتقط أنفاسك."), 1, 1),
    cheat("player.Unlimited Focus", "Unlimited Focus", "تركيز لا ينتهي", ("Slow motion while aiming never runs out, once the story has given it to you.", "بطء الوقت عند التصويب لا ينفد. يعمل بعد أن تمنحك القصة هذه القدرة."), 0, 1),
    cheat("player.No Ragdoll", "No Ragdoll", "لا يسقط أرضًا", ("You stay on your feet when hit, explosions included.", "تبقى واقفًا عند الإصابة، حتى من الانفجارات."), 0, 1),
    cheat("player.Never Hungry", "Never hungry", "لا يجوع", ("You stay fed, and eating does not add weight.", "تبقى شبعان، ولا يزيد وزنك من الأكل."), 1, 1),
    cheat("player.Infinite Consumables", "Endless consumables", "مستهلكات لا تنتهي", ("Adrenaline, cigarettes and the like come back as you use them.", "ما تستخدمه من الأدرينالين والسجائر وأمثالها يعود إليك."), 0, 1),
    cheat("sandbox.Super Punch", "Super Punch", "لكمة خارقة", ("Your punches send people and cars flying.", "لكمتك تطيّر الناس والسيارات."), 0, 1),
    Cheat {
        key: "player.Run Speed",
        en: "Run speed",
        ar: "سرعة الجري",
        about: ("×2 is a fast sprint, ×5 keeps up with traffic.", "\u{200E}×2 ركض سريع، و\u{200E}×5 يلحق بالسيارات."),
        values: &[("1.0000", "Normal", "عادية"), ("1.5000", "×1.5", "\u{200E}×1.5"), ("2.0000", "×2", "\u{200E}×2"), ("3.0000", "×3", "\u{200E}×3"), ("5.0000", "×5", "\u{200E}×5")],
        story: 0,
        chaos: 2,
    },
    Cheat {
        key: JUMP,
        en: "Super Jump",
        ar: "قفزة عالية",
        about: ("Pick a height: 10 m clears a house. Neither the jump nor the landing hurts.", "اختر الارتفاع: 10 أمتار تتجاوز بيتًا. لا تؤذيك القفزة ولا الهبوط."),
        values: &[("", "Off", "بدون"), ("5.0000", "5 m", "5 م"), ("10.0000", "10 m", "10 م"), ("20.0000", "20 m", "20 م"), ("50.0000", "50 m", "50 م")],
        story: 0,
        chaos: 2,
    },
];
pub const CHEATS_VEHICLE: [Cheat; 6] = [
    cheat("vehicle_options.Infinite Fuel", "Infinite fuel", "بنزين لا ينتهي", ("The tank stays full in anything you drive.", "الخزان ممتلئ في أي مركبة تركبها."), 1, 1),
    cheat("vehicle_options.Indestructible", "Indestructible", "لا تتضرر", ("Your vehicle takes no damage and its tyres never burst.", "لا تتضرر مركبتك، ولا تنفجر إطاراتها."), 0, 1),
    cheat("vehicle_options.Auto Repair", "Auto Repair", "تصليح تلقائي", ("It is repaired as soon as it is hit. With Indestructible, dents go too.", "تُصلَّح فور تضررها. ومع «لا تتضرر» تختفي الانبعاجات أيضًا."), 0, 1),
    cheat(NITROUS, "Unlimited nitrous", "نيترو لا ينتهي", ("Cars without nitrous get it too.", "يُضاف النيترو حتى إلى سيارة ليس فيها."), 0, 1),
    cheat("player.No Vehicle Ejection", "Stay on the bike", "لا يسقط من الدراجة", ("You stay on in a crash, and get off when you like.", "تبقى على الدراجة في الحوادث، وتنزل منها متى شئت."), 0, 1),
    Cheat {
        key: "vehicle_options.Engine Power",
        en: "Engine power",
        ar: "قوة المحرك",
        about: ("More power for anything you drive. Above ×3 it is hard to steer.", "تزيد قوة أي مركبة تقودها. ما فوق \u{200E}×3 صعب التحكم."),
        values: &[("0|x1 (stock)", "Normal", "عادية"), ("1|x1.5", "×1.5", "\u{200E}×1.5"), ("2|x2", "×2", "\u{200E}×2"), ("3|x3", "×3", "\u{200E}×3"), ("4|x5", "×5", "\u{200E}×5"), ("5|x10", "×10", "\u{200E}×10")],
        story: 0,
        chaos: 2,
    },
];
pub const CHEATS_POLICE: [Cheat; 3] = [
    cheat("wanted.Never Wanted", "Never Wanted", "لا مطلوبية", ("Your stars stay at zero, whatever you do.", "تبقى نجومك صفرًا مهما فعلت."), 0, 0),
    cheat(POLICE, "Police ignore you", "الشرطة تتجاهلك", ("The police do not chase you or fight back.", "لا تلاحقك الشرطة ولا ترد عليك."), 0, 0),
    cheat(EVERYONE, "Everyone ignores you", "الكل يتجاهلك", ("Nobody reacts to you. Turn it off if a mission stops moving.", "لا يرد عليك أحد. أطفئه إن توقفت مهمة عن التقدم."), 0, 0),
];
pub const CHEATS_WEAPONS: [Cheat; 6] = [
    cheat("ammo.Infinite Ammo", "Infinite ammo", "ذخيرة لا تنتهي", ("The weapon in your hands stays full.", "السلاح الذي بيدك ممتلئ دائمًا."), 1, 1),
    cheat("ammo.No Reload", "No reload", "بلا إعادة تعبئة", ("You fire without a pause: the magazine never empties.", "تطلق دون توقف، فالمخزن لا يفرغ."), 0, 1),
    cheat("gun_modes.No Recoil", "No Recoil", "بلا ارتداد", ("Your aim does not climb. Others with the same gun get it too.", "لا يرتفع التصويب وأنت تطلق. ويسري على من يحمل السلاح نفسه."), 0, 1),
    cheat("gun_modes.No Spread", "No Spread", "بلا تشتت", ("Bullets go where you aim. Others with the same gun get it too.", "تصيب الطلقات مكان التصويب. ويسري على من يحمل السلاح نفسه."), 0, 1),
    cheat("gun_modes.One-Hit Kills", "One-hit kills", "قتل بطلقة واحدة", ("Anyone you shoot dies at once.", "يموت من تصيبه بأول طلقة."), 0, 1),
    Cheat {
        key: "gun_modes.Impact Effect",
        en: "Bullets",
        ar: "الطلقات",
        about: ("What happens where they land: Teleport takes you there, Force throws, Delete removes.", "ما يحدث حيث تصيب: «تنقلك» إلى هناك، و«تدفع» ما أصابته، و«تخفي» تحذفه."),
        values: &[("0|Off", "Normal", "عادية"), ("1|Explosive", "Explosive", "متفجرة"), ("2|Incendiary", "Incendiary", "حارقة"), ("3|Teleport Gun", "Teleport", "تنقلك"), ("5|Force Gun", "Force", "تدفع"), ("4|Delete Gun", "Delete", "تخفي")],
        story: 0,
        chaos: 0,
    },
];
/// The ready sets leave these as they are.
pub const CHEATS_MONEY: [Cheat; 3] = [
    cheat("Cash & Bank.Lock Cash", "Lock Cash", "الكاش لا ينقص", ("It stays as it is: what you spend comes back, what you earn is not added.", "يبقى كما هو: ما تصرفه يعود، وما تكسبه لا يُضاف."), 0, 0),
    cheat("Cash & Bank.Lock BuckMe", "Lock BuckMe", "البنك لا ينقص", ("What you spend comes back, and what you earn is added.", "ما تصرفه يعود، وما تكسبه يُضاف."), 0, 0),
    cheat("sandbox.Money Gun", "Money Gun", "مسدس المال", ("Every shot drops cash where it lands: pick it up.", "كل طلقة تُسقط كاشًا حيث تصيب، فالتقطه."), 0, 0),
];
const NITROUS: &str = "vehicle_mods.Unlimited Nitrous";

pub fn all_cheats() -> impl Iterator<Item = &'static Cheat> {
    CHEATS_PLAYER.iter().chain(&CHEATS_VEHICLE).chain(&CHEATS_POLICE).chain(&CHEATS_WEAPONS).chain(&CHEATS_MONEY)
}

/// The sets on the page.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CheatSet {
    Off,
    Story,
    Chaos,
}

/// What a set makes of the cheats it touches. Chaos: every power, with the police and the people as they are.
fn cheat_set(set: CheatSet) -> impl Iterator<Item = (&'static Cheat, usize)> {
    all_cheats().filter(move |c| set == CheatSet::Off || !CHEATS_MONEY.iter().any(|m| m.key == c.key)).map(move |c| (c, match set {
        CheatSet::Off => 0,
        CheatSet::Story => c.story,
        CheatSet::Chaos => c.chaos,
    }))
}

/// The cheats as Kerosene's settings of an engine's mods folder have them.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Cheats(BTreeMap<String, String>);

impl Cheats {
    pub fn read(target: &Path) -> Cheats {
        Cheats(ini_read(&cheats_ini(target)).into_iter().filter_map(|(k, v)| Some((k.strip_prefix("remember.")?.to_owned(), v))).collect())
    }

    /// What a cheat is at: its value's place, or (chosen inside the game) one that is not among the page's.
    pub fn at(&self, c: &Cheat) -> Result<usize, String> {
        // A list is written as "place|name", a number as "1.5000".
        let number = |v: &str| v.split('|').next().and_then(|n| n.parse::<f32>().ok());
        let of = |key: &str| self.0.get(key).map(String::as_str);
        let now = if c.key == JUMP {
            if of(JUMP) != Some("1") {
                return Ok(0);
            }
            of(JUMP_HEIGHT).unwrap_or(c.values[1].0)
        } else {
            of(c.key).unwrap_or(c.values[0].0)
        };
        let Some(n) = number(now) else { return Ok(0) };
        c.values.iter().position(|v| number(v.0) == Some(n)).ok_or_else(|| match now.split_once('|') {
            Some((_, name)) => name.replace('x', "×"),
            None if c.key == JUMP => format!("{n} m"),
            None => format!("×{n}"),
        })
    }

    pub fn on(&self, c: &Cheat) -> bool {
        self.at(c) != Ok(0)
    }

    /// Whether the cheats are as `set` makes them.
    pub fn is(&self, set: CheatSet) -> bool {
        cheat_set(set).all(|(c, v)| self.at(c) == Ok(v))
    }
}

/// Sets cheats to one of their values. (The game is closed: Kerosene writes the file while it runs.)
pub fn set_cheats(target: &Path, cheats: impl IntoIterator<Item = (&'static Cheat, usize)>) {
    let mut out: Vec<(String, String)> = Vec::new();
    for (c, at) in cheats {
        let Some(v) = c.values.get(at) else { continue };
        if c.key == JUMP {
            out.push((format!("remember.{JUMP}"), if at > 0 { "1" } else { "0" }.to_owned()));
            if at > 0 {
                out.push((format!("remember.{JUMP_HEIGHT}"), v.0.to_owned()));
            }
            continue;
        }
        out.push((format!("remember.{}", c.key), v.0.to_owned()));
        // The money and nitrous rows are Kerosene's "experimental" ones: put back only with Experimental Options on.
        if at > 0 && (c.key.starts_with("Cash & Bank") || c.key == NITROUS) {
            out.push(("experimental".to_owned(), "1".to_owned()));
        }
    }
    ini_set(&cheats_ini(target), &out.iter().map(|(k, v)| (k.as_str(), v.clone())).collect::<Vec<_>>());
}

pub fn choose_cheat_set(target: &Path, set: CheatSet) {
    set_cheats(target, cheat_set(set));
}

/// The cheats as they were, for Undo.
pub fn cheats_back(target: &Path, was: &Cheats) {
    set_cheats(target, all_cheats().filter_map(|c| Some((c, was.at(c).ok()?))));
    // What was chosen inside the game, as it was written.
    let own: Vec<(String, String)> = all_cheats().filter(|c| was.at(c).is_err()).flat_map(|c| if c.key == JUMP { vec![JUMP, JUMP_HEIGHT] } else { vec![c.key] }).filter_map(|k| Some((format!("remember.{k}"), was.0.get(k)?.clone()))).collect();
    ini_set(&cheats_ini(target), &own.iter().map(|(k, v)| (k.as_str(), v.clone())).collect::<Vec<_>>());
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
        let now = || Cheats::read(&dir);
        let on = || all_cheats().filter(|c| now().on(c)).map(|c| c.key).collect::<Vec<_>>();
        assert!(now().is(CheatSet::Off) && !now().is(CheatSet::Story));
        set_cheats(&dir, [(&CHEATS_MONEY[0], 1)]);
        choose_cheat_set(&dir, CheatSet::Story);
        assert!(now().is(CheatSet::Story) && !now().is(CheatSet::Chaos) && !now().is(CheatSet::Off));
        assert_eq!(on().len(), 5, "stamina, hunger, fuel, ammo, and the cash lock left as it was");
        let before = now();
        choose_cheat_set(&dir, CheatSet::Chaos);
        assert!(now().is(CheatSet::Chaos) && !on().contains(&POLICE) && on().contains(&CHEATS_MONEY[0].key));
        cheats_back(&dir, &before);
        assert!(now().is(CheatSet::Story) && on().len() == 5);
        choose_cheat_set(&dir, CheatSet::Off);
        assert!(now().is(CheatSet::Off) && on().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Values other than on and off, those written before this page had them, and those chosen in the game's own menu.
    #[test]
    fn a_cheats_value_is_read_as_the_game_wrote_it() {
        let of = |key: &str| all_cheats().find(|c| c.key == key).unwrap();
        let kv = |pairs: &[(&str, &str)]| Cheats(pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect());
        let (jump, power, speed) = (of(JUMP), of("vehicle_options.Engine Power"), of("player.Run Speed"));
        assert_eq!(kv(&[(JUMP, "1")]).at(jump), Ok(1));
        assert_eq!(kv(&[(JUMP, "1"), (JUMP_HEIGHT, "20.0000")]).at(jump), Ok(3));
        assert_eq!(kv(&[(JUMP, "0"), (JUMP_HEIGHT, "20.0000")]).at(jump), Ok(0));
        assert_eq!(kv(&[(JUMP, "1"), (JUMP_HEIGHT, "12.0000")]).at(jump), Err("12 m".to_owned()));
        assert_eq!(kv(&[(power.key, "2|x2")]).at(power), Ok(2));
        assert_eq!(kv(&[(power.key, "6|x25")]).at(power), Err("×25".to_owned()));
        assert_eq!((kv(&[(speed.key, "1.5000")]).at(speed), kv(&[(speed.key, "1.2500")]).at(speed)), (Ok(1), Err("×1.25".to_owned())));
        // Undone, a value of the game's own menu is there again.
        let dir = std::env::temp_dir().join(format!("sunline-cheats-own-{}", std::process::id()));
        let own = kv(&[(JUMP, "1"), (JUMP_HEIGHT, "12.0000"), (power.key, "6|x25")]);
        choose_cheat_set(&dir, CheatSet::Chaos);
        cheats_back(&dir, &own);
        assert!(all_cheats().all(|c| Cheats::read(&dir).at(c) == own.at(c)));
        let _ = std::fs::remove_dir_all(&dir);
        // Every key once, and every value written another way.
        let keys: std::collections::BTreeSet<&str> = all_cheats().map(|c| c.key).collect();
        assert_eq!(keys.len(), all_cheats().count());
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
