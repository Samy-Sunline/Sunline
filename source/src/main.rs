// Sunline: a launcher for VIctory builds (personal use).
// Writes into the game folder only when the player asks (the translation, a repair). Settings live next to
// the launcher in launcher.json; logs go to the logs folder chosen below.
#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, RichText, Stroke};
use serde::{Deserialize, Serialize};
mod game_settings;
mod dialect;
mod gamecheck;
mod navigation;
mod arabic;
mod cnf_settings;
mod engine5_settings;
mod engine_settings;
mod dlss5;
mod run;
mod mods;
mod voice;
mod online;
mod steamnet;
use run::*;
mod single;
mod summary;
mod saves;
mod saves_page;
mod hardware;
mod shaders;
mod update;
mod discord;

use game_settings::{BUILT_IN, GAME_ITEMS, PATCHES, S_MODES, SECTIONS};
use navigation::Page;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
enum Build {
    /// Darner (formerly VIctory-NVIDIA) + our fixes: DLSS, Series X 1440p, frame generation.
    Nvidia,
    /// CNF (larp, gamingwithhomie) + our fixes: the graphics heap fed to the card.
    Cnf,
    /// Sunline Engine 5.0 or 4.0 ([`Settings::engine4`] says which), for NVIDIA and AMD Radeon cards (its makers are in THIRD-PARTY-NOTICES.txt).
    /// The names in launcher.json stay as they were, so everyone's settings still read.
    #[serde(rename = "Vodka2", alias = "Vodka")]
    Sunline,
}

impl Build {
    fn is_sunline(self) -> bool {
        self == Build::Sunline
    }

    fn name(self) -> &'static str {
        match self {
            Build::Sunline => ENGINE5,
            Build::Cnf => "Sunline CNF Engine",
            Build::Nvidia => "Sunline Darner Engine",
        }
    }
}

/// Sunline's two engines, in one folder with the same saves, settings, mods and NVIDIA files: the main one, and the
/// one before it.
const ENGINE5: &str = "Sunline Engine 5.0";
const ENGINE4: &str = "Sunline Engine 4.0";

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
enum Gpu {
    Nvidia,
    Amd,
}

/// A named set of graphics choices for both engines.
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
struct Profile {
    game: BTreeMap<String, String>,
    cnf: BTreeMap<String, String>,
    #[serde(rename = "vodka")]
    engine: BTreeMap<String, String>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
struct Settings {
    /// "Play anyway" after [`memory_guard`]'s warning, for this session only.
    #[serde(skip)]
    memory_ack: bool,
    game_exe: String,
    game_dir: String,
    gpu: Gpu,
    setup_done: bool,
    gpu_confirmed: bool,
    logs_dir: String,
    background: String,
    /// The RAM drain (Darner's `soft` trim and our pause drain).
    drain_on: bool,
    drain_mode: game_settings::DrainMode,
    drain_warn: bool,
    /// Minutes between low-RAM notices (5 to 120).
    drain_warn_min: u32,
    /// Minutes a shader cache file stays unasked before it is drained.
    drain_shader_min: u32,
    /// The Arabic translation's videos (1.2 GB) with it.
    arabic_videos: bool,
    /// The engine's own panels in the game (F9, F10, its notices) in Arabic, when Sunline is.
    overlay_arabic: bool,
    /// The engine's other renderer, in its `native` folder: newer, a trial, and with shaders of its own.
    native: bool,
    /// Sunline Engine 4.0 in place of 5.0, the main one.
    engine4: bool,
    /// A dialect in place of the translation in Modern Standard Arabic (dialect.rs); empty: none.
    arabic_dialect: String,
    /// Menus, objectives and help in English, dialogue and phone in Arabic.
    arabic_english_ui: bool,
    /// With the translation in, an engine with no player settings starts in Arabic with the
    /// dialogue subtitles and speaker names on ([`run::arabic_profile`]).
    arabic_start: bool,
    /// "Playing Grand Theft Auto VI" on Discord while the game runs ([`discord`]).
    discord: bool,
    build: Build,
    series_s: bool,
    output: String,
    render_scale: u32,
    port_constants: bool,
    port_descriptors: bool,
    port_cbv: bool,
    port_guard: bool,
    port_journal: bool,
    view_bytes: bool,
    own_upscaler: bool,
    port_copies: bool,
    texture_store: bool,
    texture_store_dir: String,
    lang: String,
    planes: bool,
    safe_paths: bool,
    ambient: f32,
    bvh_miss: bool,
    extra: String,
    /// The Darner repository (its own launcher script is used).
    nv_repo: String,
    /// CNF's checkout (setup-cnf.bat builds it there).
    cnf_repo: String,
    /// CNF's F10 menu choices (`cnf_settings`), written into its settings.ini at Play.
    cnf_game: BTreeMap<String, String>,
    /// CNF and the engine: the game's window hidden while the shaders load, their progress here.
    shaders_first: bool,
    /// Set once "Shaders before the game" has been turned on for this player (Sunline 3.0 b7): from
    /// then on it stays as they choose.
    shaders_first_set: bool,
    /// The Mods page: each mod's folder name, on or off ([`mods`]).
    mods_on: BTreeMap<String, bool>,
    /// Mandy's voice ([`voice`]) at Play, when it is ready.
    voice_on: bool,
    /// VSync for the engines that have it: the engine (LARP_VSYNC) and, as frames that wait for the
    /// screen's refresh (no tearing), Darner (DARNER_TEARING=0). CNF has none.
    vsync: bool,
    /// AMD cards in the engine: the sea's black or pixelated blocks gone with
    /// its promoted bindings off (LARP_PROMOTE_BINDINGS=0).
    amd_water_fix: bool,
    /// The Online page ([`online`]): the name over the player, the server's password, the last
    /// host's address.
    online_name: String,
    online_password: String,
    online_join: String,
    /// The host's choices when this Sunline hosts: story missions (else free roam), the police.
    online_story: bool,
    online_police: bool,
    /// The game's own people and traffic (else players only), how many of each (`online::AMOUNTS`),
    /// and whether everyone sees the same ones.
    online_world: bool,
    online_people: u8,
    online_traffic: u8,
    online_shared: bool,
    /// Players can always hurt each other (else only after /pvp).
    online_pvp: bool,
    /// The whole map without its fog for everyone on the server.
    online_map: bool,
    /// The host's settings shown open on the Online page.
    /// The online save played on: a named one (`online::saves_list`), or "" for a new copy of the
    /// story saves at every start.
    online_save: String,
    /// The server this Play joins, and the host's choices for it (set by the Online page for that
    /// start only).
    #[serde(skip)]
    online_server: String,
    #[serde(skip)]
    online_story_now: bool,
    #[serde(skip)]
    online_police_now: bool,
    /// The engine's folder is beside this one (it comes built in the Sunline zip).
    #[serde(rename = "vodka_repo")]
    engine_repo: String,
    /// The engine's F10 menu choices (`engine_settings`), written into its own settings.ini.
    #[serde(rename = "vodka_game")]
    engine_game: BTreeMap<String, String>,
    /// Graphics profiles the player saved by name.
    profiles: BTreeMap<String, Profile>,
    /// The preset for this PC ([`Preset::for_this_pc`]) was put in once.
    hw_preset_applied: bool,
    /// The preset last put in (the presets page marks it); none after a change by hand.
    preset: Option<Preset>,
    /// Every engine's choices as the chosen preset left them: a change from them is the
    /// player's own ("Custom").
    preset_values: Option<Profile>,
    /// The player's own choices, kept while a preset is tried and put back by "Custom".
    custom: Option<Profile>,
    /// Ray tracing (the presets page's switch), off by default and with Series S.
    rtx: bool,
    nv_cache: String,
    /// DLSS mode: quality, balanced, performance, dlaa, off.
    dlss: String,
    /// DLSS frame generation 2x from the start (RTX 40 or later).
    frame_gen: bool,
    /// The game's F1 menu settings, chosen here before the game starts (`GAME_ITEMS`):
    /// variable -> value, written to `victory-settings.txt` at PLAY.
    game: BTreeMap<String, String>,
    pending_game: BTreeSet<String>,
    /// Our patches switched on or off in Advanced > Patches (`game_settings::PATCHES`); missing: default.
    patches: BTreeMap<String, bool>,
}


impl Default for Settings {
    fn default() -> Self {
        let mut s = Settings {
            memory_ack: false,
            game_exe: String::new(),
            game_dir: String::new(),
            gpu: Gpu::Nvidia,
            setup_done: false,
            gpu_confirmed: false,
            logs_dir: here("logs"),
            background: String::new(),
            drain_on: true,
            drain_mode: game_settings::DrainMode::Both,
            drain_warn: true,
            drain_warn_min: 30,
            drain_shader_min: 10,
            arabic_videos: false,
            overlay_arabic: true,
            native: false,
            engine4: false,
            arabic_dialect: String::new(),
            arabic_start: true,
            discord: true,
            arabic_english_ui: false,
            build: Build::Sunline,
            series_s: true,
            output: "1920x1080".into(),
            render_scale: 67,
            port_constants: false,
            port_descriptors: true,
            port_cbv: false,
            port_guard: true,
            port_journal: false,
            view_bytes: false,
            own_upscaler: false,
            port_copies: true,
            texture_store: false,
            texture_store_dir: here("texture-store"),
            lang: String::new(),
            planes: true,
            safe_paths: true,
            ambient: 0.8,
            bvh_miss: true,
            extra: String::new(),
            nv_repo: here("Darner"),
            cnf_repo: here("CNF"),
            cnf_game: BTreeMap::new(),
            shaders_first: true,
            // false: a settings file from before b7 lacks the key and takes this, so load() turns it on.
            shaders_first_set: false,
            mods_on: BTreeMap::new(),
            voice_on: false,
            vsync: false,
            amd_water_fix: true,
            online_name: String::new(),
            online_password: String::new(),
            online_join: String::new(),
            online_story: false,
            online_police: false,
            online_world: true,
            // As before: shared, and half of them (VI:MP's own number for a shared world).
            online_people: 50,
            online_traffic: 50,
            online_shared: true,
            online_pvp: false,
            online_map: false,
            online_save: String::new(),
            online_server: String::new(),
            online_story_now: false,
            online_police_now: false,
            engine_repo: here("Vodka"),
            engine_game: BTreeMap::new(),
            preset_values: None,
            custom: None,
            profiles: BTreeMap::new(),
            hw_preset_applied: false,
            preset: None,
            rtx: false,
            // Empty: the engine's own shaders folder (shaders::dir).
            nv_cache: String::new(),
            dlss: "performance".into(),
            frame_gen: true,
            game: BTreeMap::new(),
            pending_game: BTreeSet::new(),
            patches: BTreeMap::new(),
        };
        s.recommended();
        s
    }
}

/// The ready sets at the top of the graphics page ([`Settings::apply_preset`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
enum Preset {
    Performance,
    SeriesS,
    SeriesX,
    High,
}

impl Preset {
    /// The preset for this PC: by the card's memory, one lower under 32 GB of RAM.
    fn for_this_pc() -> Preset {
        let hw = hardware::get();
        let vram = hw.vram_gb.unwrap_or(8);
        let ram = hw.ram_gb.unwrap_or(16);
        let by_card = match vram {
            0..=7 => Preset::Performance,
            8..=11 => Preset::SeriesS,
            12..=15 => Preset::SeriesX,
            _ => Preset::High,
        };
        if ram < 16 {
            Preset::Performance
        } else if ram < 32 {
            by_card.lower()
        } else {
            by_card
        }
    }

    /// [`Preset::for_this_pc`] once the PC's background check is done; `None` before (the
    /// window never waits for it).
    fn for_this_pc_ready() -> Option<Preset> {
        (hardware::peek().is_some() && gpu_found().is_some()).then(Preset::for_this_pc)
    }

    fn lower(self) -> Preset {
        match self {
            Preset::High => Preset::SeriesX,
            Preset::SeriesX => Preset::SeriesS,
            _ => Preset::Performance,
        }
    }

    /// Lightest to heaviest: the slider's stops.
    const ALL: [Preset; 4] = [Preset::Performance, Preset::SeriesS, Preset::SeriesX, Preset::High];

    /// A few words on it, for its tile.
    fn short(self) -> (&'static str, &'static str) {
        match self {
            Preset::Performance => ("The lightest, for 6-8 GB", "الأخف، لكروت 6 إلى 8GB"),
            Preset::SeriesS => ("1080p, no ray tracing", "1080p بدون تتبع أشعة"),
            Preset::SeriesX => ("Your screen's size", "بدقة شاشتك"),
            Preset::High => ("Above the console", "أعلى من الجهاز، والأثقل"),
        }
    }

    /// Name and description (English, Arabic).
    fn text(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Preset::SeriesS => ("Series S", "Series S",
                "As the Xbox Series S: the game in its Series S mode with all its own settings, 1920x1080 from 1280x720 with DLSS Quality, frame generation. Ray tracing off.",
                "مثل جهاز Xbox Series S: اللعبة في وضع Series S بكل إعداداتها الأصلية، وصورة 1920x1080 تُرسم من 1280x720 مع DLSS الجودة، وتوليد الإطارات. تتبع الأشعة مطفأ."),
            Preset::SeriesX => ("Series X", "Series X",
                "As the Xbox Series X: the game in its Series X mode with all its own settings, the screen's size with DLSS Quality, frame generation.",
                "مثل جهاز Xbox Series X: اللعبة في وضع Series X بكل إعداداتها الأصلية، وبدقة شاشتك مع DLSS الجودة، وتوليد الإطارات."),
            Preset::Performance => ("Performance", "أداء",
                "For 6-8 GB cards: Series S with DLSS Performance, lighter shadows, fog, reflections, water and trees, fewer people and cars and a shorter draw distance (85%), frame generation.",
                "لكروت 6 إلى 8 غيغابايت: Series S مع DLSS الأداء، وظلال وضباب وانعكاسات وماء وأشجار أخف، ومشاة وسيارات أقل ومسافة رسم أقصر (85%)، وتوليد الإطارات."),
            Preset::High => ("High quality", "جودة عالية",
                "Above the console: Series X at the screen's size with DLSS Quality, higher shadows, lighting, reflections, water, trees and textures, a longer draw distance (125%), frame generation. The heaviest.",
                "أعلى من الجهاز: Series X بدقة شاشتك مع DLSS الجودة، وظلال وإضاءة وانعكاسات وماء وأشجار وخامات أعلى، ومسافة رسم أطول (125%)، وتوليد الإطارات. الأثقل."),
        }
    }
}

/// A CNF or the engine F10 option's value in a preset: every option gets one, so a preset is the
/// whole menu (`default` is the game's own value for that console).

/// The online module's errors in the interface's language (others, from Windows, as they come).
fn online_error(l: &str, e: &str) -> String {
    if e.starts_with("port ") {
        tr(l, e, &format!("المنفذ {} يستخدمه برنامج آخر: أغلقه (كاختبار أونلاين سابق مثلًا)، ثم استضف من جديد.", online::PORT))
    } else if e == "no name" {
        tr(l, "Write a name for the save.", "اكتب اسمًا للحفظ.")
    } else if e == "a save of that name is there" {
        tr(l, "A save of that name is already there.", "يوجد حفظ بهذا الاسم.")
    } else {
        e.to_owned()
    }
}

fn f10_preset_value(preset: Preset, key: &str, values: &[&str], amd: bool, fg_dlss: bool, own_engine: bool) -> String {
    let has = |v: &str| values.contains(&v);
    let pick = |v: &str| if has(v) { v.to_owned() } else { "default".to_owned() };
    let light = preset == Preset::Performance;
    let high = preset == Preset::High;
    match key {
        "resolution" => {
            if matches!(preset, Preset::SeriesS | Preset::Performance) {
                "1920x1080".into()
            } else if own_engine {
                hardware::engine_resolution(hardware::get().screen).into()
            } else {
                hardware::cnf_resolution(hardware::get().screen).into()
            }
        }
        "upscaler" => pick(if amd { "fsr" } else { "dlss" }),
        // DLSS's mode by the output size: Quality up to 1440p, Performance at 4K (Quality there
        // draws 2560x1440 and needs more card than the console's own settings).
        "upscaler_mode" => {
            let wide = matches!(preset, Preset::SeriesX | Preset::High) && {
                let res = if own_engine { hardware::engine_resolution(hardware::get().screen) } else { hardware::cnf_resolution(hardware::get().screen) };
                res.split('x').next().and_then(|w| w.parse::<u32>().ok()).is_some_and(|w| w >= 3840)
            };
            pick(if light || wide { "performance" } else { "quality" })
        }
        "frame_generation" => pick("2x"),
        "frame_generator" => pick(if amd { "fsr" } else if fg_dlss || own_engine { "dlss" } else { "mvfg" }),
        "reflex" => pick(if amd { "default" } else { "on" }),
        "display_mode" => pick("borderless"),
        "draw_scale" => pick(if light { "85%" } else if high { "125%" } else { "100%" }),
        "crowd_density" | "traffic_density" => pick(if light { "85%" } else { "100%" }),
        // The game's own heavy settings: lighter in Performance, higher in High quality.
        "directional_shadow_quality" | "local_shadow_quality" | "world_height_shadow_quality" | "shadow_alpha_shadow_quality"
        | "reflection_quality" | "water_quality" | "particle_quality" | "tree_quality" | "global_illumination_quality"
        | "lighting_quality" | "mirror_quality" => pick(if light { "medium" } else if high { "high" } else { "default" }),
        "volumetrics_quality" | "volumetrics_lighting_quality" => pick(if light { "low" } else if high { "high" } else { "default" }),
        "texture_quality" | "texture_streaming_quality" => pick(if high { "high" } else { "default" }),
        _ => "default".into(),
    }
}

impl Settings {
    /// The set measured best so far on this PC (Ryzen 7 7700X, RTX 4070 Ti, 32 GB).
    /// Quality: the sharpest picture with the best frame rate measured.
    fn recommended(&mut self) {
        self.recommended_classic();
        // Darner + our fixes: DLSS Quality at 2560x1440 (Series X), sharp, no crashes
        // (2026-11-28); the water's dark squares left out.
        self.series_s = false;
        self.game_defaults();
    }

    /// The one set we settled on (2026-11-28): Series X 2560x1440, DLSS Quality, frame generation
    /// 2x on an RTX 40/50 (card-bound: about 33 ms of GPU a frame, 16-19 fps, about twice shown),
    /// the frame rate held at 120, our light estimate. On AMD: Series S, no DLSS.
    fn game_defaults(&mut self) {
        self.game.clear();
        for item in GAME_ITEMS {
            self.game.insert(item.var.into(), item.values[0].0.into());
        }
        let fg = detect_gpu().map(|(_, n)| n.contains("RTX 40") || n.contains("RTX 50")).unwrap_or(false);
        self.game.insert("VICTORY_MENU_FRAMEGEN".into(), if fg { "2" } else { "0" }.into());
        if self.gpu == Gpu::Amd {
            // No DLSS on AMD: the title's own upscaler, which takes the Series S sizes only.
            self.game.insert("VICTORY_MENU_CONSOLE".into(), "series-s".into());
            self.game.insert("VICTORY_MENU_DLSS".into(), "off".into());
            self.game.insert("VICTORY_MENU_FRAMEGEN".into(), "0".into());
        }
        self.sync_game();
    }

    /// A game setting: chosen here, else its first value.
    fn game_value(&self, var: &str) -> String {
        game_settings::value(&self.game, var).to_owned()
    }

    /// The launcher's own fields (console, DLSS, frame generation) from the game settings.
    fn sync_game(&mut self) {
        self.series_s = self.game_value("VICTORY_MENU_CONSOLE") == "series-s";
        self.dlss = self.game_value("VICTORY_MENU_DLSS");
        self.frame_gen = self.game_value("VICTORY_MENU_FRAMEGEN") != "0";
    }

    /// A ready set ([`Preset`]) for every engine at once: Darner's whole F1 menu, CNF's and
    /// the engine's whole F10 menus, and our fixes. Series S turns ray tracing off.
    fn apply_preset(&mut self, preset: Preset) {
        let amd = self.gpu == Gpu::Amd;
        let card = detect_gpu().map(|(_, n)| n).unwrap_or_default();
        let fg_dlss = card.contains("RTX 40") || card.contains("RTX 50");
        // Frame generation everywhere: DLSS on RTX 40/50, FSR 3 2x on older cards, none on AMD.
        let (fg, fg_type) = if amd { ("0", "auto") } else if fg_dlss { ("2", "dlss") } else { ("2", "fsr") };
        let console = |x: bool| if x && !amd { "series-x" } else { "series-s" };
        // The player's own frame generation stays as they set it: the number of frames (when it
        // is on), the generator, Darner's RTX 40 3X mod and the MFG Unlocker. A preset changes
        // the rest of the picture.
        let kept_darner: Vec<(&str, String)> = ["VICTORY_MENU_FRAMEGEN", "VICTORY_MENU_FG_TYPE", "VICTORY_FORCE_MFG_RTX40", "VICTORY_MFG_UNLOCKER"]
            .into_iter()
            .map(|k| (k, self.game_value(k)))
            .filter(|(k, v)| if *k == "VICTORY_MENU_FRAMEGEN" { !matches!(v.as_str(), "" | "0") } else { !v.is_empty() })
            .collect();
        let kept_f10 = |menu: &BTreeMap<String, String>| -> Vec<(String, String)> {
            ["frame_generation", "frame_generator"]
                .into_iter()
                .filter_map(|k| menu.get(k).map(|v| (k.to_owned(), v.clone())))
                .filter(|(k, v)| v != "default" && !(k == "frame_generation" && v == "off"))
                .collect()
        };
        let (kept_cnf, mut kept_engine) = (kept_f10(&self.cnf_game), kept_f10(&self.engine_game));
        // The screen's HDR, the controller and the F9 and F10 panels are the player's, not a preset's.
        for item in engine5_settings::ENGINE5_ITEMS.iter().chain(engine_settings::ENGINE_ITEMS).filter(|i| i.section >= 9) {
            if let Some(v) = self.engine_game.get(item.key) {
                kept_engine.push((item.key.to_owned(), v.clone()));
            }
        }
        let dlss = |mode: &'static str| if amd { "off" } else { mode };
        // Darner: its whole menu back to its defaults, then the preset's own values.
        self.game_defaults();
        let set: Vec<(&str, &str)> = match preset {
            Preset::Performance => vec![
                ("VICTORY_MENU_CONSOLE", "series-s"), ("VICTORY_MENU_S_RES", "540"), ("VICTORY_MENU_DLSS", dlss("performance")),
                ("VICTORY_AMBIENT", "0.8"), ("VICTORY_AMBIENT_SPECULAR", "1"), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", ""),
                ("VICTORY_MENU_FPS", "120"),
                ("VICTORY_LOD_SCALE", "0.35"), ("VICTORY_LOW_SHADOWS", "1280"), ("VICTORY_LOW_VOLUMETRIC", "1"), ("VICTORY_SMALL_CULL", "2.0"),
                ("VICTORY_VEHICLE_LOD_BIAS", "0.5"), ("VICTORY_TREE_QUALITY", ""), ("VICTORY_GRASS_SHADOWS", "0"), ("VICTORY_SHADOW_EXTRAS", "0"),
            ],
            Preset::SeriesS => vec![
                ("VICTORY_MENU_CONSOLE", "series-s"), ("VICTORY_MENU_S_RES", "720"), ("VICTORY_MENU_DLSS", dlss("quality")),
                ("VICTORY_AMBIENT", "1"), ("VICTORY_AMBIENT_SPECULAR", "1"), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", ""),
                ("VICTORY_MENU_FPS", "120"),
                ("VICTORY_LOD_SCALE", ""), ("VICTORY_LOW_SHADOWS", ""), ("VICTORY_LOW_VOLUMETRIC", ""), ("VICTORY_SMALL_CULL", ""),
                ("VICTORY_VEHICLE_LOD_BIAS", ""), ("VICTORY_TREE_QUALITY", ""), ("VICTORY_GRASS_SHADOWS", ""), ("VICTORY_SHADOW_EXTRAS", ""),
            ],
            Preset::SeriesX => vec![
                ("VICTORY_MENU_CONSOLE", console(true)), ("VICTORY_MENU_RES", "1440"), ("VICTORY_MENU_S_RES", "720"),
                ("VICTORY_MENU_DLSS", dlss("quality")),
                ("VICTORY_AMBIENT", "1"), ("VICTORY_AMBIENT_SPECULAR", "1"), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", ""),
                ("VICTORY_MENU_FPS", "120"),
                ("VICTORY_LOD_SCALE", ""), ("VICTORY_LOW_SHADOWS", ""), ("VICTORY_LOW_VOLUMETRIC", ""), ("VICTORY_SMALL_CULL", ""),
                ("VICTORY_VEHICLE_LOD_BIAS", ""), ("VICTORY_TREE_QUALITY", ""), ("VICTORY_GRASS_SHADOWS", ""), ("VICTORY_SHADOW_EXTRAS", ""),
            ],
            Preset::High => vec![
                ("VICTORY_MENU_CONSOLE", console(true)), ("VICTORY_MENU_RES", "1440"), ("VICTORY_MENU_S_RES", "1080"),
                ("VICTORY_MENU_DLSS", dlss("quality")),
                ("VICTORY_AMBIENT", "1"), ("VICTORY_AMBIENT_SPECULAR", "1"), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", "1"),
                ("VICTORY_MENU_FPS", "120"),
                ("VICTORY_LOD_SCALE", "1.0"), ("VICTORY_LOW_SHADOWS", "2048"), ("VICTORY_LOW_VOLUMETRIC", ""), ("VICTORY_SMALL_CULL", ""),
                ("VICTORY_VEHICLE_LOD_BIAS", ""), ("VICTORY_TREE_QUALITY", "ultra"), ("VICTORY_GRASS_SHADOWS", ""), ("VICTORY_SHADOW_EXTRAS", ""),
            ],
        };
        for (key, value) in set.into_iter().chain([
            ("VICTORY_MENU_FRAMEGEN", fg), ("VICTORY_MENU_FG_TYPE", fg_type), ("VICTORY_BVH_BUILDER", ""),
            ("VICTORY_DLSS_PRESET", "auto"), ("VICTORY_REFLEX", if amd { "" } else { "on" }),
        ]) {
            self.game.insert(key.into(), value.into());
        }
        self.pending_game.extend(GAME_ITEMS.iter().map(|item| item.var.to_owned()));
        // CNF and the engine: every option of their F10 menus.
        for (own_engine, items) in [(false, cnf_settings::CNF_ITEMS), (true, engine_settings::ENGINE_ITEMS)] {
            let mut menu = BTreeMap::new();
            for item in items {
                let values: Vec<&str> = item.values.iter().map(|v| v.0).collect();
                menu.insert(item.key.to_owned(), f10_preset_value(preset, item.key, &values, amd, fg_dlss, own_engine));
            }
            if own_engine {
                self.engine_game = menu;
            } else {
                self.cnf_game = menu;
            }
        }
        for (key, value) in kept_darner {
            self.game.insert(key.into(), value);
        }
        self.cnf_game.extend(kept_cnf);
        self.engine_game.extend(kept_engine);
        for (key, on) in [("gray_stand_in", preset == Preset::Performance), ("steady_vram", true), ("present_sent", true), ("skip_intro", true), ("ring_guard", true), ("submit_split", false)] {
            self.patches.insert(key.into(), on);
        }
        // Ray tracing off with Series S only: every other preset turns it on. A Radeon RX 6000
        // (RDNA 2) keeps it off too: its ray tracing is too slow for this game.
        self.rtx = preset != Preset::SeriesS && !(amd && card.contains("RX 6"));
        self.preset = Some(preset);
        self.apply_rtx();
        // NVIDIA's Ray Reconstruction is not the console's: High only.
        if preset != Preset::High {
            self.engine_game.insert("ray_reconstruction".into(), "off".into());
        }
        self.sync_game();
        self.preset_values = Some(self.current_values());
    }

    fn current_values(&self) -> Profile {
        Profile { game: self.game.clone(), cnf: self.cnf_game.clone(), engine: self.engine_game.clone() }
    }

    /// A change from the chosen preset makes the choices the player's own ("Custom"); they are
    /// kept in `custom` as they change.
    fn track_custom(&mut self) {
        // Settings from before the slider name a preset without its values: what is there now
        // may not be it, so it counts as the player's own.
        if self.preset.is_some() && self.preset_values.is_none() {
            self.preset = None;
        }
        if let Some(v) = &self.preset_values {
            if v.game != self.game || v.cnf != self.cnf_game || v.engine != self.engine_game {
                self.preset = None;
                self.preset_values = None;
            }
        }
        if self.preset.is_none() {
            let same = self.custom.as_ref().is_some_and(|c| c.game == self.game && c.cnf == self.cnf_game && c.engine == self.engine_game);
            if !same {
                self.custom = Some(self.current_values());
            }
        }
    }

    /// Back to the player's own choices.
    fn load_custom(&mut self) {
        if let Some(c) = self.custom.clone() {
            self.game = c.game;
            self.cnf_game = c.cnf;
            self.engine_game = c.engine;
            self.preset = None;
            self.preset_values = None;
            self.pending_game.extend(GAME_ITEMS.iter().map(|item| item.var.to_owned()));
            self.sync_game();
        }
    }

    /// The ray tracing switch, into every engine's menu: Darner's ray tracing (software: the
    /// card's RT cores where it has them), and CNF's and the engine's ray-traced shadows at their
    /// lowest when off (the engine's own rays go off too, at the start: LARP_RT=off).
    fn apply_rtx(&mut self) {
        let on = self.rtx;
        self.game.insert("VICTORY_MENU_RT".into(), if on { "software" } else { "off" }.into());
        self.pending_game.insert("VICTORY_MENU_RT".into());
        self.patches.insert("hw_rt".into(), false);
        for key in ["rt_directional_shadows", "rt_local_shadows", "rt_lod_light_shadows", "rt_dynamic_shadows"] {
            let v = if on { "default" } else { "low" };
            self.cnf_game.insert(key.into(), v.into());
            self.engine_game.insert(key.into(), v.into());
        }
        let rr = if on && self.gpu != Gpu::Amd { "on" } else { "off" };
        self.engine_game.insert("ray_reconstruction".into(), rr.into());
    }

    /// The best set on the 7900XTX builds (before Darner).
    fn recommended_classic(&mut self) {
        // New build (latest VIctory-7900XTX with all Belobug ports): best picture, and with
        // VICTORY_VIEW_BYTES=0 9.8 fps against 5 without it.
        self.series_s = true;
        self.output = "1920x1080".into();
        self.render_scale = 67;
        self.port_constants = false; // off: 13.4-14.5 fps against 9.8 with it, picture as good
        self.port_descriptors = true;
        self.port_cbv = false; // needs patch 1
        self.port_guard = true;
        self.port_journal = true;
        self.view_bytes = false; // their own copies: 13x the new-memory waits, 5 fps
        self.own_upscaler = false; // FSR4: sharper, 13.4-14.5 fps
        self.port_copies = true; // fewer missed texture updates
        self.texture_store = false; // off: made textures flicker (two textures sharing small levels swap)
        self.planes = true; // faces with skin on Series S
        self.safe_paths = true;
        self.ambient = 0.8;
        self.bvh_miss = true;
    }

    /// Built and current: for Darner the build must be of the commit Sunline is made for
    /// (setup-nv.bat and _NV.bat write it to sunline-build.txt after a good build).
    fn build_current(&self) -> bool {
        if !Path::new(&self.victory_exe()).is_file() {
            return false;
        }
        match self.build {
            Build::Nvidia => std::fs::read_to_string(Path::new(self.nv_repo.trim()).join("sunline-build.txt"))
                .map(|t| t.trim() == NV_COMMIT)
                .unwrap_or(false),
            Build::Cnf => std::fs::read_to_string(Path::new(self.cnf_repo.trim()).join("sunline-build.txt"))
                .map(|t| t.trim() == CNF_COMMIT)
                .unwrap_or(false),
            Build::Sunline => {
                let (mark, build) = if self.engine4 { ("sunline-build.txt", run::ENGINE_BUILD) } else { ("sunline-build5.txt", run::ENGINE5_BUILD) };
                std::fs::read_to_string(self.engine_dir().join(mark)).is_ok_and(|t| t.trim() == build)
            }
        }
    }

    /// The game's EXE from its folder. `under`: the game may be in a folder under the chosen one
    /// (a player often picks the one above), which then becomes the chosen one.
    fn find_game(&mut self, under: bool) {
        let mut dir = PathBuf::from(self.game_dir.trim());
        if under {
            if let Some(found) = gamecheck::find(&dir) {
                self.game_dir = found.to_string_lossy().into_owned();
                dir = found;
            }
        }
        self.game_exe = find_exe(&dir).map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    }

    fn ready_to_play(&self) -> bool {
        self.gpu_confirmed
            && !self.game_dir.trim().is_empty()
            && Path::new(self.game_dir.trim()).is_dir()
            && exe_there(&self.game_exe)
            && missing_game_files(&self.game_exe).is_empty()
            && Path::new(&self.victory_exe()).is_file()
            // CNF or the engine from an older patch would run without what Sunline asks of it
            // (the shaders before the game among it).
            && (self.build == Build::Nvidia || self.build_current())
    }

    fn victory_exe(&self) -> String {
        match self.build {
            Build::Nvidia => Path::new(self.nv_repo.trim()).join("target").join("release").join("darner.exe").to_string_lossy().into_owned(),
            Build::Cnf => Path::new(self.cnf_repo.trim()).join("target").join("release").join("larp.exe").to_string_lossy().into_owned(),
            Build::Sunline => self.engine_dir().join("target").join("release").join(if self.engine4 { "vodka.exe" } else { "tequila.exe" }).to_string_lossy().into_owned(),
        }
    }

    /// The main engine, 5.0, is the chosen one.
    fn engine5(&self) -> bool {
        self.build.is_sunline() && !self.engine4
    }

    /// The chosen engine's name.
    fn engine_name(&self) -> &'static str {
        if self.build.is_sunline() && self.engine4 { ENGINE4 } else { self.build.name() }
    }

    /// Native can be played here: its files are there (in 5.0's own EXE, or 4.0's `native` folder), and the card and
    /// Windows are ones it runs on.
    fn native_ready(&self) -> bool {
        let card = gpu_found().flatten().map(|(_, card)| card).unwrap_or_default();
        let exe = PathBuf::from(self.victory_exe());
        let program = if self.engine5() { exe } else { exe.with_file_name("native").join("vodka-native.exe") };
        self.build.is_sunline() && program.is_file() && hardware::native_runs(&card, hardware::windows_build())
    }

    /// The engine's folder. It and its EXE keep their names: moved, the graphics card may build the shaders
    /// again, and the mods know the engine by its EXE's name.
    fn engine_dir(&self) -> PathBuf {
        let v1 = PathBuf::from(self.engine_repo.trim());
        v1.parent().map(|p| p.join("Vodka2")).unwrap_or_else(|| PathBuf::from(here("Vodka2")))
    }

    /// The engine plays on NVIDIA and AMD Radeon cards; the others are built for NVIDIA.
    fn engine_on_this_card(&self, build: Build) -> bool {
        self.gpu != Gpu::Amd || build == Build::Sunline
    }

    /// The F10 options of CNF or the engine, and the player's choices for them.
    fn f10(&self) -> (&'static [cnf_settings::CnfItem], &BTreeMap<String, String>) {
        if self.engine5() {
            (&engine5_settings::ENGINE5_ITEMS, &self.engine_game)
        } else if self.build.is_sunline() {
            (engine_settings::ENGINE_ITEMS, &self.engine_game)
        } else {
            (cnf_settings::CNF_ITEMS, &self.cnf_game)
        }
    }

    /// DLSS 5 beside frames only MFG Unlocker makes: on some PCs the card stops answering then
    /// (its makers' issues #3123, #3756). The page warns, and the engine is told not to pause DLSS 5 for it.
    pub(crate) fn nr_risky(&self) -> bool {
        self.build.is_sunline() && self.gpu != Gpu::Amd && nr_risk(self.f10().1, &gpu_found().flatten().map(|(_, card)| card).unwrap_or_default())
    }

    fn f10_mut(&mut self) -> &mut BTreeMap<String, String> {
        if self.build.is_sunline() {
            &mut self.engine_game
        } else {
            &mut self.cnf_game
        }
    }



    fn file() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("launcher.json")))
            .unwrap_or_else(|| PathBuf::from("launcher.json"))
    }



    /// Choices made on 4.0 that 5.0 has under other names.
    fn carry_names(&mut self) {
        for (old, new) in engine5_settings::RENAMED {
            let Some(v) = self.engine_game.get(*old).filter(|v| *v != "default").cloned() else { continue };
            self.engine_game.entry((*new).to_owned()).or_insert(v);
        }
    }

    fn load() -> Settings {
        let mut s: Settings = std::fs::read_to_string(Self::file()).map(|t| settings_from(&t)).unwrap_or_default();
        s.drain_warn_min = s.drain_warn_min.clamp(5, 120);
        s.drain_shader_min = s.drain_shader_min.clamp(1, 60);
        // "Shaders before the game" on for everyone once (it was off for some): the shaders build
        // with all the workers, the window hidden, instead of slowly under the game.
        if !s.shaders_first_set {
            s.shaders_first = true;
            s.shaders_first_set = true;
        }
        // Darner and CNF are out of Sunline for now (see guide()): who chose them plays Sunline's engine.
        if s.build != Build::Sunline {
            s.build = Build::Sunline;
        }
        s.carry_names();
        s.find_game(false);
        // Old defaults (empty, or VIctory's own folders) move to the Sunline folder.
        if s.game.is_empty() {
            s.game_defaults();
        }
        // VIctory-NVIDIA became Darner: the old folder and cache move to the new ones.
        if s.nv_repo.trim().ends_with(concat!("VIctory", "-NVIDIA")) {
            if let Some(parent) = Path::new(s.nv_repo.trim()).parent() {
                s.nv_repo = parent.join("Darner").to_string_lossy().into_owned();
            }
        }
        // No Darner checkout where the settings say (they were lost): a `Darner` beside
        // Sunline or in a folder above it that has one.
        if !Path::new(s.nv_repo.trim()).join(".git").is_dir() {
            let found = std::env::current_exe()
                .ok()
                .and_then(|e| e.ancestors().skip(1).map(|d| d.join("Darner")).find(|d| d.join(".git").is_dir()));
            if let Some(found) = found {
                s.nv_repo = found.to_string_lossy().into_owned();
            }
        }
        if s.nv_cache.contains("cache-nv") || s.nv_cache.trim().is_empty() {
            s.nv_cache = darner_home().join("cache-sunline").to_string_lossy().into_owned();
        }
        if s.build == Build::Nvidia {
            s.adopt_menu();
        }
        s
    }

    /// The F1 menu's file (`darner-settings.txt` in `%LOCALAPPDATA%\darner`, where darner.exe reads it).
    fn menu_file(&self) -> PathBuf {
        darner_home().join("darner-settings.txt")
    }

    /// What was last chosen in the game's F1 menu shows here too (the menu's file goes over
    /// the script's options, so the two stay the same).
    fn adopt_menu(&mut self) {
        let Ok(text) = std::fs::read_to_string(self.menu_file()) else { return };
        let text = game_settings::keys_to_victory(&text);
        game_settings::adopt(&mut self.game, &self.pending_game, &text);
        self.sync_game();
    }

    fn write_menu(&self) -> std::io::Result<()> {
        let file = self.menu_file();
        let text = match std::fs::read_to_string(&file) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(err) => return Err(err),
        };
        // Only the menu's own choices go into the file (darner.exe drops engine switch lines from it
        // on a new version); our patches and the engine's quality go in as --set at the start.
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = game_settings::keys_to_victory(&text);
        let out = game_settings::render_menu(&self.game, &[], &text);
        game_settings::write_settings_file(&file, &game_settings::keys_to_darner(&out))
    }

    fn save(&self) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        game_settings::write_settings_file(&Self::file(), &text)
    }

}

#[derive(Default)]
struct Progress {
    phase: String,
    done: usize,
    total: usize,
    /// Native's work, step by step: which of how many.
    step: String,
    /// Native could not start here: the engine went on with its usual way of drawing.
    native_off: bool,
    /// What is left of it may be put off to after the game: the file that says so.
    play_now: Option<PathBuf>,
    line: String,
    log: Vec<String>,
    running: bool,
    finished_msg: String,
    failed: bool,
    stopped: bool,
    game_started: bool,
    /// A CNF start: the game counts as started when its window shows after the shaders.
    preload: bool,
    /// [`memory_guard`]'s warning: the start waits for the player's choice in [`App::memory_dialog`].
    memory_warning: Option<String>,
}

/// Each engine's last session: 5.0, 4.0, CNF and Darner.
const SESSION_LOGS: [&str; 4] = ["engine5-run.log", "engine-run.log", "cnf-run.log", "nvidia-run.log"];

struct Shots {
    dir: PathBuf,
    step: usize,
    wait: u32,
    lang: String,
}

struct App {
    /// The icon for our own title bar.
    logo: Option<egui::TextureHandle>,
    /// SUNLINE_SHOTS=<folder>: take a picture of every page in both languages, then close.
    shots: Option<Shots>,
    s: Settings,
    progress: Arc<Mutex<Progress>>,
    child: Arc<Mutex<Option<Child>>>,
    bg: Option<egui::TextureHandle>,
    /// Sunline's own picture for the home page.
    /// When the translation was last looked for in the game folder, and whether it is there.
    arabic_seen: Option<(f64, bool)>,
    bg_loaded_for: String,
    save_error: Option<String>,
    confirm_reset: bool,
    tab: usize,
    page: Page,
    detected: String,
    saved: String,
    /// Sunline minimized itself for the running game (and comes back when it ends).
    hidden_for_game: bool,
    /// The Arabic installer's work, and whether its status was asked this session.
    arabic: Arc<Mutex<arabic::Job>>,
    dialect: Arc<Mutex<dialect::Job>>,
    /// The check of the game's files, and the folder it was last made for.
    files: Arc<Mutex<gamecheck::Job>>,
    files_for: String,
    /// Mandy's voice: its download and preparing.
    voice: Arc<Mutex<voice::Job>>,
    /// The Online page's server, while this Sunline hosts.
    online: Arc<Mutex<online::Host>>,
    online_note: String,
    /// The Online page's tab (0 host, 1 join), the lobby this Sunline is in, a new save's name.
    online_tab: u8,
    lobby: Option<online::Lobby>,
    public: Arc<Mutex<online::PublicList>>,
    /// The public list's search box.
    public_find: String,
    /// Online through Steam: the host's or the joiner's bridge.
    steam: Option<steamnet::Bridge>,
    /// Join through Steam: the lobby starts once the bridge has its local port.
    steam_join: bool,
    new_save: String,
    voice_looked: bool,
    update: update::Job,
    /// The Discord presence's switch while it is shown.
    presence: Option<Arc<std::sync::atomic::AtomicBool>>,
    arabic_asked: bool,
    /// The open page of the graphics settings (`game_settings::SECTIONS`).
    /// The graphics page shows every F1 page (folded) instead of the quick options.
    all_graphics: bool,
    /// The section open in All settings.
    graphics_page: usize,
    /// The search over all the engine's settings.
    option_find: String,
    /// When CNF's settings.ini was last read (F10 writes it while the game runs).
    cnf_seen: Option<std::time::SystemTime>,
    engine_seen: Option<std::time::SystemTime>,
    /// The last session of Darner and of CNF, read again when its log changes.
    sessions: [(Option<std::time::SystemTime>, Option<summary::Summary>); 4],
    /// What the last build press found missing (Git, Rust, C++ tools, dxc, disk space).
    saves: saves_page::Shared,
    gpu_tried: bool,
    shader_sizes: Option<Vec<u64>>,
    shader_delete: Option<usize>,
    profile_name: String,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> App {
        style(&cc.egui_ctx);
        fonts(&cc.egui_ctx);
        let s = Settings::load();
        let page = Page::initial(s.setup_done, s.ready_to_play());
        // The card and the PC's memory and screen are asked of Windows in the background
        // (PowerShell, up to a few seconds) so the window opens at once.
        let repaint = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            detect_gpu();
            hardware::get();
            repaint.request_repaint();
        });
        let logo = {
            let i = icon();
            Some(cc.egui_ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba), egui::TextureOptions::LINEAR))
        };
        App {
            logo,
            shots: std::env::var("SUNLINE_SHOTS").ok().map(|dir| Shots { dir: dir.into(), step: 0, wait: 0, lang: String::new() }),
            s,
            progress: Arc::new(Mutex::new(Progress::default())),
            update: Default::default(),
            presence: None,
            child: Arc::new(Mutex::new(None)),
            bg: None,
            arabic_seen: None,
            bg_loaded_for: String::new(),
            save_error: None,
            confirm_reset: false,
            tab: 3,
            page,
            detected: String::new(),
            saved: String::new(),
            hidden_for_game: false,
            arabic: Arc::new(Mutex::new(arabic::Job::default())),
            dialect: Default::default(),
            files: Arc::new(Mutex::new(gamecheck::Job::default())),
            files_for: String::new(),
            voice: Arc::new(Mutex::new(voice::Job::default())),
            online: Arc::new(Mutex::new(online::Host::default())),
            public: Arc::new(Mutex::new(online::PublicList::Idle)),
            public_find: String::new(),
            steam: None,
            steam_join: false,
            online_note: String::new(),
            online_tab: 0,
            lobby: None,
            new_save: String::new(),
            voice_looked: false,
            arabic_asked: false,
            all_graphics: false,
            graphics_page: 0,
            option_find: String::new(),
            cnf_seen: None,
            engine_seen: None,
            sessions: Default::default(),
            saves: saves_page::open(&cc.egui_ctx),
            gpu_tried: false,
            shader_sizes: None,
            shader_delete: None,
            profile_name: String::new(),
        }
    }

    fn checks(&self) -> Vec<String> {
        let l = &self.s.lang;
        let mut bad = Vec::new();
        if !exe_there(&self.s.game_exe) {
            bad.push(no_exe_text(l));
        }
        if !self.s.game_dir.trim().is_empty() && !Path::new(self.s.game_dir.trim()).is_dir() {
            bad.push(tr(l, "Game folder not found", "لم يُعثر على مجلد اللعبة"));
        }
        let missing = missing_game_files(&self.s.game_exe);
        if !missing.is_empty() {
            bad.push(missing_files_text(l, &missing));
        }
        if !Path::new(&self.s.victory_exe()).is_file() {
            bad.push(tr(l, "VIctory is not built yet", "المحرك غير جاهز بعد"));
        }
        bad
    }

    /// Runs the steps one after another on a thread: warm --used, the game,
    /// warm --used again. Only VIctory's own files and the logs are written.
    fn start(&mut self, mode: &'static str, ctx: egui::Context) {
        if self.s.build != Build::Nvidia {
            self.adopt_f10();
        }
        if self.s.build == Build::Nvidia && mode == "play" {
            self.s.adopt_menu();
            if let Err(err) = self.s.write_menu() {
                *self.progress.lock().unwrap() = Progress {
                    failed: true,
                    finished_msg: tr(&self.s.lang, "Could not save game settings", "تعذّر حفظ إعدادات اللعبة"),
                    line: err.to_string(),
                    ..Default::default()
                };
                return;
            }
            self.s.pending_game.clear();
        }
        if mode == "play" {
            self.s.setup_done |= self.s.ready_to_play();
            self.page = Page::Home;
        }
        let s = self.s.clone();
        let progress = self.progress.clone();
        let slot = self.child.clone();
        let saves = self.saves.clone();
        {
            let mut p = progress.lock().unwrap();
            *p = Progress { running: true, ..Default::default() };
        }
        std::thread::spawn(move || {
            {
                if mode == "play" {
                    match saves_page::before_play(&saves, &s.lang) {
                        Ok(true) => {}
                        // Not started: the player chooses the saves first, or closes the game that has them open.
                        stop => {
                            *progress.lock().unwrap() = Progress { failed: stop.is_err(), finished_msg: stop.err().unwrap_or_default(), ..Default::default() };
                            ctx.request_repaint();
                            return;
                        }
                    }
                }
                let success = if s.build == Build::Nvidia { run_nvidia(&s, mode, &progress, &slot, &ctx) } else { run_cnf(&s, mode, &progress, &slot, &ctx) };
                if mode == "play" {
                    saves_page::after_play(&saves);
                }
                let mut p = progress.lock().unwrap();
                p.running = false;
                p.failed = !success && !p.stopped;
                p.finished_msg = if p.stopped {
                    tr(&s.lang, "Stopped", "تم الإيقاف")
                } else if success {
                    tr(&s.lang, "Session finished", "انتهت الجلسة")
                } else {
                    tr(&s.lang, "The operation failed", "تعذّر إكمال العملية")
                };
                ctx.request_repaint();
                return;
            }
        });
    }

    /// The Cheats page: Kerosene (its full menu in the game: F4) on or off, and the cheats it turns on by
    /// itself at each start.
    fn cheats_card(&mut self, ui: &mut egui::Ui, running: bool) {
        let l = self.s.lang.clone();
        let warn = Color32::from_rgb(255, 190, 120);
        let target = self.s.engine_dir().join("target").join("release").join("mods");
        ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| ui.add_enabled_ui(!running, |ui| {
            page_title(ui, tr(&l, "Cheats", "الغش"), None);
            if !mods::home().join(mods::CHEATS).join("Kerosene.asi").is_file() {
                ui.label(RichText::new(tr(&l, "The cheat files are not in Sunline's mods folder: download Sunline again and extract all of it.", "ملفات الغش غير موجودة في مجلد مودات Sunline: نزّل Sunline من جديد وفك الملف كاملًا.")).color(warn));
                return;
            }
            let rtl = l == "ar";
            let mut on = self.s.mods_on.get(mods::CHEATS).copied().unwrap_or(false);
            let now = mods::cheats_on(&target);
            let groups = [&mods::CHEATS_PLAYER[..], &mods::CHEATS_VEHICLE[..], &mods::CHEATS_POLICE[..], &mods::CHEATS_WEAPONS[..], &mods::CHEATS_MONEY[..]];
            let count = groups.iter().flat_map(|g| g.iter()).filter(|c| now.contains(c.key)).count();
            // The menu itself: on or off, and how many cheats wait for the next start.
            let (state, tint) = if !on {
                (tr(&l, "Off: no cheat goes into the game", "غير مفعّلة، ولن يدخل أي غش إلى اللعبة"), QUIET)
            } else if count == 0 {
                (tr(&l, "On, with no cheat chosen", "مفعّلة، ولم تختر أي غش"), READY_GREEN)
            } else {
                (tr(&l, &format!("Cheats on at the next start: {count}"), &format!("الغش الذي سيعمل عند التشغيل: {count}")), SUNSET_PEACH)
            };
            if banner(ui, &l, Icon::Bolt, tr(&l, "Cheats menu", "قائمة الغش"), state, tint, &mut on) {
                self.s.mods_on.insert(mods::CHEATS.to_owned(), on);
            }
            about(ui, &l, tr_wrap(&l, "In the game, F4 opens it, or L1+R1+L3+R3 on a pad. The cheats start about 5 seconds after you are in control.", "تفتحها داخل اللعبة بـ F4، أو L1+R1+L3+R3 في اليد. يبدأ الغش بعد نحو 5 ثوانٍ من تحكمك بالشخصية.", 60));
            ui.add_space(12.0);
            ui.add_enabled_ui(on, |ui| {
                // Ready sets.
                let title = ui.label(bold(tr(&l, "Ready sets", "أوضاع جاهزة"), 17.0)).rect;
                anchor(ui, HINT_TITLE, title);
                about(ui, &l, tr_wrap(&l, "Easy story: running, fuel and ammo. Chaos: every cheat, with the police after you.", "راحة في القصة: ركض وبنزين وذخيرة. فوضى: كل الغش، والشرطة خلفك.", 60));
                row(ui, &l, |ui| {
                    let third = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
                    for (set, en, ar) in [(mods::CheatSet::Story, "Easy story", "راحة في القصة"), (mods::CheatSet::Chaos, "Chaos", "فوضى"), (mods::CheatSet::Off, "No cheats", "بدون غش")] {
                        if chip(ui, tr(&l, en, ar), mods::cheat_set_on(set, |k| now.contains(k)), third).clicked() {
                            mods::choose_cheat_set(&target, set);
                        }
                    }
                });
                ui.add_space(10.0);
                // The groups, two beside each other.
                let two = |ui: &mut egui::Ui, add: &mut dyn FnMut(&mut egui::Ui, usize)| {
                    let half = (ui.available_width() - 12.0) / 2.0;
                    let dir = if rtl { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), dir, |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        for side in 0..2 {
                            ui.allocate_ui_with_layout(egui::vec2(half, 0.0), egui::Layout::top_down(text_align(&l)), |ui| add(ui, side));
                        }
                    });
                    ui.add_space(6.0);
                };
                for pair in [
                    [(Icon::Person, "Player", "اللاعب", groups[0]), (Icon::Car, "Vehicle", "المركبة", groups[1])],
                    [(Icon::Shield, "Police and people", "الشرطة والناس", groups[2]), (Icon::Target, "Weapons", "السلاح", groups[3])],
                ] {
                    let rows = pair[0].3.len().max(pair[1].3.len());
                    two(ui, &mut |ui, side| {
                        let (icon, en, ar, cheats) = pair[side];
                        let lit = cheats.iter().filter(|c| now.contains(c.key)).count();
                        group_card(ui, &l, icon, tr(&l, en, ar), (lit, cheats.len()), rows as f32 * CHEAT_ROW, |ui| {
                            for c in cheats {
                                cheat_row(ui, &l, &target, c, now.contains(c.key));
                            }
                        });
                    });
                }
                two(ui, &mut |ui, side| {
                    let bank = side == 1;
                    let steps: &[i64] = if bank { &mods::BANK_STEPS } else { &mods::CASH_STEPS };
                    let lock = &mods::CHEATS_MONEY[side];
                    let title = if bank { tr(&l, "Bank (BuckMe)", "البنك (BuckMe)") } else { tr(&l, "Cash", "الكاش") };
                    group_card(ui, &l, Icon::Coin, title, (now.contains(lock.key) as usize, 1), 2.0 * CHEAT_ROW, |ui| {
                        cheat_row(ui, &l, &target, lock, now.contains(lock.key));
                        let i = mods::cheat_amount(&target, bank).min(steps.len() - 1);
                        let mut pick = i;
                        opt_row(ui, &l, opt_name(&l, "Amount", "المبلغ", false), String::new(), |ui| {
                            egui::ComboBox::from_id_salt(("cheat money", bank)).width(130.0).selected_text(mods::money(steps[i])).show_ui(ui, |ui| {
                                for (k, a) in steps.iter().enumerate() {
                                    ui.selectable_value(&mut pick, k, mods::money(*a));
                                }
                            });
                        });
                        if pick != i {
                            mods::set_cheat_amount(&target, bank, pick);
                        }
                    });
                });
                desc_label(ui, &l, tr(&l, "The amount does not come by itself: set it in the game from F4 → Cash & Bank.", "لا يأتي المبلغ وحده: اضبطه داخل اللعبة من F4 ← الكاش والبنك."));
            });
        }));
    }

    /// The Mods page: a card for each mod with its switch, and its options when it has some.
    fn mods_card(&mut self, ui: &mut egui::Ui, running: bool, ctx: &egui::Context) {
        let l = self.s.lang.clone();
        let side = text_align(&l);
        ui.with_layout(egui::Layout::top_down(side), |ui| ui.add_enabled_ui(!running, |ui| {
            page_title(ui, tr(&l, "Mods", "المودات"), None);
            ui.add_space(8.0);
            let mods: Vec<mods::Mod> = mods::list().into_iter().filter(|m| m.id != mods::CHEATS).collect();
            let mut remove: Option<String> = None;
            for m in &mods {
                let (icon, title, line) = match m.id.as_str() {
                    mods::SWAP => (Icon::Person, tr(&l, "Protagonist Swap", "تبديل الشخصية"), tr(&l, "Play as another character. More of them in F5, in the game", "العب بشخصية أخرى، والمزيد في F5 داخل اللعبة")),
                    mods::GOALS => (Icon::Trophy, tr(&l, "Achievements, 100% and map", "الإنجازات وقائمة 100% والخريطة"), tr(&l, "F7 in the game", "F7 داخل اللعبة، بالإنجليزية")),
                    mods::SPEEDO => (Icon::Gauge, tr(&l, "Speedometer", "عدّاد السرعة"), tr(&l, "On screen while you drive. Its options: F4 → Better Speedometer", "يظهر أثناء القيادة، وخياراته في F4 ← Better Speedometer")),
                    mods::TPFOV => (Icon::Camera, tr(&l, "Third-person FOV", "اتساع الكاميرا (FOV)"), tr(&l, "A wider or narrower third-person view", "رؤية أوسع أو أضيق بالمنظور الثالث")),
                    id => (Icon::Puzzle, typed_text(id), tr(&l, "Added by you", "أضفته أنت")),
                };
                let mut on = self.s.mods_on.get(&m.id).copied().unwrap_or(false);
                let was = on;
                let busy = m.id == mods::SWAP && matches!(self.voice.lock().unwrap().stage, voice::Stage::Downloading | voice::Stage::Preparing);
                mod_card(ui, &l, icon, title, line, &mut on, |ui| match m.id.as_str() {
                    mods::SWAP if was => {
                        body_line(ui);
                        self.swap_options(ui);
                        body_line(ui);
                        self.voice_section(ui, ctx);
                    }
                    mods::SWAP => {
                        if ["lucia_was_swapped", "jason_was_swapped"].iter().any(|k| mods::swap_value(k).as_deref() == Some("yes")) {
                            desc_label(ui, &l, tr_wrap(&l, "Turned off for good? Load your save and save again, so the leads get their own looks back.", "عطّلته نهائيًا؟ حمّل حفظك واحفظ من جديد، لتعود لكل شخصية هيئتها.", 80));
                        }
                        if busy {
                            body_line(ui);
                            self.voice_section(ui, ctx);
                        }
                    }
                    mods::TPFOV if was => {
                        body_line(ui);
                        let now = mods::tpfov_scale();
                        let shown = mods::TPFOV_SCALES.iter().find(|c| c.0 == now).map(|c| tr(&l, c.1, c.2)).unwrap_or_else(|| now.clone());
                        opt_row(ui, &l, opt_name(&l, "Width", "الاتساع", false), String::new(), |ui| {
                            egui::ComboBox::from_id_salt("tpfov").selected_text(shown).width(200.0).show_ui(ui, |ui| {
                                for c in mods::TPFOV_SCALES {
                                    if ui.selectable_label(now == c.0, tr(&l, c.1, c.2)).clicked() {
                                        mods::set_tpfov_scale(c.0);
                                    }
                                }
                            });
                        });
                    }
                    mods::SPEEDO if was => {
                        // It comes through the cheats menu.
                        if !self.s.mods_on.get(mods::CHEATS).copied().unwrap_or(false) {
                            body_line(ui);
                            opt_row(ui, &l, warn_name(&l, "Needs the cheats menu on (with no cheat, if you like)", "يحتاج إلى قائمة الغش مفعّلة، حتى بدون أي غش"), String::new(), |ui| {
                                if ui.button(tr(&l, "Turn it on", "فعّلها")).clicked() {
                                    self.s.mods_on.insert(mods::CHEATS.to_owned(), true);
                                }
                            });
                        }
                    }
                    mods::GOALS | mods::SPEEDO | mods::TPFOV => {}
                    _ => {
                        body_line(ui);
                        row(ui, &l, |ui| {
                            if ui.button(tr(&l, "Remove this mod", "إزالة المود")).clicked() {
                                remove = Some(m.id.clone());
                            }
                        });
                    }
                });
                if on != was {
                    self.s.mods_on.insert(m.id.clone(), on);
                }
                ui.add_space(4.0);
            }
            if let Some(id) = remove {
                if mods::remove(&id).is_ok() {
                    self.s.mods_on.remove(&id);
                }
            }
            // Another mod, from the player's own file.
            card(ui, "", |ui| {
                opt_row(ui, &l, opt_name(&l, "Add a mod of your own (.dll or .asi)", "أضف مودًا خاصًا بك (ملف dll أو asi)", false), String::new(), |ui| {
                    if ui.button(tr(&l, "Choose its file…", "اختر الملف…")).clicked() {
                        if let Some(p) = rfd::FileDialog::new().add_filter("Mod", &["dll", "asi"]).pick_file() {
                            if let Ok(id) = mods::add(&p) {
                                self.s.mods_on.entry(id).or_insert(false);
                            }
                        }
                    }
                });
                desc_label(ui, &l, tr(&l, "A mod is a program: add only one from a source you trust.", "المود برنامج، فلا تُضفه إلا من مصدر تثق به."));
            });
        }));
    }

    /// Protagonist Swap's choices: Lucia and Jason beside each other, each with who they become and what they wear.
    fn swap_options(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let half = (ui.available_width() - 36.0) / 2.0;
        let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), dir, |ui| {
            ui.spacing_mut().item_spacing.x = 36.0;
            for (key, en, ar, list, wardrobe, look) in [
                ("lucia", "Lucia plays as", "تصبح لوسيا", &mods::LUCIA_AS[..], "wardrobe", "lucia_look"),
                ("jason", "Jason plays as", "يصبح جيسون", &mods::JASON_AS[..], "jason_wardrobe", "jason_look"),
            ] {
                ui.allocate_ui_with_layout(egui::vec2(half, 0.0), egui::Layout::top_down(text_align(&l)), |ui| {
                    ui.set_width(half);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let now = mods::swap_value(key).unwrap_or_else(|| key.to_owned());
                    let shown = list.iter().find(|c| c.0 == now).map(|c| tr(&l, c.1, c.2)).unwrap_or_else(|| now.clone());
                    opt_row(ui, &l, opt_name(&l, en, ar, false), String::new(), |ui| {
                        egui::ComboBox::from_id_salt(("swap", key)).selected_text(shown).width(190.0).show_ui(ui, |ui| {
                            for c in list {
                                if ui.selectable_label(now == c.0, tr(&l, c.1, c.2)).clicked() {
                                    mods::set_swap(&[(key, c.0)]);
                                }
                            }
                        });
                    });
                    if now == key {
                        return;
                    }
                    // What the character wears: the game's own wardrobe and shops, or one of their outfits.
                    let shop = mods::swap_value(wardrobe).is_none_or(|v| !matches!(v.as_str(), "off" | "0"));
                    let worn = mods::swap_value(look).unwrap_or_else(|| "0".into());
                    let from_game = tr(&l, "Wardrobe and shops", "خزانة اللعبة والمحلات");
                    let own = |n: &str| tr(&l, &format!("Own outfit {n}"), &format!("زيّ الشخصية {n}"));
                    opt_row(ui, &l, opt_name(&l, "Clothes", "الملابس", false), String::new(), |ui| {
                        egui::ComboBox::from_id_salt(("clothes", key)).selected_text(if shop { from_game.clone() } else { own(&worn) }).width(190.0).show_ui(ui, |ui| {
                            if ui.selectable_label(shop, from_game).clicked() {
                                mods::set_swap(&[(wardrobe, "on")]);
                            }
                            // The main cast has nine outfits or more; the rest are in F5.
                            for n in 0..9 {
                                let n = n.to_string();
                                if ui.selectable_label(!shop && worn == n, own(&n)).clicked() {
                                    mods::set_swap(&[(wardrobe, "off"), (look, &n)]);
                                }
                            }
                        });
                    });
                });
            }
        });
    }

    /// Mandy's voice, under Protagonist Swap: download (pause, continue), prepare, then a switch.
    fn voice_section(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let l = self.s.lang.clone();
        if !self.voice_looked {
            self.voice_looked = true;
            voice::look(&self.voice);
        }
        let (stage, done, bytes, made, speed, note, failed) = {
            let j = self.voice.lock().unwrap();
            (j.stage, j.done, j.bytes, j.made_bytes, j.speed, j.note.clone(), j.failed)
        };
        let name = || opt_name(&l, "Mandy's voice (optional)", "صوت ماندي (اختياري)", false);
        let game = self.s.game_exe.clone();
        match stage {
            voice::Stage::Downloading => {
                let f = done as f32 / voice::FILES as f32;
                opt_row(ui, &l, name(), String::new(), |ui| {
                    if ui.button(tr(&l, "⏸ Pause", "⏸ إيقاف مؤقت")).clicked() {
                        voice::stop(&self.voice);
                    }
                });
                ui.add(egui::ProgressBar::new(f).text(format!("{done} / {}  ·  {} MB  ·  {} KB/s", voice::FILES, bytes / 1_000_000, speed / 1000)));
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
            voice::Stage::Preparing => {
                let f = (made as f32 / (voice::ARCHIVES_GB as f32 * 1e9)).min(0.99);
                opt_row(ui, &l, name(), tr_wrap(&l, "If you stop it, it starts from the beginning next time.", "إذا أوقفته، يبدأ من البداية في المرة القادمة.", 60), |ui| {
                    if ui.button(tr(&l, "Stop", "إيقاف")).clicked() {
                        voice::stop(&self.voice);
                    }
                });
                ui.add(egui::ProgressBar::new(f).text(tr(&l, &format!("Preparing the archives: {:.1} / ~{} GB", made as f32 / 1e9, voice::ARCHIVES_GB), &format!("تجهيز الملفات: {:.1} / ~{} غيغابايت", made as f32 / 1e9, voice::ARCHIVES_GB))));
                ctx.request_repaint_after(std::time::Duration::from_millis(500));
            }
            voice::Stage::Ready => {
                opt_row(ui, &l, opt_name(&l, "Mandy's voice", "صوت ماندي", false), String::new(), |ui| {
                    toggle(ui, &mut self.s.voice_on);
                });
                row(ui, &l, |ui| {
                    if ui.small_button(tr(&l, "Prepare again", "تجهيز من جديد")).on_hover_text(tr(&l, "After a new translation of the game", "بعد تحديث تعريب اللعبة")).clicked() {
                        voice::prepare_again(self.voice.clone(), game.clone(), ctx.clone());
                    }
                    if ui.small_button(tr(&l, "Remove the voice", "إزالة الصوت")).clicked() && voice::remove().is_ok() {
                        self.s.voice_on = false;
                        voice::look(&self.voice);
                    }
                });
            }
            voice::Stage::Idle => {
                opt_row(ui, &l, name(), String::new(), |ui| {
                    let (en, ar) = if done == 0 { ("⬇ Download", "⬇ تنزيل") } else if done < voice::FILES { ("▶ Continue", "▶ استكمال") } else { ("Prepare", "تجهيز") };
                    if ui.button(tr(&l, en, ar)).clicked() {
                        if done < voice::FILES {
                            voice::download(self.voice.clone(), game.clone(), ctx.clone());
                        } else {
                            voice::prepare_again(self.voice.clone(), game.clone(), ctx.clone());
                        }
                    }
                    if done > 0 && ui.button(tr(&l, "Cancel and remove", "إلغاء وإزالة")).clicked() && voice::remove().is_ok() {
                        voice::look(&self.voice);
                    }
                });
                if done == 0 {
                    desc_label(ui, &l, tr(&l, &format!("Download {} MB, then {} GB on Sunline's drive", voice::DOWNLOAD_MB, voice::ARCHIVES_GB), &format!("تنزيل {} ميغابايت، ثم {} غيغابايت على قرص Sunline", voice::DOWNLOAD_MB, voice::ARCHIVES_GB)));
                } else {
                    ui.add(egui::ProgressBar::new(done as f32 / voice::FILES as f32).text(format!("{done} / {}", voice::FILES)));
                }
            }
        }
        if !note.is_empty() {
            let c = if failed { Color32::from_rgb(255, 150, 120) } else { Color32::GRAY };
            ui.label(RichText::new(note).color(c));
        }
    }

    /// The Online page: play with friends. On top who you are; then Host or Join, each with the
    /// lobby (who is at the host's address, in the game or not yet); then the online saves.
    fn online_card(&mut self, ui: &mut egui::Ui, running: bool, ctx: &egui::Context) {
        let l = self.s.lang.clone();
        let side = text_align(&l);
        let warn = Color32::from_rgb(255, 150, 120);
        ui.with_layout(egui::Layout::top_down(side), |ui| ui.add_enabled_ui(!running, |ui| {
            page_title(ui, tr(&l, "Online", "الأونلاين"), None);
            ui.add_space(8.0);
            if !online::ready() {
                ui.label(RichText::new(tr(&l, "The online files are not in Sunline's online folder: download Sunline again and extract all of it.", "ملفات الأونلاين غير موجودة في مجلد online الخاص بـSunline: نزّل Sunline من جديد وفك الملف كاملًا.")).color(warn));
                return;
            }
            let (hosting, router, _lan, ended) = {
                let mut h = self.online.lock().unwrap();
                let on = h.running();
                (on, h.router.clone(), h.lan, h.ended.clone())
            };
            let in_lobby = self.lobby.is_some() || self.steam_join;
            // Host, Join or the public servers.
            ui.add_enabled_ui(!hosting && !in_lobby, |ui| {
                let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), dir, |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let third = (ui.available_width() - 20.0) / 3.0;
                    for (tab, icon, title, line) in [
                        (0, Icon::Home, tr(&l, "Host", "استضافة"), tr(&l, "Friends play on your PC", "أصدقاؤك يدخلون عندك")),
                        (1, Icon::People, tr(&l, "Join", "انضمام"), tr(&l, "With a friend's code", "بكود صديقك")),
                        (2, Icon::Letters, tr(&l, "Public servers", "سيرفرات عامة"), tr(&l, "Open to everyone", "مفتوحة للجميع")),
                    ] {
                        if tab_tile(ui, &l, third, icon, title, line, self.online_tab == tab).clicked() {
                            self.online_tab = tab;
                            if tab == 2 && matches!(*self.public.lock().unwrap(), online::PublicList::Idle | online::PublicList::Failed(_)) {
                                online::public_fetch(&self.public, ui.ctx());
                            }
                        }
                    }
                });
            });
            ui.add_space(4.0);
            // Who you are, and the server's password.
            card(ui, "", |ui| {
                ui.add_enabled_ui(!hosting && !in_lobby, |ui| {
                    let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
                    let half = (ui.available_width() - 14.0) / 2.0;
                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), dir, |ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        ui.allocate_ui_with_layout(egui::vec2(half, 0.0), egui::Layout::top_down(side), |ui| {
                            // Letters the game cannot take are left out as they are typed: said under it.
                            let dropped = ui.id().with("name dropped");
                            let mut n = self.s.online_name.clone();
                            if field(ui, &l, &tr(&l, "Your name", "اسمك"), &mut n, &tr(&l, "In English letters", "بالأحرف الإنجليزية"), false, None).0.changed() {
                                self.s.online_name = online::name_chars(&n);
                                let bad = self.s.online_name != n;
                                ui.data_mut(|d| d.insert_temp(dropped, bad));
                            }
                            if ui.data(|d| d.get_temp(dropped)).unwrap_or(false) {
                                ui.label(RichText::new(tr(&l, "English letters and numbers only.", "أحرف إنجليزية وأرقام فقط.")).size(13.5).color(warn));
                            } else if self.s.online_name.trim().is_empty() {
                                ui.label(RichText::new(tr(&l, "Write your name first.", "اكتب اسمك أولًا.")).size(13.5).color(warn));
                            }
                        });
                        ui.allocate_ui_with_layout(egui::vec2(half, 0.0), egui::Layout::top_down(side), |ui| {
                            let shown = ui.id().with("password shown");
                            let show: bool = ui.data(|d| d.get_temp(shown)).unwrap_or(false);
                            let mut p = self.s.online_password.clone();
                            let button = (!p.is_empty()).then(|| if show { tr(&l, "Hide", "إخفاء") } else { tr(&l, "Show", "إظهار") });
                            let (name, empty) = if self.online_tab == 0 {
                                (tr(&l, "Your server's password (optional)", "كلمة سر سيرفرك (اختياري)"), tr(&l, "Empty: open to all", "فارغة: مفتوح للجميع"))
                            } else {
                                (tr(&l, "The server's password", "كلمة سر السيرفر"), tr(&l, "Only if it has one", "إن كانت له كلمة سر"))
                            };
                            let (typed, pressed) = field(ui, &l, &name, &mut p, &empty, !show, button);
                            if typed.changed() {
                                self.s.online_password = online::password_chars(&p);
                            }
                            if pressed {
                                ui.data_mut(|d| d.insert_temp(shown, !show));
                            }
                        });
                    });
                });
            });
            ui.add_space(4.0);
            let named = !self.s.online_name.trim().is_empty();
            let (mut start_host, mut stop_host, mut play_here, mut join, mut leave, mut play_joined) = (false, false, false, false, false, false);
            let mut play_public: Option<String> = None;
            if self.online_tab == 0 {
                if !hosting {
                    card(ui, &tr(&l, "How you play", "طريقة اللعب"), |ui| {
                        row(ui, &l, |ui| {
                            let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                            if chip(ui, tr(&l, "Free roam", "تجول حر"), !self.s.online_story, half).clicked() {
                                self.s.online_story = false;
                            }
                            if chip(ui, tr(&l, "Story missions", "مهام القصة"), self.s.online_story, half).clicked() {
                                self.s.online_story = true;
                            }
                        });
                        desc_label(ui, &l, if self.s.online_story { tr(&l, "Everyone plays their own missions, and you see each other.", "كل لاعب يلعب مهامه وحده، وترون بعضكم.") } else { tr(&l, "Everyone starts at the same place, with no missions.", "يبدأ الجميع في المكان نفسه، بلا مهام.") });
                        body_line(ui);
                        opt_row(ui, &l, opt_name(&l, "People and traffic", "الناس والزحمة", false), String::new(), |ui| {
                            toggle(ui, &mut self.s.online_world);
                        });
                        if self.s.online_world {
                            for (id, en, ar, n) in [("online people", "How many people", "عدد الناس", &mut self.s.online_people), ("online traffic", "How many cars", "عدد السيارات", &mut self.s.online_traffic)] {
                                opt_row(ui, &l, opt_name(&l, en, ar, false), String::new(), |ui| {
                                    let shown = online::AMOUNTS.iter().find(|a| a.0 == *n).map(|a| tr(&l, a.1, a.2)).unwrap_or_else(|| format!("{n}%"));
                                    egui::ComboBox::from_id_salt(id).width(130.0).selected_text(shown).show_ui(ui, |ui| {
                                        for a in online::AMOUNTS {
                                            ui.selectable_value(n, a.0, tr(&l, a.1, a.2));
                                        }
                                    });
                                });
                            }
                            opt_row(ui, &l, opt_name(&l, "The same for everyone", "مشتركة بين الجميع", false), tr_wrap(&l, "Everyone sees the same people, cars and trains; half of them works best. Off: each player has their own, and the others do not see them.", "يرى الجميع الناس والسيارات والقطارات نفسها، والأفضل معها اختيار النصف. عند الإيقاف: لكل لاعب ناسه وسياراته، ولا يراها غيره.", 60), |ui| {
                                toggle(ui, &mut self.s.online_shared);
                            });
                        }
                        if !self.s.online_story {
                            opt_row(ui, &l, opt_name(&l, "Police", "الشرطة", false), String::new(), |ui| {
                                toggle(ui, &mut self.s.online_police);
                            });
                        }
                        opt_row(ui, &l, opt_name(&l, "Fighting open to all", "القتال مفتوح للجميع", false), tr_wrap(&l, "Off: only between players who typed /pvp in the chat.", "عند الإيقاف: فقط بين من كتبوا \u{200E}/pvp في الدردشة.", 60), |ui| {
                            toggle(ui, &mut self.s.online_pvp);
                        });
                        opt_row(ui, &l, opt_name(&l, "Whole map open", "الخريطة مكشوفة كاملة", false), tr_wrap(&l, "No fog on the map for anyone. Off: as each player's save has it. In free roam, M opens the full map.", "بلا ضباب على الخريطة للجميع. عند الإيقاف: كما في حفظ كل لاعب. وفي التجول الحر يفتح زر M الخريطة الكاملة.", 60), |ui| {
                            toggle(ui, &mut self.s.online_map);
                        });
                        body_line(ui);
                        ui.add_space(4.0);
                        row(ui, &l, |ui| {
                            start_host = main_button(ui, named, tr(&l, "Start hosting", "ابدأ الاستضافة"), egui::vec2(190.0, 42.0)).clicked();
                        });
                        desc_label(ui, &l, tr(&l, "If Windows asks about the network, choose Allow.", "إذا سألك ويندوز عن الشبكة، فاختر السماح."));
                        if !ended.is_empty() {
                            ui.label(RichText::new(format!("{} {ended}", tr(&l, "The server stopped:", "توقف السيرفر:"))).color(warn));
                        }
                    });
                } else {
                    card(ui, &tr(&l, "Your server is on", "سيرفرك يعمل"), |ui| {
                        let mut rules = vec![if self.s.online_story { tr(&l, "Story missions", "مهام القصة") } else if self.s.online_police { tr(&l, "Free roam with police", "تجول حر مع الشرطة") } else { tr(&l, "Free roam, no police", "تجول حر بدون شرطة") }];
                        rules.push(online_world_text(&l, self.s.online_world && self.s.online_people + self.s.online_traffic > 0, self.s.online_shared));
                        rules.push(if self.s.online_pvp { tr(&l, "fighting open to all", "القتال مفتوح") } else { tr(&l, "fighting after /pvp", "القتال بعد \u{200E}/pvp") });
                        if self.s.online_map {
                            rules.push(tr(&l, "whole map open", "الخريطة مكشوفة"));
                        }
                        dots(ui, &l, &rules);
                        desc_label(ui, &l, tr(&l, "Friends need the same Sunline version as yours.", "يحتاج أصدقاؤك إلى إصدار Sunline نفسه الذي عندك."));
                        ui.add_space(6.0);
                        let sv = self.steam.as_ref().map(|b| b.view.lock().unwrap().clone()).unwrap_or_default();
                        if !sv.error.is_empty() {
                            ui.label(RichText::new(format!("{} ({})", tr(&l, "Steam is not reachable: open Steam and sign in, then host again.", "تعذّر الوصول إلى Steam: افتح Steam وسجّل الدخول، ثم استضف من جديد."), sv.error)).color(warn));
                        } else if sv.code.is_empty() {
                            row(ui, &l, |ui| {
                                ui.spinner();
                                ui.label(tr(&l, "Connecting to Steam…", "جارٍ الاتصال بـSteam…"));
                            });
                        } else {
                            copy_box(ui, &l, tr(&l, "Send your friends this code (Steam open for everyone)", "أرسل هذا الكود إلى أصدقائك (ويكون Steam مفتوحًا عند الجميع)"), &sv.code);
                        }
                        match &router {
                            online::Router::Idle | online::Router::Asking => {
                                row(ui, &l, |ui| {
                                    ui.spinner();
                                    ui.label(tr(&l, "Asking the router to open the port…", "جارٍ طلب فتح المنفذ من الراوتر…"));
                                });
                            }
                            online::Router::Open(ip) => copy_box(ui, &l, tr(&l, "Or this address, without Steam", "أو هذا العنوان، بدون Steam"), &format!("{ip}:{}", online::PORT)),
                            // No warning when the router does not open the port: the Steam code works without it.
                            online::Router::Shared(_) | online::Router::Closed(_) => {}
                        }
                        if !sv.code.is_empty() {
                            steam_pad_note(ui, &l);
                        }
                        ui.add_space(6.0);
                        row(ui, &l, |ui| {
                            play_here = main_button(ui, true, tr(&l, "Play on my server", "العب على سيرفري"), egui::vec2(200.0, 42.0)).clicked();
                            stop_host = quiet_button(ui, tr(&l, "Stop hosting", "أوقف الاستضافة"), 42.0).clicked();
                        });
                    });
                }
            } else if self.online_tab == 2 {
                let list = self.public.lock().unwrap().clone();
                card(ui, &tr(&l, "Public servers", "سيرفرات عامة"), |ui| {
                    match &list {
                        online::PublicList::Idle | online::PublicList::Loading => {
                            row(ui, &l, |ui| {
                                ui.spinner();
                                ui.label(tr(&l, "Reading the list…", "جارٍ قراءة القائمة…"));
                            });
                        }
                        online::PublicList::Failed(e) => {
                            ui.label(RichText::new(format!("{} ({e})", tr(&l, "The list could not be read.", "تعذّرت قراءة القائمة."))).color(warn));
                        }
                        online::PublicList::Done(servers) => {
                            let people: u64 = servers.iter().map(|s| s.players).sum();
                            let mut refresh = false;
                            row(ui, &l, |ui| {
                                ui.label(RichText::new(tr(&l, &format!("{} servers · {people} playing now", servers.len()), &format!("{} سيرفر · {people} لاعب الآن", servers.len()))).strong().color(SUNSET_PEACH));
                                let other = if l == "ar" { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
                                ui.with_layout(other, |ui| {
                                    refresh = ui.add(egui::Button::new(tr(&l, "⟳ Refresh", "⟳ تحديث")).rounding(8.0)).clicked();
                                });
                            });
                            ui.add_space(4.0);
                            let button = (!self.public_find.is_empty()).then(|| tr(&l, "Clear", "مسح"));
                            if field(ui, &l, "", &mut self.public_find, &tr(&l, "Search by name", "ابحث بالاسم"), false, button).1 {
                                self.public_find.clear();
                            }
                            if servers.iter().any(|s| s.locked) {
                                desc_label(ui, &l, tr(&l, "A 🔒 server: write its password above before you join.", "السيرفر الذي عليه 🔒: اكتب كلمة سره في الأعلى قبل الدخول."));
                            }
                            ui.add_space(4.0);
                            if refresh {
                                online::public_fetch(&self.public, ui.ctx());
                            }
                            let find = self.public_find.trim().to_lowercase();
                            let shown: Vec<&online::Public> = servers.iter().filter(|s| find.is_empty() || s.name.to_lowercase().contains(&find)).collect();
                            if servers.is_empty() {
                                ui.label(RichText::new(tr(&l, "No server is open now. Try again in a little while.", "لا يوجد سيرفر مفتوح الآن. جرّب بعد قليل.")).color(Color32::GRAY));
                            } else if shown.is_empty() {
                                ui.label(RichText::new(tr(&l, "No server has that name.", "لا يوجد سيرفر بهذا الاسم.")).color(Color32::GRAY));
                            }
                            for sv in shown {
                                if server_tile(ui, &l, sv, named) {
                                    play_public = Some(sv.addr.clone());
                                }
                            }
                        }
                    }
                    if !matches!(list, online::PublicList::Done(_)) && ui.button(tr(&l, "⟳ Refresh", "⟳ تحديث")).clicked() {
                        online::public_fetch(&self.public, ui.ctx());
                    }
                });
            } else {
                card(ui, &tr(&l, "Join a friend", "الدخول عند صديق"), |ui| {
                    if !in_lobby {
                        let button = if self.s.online_join.is_empty() { tr(&l, "Paste", "لصق") } else { tr(&l, "Clear", "مسح") };
                        let (typed, pressed) = field(ui, &l, &tr(&l, "The host's Steam code or address", "كود Steam أو عنوان المستضيف"), &mut self.s.online_join, &tr(&l, "76561198… or 1.2.3.4:7788", "76561198… أو 1.2.3.4:7788"), false, Some(button));
                        if typed.changed() {
                            // Arabic digits as they are typed on an Arabic keyboard.
                            self.s.online_join = self.s.online_join.chars().map(|c| match c { '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8), c => c }).collect();
                        }
                        if pressed {
                            typed.request_focus();
                            if self.s.online_join.is_empty() {
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                            }
                            self.s.online_join.clear();
                        }
                        join |= typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.s.online_name.trim().is_empty() && !self.s.online_join.trim().is_empty();
                    }
                    let to = self.s.online_join.trim();
                    if !in_lobby && !to.is_empty() {
                        let (text, tint) = if steamnet::parse_code(to).is_some() {
                            (tr(&l, "✔ A Steam code", "كود Steam صحيح ✔"), READY_GREEN)
                        } else if to.chars().all(|c| c.is_ascii_digit()) {
                            (tr(&l, "A Steam code has 17 digits and starts with 7656119.", "كود Steam مكوّن من 17 رقمًا ويبدأ بـ7656119."), warn)
                        } else {
                            (tr(&l, &format!("Address: {}", online::address(to)), &format!("العنوان: {}", online::address(to))), QUIET)
                        };
                        ui.label(RichText::new(text).size(13.5).color(tint));
                    }
                    if steamnet::parse_code(&self.s.online_join).is_some() {
                        steam_pad_note(ui, &l);
                    }
                    if !in_lobby {
                        ui.add_space(6.0);
                        row(ui, &l, |ui| {
                            join |= main_button(ui, named && !self.s.online_join.trim().is_empty(), tr(&l, "Enter the lobby", "ادخل غرفة الانتظار"), egui::vec2(200.0, 42.0)).clicked();
                        });
                    } else {
                        let v = self.lobby.as_ref().map(|lb| lb.view.lock().unwrap().clone()).unwrap_or_default();
                        if v.answered && v.error.is_empty() {
                            let host = if v.host.is_empty() { "?".to_owned() } else { v.host.clone() };
                            ui.add_space(6.0);
                            ui.label(bold(tr(&l, &format!("{host}'s server"), &format!("سيرفر {host}")), 16.5));
                            let mode = if v.story { tr(&l, "Story missions", "مهام القصة") } else if v.police { tr(&l, "Free roam with police", "تجول حر مع الشرطة") } else { tr(&l, "Free roam, no police", "تجول حر بدون شرطة") };
                            let world = online_world_text(&l, v.world, v.shared);
                            let pvp = if v.pvp { tr(&l, "fighting open to all", "القتال مفتوح") } else { tr(&l, "fighting after /pvp", "القتال بعد \u{200E}/pvp") };
                            let mut rules = vec![mode, world, pvp];
                            if v.map {
                                rules.push(tr(&l, "whole map open", "الخريطة مكشوفة"));
                            }
                            dots(ui, &l, &rules);
                        }
                        ui.add_space(6.0);
                        row(ui, &l, |ui| {
                            play_joined = main_button(ui, v.answered && v.error.is_empty(), tr(&l, "Start playing", "ابدأ اللعب"), egui::vec2(180.0, 42.0)).clicked();
                            leave = quiet_button(ui, tr(&l, "Leave", "اخرج"), 42.0).clicked();
                        });
                    }
                });
            }
            // The lobby.
            if let Some(lb) = &self.lobby {
                let v = lb.view.lock().unwrap().clone();
                ui.add_space(6.0);
                card(ui, &tr(&l, "Lobby", "غرفة الانتظار"), |ui| {
                    if !v.error.is_empty() {
                        let e = if v.error == "password" { tr(&l, "The password is wrong.", "كلمة السر خاطئة.") } else { format!("{} ({})", tr(&l, "No answer from the server.", "لم يستجب السيرفر."), v.error) };
                        ui.label(RichText::new(e).color(warn));
                    } else if !v.answered {
                        row(ui, &l, |ui| {
                            ui.spinner();
                            ui.label(tr(&l, "Connecting…", "جارٍ الاتصال…"));
                        });
                    } else {
                        let mut names: Vec<String> = v.lobby.clone();
                        for p in &v.playing {
                            if !names.contains(p) {
                                names.push(p.clone());
                            }
                        }
                        desc_label(ui, &l, tr(&l, &format!("{} of {} connected", names.len(), v.max), &format!("{} من {} متصلون", names.len(), v.max)));
                        for n in names {
                            player_row(ui, &l, &n, v.playing.contains(&n));
                        }
                    }
                });
                ctx.request_repaint_after(std::time::Duration::from_secs(2));
            }
            // The online saves.
            ui.add_space(6.0);
            let data = cnf_settings::data_dir("vodka");
            card(ui, &tr(&l, "Online saves", "ملفات حفظ الأونلاين"), |ui| {
                desc_label(ui, &l, tr(&l, "Your story saves are never changed.", "لا يتغير حفظ قصتك أبدًا."));
                if pick_row(ui, &l, &tr(&l, "Keep nothing: a new copy of my story each time", "بلا حفظ: نسخة جديدة من قصتي كل مرة"), self.s.online_save.is_empty(), None).0 {
                    self.s.online_save.clear();
                }
                let mut remove: Option<String> = None;
                for name in online::saves_list(&data) {
                    // Removed: it goes into Sunline's old files.
                    let (picked, gone) = pick_row(ui, &l, &name, self.s.online_save == name, Some(tr(&l, "Remove", "إزالة")));
                    if gone {
                        remove = Some(name);
                    } else if picked {
                        self.s.online_save = name;
                    }
                }
                if let Some(n) = remove {
                    match online::saves_remove(&data, &n) {
                        Ok(()) => {
                            if self.s.online_save == n {
                                self.s.online_save.clear();
                            }
                        }
                        Err(e) => self.online_note = online_error(&l, &e),
                    }
                }
                ui.add_space(4.0);
                let named = !online::name_chars(&self.new_save).trim().is_empty();
                let (typed, pressed) = field(ui, &l, &tr(&l, "New save from my story", "حفظ جديد من قصتي"), &mut self.new_save, &tr(&l, "Its name, in English letters", "اسمه بالأحرف الإنجليزية"), false, named.then(|| tr(&l, "Add", "إضافة")));
                if named && (pressed || typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
                    match online::saves_new(&data, &self.new_save) {
                        Ok(n) => {
                            self.s.online_save = n;
                            self.new_save.clear();
                        }
                        Err(e) => self.online_note = online_error(&l, &e),
                    }
                }
            });
            if !self.online_note.is_empty() {
                ui.label(RichText::new(&self.online_note).color(warn));
            }
            if start_host {
                self.online_note = match online::start(&self.online, &self.s.online_name, &self.s.online_password, online::Rules { story: self.s.online_story, police: self.s.online_police, world: self.s.online_world, people: self.s.online_people, traffic: self.s.online_traffic, shared: self.s.online_shared, pvp: self.s.online_pvp, map: self.s.online_map }, ctx) {
                    Ok(()) => {
                        self.steam = Some(steamnet::host(online::PORT, ctx));
                        self.lobby = Some(online::lobby_join(&format!("127.0.0.1:{}", online::PORT), &self.s.online_name, &self.s.online_password, ctx));
                        String::new()
                    }
                    Err(e) => format!("{} {}", tr(&l, "The server did not start:", "لم يعمل السيرفر:"), online_error(&l, &e)),
                };
            }
            if stop_host {
                self.lobby = None;
                self.steam = None;
                online::stop(&self.online);
            }
            if join {
                self.online_note.clear();
                if let Some(code) = steamnet::parse_code(&self.s.online_join) {
                    self.steam = Some(steamnet::join(code, ctx));
                    self.steam_join = true;
                } else {
                    self.steam = None;
                    self.lobby = Some(online::lobby_join(&self.s.online_join, &self.s.online_name, &self.s.online_password, ctx));
                }
            }
            if self.steam_join {
                let sv = self.steam.as_ref().map(|b| b.view.lock().unwrap().clone()).unwrap_or_default();
                if !sv.error.is_empty() {
                    self.steam_join = false;
                    self.steam = None;
                    self.online_note = format!("{} ({})", tr(&l, "Steam is not reachable: open Steam and sign in, then join again.", "تعذّر الوصول إلى Steam: افتح Steam وسجّل الدخول، ثم انضم من جديد."), sv.error);
                } else if !sv.local.is_empty() {
                    self.steam_join = false;
                    self.lobby = Some(online::lobby_join(&sv.local, &self.s.online_name, &self.s.online_password, ctx));
                }
            }
            if leave {
                self.lobby = None;
                self.steam = None;
                self.steam_join = false;
            }
            if play_here {
                let (story, police) = (self.s.online_story, self.s.online_story || self.s.online_police);
                self.play_online(format!("127.0.0.1:{}", online::PORT), story, police, ctx);
            }
            if let Some(to) = play_public {
                self.lobby = None;
                self.play_online(to, false, false, ctx);
            }
            if play_joined {
                let v = self.lobby.as_ref().map(|lb| lb.view.lock().unwrap().clone()).unwrap_or_default();
                let local = self.steam.as_ref().map(|b| b.view.lock().unwrap().local.clone()).unwrap_or_default();
                let to = if local.is_empty() { self.s.online_join.clone() } else { local };
                self.play_online(to, v.story, v.story || v.police, ctx);
            }
        }));
    }

    /// Plays through the engine joined to `server`, as the host chose; the engine chosen for playing
    /// alone stays.
    fn play_online(&mut self, server: String, story: bool, police: bool, ctx: &egui::Context) {
        let build = self.s.build;
        self.s.build = Build::Sunline;
        let bad = self.checks();
        if bad.is_empty() {
            self.online_note.clear();
            self.s.online_server = online::address(&server);
            self.s.online_story_now = story;
            self.s.online_police_now = police;
            self.start("play", ctx.clone());
            self.s.online_server.clear();
        } else {
            self.online_note = bad.join(" · ");
        }
        self.s.build = build;
    }

    /// The game's files are checked by themselves once for each folder chosen (a second or two), and
    /// an EXE put back into the folder is seen.
    fn watch_files(&mut self, ctx: &egui::Context) {
        let dir = self.s.game_dir.trim().to_owned();
        if !exe_there(&self.s.game_exe) && Path::new(&dir).join(gamecheck::EXE).is_file() {
            self.s.find_game(false);
        }
        if dir != self.files_for && !self.files.lock().unwrap().running && Path::new(&dir).is_dir() {
            self.files_for = dir.clone();
            self.files.lock().unwrap().bad = None;
            gamecheck::start(&self.files, dir, None, ctx.clone());
        }
    }

    /// The game's files: whole or not, which are not, and putting them right from another copy.
    fn files_card(&mut self, ui: &mut egui::Ui, playing: bool) {
        use gamecheck::{Fault, Trouble};
        let l = self.s.lang.clone();
        let (running, stop) = {
            let j = self.files.lock().unwrap();
            (j.running, j.stop.clone())
        };
        let mut again = false;
        let mut repair: Option<gamecheck::Repair> = None;
        ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| {
            // The EXE by itself: what most often goes wrong, after a translation or a mod that is not Sunline's.
            card(ui, &tr(&l, "The game's EXE", "ملف تشغيل اللعبة (EXE)"), |ui| {
                let (exe, looked, none, repairing) = {
                    let j = self.files.lock().unwrap();
                    (j.exe, j.bad.is_some(), j.error == Some(Trouble::NoOriginal), j.file == gamecheck::EXE)
                };
                let warn = Color32::from_rgb(255, 190, 90);
                let (en, ar, colour) = match exe {
                    _ if running && repairing => ("Looking for the original on this PC and putting it back...", "جارٍ البحث عن الملف الأصلي في جهازك وإعادته...", QUIET),
                    _ if running => ("Checking...", "جارٍ الفحص...", QUIET),
                    _ if !looked => ("Not checked yet", "لم يُفحص بعد", QUIET),
                    Some(run::Exe::Original) => ("✔ The original", "أصلي ✔", READY_GREEN),
                    Some(run::Exe::Translated) => ("✔ Changed by the Arabic translation", "معدّل من التعريب ✔", READY_GREEN),
                    Some(run::Exe::Changed) => ("Not the original: the engine cannot run it", "ليس الأصلي، ولا يستطيع المحرك تشغيله", warn),
                    None => ("Missing", "مفقود", warn),
                };
                ui.label(bold(tr(&l, en, ar), 15.0).color(colour));
                if running || !looked || matches!(exe, Some(run::Exe::Original | run::Exe::Translated)) {
                    return;
                }
                if none {
                    ui.label(RichText::new(tr_wrap(&l, "The original is nowhere on this PC, and Sunline has no game files. If you have another copy of your game (another drive, a USB disk), show it below with \"Repair from another copy\".", "لم يُعثر على الملف الأصلي في جهازك، ولا يحتوي Sunline على ملفات اللعبة. إن كانت لديك نسخة أخرى من لعبتك على قرص آخر أو USB، فحدّدها من زر «إصلاح من نسخة أخرى» في الأسفل.", 90)).color(warn));
                } else {
                    desc_label(ui, &l, tr_wrap(&l, "An outside translation or a mod changed it. Sunline looks for the original on this PC, also where that translation kept it, and puts it back. The changed one stays beside it as game_scarlett_master.changed.exe.", "عدّله تعريب خارجي أو مود. يبحث Sunline عن الأصلي في جهازك، ومن ذلك النسخة التي يحتفظ بها التعريب نفسه، ثم يعيده. ويبقى المعدّل بجانبه باسم game_scarlett_master.changed.exe.", 90));
                }
                ui.add_space(4.0);
                row(ui, &l, |ui| {
                    ui.add_enabled_ui(!playing, |ui| {
                        if chip(ui, tr(&l, "Repair the EXE", "إصلاح ملف التشغيل"), true, 190.0).clicked() {
                            repair = Some(gamecheck::Repair::Exe);
                        }
                    });
                });
            });
            card(ui, &tr(&l, "The game's files", "ملفات اللعبة"), |ui| {
                let job = self.files.lock().unwrap();
                let warn = Color32::from_rgb(255, 190, 90);
                if !Path::new(self.s.game_dir.trim()).join(gamecheck::EXE).is_file() {
                    ui.label(bold(no_exe_text(&l), 15.0).color(warn));
                }
                if job.running {
                    if job.total > 0 {
                        let gb = |n: u64| n as f64 / (1u64 << 30) as f64;
                        ui.label(tr(&l, &format!("Copying {}: {:.1} of {:.1} GB", job.file, gb(job.done), gb(job.total)), &format!("جارٍ نسخ {}: {:.1} من {:.1} غيغابايت", job.file, gb(job.done), gb(job.total))));
                        ui.add(egui::ProgressBar::new(job.done as f32 / job.total as f32).desired_height(8.0).fill(SUNSET_ACTION));
                    } else {
                        ui.label(tr(&l, "Checking...", "جارٍ الفحص..."));
                    }
                } else if let Some(bad) = &job.bad {
                    let all = gamecheck::count();
                    if job.repaired > 0 {
                        ui.label(RichText::new(tr(&l, &format!("Repaired: {}", job.repaired), &format!("تم إصلاح {}", job.repaired))).color(READY_GREEN));
                    }
                    match &job.error {
                        Some(Trouble::NothingThere) => {
                            ui.label(RichText::new(tr(&l, "No whole copy of these files was found there.", "لم توجد نسخة سليمة من هذه الملفات هناك.")).color(warn));
                        }
                        Some(Trouble::NoOriginal) => {} // Said with the EXE.
                        Some(Trouble::NoRoom(mb)) => {
                            ui.label(RichText::new(tr(&l, &format!("Not enough room on the game's drive: free {} GB more.", mb / 1024 + 1), &format!("لا توجد مساحة كافية على قرص اللعبة: وفّر {} غيغابايت إضافية.", mb / 1024 + 1))).color(warn));
                        }
                        Some(Trouble::Copy(e)) => {
                            ui.label(RichText::new(tr(&l, &format!("The copy stopped: {e}"), &format!("توقف النسخ: {e}"))).color(warn));
                        }
                        None => {}
                    }
                    if bad.is_empty() {
                        ui.label(bold(tr(&l, &format!("✔ Complete: all {all} files are in place"), &format!("مكتملة: كل الملفات موجودة ({all}) ✔")), 15.0).color(READY_GREEN));
                    } else {
                        ui.label(bold(tr(&l, &format!("{} of {all} files need attention", bad.len()), &format!("ملفات تحتاج إلى مراجعة: {} من {all}", bad.len())), 15.0).color(warn));
                        for b in bad.iter().take(12) {
                            let (en, ar) = match b.fault {
                                Fault::Missing => ("missing", "مفقود"),
                                Fault::Unfinished => ("unfinished or damaged", "غير مكتمل أو تالف"),
                                Fault::Changed => ("not the original", "ليس الأصلي"),
                            };
                            row(ui, &l, |ui| {
                                ui.label(RichText::new(b.file).color(TEXT));
                                ui.label(RichText::new(tr(&l, en, ar)).color(QUIET));
                            });
                        }
                        if bad.len() > 12 {
                            ui.label(RichText::new(tr(&l, &format!("and {} more", bad.len() - 12), &format!("و{} غيرها", bad.len() - 12))).color(QUIET));
                        }
                        if bad.iter().any(|b| b.translation) {
                            desc_label(ui, &l, tr_wrap(&l, "Some of these belong to the Arabic translation: remove it and install it again from its page, and it puts back the originals it kept.", "بعض هذه الملفات يخص التعريب: أزله ثم ثبّته من صفحته، فيعيد الملفات الأصلية التي احتفظ بها.", 90));
                        }
                        if bad.iter().any(|b| !b.translation) {
                            desc_label(ui, &l, tr_wrap(&l, "Sunline has no game files and downloads none. Show it another copy of your game (1.0.2.1), and it takes from it only the files that are wrong here. The game folder's file is replaced only after its copy is whole.", "لا يحتوي Sunline على ملفات اللعبة ولا ينزّلها. حدّد له نسخة أخرى من لعبتك (1.0.2.1)، فيأخذ منها الملفات التي بها خلل فقط، ولا يستبدل أي ملف إلا بعد اكتمال نسخه.", 90));
                        }
                    }
                }
                let fixable = job.bad.as_ref().is_some_and(|b| b.iter().any(|b| !b.translation));
                drop(job);
                ui.add_space(6.0);
                row(ui, &l, |ui| {
                    if running {
                        if ui.button(tr(&l, "Stop", "إيقاف")).clicked() {
                            stop.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                        return;
                    }
                    again = ui.button(tr(&l, "Check the files", "فحص الملفات")).clicked();
                    if fixable {
                        ui.add_enabled_ui(!playing, |ui| {
                            if ui.button(tr(&l, "Repair from another copy", "إصلاح من نسخة أخرى")).clicked() {
                                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                    repair = Some(gamecheck::Repair::From(p));
                                }
                            }
                            // The originals an earlier translation kept, when it left them behind.
                            let kept = Path::new(self.s.game_dir.trim()).join("arabic-mod-backup").is_dir() && !run::arabic_installed(&self.s.game_dir);
                            if kept && ui.button(tr(&l, "Repair from the kept originals", "إصلاح من النسخ الأصلية المحفوظة")).clicked() {
                                repair = Some(gamecheck::Repair::Kept);
                            }
                        });
                    }
                });
            });
        });
        if again || repair.is_some() {
            gamecheck::start(&self.files, self.s.game_dir.clone(), repair, ui.ctx().clone());
        }
    }

    fn startup(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let bad_c = Color32::from_rgb(255, 130, 120);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("SUNLINE").strong().size(17.0).color(SUNSET_PEACH));
            ui.label(RichText::new(tr(&l, "First-time setup", "إعداد أول تشغيل")).strong().size(30.0));
        });
        ui.add_space(10.0);
        // One row per step: its name on the reading side, then what to choose.
        let step = |ui: &mut egui::Ui, title: String, add: &mut dyn FnMut(&mut egui::Ui)| {
            card(ui, "", |ui| {
                row(ui, &l, |ui| {
                    ui.add_sized([150.0, 30.0], egui::Label::new(RichText::new(title).size(18.0).strong()));
                    add(ui);
                });
            });
        };
        let action = |text: String| egui::Button::new(RichText::new(text).strong().color(SUNSET_BG)).fill(SUNSET_ACTION).min_size(egui::vec2(150.0, 32.0));

        step(ui, tr(&l, "Game folder", "مجلد اللعبة"), &mut |ui| {
            let path = ui.add(egui::TextEdit::singleline(&mut self.s.game_dir).desired_width((ui.available_width() - 175.0).clamp(140.0, 360.0)));
            if path.lost_focus() {
                self.s.find_game(true);
            }
            if ui.add(action(tr(&l, "Choose folder", "اختيار المجلد"))).clicked() {
                self.pick_game_dir();
            }
        });

        step(ui, tr(&l, "Graphics card", "كرت الرسوميات"), &mut |ui| {
            for gpu in [Gpu::Nvidia, Gpu::Amd] {
                let on = self.s.gpu_confirmed && self.s.gpu == gpu;
                let name = if gpu == Gpu::Nvidia { "NVIDIA" } else { "AMD" };
                let text = if on { tr(&l, &format!("✔ {name}"), &format!("{name} ✔")) } else { name.to_owned() };
                if chip(ui, text, on, 140.0).clicked() {
                    self.set_gpu(gpu);
                }
            }
            if ui.small_button(tr(&l, "Detect", "اكتشاف تلقائي")).clicked() {
                self.detect();
            }
        });
        if !self.detected.is_empty() {
            ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| {
                ui.label(RichText::new(&self.detected).small().color(READY_GREEN));
            });
        }

        if Path::new(self.s.game_dir.trim()).is_dir() {
            self.files_card(ui, false);
        }

        if !self.s.build_current() {
            step(ui, tr(&l, "Engine", "المحرك"), &mut |ui| {
                ui.label(RichText::new(tr(&l, "Missing: download Sunline again and extract all of it into one folder.", "غير موجود: نزّل Sunline من جديد وفك الملف كاملًا في مجلد واحد.")).color(bad_c));
            });
        }
    }

    fn detect(&mut self) {
        let l = self.s.lang.clone();
        match detect_gpu() {
            Some((g, name)) => {
                self.set_gpu(g);
                self.detected = format!("{} {name}", tr(&l, "Found:", "عُثر على:"));
            }
            None => self.detected = tr(&l, "Could not tell - choose it yourself", "لم يُتعرَّف عليها، فاخترها بنفسك"),
        }
    }

    fn set_gpu(&mut self, g: Gpu) {
        let fast = self.s.own_upscaler;
        self.s.gpu = g;
        self.s.recommended();
        self.s.own_upscaler = fast;
        self.s.gpu_confirmed = true;
    }

    /// What CNF's or the engine's F10 wrote since it was last read: it wins (the player changed it in
    /// the game). Read on the graphics page and before each Play, so a change made in F10 is never
    /// written over by the older choice kept here.
    fn adopt_f10(&mut self) {
        let own_engine = self.s.build.is_sunline();
        let items = self.s.f10().0;
        let file = cnf_settings::file(if own_engine { "vodka" } else { "larp" });
        let modified = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        // Only a file newer than Sunline's own settings (saved at each change here) holds choices
        // made in F10 after them; an older one would put back what a preset or a change here
        // has since replaced.
        let ours = std::fs::metadata(Settings::file()).and_then(|m| m.modified()).ok();
        let newer = match (modified, ours) {
            (Some(m), Some(o)) => m > o,
            (m, _) => m.is_some(),
        };
        let seen = if own_engine { &mut self.engine_seen } else { &mut self.cnf_seen };
        if newer && modified != *seen {
            *seen = modified;
            if let Ok(text) = std::fs::read_to_string(&file) {
                let mut read = cnf_settings::read(&text, items);
                // Off there for Local Achievements' F7 only (run.rs), not the player's choice.
                if self.s.mods_on.get(mods::GOALS).copied().unwrap_or(false) {
                    read.remove("first_person_key");
                }
                // The 60 that Sunline itself gives 5.0 for "Original" (run.rs).
                if self.s.engine5() && read.get("frame_rate").is_some_and(|v| v == "60") && cnf_settings::value(self.s.f10().1, "frame_rate") == "default" {
                    read.remove("frame_rate");
                }
                self.s.f10_mut().extend(read);
            }
        }
    }

    /// The game's F1 menu, here: chosen before the game starts, written to the menu's file at PLAY
    /// (and read back from it at start, so a change made in F1 shows here too).
    /// The graphics pages for CNF: its F10 menu, and the Darner settings it takes by switches.
    fn cnf_card(&mut self, ui: &mut egui::Ui, running: bool) {
        let l = self.s.lang.clone();
        let items = self.s.f10().0;
        self.adopt_f10();
        if self.s.f10().1.is_empty() {
            for (k, v) in game_settings::cnf_seed(&self.s.game) {
                if items.iter().any(|i| i.key == k) {
                    self.s.f10_mut().insert(k.into(), v);
                }
            }
        }
        ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| {
            page_title(ui, tr(&l, "Graphics and performance", "الرسوم والأداء"), None);
            if running {
                ui.label(RichText::new(tr(&l, "The game is running: change these from F10 inside the game. Here they unlock when the game closes.", "اللعبة تعمل الآن: غيّر الإعدادات من قائمة F10 داخل اللعبة، وستُتاح هنا بعد إغلاقها.")).color(Color32::from_rgb(230, 170, 60)));
            }
            row(ui, &l, |ui| {
                let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                if chip(ui, tr(&l, "Quick", "سريعة"), !self.all_graphics, half).clicked() {
                    self.all_graphics = false;
                }
                if chip(ui, tr(&l, "All settings", "كل الإعدادات"), self.all_graphics, half).clicked() {
                    self.all_graphics = true;
                }
            });
            ui.add_space(8.0);
            self.s.track_custom();
            ui.add_enabled_ui(!running, |ui| {
                if !self.all_graphics {
                    self.preset_tiles(ui);
                }
                self.dlss5_warning(ui);
                if self.all_graphics {
                    self.all_options(ui, items);
                } else {
                    self.quick_options(ui, items);
                }
                ui.add_space(8.0);
                row(ui, &l, |ui| {
                    if quiet_button(ui, tr(&l, "Put every setting back to the original", "إعادة كل الإعدادات إلى الأصلي"), 36.0).clicked() {
                        self.s.f10_mut().clear();
                    }
                });
            });
        });
    }

    /// What does not work together, said with its cure.
    fn dlss5_warning(&mut self, ui: &mut egui::Ui) {
        if !self.s.nr_risky() {
            return;
        }
        let l = self.s.lang.clone();
        let old = gpu_found().flatten().is_some_and(|(_, card)| card.contains("RTX 20") || card.contains("RTX 30"));
        egui::Frame::none().fill(Color32::from_rgb(56, 38, 34)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(150, 104, 60))).rounding(14.0).inner_margin(egui::Margin::symmetric(18.0, 12.0)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(bold(tr(&l, "DLSS 5 with this frame generation is not official on your card", "DLSS 5 مع هذا التوليد غير رسمي على كرتك"), 15.5).color(Color32::from_rgb(255, 190, 90)));
            ui.label(RichText::new(tr(&l, "The game or the PC may freeze. If it does, pick one of these:", "قد تتجمد اللعبة أو الجهاز. إذا حدث ذلك فاختر أحد الحلّين:")).size(14.0).color(TEXT));
            row(ui, &l, |ui| {
                let safe = if old { tr(&l, "Frame generation to FSR 2x", "اجعل التوليد FSR 2x") } else { tr(&l, "Frame generation to 2x", "اجعل التوليد 2x") };
                if ui.button(safe).clicked() {
                    self.s.f10_mut().insert("frame_generation".into(), "2x".into());
                    if old {
                        self.s.f10_mut().insert("frame_generator".into(), "fsr".into());
                    }
                }
                if ui.button(tr(&l, "Turn DLSS 5 off", "أوقف DLSS 5")).clicked() {
                    self.s.f10_mut().insert("neural_rendering".into(), "default".into());
                }
            });
        });
        ui.add_space(6.0);
    }

    /// Quick: what most players change, in groups, each choice one press away.
    fn quick_options(&mut self, ui: &mut egui::Ui, items: &'static [cnf_settings::CnfItem]) {
        let l = self.s.lang.clone();
        let own_engine = self.s.build.is_sunline();
        const QUICK: [(Icon, &str, &str, &[&str]); 4] = [
            (Icon::Screen, "Picture", "الصورة", &["resolution", "upscaler", "upscaler_mode", "ray_tracing"]),
            (Icon::Gauge, "Smoothness", "السلاسة", &["frame_generation", "frame_generator", "frame_rate", "vsync", "reflex", "anti_lag"]),
            (Icon::Bolt, "DLSS 5", "DLSS 5", &["neural_rendering", "neural_rendering_scale", "neural_rendering_strength", "nr_intensity"]),
            (Icon::Chip, "Lighter on the PC", "تخفيف الحمل على الجهاز", &["texture_detail", "draw_scale", "crowd_density", "traffic_density"]),
        ];
        if own_engine {
            self.engine_card(ui);
        }
        for (icon, en, ar, keys) in QUICK {
            if !keys.iter().any(|k| *k == "ray_tracing" || self.f10_applies(k)) {
                continue;
            }
            group_card(ui, &l, icon, tr(&l, en, ar), (0, 0), 0.0, |ui| {
                for key in keys {
                    match *key {
                        "vsync" if own_engine => self.vsync_row(ui),
                        "ray_tracing" => self.rtx_row(ui),
                        key => {
                            if let Some(item) = items.iter().find(|i| i.key == key) {
                                self.f10_row(ui, item);
                            }
                        }
                    }
                }
            });
            ui.add_space(4.0);
        }
        if own_engine && self.s.gpu == Gpu::Amd {
            self.amd_water_card(ui);
        }
        group_card(ui, &l, Icon::Keyboard, tr(&l, "In the game", "داخل اللعبة"), (0, 0), 0.0, |ui| {
            ui.add_space(4.0);
            let mut keys = vec![("F10", "Settings", "الإعدادات"), ("F9", "Performance panel", "لوحة الأداء"), ("F7", "First person", "منظور الشخص الأول")];
            if self.s.mods_on.get(mods::CHEATS).copied().unwrap_or(false) {
                keys.push(("F4", "Cheats", "الغش"));
            }
            row_wrap(ui, &l, |ui| {
                for (key, en, ar) in keys {
                    keycap(ui, key);
                    ui.label(RichText::new(tr(&l, en, ar)).size(14.0).color(TEXT));
                    ui.add_space(14.0);
                }
            });
            if own_engine && l == "ar" {
                opt_row(ui, &l, opt_name(&l, "", "قائمتا F10 وF9 بالعربية", false), String::new(), |ui| {
                    toggle(ui, &mut self.s.overlay_arabic);
                });
            }
        });
    }

    /// All settings: the sections on the reading side, the chosen one's options beside them; a search over all of them.
    fn all_options(&mut self, ui: &mut egui::Ui, items: &'static [cnf_settings::CnfItem]) {
        let l = self.s.lang.clone();
        let own_engine = self.s.build.is_sunline();
        let button = (!self.option_find.is_empty()).then(|| tr(&l, "Clear", "مسح"));
        if field(ui, &l, "", &mut self.option_find, &tr(&l, "Search the settings", "ابحث في الإعدادات"), false, button).1 {
            self.option_find.clear();
        }
        ui.add_space(4.0);
        let find = search_text(&self.option_find);
        if !find.is_empty() {
            let has = |names: &[&str]| names.iter().any(|t| search_text(t).contains(&find));
            card(ui, "", |ui| {
                let mut any = false;
                if has(&["ray tracing", "rtx", "تتبع الأشعة"]) {
                    self.rtx_row(ui);
                    any = true;
                }
                if own_engine && has(&["vsync", "المزامنة الرأسية"]) {
                    self.vsync_row(ui);
                    any = true;
                }
                for item in items.iter().filter(|i| !DEAD_OPTIONS.contains(&i.key) && has(&[i.en, i.ar, i.key, GRAPHICS_PAGES[graphics_page(i)].1, GRAPHICS_PAGES[graphics_page(i)].2])) {
                    self.f10_option(ui, item, true);
                    any = true;
                }
                if !any {
                    ui.label(RichText::new(tr(&l, "No setting has that name.", "لا يوجد إعداد بهذا الاسم.")).color(QUIET));
                }
            });
            return;
        }
        let shown: Vec<usize> = (0..GRAPHICS_PAGES.len()).filter(|p| *p == ADVANCED_PAGE || items.iter().any(|i| graphics_page(i) == *p && self.f10_applies(i.key))).collect();
        if !shown.contains(&self.graphics_page) {
            self.graphics_page = shown[0];
        }
        let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), dir, |ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let list = 206.0;
            let rest = ui.available_width() - list - 12.0;
            ui.allocate_ui_with_layout(egui::vec2(list, 0.0), egui::Layout::top_down(text_align(&l)), |ui| {
                ui.set_width(list);
                egui::Frame::none().fill(SUNSET_PANEL).rounding(14.0).inner_margin(egui::Margin::same(8.0)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for p in shown {
                        let (icon, en, ar) = GRAPHICS_PAGES[p];
                        if nav_item(ui, 40.0, self.graphics_page == p, icon, tr(&l, en, ar)).clicked() {
                            self.graphics_page = p;
                        }
                    }
                });
            });
            ui.allocate_ui_with_layout(egui::vec2(rest, 0.0), egui::Layout::top_down(text_align(&l)), |ui| {
                ui.set_width(rest);
                let page = self.graphics_page;
                let (icon, en, ar) = GRAPHICS_PAGES[page];
                group_card(ui, &l, icon, tr(&l, en, ar), (0, 0), 0.0, |ui| self.options_page(ui, items, page));
            });
        });
    }

    /// One section's options, and putting them back when one was changed.
    fn options_page(&mut self, ui: &mut egui::Ui, items: &'static [cnf_settings::CnfItem], page: usize) {
        let l = self.s.lang.clone();
        let own_engine = self.s.build.is_sunline();
        // The console's own options, whose effect on a PC nobody measured.
        if items.iter().any(|i| graphics_page(i) == page && matches!(i.section, 3..=7)) {
            desc_label(ui, &l, tr(&l, "The game's own options; their effect on PC was not measured.", "خيارات اللعبة نفسها، ولم يُقَس أثرها على الكمبيوتر."));
        }
        for item in items.iter().filter(|i| graphics_page(i) == page) {
            self.f10_row(ui, item);
            match item.key {
                "upscaler_sharpener" => self.rtx_row(ui),
                "frame_rate" if own_engine => self.vsync_row(ui),
                _ => {}
            }
        }
        let sunline: Vec<&'static game_settings::GameItem> = GAME_ITEMS.iter().filter(|i| game_settings::from_sunline(own_engine).contains(&i.var) && page == if matches!(i.var, "VICTORY_CONTROLS" | "VICTORY_MNK" | "VICTORY_VEHICLE_AUTO_CENTER") { 11 } else { ADVANCED_PAGE }).collect();
        for item in &sunline {
            let now = self.s.game_value(item.var);
            if let Some(v) = choice_row(ui, &l, item.var, (item.en, item.ar), tr_wrap(&l, item.desc_en, item.desc_ar, 60), item.values, &now) {
                self.s.game.insert(item.var.into(), v.into());
                self.s.pending_game.insert(item.var.into());
            }
        }
        let changed = items.iter().any(|i| graphics_page(i) == page && cnf_settings::value(self.s.f10().1, i.key) != "default")
            || sunline.iter().any(|i| self.s.game_value(i.var) != i.values[0].0);
        if changed {
            ui.add_space(6.0);
            row(ui, &l, |ui| {
                if ui.button(tr(&l, "Put this section back to the original", "إعادة هذا القسم إلى الأصلي")).clicked() {
                    for item in items.iter().filter(|i| graphics_page(i) == page) {
                        self.s.f10_mut().remove(item.key);
                    }
                    for item in sunline {
                        self.s.game.insert(item.var.into(), item.values[0].0.into());
                        self.s.pending_game.insert(item.var.into());
                    }
                }
            });
        }
    }

    /// The engine: 5.0, the main one, or 4.0; and its other renderer, off until the player asks for it and only where
    /// it runs.
    fn engine_card(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        group_card(ui, &l, Icon::Chip, tr(&l, "Engine", "المحرك"), (0, 0), 0.0, |ui| {
            ui.add_space(4.0);
            row(ui, &l, |ui| {
                let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                for (four, name) in [(false, ENGINE5), (true, ENGINE4)] {
                    let picked = chip(ui, name.into(), self.s.engine4 == four, half);
                    if !four {
                        let r = picked.rect;
                        new_tag(ui, egui::Rect::from_min_max(egui::pos2(r.left(), r.top() - 2.0), r.max), l == "ar");
                    }
                    if picked.clicked() && self.s.engine4 != four {
                        self.adopt_f10();
                        self.s.engine4 = four;
                        self.shader_sizes = None;
                        self.shader_delete = None;
                    }
                }
            });
            desc_label(ui, &l, tr_wrap(&l, "5.0 is the main one. Both have the same saves, settings and mods, and each builds its own shaders once.", "5.0 هو الرئيسي. لهما ملفات الحفظ والإعدادات والمودات نفسها، ويبني كل منهما شيدرز خاصة به مرة واحدة.", 90));
            if !self.s.build_current() {
                ui.label(RichText::new(tr(&l, "Its files are missing: download Sunline again", "ملفاته غير موجودة: نزّل Sunline من جديد")).color(SUNSET_PEACH));
            }
            if !self.s.native_ready() {
                return;
            }
            let about = tr_wrap(&l, "A newer way of drawing by the same engine. The shaders of the usual one stay as they are.", "طريقة رسم أحدث من المحرك نفسه. تبقى شيدرز الطريقة العادية كما هي.", 60);
            opt_row(ui, &l, opt_name(&l, "Native (trial)", "Native (تجريبي)", false), about, |ui| {
                toggle(ui, &mut self.s.native);
            });
            if self.s.native {
                let warning = if self.s.engine5() {
                    tr_wrap(&l, "Its first start converts the game's shaders: about 10 minutes, then up to half an hour that can be left for later. It needs 10 GB free on the drive of Sunline. Some mods and the two dialects may not work with it: turn it off then. Online always uses the usual way.", "يحوّل أول تشغيل لها شيدرز اللعبة: نحو 10 دقائق، ثم حتى نصف ساعة يمكن تأجيلها. تحتاج 10 غيغابايت خالية في قرص Sunline. قد لا تعمل معها بعض المودات واللهجتان: أطفئها عندئذ. الأونلاين يعمل دائمًا بالطريقة العادية.", 90)
                } else {
                    tr_wrap(&l, "Its first start prepares shaders of its own for several minutes. On some NVIDIA cards the game stops after 20 to 50 minutes, and some mods may not work with it: turn it off then. Online always uses the usual way.", "يجهّز أول تشغيل لها شيدرز خاصة بها لعدة دقائق. قد تتوقف اللعبة على بعض كروت NVIDIA بعد 20 إلى 50 دقيقة، وقد لا تعمل معها بعض المودات: أطفئها عندئذ. الأونلاين يعمل دائمًا بالطريقة العادية.", 90)
                };
                ui.label(RichText::new(warning).size(14.0).color(Color32::from_rgb(255, 190, 90)));
            }
        });
        ui.add_space(4.0);
    }

    /// AMD in the engine: the sea's black or pixelated blocks.
    fn amd_water_card(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| {
            card(ui, &tr(&l, "Sea fix (AMD)", "إصلاح البحر (AMD)"), |ui| {
                row(ui, &l, |ui| {
                    let mut on = self.s.amd_water_fix;
                    if toggle(ui, &mut on).changed() {
                        self.s.amd_water_fix = on;
                    }
                    ui.label(RichText::new(if on { tr(&l, "On", "مفعّل") } else { tr(&l, "Off", "غير مفعّل") }).strong());
                });
                about(ui, &l, tr_wrap(&l, "Removes the black squares in the sea on AMD cards. The shaders are built again once.", "يزيل المربعات السوداء من البحر على كروت AMD. تُبنى الشيدرز من جديد مرة واحدة.", 60));
            });
        });
    }

    /// Whether these files are in the engine's folder: an option that needs one not shipped shows once it is there.
    fn engine_has(&self, files: &[&str]) -> bool {
        Path::new(&self.s.victory_exe()).parent().is_some_and(|dir| files.iter().all(|f| dir.join(f).is_file()))
    }

    /// Whether an option does anything beside the others as chosen: one that does not is left out.
    fn f10_applies(&self, key: &str) -> bool {
        let (_, chosen) = self.s.f10();
        let on = |key: &str| !matches!(cnf_settings::value(chosen, key), "default" | "off");
        let nr = self.s.gpu != Gpu::Amd && on("neural_rendering");
        match key {
            k if DEAD_OPTIONS.contains(&k) => false,
            "ray_reconstruction" => self.s.gpu != Gpu::Amd && (on(key) || self.engine_has(&["dlss/nvngx_dlssd.dll"])),
            "neural_rendering" | "reflex" => self.s.gpu != Gpu::Amd,
            "anti_lag" => self.s.gpu == Gpu::Amd,
            // Each needs a file of NVIDIA's that Sunline does not bring: there once the player has put it in.
            "beer_rr" => self.s.gpu != Gpu::Amd && (on(key) || self.engine_has(&["dlss/nvngx_dlssd.dll"])),
            "frame_warp" => self.s.gpu != Gpu::Amd && (on(key) || self.engine_has(&["dlss/nvngx_latewarp.dll"])),
            // DLSS 5 turns DLSS upscaling on with it.
            "upscaler_mode" | "upscaler_sharpening" | "upscaler_sharpener" => on("upscaler") || nr,
            "scaling_mode" => !on("upscaler") && !nr,
            "frame_generator" => on("frame_generation"),
            "gamma" => !on("hdr"),
            "motion_blur_limit" | "motion_blur_scale" => cnf_settings::value(chosen, "motion_blur") != "off",
            // RenoDX's HDR has rows of its own, in F10.
            k if k.starts_with("hdr_") => cnf_settings::value(chosen, "hdr") == "on",
            k if k.starts_with("neural_rendering_") || k.starts_with("nr_") => nr,
            _ => true,
        }
    }

    /// An option on its page: left out while it does nothing.
    fn f10_row(&mut self, ui: &mut egui::Ui, item: &'static cnf_settings::CnfItem) {
        if self.f10_applies(item.key) {
            self.f10_option(ui, item, false);
        }
    }

    /// One option of the engine's menu: its name, and its choices on the far side.
    fn f10_option(&mut self, ui: &mut egui::Ui, item: &'static cnf_settings::CnfItem, found: bool) {
        let l = self.s.lang.clone();
        let now = cnf_settings::value(self.s.f10().1, item.key).to_owned();
        let (en, ar) = cnf_settings::brief(item.key, item.desc_en, item.desc_ar);
        let mut meaning = tr_wrap(&l, en, ar, 60);
        // What the card allows: NVIDIA stops RTX 40 at 2x by DLSS; more goes through MFG Unlocker (on by itself).
        if item.key == "frame_generation" && gpu_found().flatten().is_some_and(|(_, c)| c.contains("RTX 40")) {
            meaning = format!("{meaning}\n{}", tr(&l, "2x also turns on inside the game. 3x and 4x: choose them here before Play.", "يمكن تشغيل 2x من داخل اللعبة. أما 3x و4x فاخترهما هنا قبل التشغيل."));
        }
        // Found by the search, a name that leans on its section is said with it.
        let page = GRAPHICS_PAGES[graphics_page(item)];
        let (mut en, mut ar) = (item.en.to_owned(), item.ar.to_owned());
        if found && matches!(graphics_page(item), 2 | 3 | 9) && !item.ar.contains(GRAPHICS_PAGES[graphics_page(item)].2) && item.key != "neural_rendering" && item.key != "hdr" {
            (en, ar) = (format!("{}: {en}", page.1), format!("{}: {ar}", page.2));
        }
        let xess: &[&str] = if item.key == "upscaler" { &["xess/libxess.dll"] } else { &["xess/libxess_fg.dll", "xess/libxell.dll"] };
        let values = match item.values.split_last() {
            Some((last, rest)) if last.0 == "xess" && now != "xess" && !self.engine_has(xess) => rest,
            _ => item.values,
        };
        if let Some(v) = choice_row(ui, &l, item.key, (&en, &ar), meaning, values, &now) {
            self.s.f10_mut().insert(item.key.into(), v.into());
        }
    }

    /// Ray tracing, as a row among the engine's options.
    fn rtx_row(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let mut on = self.s.rtx;
        let about = tr_wrap(&l, "More lifelike light, shadows and reflections, at fewer frames.", "إضاءة وظلال وانعكاسات أقرب للواقع، لكن بإطارات أقل.", 60);
        opt_row(ui, &l, opt_name(&l, "Ray tracing", "تتبع الأشعة (Ray Tracing)", false), about, |ui| {
            toggle(ui, &mut on);
        });
        if on != self.s.rtx {
            self.s.rtx = on;
            self.s.apply_rtx();
            self.s.sync_game();
            // The switch is part of the preset, not a change of the player's own.
            if self.s.preset.is_some() {
                self.s.preset_values = Some(self.s.current_values());
            }
        }
    }

    /// VSync, as a row among the engine's options.
    fn vsync_row(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let about = tr_wrap(&l, "Shows whole frames in step with the screen: no tearing, a little more input delay.", "تعرض الإطارات كاملة مع تحديث الشاشة: بلا تقطّع في الصورة، مع تأخير بسيط في الاستجابة.", 46);
        opt_row(ui, &l, opt_name(&l, "VSync", "المزامنة الرأسية (VSync)", false), about, |ui| {
            toggle(ui, &mut self.s.vsync);
        });
    }

    /// The ready sets as tiles, from the lightest to the heaviest, the one for this PC marked; then the PC's line,
    /// and the way back to the player's own choices.
    fn preset_tiles(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let best = Preset::for_this_pc_ready();
        let mut chosen = None;
        let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 0.0), dir, |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let width = (ui.available_width() - 30.0) / 4.0;
            for p in Preset::ALL {
                let (en, ar, den, dar) = p.text();
                let (sen, sar) = p.short();
                if preset_tile(ui, &l, width, tr(&l, en, ar), tr(&l, sen, sar), self.s.preset == Some(p), best == Some(p)).on_hover_ui(|ui| tip(ui, &l, tr_wrap(&l, den, dar, 70))).clicked() {
                    chosen = Some(p);
                }
            }
        });
        row(ui, &l, |ui| {
            if self.s.preset.is_none() {
                ui.label(bold(tr(&l, "Now: your own choices", "الآن: إعداداتك الخاصة"), 14.5).color(SUNSET_PEACH));
                ui.label(RichText::new("·").color(QUIET));
            } else if self.s.custom.is_some() {
                if ui.button(tr(&l, "Back to my own choices", "ارجع إلى إعداداتي الخاصة")).clicked() {
                    self.s.load_custom();
                }
                ui.label(RichText::new("·").color(QUIET));
            }
            ui.label(RichText::new(hardware_line(&l)).size(13.5).color(QUIET));
        });
        if let Some(p) = chosen {
            self.s.apply_preset(p);
        }
        ui.add_space(6.0);
    }

    /// Save the graphics choices of both engines under a name, and load or delete them.
    fn profiles_ui(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        card(ui, &tr(&l, "Graphics profiles", "ملفات إعدادات الرسوميات"), |ui| {
            row(ui, &l, |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.profile_name).desired_width(200.0).hint_text(tr(&l, "Profile name", "اسم الملف")));
                let name = self.profile_name.trim().to_owned();
                if ui.add_enabled(!name.is_empty(), egui::Button::new(tr(&l, "Save", "حفظ"))).clicked() {
                    self.s.profiles.insert(name, Profile { game: self.s.game.clone(), cnf: self.s.cnf_game.clone(), engine: self.s.engine_game.clone() });
                    self.profile_name.clear();
                }
            });
            let mut load = None;
            let mut delete = None;
            for name in self.s.profiles.keys() {
                row(ui, &l, |ui| {
                    if ui.small_button(tr(&l, "Load", "تحميل")).clicked() {
                        load = Some(name.clone());
                    }
                    if ui.small_button(tr(&l, "Delete", "حذف")).clicked() {
                        delete = Some(name.clone());
                    }
                    ui.label(name);
                });
            }
            if let Some(p) = load.and_then(|n| self.s.profiles.get(&n).cloned()) {
                self.s.game = p.game;
                self.s.cnf_game = p.cnf;
                self.s.engine_game = p.engine;
                self.s.pending_game.extend(GAME_ITEMS.iter().map(|item| item.var.to_owned()));
                self.s.sync_game();
            }
            if let Some(n) = delete {
                self.s.profiles.remove(&n);
            }
        });
    }

    fn game_card(&mut self, ui: &mut egui::Ui, running: bool) {
        if self.s.build != Build::Nvidia {
            return self.cnf_card(ui, running);
        }
        let l = self.s.lang.clone();
        let align = if l == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
        let sections: Vec<(&str, &str, Vec<&game_settings::GameItem>)> = SECTIONS
            .iter()
            .enumerate()
            .map(|(i, (en, ar))| (*en, *ar, GAME_ITEMS.iter().filter(|item| item.section as usize == i).collect()))
            .collect();
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            page_title(ui, tr(&l, "Graphics and performance", "الرسوم والأداء"), None);
            if running {
                ui.label(RichText::new(tr(&l, "The game is running: change these from F1 inside the game. Here they unlock when the game closes.", "اللعبة تعمل الآن: غيّر الإعدادات من قائمة F1 داخل اللعبة، وستُتاح هنا بعد إغلاقها.")).color(Color32::from_rgb(230, 170, 60)));
            } else {
            }
        });
        ui.add_space(6.0);
        // Quick: the five options most players change. All settings: every page of F1, folded.
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            row(ui, &l, |ui| {
                let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                if chip(ui, tr(&l, "Quick", "سريعة"), !self.all_graphics, half).clicked() {
                    self.all_graphics = false;
                }
                if chip(ui, tr(&l, "All settings", "كل الإعدادات"), self.all_graphics, half).clicked() {
                    self.all_graphics = true;
                }
            });
        });
        ui.add_space(6.0);
        self.s.track_custom();
        ui.add_enabled_ui(!running, |ui| self.preset_tiles(ui));
        ui.add_enabled_ui(!running, |ui| card(ui, "", |ui| self.vsync_row(ui)));
        let sections: Vec<(&str, &str, Vec<&game_settings::GameItem>)> = if self.all_graphics {
            sections
        } else {
            const QUICK: [&str; 5] = ["VICTORY_MENU_CONSOLE", "VICTORY_MENU_S_RES", "VICTORY_MENU_RES", "VICTORY_MENU_DLSS", "VICTORY_MENU_FRAMEGEN"];
            vec![("Common settings", "الإعدادات الأساسية", QUICK.iter().filter_map(|key| GAME_ITEMS.iter().find(|item| item.var == *key)).collect())]
        };
        let all = self.all_graphics;
        for (index, (en, ar, items)) in sections.into_iter().enumerate() {
            ui.add_enabled_ui(!running, |ui| {
            ui.with_layout(egui::Layout::top_down(align), |ui| {
            let mut page = |ui: &mut egui::Ui| {
                if en.starts_with("Engine") {
                }
                for item in &items {
                    if !game_settings::option_visible(&self.s.game, item.var) {
                        continue;
                    }
                    let dir = if l == "ar" {
                        egui::Layout::right_to_left(egui::Align::Center)
                    } else {
                        egui::Layout::left_to_right(egui::Align::Center)
                    };
                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 30.0), dir, |ui| {
                        let now = self.s.game_value(item.var);
                        opt_label(ui, opt_name(&l, item.en, item.ar, now != item.values[0].0))
                            .on_hover_text(tr_wrap(&l, item.desc_en, item.desc_ar, 46));
                        let mut selected = now.clone();
                        let shown = item.values.iter().find(|(value, _, _)| *value == now)
                            .map(|(_, en, ar)| tr(&l, en, ar))
                            .unwrap_or_else(|| now.clone());
                        egui::ComboBox::from_id_salt(item.var).width(245.0).selected_text(shown).show_ui(ui, |ui| {
                            for (value, en, ar) in item.values {
                                ui.selectable_value(&mut selected, value.to_string(), tr(&l, en, ar));
                            }
                        });
                        if selected != now {
                            // Series S: its picture size and the DLSS mode are kept matched, as in F1.
                            if item.var == "VICTORY_MENU_S_RES" && self.s.game_value("VICTORY_MENU_DLSS") != "off" {
                                if let Some((_, mode)) = S_MODES.iter().find(|(size, _)| *size == selected) {
                                    self.s.game.insert("VICTORY_MENU_DLSS".into(), (*mode).into());
                                    self.s.pending_game.insert("VICTORY_MENU_DLSS".into());
                                }
                            }
                            if item.var == "VICTORY_MENU_DLSS" && self.s.game_value("VICTORY_MENU_CONSOLE") == "series-s" {
                                let size = S_MODES.iter().find(|(_, mode)| *mode == selected).map_or("720", |(size, _)| *size);
                                self.s.game.insert("VICTORY_MENU_S_RES".into(), size.into());
                                self.s.pending_game.insert("VICTORY_MENU_S_RES".into());
                            }
                            self.s.game.insert(item.var.into(), selected);
                            self.s.pending_game.insert(item.var.into());
                            self.s.sync_game();
                        }
                    });
                }
                ui.add_space(4.0);
                if ui.button(tr(&l, "Reset this page", "إعادة هذه الصفحة للافتراضي")).clicked() {
                    for item in &items {
                        self.s.game.insert(item.var.into(), item.values[0].0.into());
                        self.s.pending_game.insert(item.var.into());
                    }
                    self.s.sync_game();
                }
            };
            if all {
                let id = ui.make_persistent_id(("darner_section", index));
                let mut shown = ui.data_mut(|d| *d.get_persisted_mut_or(id, index == 0));
                if section_bar(ui, &l, &tr(&l, en, ar), shown).clicked() {
                    shown = !shown;
                    ui.data_mut(|d| d.insert_persisted(id, shown));
                }
                if shown {
                    card(ui, "", |ui| page(ui));
                }
            } else {
                card(ui, &tr(&l, en, ar), |ui| page(ui));
            }
            });
            });
        }
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            if self.s.series_s && !matches!(self.s.dlss.as_str(), "quality" | "off") {
                ui.label(RichText::new(tr(&l, "Series S may switch this DLSS mode to DLAA. Choose Quality for upscaling.", "قد يتحوّل وضع DLSS هذا إلى DLAA مع Series S. اختر الجودة لرفع الدقة.")).color(Color32::from_rgb(255, 190, 90)));
            }
            if ui.button(tr(&l, "Restore recommended settings", "استعادة الإعدادات الموصى بها")).clicked() {
                self.s.game_defaults();
                self.s.pending_game.extend(GAME_ITEMS.iter().map(|item| item.var.to_owned()));
            }
        });
    }

    /// A dialect: whose it is, its download, and what to pick in the game.
    fn dialect_card(&mut self, ui: &mut egui::Ui, d: &'static dialect::Dialect, busy: bool, running: bool, ctx: &egui::Context) {
        let l = self.s.lang.clone();
        let saudi = d.id == "saudi";
        card(ui, &if saudi { tr(&l, "Saudi dialect", "اللهجة السعودية") } else { tr(&l, "Egyptian dialect", "اللهجة المصرية") }, |ui| {
            let warn = Color32::from_rgb(255, 190, 90);
            ui.label(RichText::new(if saudi {
                tr_wrap(&l, "For adults only: a literal translation, with the game's swearing, sexual and racist language as it is.", "للكبار فقط: ترجمة حرفية فيها ما في اللعبة من شتائم وكلام جنسي وعنصري دون تخفيف.", 90)
            } else {
                tr_wrap(&l, "For adults only: everyday Egyptian, with its swearing.", "للكبار فقط: بالعامية المصرية وفيها شتائم.", 90)
            }).color(warn));
            about(ui, &l, tr(&l, &format!("By {}. The videos stay in English.", d.by), &format!("من عمل {}. تبقى الفيديوهات بالإنجليزية.", d.by)));
            let (loading, got, of, error, said) = {
                let j = self.dialect.lock().unwrap();
                (j.running, j.got, j.of, j.error.clone(), j.said)
            };
            let ready = d.ready() && said != Some(dialect::Said::Damaged);
            ui.add_space(4.0);
            // Its state and its buttons, as the other translation has them.
            let (en, ar, colour) = match said {
                _ if loading && of == 0 => ("Checking…", "جارٍ الفحص…", SUNSET_PEACH),
                _ if loading => ("Downloading…", "جارٍ التنزيل…", SUNSET_PEACH),
                Some(dialect::Said::Damaged) => ("Files missing or damaged", "ملفاته ناقصة أو تالفة", Color32::from_rgb(255, 130, 120)),
                _ if ready => ("✔ Ready: it goes in at Play", "جاهز ويدخل عند التشغيل ✔", READY_GREEN),
                _ => ("Not downloaded", "غير منزّل", Color32::from_gray(170)),
            };
            row(ui, &l, |ui| {
                ui.label(RichText::new(tr(&l, "Translation state", "حالة التعريب")).size(19.0).strong());
                ui.label(RichText::new(tr(&l, en, ar)).size(16.0).strong().color(colour));
            });
            if loading && of > 0 {
                ui.label(tr(&l, &format!("{} of {} MB", got >> 20, of >> 20), &format!("{} من {} ميغابايت", got >> 20, of >> 20)));
                ui.add(egui::ProgressBar::new(got as f32 / of as f32).desired_height(8.0).fill(SUNSET_ACTION));
            }
            if !error.is_empty() {
                ui.label(RichText::new(tr(&l, &format!("It could not be done: {error}"), &format!("تعذّر ذلك: {error}"))).color(warn));
            }
            let (en, ar) = match said {
                Some(dialect::Said::Whole) => ("Checked: every file is whole ✔", "فُحصت الملفات وكلها سليمة ✔"),
                Some(dialect::Said::Damaged) => ("Download it again.", "نزّله من جديد."),
                Some(dialect::Said::Removed) => ("Removed. The game starts without it, and its files are in \"old files\" ✔", "أُزيل التعريب، وتبدأ اللعبة بدونه. ملفاته في مجلد old files ✔"),
                _ => ("", ""),
            };
            if !en.is_empty() {
                ui.label(RichText::new(tr(&l, en, ar)).color(if said == Some(dialect::Said::Damaged) { warn } else { Color32::from_rgb(145, 220, 175) }));
            }
            if ready {
                desc_label(ui, &l, tr_wrap(&l, "In the game's settings choose English as the language and turn the subtitles on.", "في إعدادات اللعبة اختر English للغة، وفعّل ترجمة الحوارات.", 90));
            }
            if !saudi {
                ui.add_space(4.0);
                row(ui, &l, |ui| {
                    let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                    for (english, en, ar) in [(false, "All in Arabic", "كلها بالعربية"), (true, "English menus", "القوائم بالإنجليزية")] {
                        if chip(ui, tr(&l, en, ar), self.s.arabic_english_ui == english, half).clicked() {
                            self.s.arabic_english_ui = english;
                        }
                    }
                });
            }
            ui.add_space(4.0);
            ui.add_enabled_ui(!busy && !running && !loading, |ui| {
                row_wrap(ui, &l, |ui| {
                    if !ready && chip(ui, tr(&l, &format!("Download ({} MB)", d.size() >> 20), &format!("تنزيل ({} ميغابايت)", d.size() >> 20)), true, 170.0).clicked() {
                        dialect::start(d, &self.dialect, ctx.clone());
                    }
                    if (d.ready() || said == Some(dialect::Said::Damaged)) && ui.button(tr(&l, "Remove the translation", "إزالة التعريب")).clicked() {
                        let done = dialect::remove(d, &Path::new(&self.s.victory_exe()).parent().map(|p| p.join("mods")).unwrap_or_default());
                        *self.dialect.lock().unwrap() = match done {
                            Ok(()) => dialect::Job { said: Some(dialect::Said::Removed), ..Default::default() },
                            Err(e) => dialect::Job { error: e.to_string(), ..Default::default() },
                        };
                    }
                    if ui.button(tr(&l, "Check again", "تحديث الحالة")).clicked() {
                        dialect::check(d, &self.dialect, ctx.clone());
                    }
                });
            });
            if running {
                ui.label(RichText::new(tr(&l, "Close the game to change the translation.", "أغلق اللعبة لتغيير التعريب.")).weak());
            }
        });
    }

    fn arabic_card(&mut self, ui: &mut egui::Ui, running: bool, ctx: &egui::Context) {
        use arabic::{Action, State};
        let l = self.s.lang.clone();
        let game = self.s.game_dir.trim().to_owned();
        if !game.is_empty() && !self.arabic_asked {
            self.arabic_asked = true;
            arabic::run(game.clone(), Action::Status, self.arabic.clone(), ctx.clone());
        }
        let (busy, status, mut note, failed, bar, done, have, latest) = {
            let j = self.arabic.lock().unwrap();
            (j.running, j.status.clone(), j.note.clone(), j.failed, j.bar.clone(), j.done.clone(), j.installed_version.clone(), j.latest_version.clone())
        };
        // A newer translation than the one in the game (its number, not the installer's).
        let update = match (&have, &latest) {
            (Some(h), Some(n)) if status.state == State::Installed && arabic::newer(n, h) => Some((h.clone(), n.clone())),
            _ => None,
        };
        if note.is_empty() && !busy {
            let (en, ar) = match (&done, failed) {
                (Some(Action::Status) | None, false) => ("", ""),
                (Some(Action::Install { .. }), false) => ("Installed ✔", "تم التثبيت ✔"),
                (Some(Action::Ui { .. }), false) => ("Interface language changed ✔", "تم تغيير لغة الواجهة ✔"),
                (Some(Action::AddVideos), false) => ("Videos added ✔", "تمت إضافة الفيديوهات ✔"),
                (Some(Action::Uninstall), false) => ("Removed: the original files are back ✔", "تمت الإزالة وأُعيدت الملفات الأصلية ✔"),
                (_, true) => ("It did not finish, and the installer gave no reason. Close the game and any torrent program, check the free space, then try again.", "لم يكتمل، ولم يذكر المثبّت السبب. أغلق اللعبة وأي برنامج تورنت، وتأكد من المساحة الفارغة، ثم حاول مرة أخرى."),
            };
            note = tr(&l, en, ar);
        } else if failed && note.chars().any(|c| ('\u{600}'..='\u{6FF}').contains(&c)) {
            // The installer's own reason, in Arabic.
            note = tr_wrap("ar", "", &note, 90);
        }
        ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| {
            page_title(ui, tr(&l, "Arabic translation", "التعريب"), None);
            ui.add_space(6.0);
            card(ui, &tr(&l, "Dialect", "اللهجة"), |ui| {
                ui.add_enabled_ui(!busy && !running && !self.dialect.lock().unwrap().running, |ui| {
                    row(ui, &l, |ui| {
                        let third = (ui.available_width() - ui.spacing().item_spacing.x * 2.0) / 3.0;
                        for (id, en, ar) in [("", "Modern Standard", "الفصحى"), ("saudi", "Saudi (18+)", "السعودية (+18)"), ("egyptian", "Egyptian (18+)", "المصرية (+18)")] {
                            if chip(ui, tr(&l, en, ar), self.s.arabic_dialect == id, third).clicked() {
                                self.s.arabic_dialect = id.into();
                                *self.dialect.lock().unwrap() = Default::default();
                            }
                        }
                    });
                });
            });
            if let Some(d) = dialect::find(&self.s.arabic_dialect) {
                self.dialect_card(ui, d, busy, running, ctx);
                if bar.is_some() || run::arabic_installed(&game) {
                    // The other translation is in the game's files: it goes out first.
                    card(ui, "", |ui| {
                        let warn = Color32::from_rgb(255, 190, 90);
                        ui.label(RichText::new(if bar.is_some() { tr(&l, "Removing the translation... This can take several minutes.", "جارٍ إزالة التعريب الفصيح... قد يستغرق بضع دقائق.") } else { tr(&l, "The translation in Modern Standard Arabic is in the game: remove it first, the two do not work together.", "التعريب الفصيح مثبّت في اللعبة: أزله أولًا، فلا يعمل الاثنان معًا.") }).color(warn));
                        if !note.is_empty() && failed {
                            ui.label(RichText::new(&note).color(warn));
                        }
                        if self.s.voice_on && voice::ready() {
                            desc_label(ui, &l, tr_wrap(&l, "Mandy's voice was prepared from the translated game: prepare it again afterwards, from the Mods page.", "جُهّز صوت ماندي من اللعبة المعرّبة: جهّزه من جديد بعد الإزالة من صفحة المودات.", 90));
                        }
                        if ui.add_enabled(!busy && !running, egui::Button::new(tr(&l, "Remove it and put the original files back", "إزالته وإعادة الملفات الأصلية"))).clicked() {
                            let _ = saves::Store::new().keep("arabic");
                            arabic::run(game.clone(), Action::Uninstall, self.arabic.clone(), ctx.clone());
                        }
                    });
                }
                return;
            }
            // The state, as the home page shows the engine's: its word on the title's line.
            let (en, ar, colour) = match status.state {
                _ if busy => ("Working…", "جارٍ العمل…", SUNSET_PEACH),
                State::Installed => ("✔ Installed", "مثبّت ✔", READY_GREEN),
                State::NotInstalled => ("Not installed", "غير مثبّت", Color32::from_gray(170)),
                State::Broken => ("Stopped halfway", "لم يكتمل", Color32::from_rgb(255, 130, 120)),
                State::Unsupported => ("Not the original 1.0.2.1", "ليست النسخة 1.0.2.1", Color32::from_rgb(255, 130, 120)),
                State::Unknown => ("Unknown", "غير معروفة", Color32::from_gray(170)),
            };
            card(ui, "", |ui| {
                row(ui, &l, |ui| {
                    ui.label(RichText::new(tr(&l, "Translation state", "حالة التعريب")).size(19.0).strong());
                    ui.label(RichText::new(tr(&l, en, ar)).size(16.0).strong().color(colour));
                });
                let detail = match status.state {
                    _ if busy => tr(&l, "This can take several minutes.", "قد يستغرق بضع دقائق."),
                    State::Installed if have.as_deref().is_some_and(arabic::for_other_launchers) => tr_wrap(&l, "This version does not work through Sunline: remove it, then install the translation again.", "هذا الإصدار لا يعمل مع Sunline: أزله، ثم ثبّت التعريب من جديد.", 90),
                    State::Installed => format!(
                        "{} · {}",
                        if status.videos { tr(&l, "with videos", "مع الفيديوهات") } else { tr(&l, "no videos", "بدون الفيديوهات") },
                        if status.english_ui { tr(&l, "English interface", "واجهة إنجليزية") } else { tr(&l, "Arabic interface", "واجهة عربية") }
                    ),
                    State::Broken => tr(&l, "A past install stopped halfway: remove it first.", "لم يكتمل تثبيت سابق: أزل التعريب أولًا."),
                    State::Unsupported => tr(&l, "These game files are not the original 1.0.2.1.", "ملفات اللعبة ليست النسخة الأصلية 1.0.2.1."),
                    State::Unknown => tr(&l, "Press Check again.", "اضغط «تحديث الحالة»."),
                    State::NotInstalled => tr(&l, "Works with every engine.", "يعمل مع كل المحركات."),
                };
                ui.label(RichText::new(detail).color(Color32::GRAY));
                if let Some(b) = bar.filter(|_| busy) {
                    let (en, ar) = match b.phase {
                        arabic::Phase::Installer => ("Downloading the installer", "تنزيل المثبّت"),
                        arabic::Phase::Videos => ("Downloading the videos", "تنزيل الفيديوهات"),
                        arabic::Phase::Install => ("Installing", "جاري التثبيت"),
                    };
                    let mut text = tr(&l, en, ar);
                    if let Some(f) = b.fraction() {
                        text += &format!(" · {:.0}% · {} / {} MB", f * 100.0, b.done >> 20, b.total >> 20);
                        match b.rate_and_left() {
                            Some((rate, left)) => {
                                text += &format!(" · {:.1} MB/s · {} {}", rate / 1048576.0, tr(&l, "left", "متبقي"), arabic::clock(left))
                            }
                            None => text += &tr(&l, " · working out the time left…", " · جارٍ حساب الوقت المتبقي…"),
                        }
                    } else {
                        text += &format!(" · {} {}", arabic::clock(b.since.elapsed().as_secs()), tr(&l, "so far", "مضت"));
                    }
                    // The words above the bar, on the language's side (the bar's own text sits left).
                    ui.label(text);
                    let p = egui::ProgressBar::new(b.fraction().unwrap_or(0.0)).animate(b.fraction().is_none());
                    ui.add(p);
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                }
                if !note.is_empty() {
                    let colour = if failed { Color32::from_rgb(255, 180, 110) } else { Color32::from_rgb(145, 220, 175) };
                    ui.label(RichText::new(&note).color(colour));
                }
                // The translation's own update: its newest installer over the one in the game
                // (it keeps the backups, the videos and the interface language).
                if let Some((have, new)) = &update {
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr(&l, &format!("A newer translation is out: {new} (yours: {have})"), &format!("يوجد تحديث للتعريب: {new} (عندك {have})"))).strong().color(SUNSET_PEACH));
                    if running {
                        ui.label(RichText::new(tr(&l, "Close the game first.", "أغلق اللعبة أولًا.")).small().color(Color32::GRAY));
                    }
                    let go = egui::Button::new(RichText::new(tr(&l, "⬇  Update the translation", "تحديث التعريب  ⬇")).strong().color(SUNSET_BG))
                        .fill(SUNSET_ACTION).min_size(egui::vec2(180.0, 32.0));
                    if ui.add_enabled(!busy && !running, go).clicked() {
                        arabic::run(game.clone(), Action::Install { english_ui: status.english_ui, videos: false }, self.arabic.clone(), ctx.clone());
                    }
                }
            });
            // The game's interface language, as two choices like the graphics page's.
            card(ui, &tr(&l, "Game interface", "لغة واجهة اللعبة"), |ui| {
                row(ui, &l, |ui| {
                    let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0;
                    if chip(ui, tr(&l, "All in Arabic", "كلها بالعربية"), !self.s.arabic_english_ui, half).clicked() {
                        self.s.arabic_english_ui = false;
                    }
                    if chip(ui, tr(&l, "English menus", "القوائم بالإنجليزية"), self.s.arabic_english_ui, half)
                        .on_hover_text(tr(&l, "Menus, objectives and help in English; dialogue and phone in Arabic.", "القوائم والمهام والمساعدة بالإنجليزية، والحوار والهاتف بالعربية."))
                        .clicked()
                    {
                        self.s.arabic_english_ui = true;
                    }
                });
            });
            card(ui, &tr(&l, "When the game starts", "عند بدء اللعبة"), |ui| {
                row(ui, &l, |ui| {
                    let on = self.s.arabic_start;
                    let label = tr(&l, if on { "✔ Arabic, subtitles and speaker names" } else { "Arabic, subtitles and speaker names" }, if on { "العربية مع الترجمة واسم المتحدث ✔" } else { "العربية مع الترجمة واسم المتحدث" });
                    if chip(ui, label, on, 260.0).clicked() {
                        self.s.arabic_start = !on;
                    }
                });
                about(ui, &l, tr_wrap(&l, "Works when you have a save and no settings yet. A new player picks Arabic in the game.", "يعمل إذا كان لديك حفظ بلا إعدادات. اللاعب الجديد يختار العربية من داخل اللعبة.", 60));
            });
            card(ui, &tr(&l, "Translated videos", "الفيديوهات المترجمة"), |ui| {
                row(ui, &l, |ui| {
                    let on = self.s.arabic_videos;
                    if chip(ui, tr(&l, if on { "✔ With the videos" } else { "With the videos" }, if on { "مع الفيديوهات ✔" } else { "مع الفيديوهات" }), on, 170.0).clicked() {
                        self.s.arabic_videos = !on;
                    }
                    ui.label(RichText::new(tr(&l, "46 videos with on-screen text · 1.2 GB download", "46 فيديو فيها نصوص على الشاشة · تنزيل 1.2 غيغابايت")).color(Color32::GRAY));
                });
            });
            card(ui, "", |ui| {
                let mut todo: Option<Action> = None;
                ui.add_enabled_ui(!game.is_empty() && !busy && !running, |ui| {
                    row_wrap(ui, &l, |ui| {
                        match status.state {
                            State::Installed => {
                                if status.english_ui != self.s.arabic_english_ui && chip(ui, tr(&l, "Apply interface language", "تطبيق لغة الواجهة"), true, 170.0).clicked() {
                                    todo = Some(Action::Ui { english_ui: self.s.arabic_english_ui });
                                }
                                if self.s.arabic_videos && !status.videos && chip(ui, tr(&l, "Add the videos", "إضافة الفيديوهات"), true, 150.0).clicked() {
                                    todo = Some(Action::AddVideos);
                                }
                                if ui.button(tr(&l, "Remove the translation", "إزالة التعريب")).clicked() {
                                    todo = Some(Action::Uninstall);
                                }
                            }
                            State::Broken | State::Unknown if Path::new(&game).join("arabic-mod-backup").is_dir() => {
                                if ui.button(tr(&l, "Remove the translation", "إزالة التعريب")).clicked() {
                                    todo = Some(Action::Uninstall);
                                }
                            }
                            State::NotInstalled => {
                                if chip(ui, tr(&l, "Install the translation", "تثبيت التعريب"), true, 170.0).clicked() {
                                    todo = Some(Action::Install { english_ui: self.s.arabic_english_ui, videos: self.s.arabic_videos });
                                }
                            }
                            _ => {}
                        }
                        if ui.button(tr(&l, "Check again", "تحديث الحالة")).clicked() {
                            todo = Some(Action::Status);
                        }
                    });
                });
                if let Some(action) = todo {
                    if !matches!(action, Action::Status) {
                        let _ = saves::Store::new().keep("arabic");
                    }
                    arabic::run(game.clone(), action, self.arabic.clone(), ctx.clone());
                }
                if running {
                    ui.label(RichText::new(tr(&l, "Close the game to change the translation.", "أغلق اللعبة لتغيير التعريب.")).weak());
                }
            });
        });
    }

    fn reset_dialog(&mut self, ctx: &egui::Context, running: bool) {
        if !self.confirm_reset {
            return;
        }
        let l = self.s.lang.clone();
        egui::Window::new(tr(&l, "Reset all settings?", "هل تريد إعادة ضبط كل الإعدادات؟"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(tr(
                    &l,
                    "This clears the saved paths, language, drain and game preferences.",
                    "ستعود اللغة والمسارات والتصريف وإعدادات اللعبة إلى الوضع الافتراضي.",
                ));
                ui.horizontal(|ui| {
                    if ui.button(tr(&l, "Cancel", "إلغاء")).clicked() {
                        self.confirm_reset = false;
                    }
                    if ui.add_enabled(!running, egui::Button::new(tr(&l, "Reset all", "إعادة ضبط الكل"))).clicked() {
                        self.s = Settings::default();
                        self.s.pending_game.extend(GAME_ITEMS.iter().map(|item| item.var.to_owned()));
                        self.page = Page::Setup;
                        self.tab = 3;
                        self.confirm_reset = false;
                    }
                });
            });
    }

    /// The page-file warning before a game: fix it as administrator (one elevated PowerShell,
    /// setup\fix-pagefile.ps1, then a restart), play anyway, or cancel. Sunline itself stays a normal program.
    fn memory_dialog(&mut self, ctx: &egui::Context, running: bool) {
        let Some(text) = self.progress.lock().unwrap().memory_warning.clone() else { return };
        if running {
            return;
        }
        let l = self.s.lang.clone();
        let mut close = false;
        egui::Window::new(tr(&l, "Memory may run out in long sessions", "قد تنفد الذاكرة في الجلسات الطويلة"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(&text);
                ui.add_space(6.0);
                ui.label(RichText::new(tr(&l,
                    "Fix: Sunline sets the page file (asks for administrator once), then restart the PC.",
                    "الإصلاح: يضبط Sunline ملف التبديل (يطلب صلاحية المسؤول مرة واحدة)، ثم أعد تشغيل الجهاز.")).small());
                ui.horizontal(|ui| {
                    if ui.button(tr(&l, "Fix the page file", "أصلح ملف التبديل")).clicked() {
                        let msg = fix_pagefile(&l);
                        self.progress.lock().unwrap().log.push(msg);
                        close = true;
                    }
                    if ui.button(tr(&l, "Play anyway", "العب على أي حال")).clicked() {
                        self.s.memory_ack = true;
                        close = true;
                        self.progress.lock().unwrap().memory_warning = None;
                        self.start("play", ctx.clone());
                    }
                    if ui.button(tr(&l, "Cancel", "إلغاء")).clicked() {
                        close = true;
                    }
                });
            });
        if close {
            self.progress.lock().unwrap().memory_warning = None;
        }
    }

    fn navigation(&mut self, ctx: &egui::Context, running: bool) {
        let l = self.s.lang.clone();
        if l.is_empty() {
            return;
        }
        let panel = if l == "ar" {
            egui::SidePanel::right("navigation")
        } else {
            egui::SidePanel::left("navigation")
        };
        panel.exact_width(236.0).resizable(false).show_separator_line(false)
            .frame(egui::Frame::none().fill(SUNSET_BG).inner_margin(egui::Margin { left: 22.0, right: 22.0, top: 16.0, bottom: 24.0 }))
            .show(ctx, |ui| {
                ui.painter().rect_filled(ui.max_rect().expand(12.0), 16.0, Color32::from_rgb(28, 20, 39));
                ui.set_min_height(ui.available_height());
                // Eleven lines, lower in a low window so that all of them have their place.
                let tall = ((ui.available_height() - 78.0) / 11.0 - 3.0).clamp(28.0, 40.0);
                let align = if l == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
                let go = |app: &mut Self, page: Page| {
                    if page == Page::Game && !running {
                        app.s.adopt_menu();
                    }
                    app.page = page;
                };
                // What is not play is kept at the bottom.
                egui::TopBottomPanel::bottom("navigation_end").show_separator_line(false).frame(egui::Frame::none()).show_inside(ui, |ui| {
                    ui.with_layout(egui::Layout::top_down(align), |ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.separator();
                        ui.add_space(4.0);
                        if nav_item(ui, tall, matches!(self.page, Page::Advanced | Page::Setup), Icon::Gear, tr(&l, "Settings", "الإعدادات")).clicked() {
                            go(self, Page::Advanced);
                        }
                        if nav_item(ui, tall, self.page == Page::Diagnostics, Icon::Pulse, tr(&l, "Diagnostics", "التشخيص")).clicked() {
                            go(self, Page::Diagnostics);
                        }
                        self.update_box(ui, tall, running);
                        let other = if l == "ar" { "English".to_owned() } else { tr("ar", "", "العربية") };
                        if nav_item(ui, tall, false, Icon::Letters, other).clicked() {
                            self.s.lang = if l == "ar" { "en".into() } else { "ar".into() };
                        }
                    });
                });
                ui.with_layout(egui::Layout::top_down(align), |ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let (name, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 52.0), egui::Sense::hover());
                    let rtl = l == "ar";
                    if let Some(logo) = &self.logo {
                        let x = if rtl { name.right() - 24.0 } else { name.left() + 24.0 };
                        egui::Image::new((logo.id(), egui::vec2(36.0, 36.0))).rounding(10.0).paint_at(ui, egui::Rect::from_center_size(egui::pos2(x, name.center().y), egui::vec2(36.0, 36.0)));
                    }
                    let (x, side) = if rtl { (name.right() - 52.0, egui::Align2::RIGHT_CENTER) } else { (name.left() + 52.0, egui::Align2::LEFT_CENTER) };
                    ui.painter().text(egui::pos2(x, name.center().y), side, "Sunline", egui::FontId::new(20.0, egui::FontFamily::Name("bold".into())), TEXT);
                    ui.add_space(6.0);
                    for (page, icon, en, ar) in [
                        (Page::Home, Icon::Home, "Home", "الرئيسية"),
                        (Page::Game, Icon::Sliders, "Graphics", "الرسوم والأداء"),
                        (Page::Arabic, Icon::Letters, "Arabic translation", "التعريب"),
                        (Page::Mods, Icon::Puzzle, "Mods", "المودات"),
                        (Page::Cheats, Icon::Bolt, "Cheats", "الغش"),
                        (Page::Online, Icon::People, "Online", "الأونلاين"),
                        (Page::Saves, Icon::Save, "Saves", "التخزين"),
                    ] {
                        if nav_item(ui, tall, self.page == page, icon, tr(&l, en, ar)).clicked() {
                            go(self, page);
                        }
                    }
                });
            });
    }

    /// The settings page's own pages, as a row over it.
    fn settings_tabs(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| {
            page_title(ui, tr(&l, "Settings", "الإعدادات"), None);
            row_wrap(ui, &l, |ui| {
                for (i, en, ar) in [(3, "Files", "الملفات"), (0, "Engine", "المحرك"), (2, "Graphics", "إعدادات الرسوم"), (1, "Fixes", "الإصلاحات")] {
                    if chip(ui, tr(&l, en, ar), self.tab == i, 104.0).clicked() {
                        self.tab = i;
                    }
                }
            });
        });
        ui.add_space(8.0);
    }

    /// The sidebar's update box: check GitHub, get and put the new release, start it.
    fn update_box(&mut self, ui: &mut egui::Ui, tall: f32, running: bool) {
        let l = self.s.lang.clone();
        let state = self.update.lock().unwrap().clone();
        let small = |ui: &mut egui::Ui, text: String| {
            ui.add(egui::Label::new(egui::RichText::new(text).small().color(egui::Color32::from_gray(185))).wrap());
        };
        match &state {
            update::State::Checking => small(ui, tr(&l, "Checking for updates...", "جارٍ التحقق من التحديثات...")),
            update::State::Found(f) => {
                small(ui, tr(&l, &format!("Update found: build {} ({} MB)", f.build, f.size >> 20), &format!("يوجد تحديث: البناء {} ({} م.ب)", f.build, f.size >> 20)));
                if running {
                    small(ui, tr(&l, "Close the game first.", "أغلق اللعبة أولًا."));
                }
                if nav_item(ui, tall, false, Icon::Download, tr(&l, "Update", "تحديث")).clicked() && !running {
                    update::start_install(&self.update, f.clone());
                }
            }
            update::State::Getting { got, of } => {
                small(ui, tr(&l, "Downloading the update...", "جارٍ تنزيل التحديث..."));
                ui.add(egui::ProgressBar::new(if *of > 0 { *got as f32 / *of as f32 } else { 0.0 }).desired_height(6.0));
            }
            update::State::Installing => small(ui, tr(&l, "Installing the update...", "جارٍ تثبيت التحديث...")),
            update::State::Ready => {
                small(ui, tr(&l, "Update installed. Restart Sunline to use it.", "تم تثبيت التحديث. أعد تشغيل Sunline لاستخدامه."));
                if nav_item(ui, tall, false, Icon::Refresh, tr(&l, "Restart now", "أعد التشغيل الآن")).clicked() {
                    update::restart();
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            update::State::Idle | update::State::Latest(_) | update::State::Failed(_) => {
                if nav_item(ui, tall, false, Icon::Refresh, tr(&l, "Check for updates", "التحديثات")).clicked() {
                    update::start_check(&self.update);
                }
                match &state {
                    update::State::Latest(b) => small(ui, tr(&l, &format!("You have the latest version (build {b})."), &format!("لديك أحدث نسخة (البناء {b})."))),
                    // The reason is in English: on a line of its own, not mixed into the Arabic one.
                    update::State::Failed(e) => {
                        small(ui, tr(&l, "Could not update. Nothing was changed.", "تعذّر التحديث، ولم يتغيّر شيء."));
                        small(ui, e.clone());
                    }
                    _ => {}
                }
            }
        }
        if matches!(state, update::State::Checking | update::State::Getting { .. } | update::State::Installing) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        }
        // The bar is laid out by its height a frame ago: drawn once more when the box grew or shrank, or its
        // buttons would move at the player's next touch of the mouse, away from under it.
        let (id, height) = (egui::Id::new("update_box"), ui.min_rect().height());
        if ui.data(|d| d.get_temp::<f32>(id)) != Some(height) {
            ui.data_mut(|d| d.insert_temp(id, height));
            ui.ctx().request_repaint();
        }
    }

    /// The simple view: what is ready, and the one thing to do next.
    /// Each engine's shaders folder (its own): size, open and delete.
    fn shaders_card(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let engines = [("sunline5", ENGINE5), ("native5", "5.0 · Native"), ("vodka", ENGINE4), ("native", "4.0 · Native"), ("cnf", "Sunline CNF Engine"), ("darner", "Sunline Darner Engine")];
        if self.shader_sizes.as_ref().is_none_or(|s| s.len() != engines.len()) {
            self.shader_sizes = Some(engines.iter().map(|(e, _)| shaders::used_mb(e)).collect());
        }
        let sizes = self.shader_sizes.clone().unwrap_or_default();
        card(ui, &tr(&l, "Shaders", "ملفات الشيدرز"), |ui| {
            ui.label(tr(&l, "Each engine keeps its shaders in its own folder. Deleting them frees the space; the next start builds them again (it takes a while). Saves are not in it.", "كل محرك يحفظ الشيدرز في مجلده الخاص. حذفها يحرر المساحة، ويعيد أول تشغيل بعدها بناءها (يستغرق وقتًا). ملفات الحفظ ليست فيه."));
            for (i, (engine, name)) in engines.iter().enumerate() {
                row(ui, &l, |ui| {
                    let confirm = self.shader_delete == Some(i);
                    let label = if confirm { tr(&l, "Sure? Delete", "متأكد؟ احذف") } else { tr(&l, "Delete", "حذف") };
                    if ui.add_enabled(sizes[i] > 0, egui::Button::new(label)).clicked() {
                        if confirm {
                            shaders::delete(engine);
                            self.shader_delete = None;
                            self.shader_sizes = None;
                        } else {
                            self.shader_delete = Some(i);
                        }
                    }
                    if ui.button(tr(&l, "Open", "فتح")).clicked() {
                        let dir = shaders::dir(engine);
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = Command::new("explorer").arg(dir).spawn();
                    }
                    ui.label(format!("{name}: {} MB", sizes[i]));
                });
            }
        });
    }

    /// The last session of each engine side by side, so the two can be compared.
    fn sessions_card(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let logs = Path::new(&self.s.logs_dir);
        for (i, name) in SESSION_LOGS.iter().enumerate() {
            let path = logs.join(name);
            let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            if modified != self.sessions[i].0 {
                self.sessions[i] = (modified, modified.and_then(|_| summary::read(&path)));
            }
        }
        if self.sessions.iter().all(|s| s.1.is_none()) {
            return;
        }
        card(ui, &tr(&l, "Each engine's last session", "آخر جلسة لكل محرك"), |ui| {
            // The table in a plain left-to-right column of the card's width: a grid laid out in
            // the right-aligned page grew without end and egui's hit test then panicked.
            ui.vertical(|ui| {
            ui.set_max_width(ui.available_width());
            egui::Grid::new("sessions").striped(true).spacing([24.0, 6.0]).show(ui, |ui| {
                let rows: [(&str, &str, fn(&summary::Summary) -> String); 6] = [
                    ("Played", "مدة اللعب", |s| format!("{} min", s.seconds / 60)),
                    ("Median fps", "متوسط الإطارات", |s| format!("{:.0}", s.fps_median)),
                    ("Slowest tenth", "أدنى 10٪", |s| format!("{:.0}", s.fps_low)),
                    ("Stutters", "التقطعات", |s| s.hitches.to_string()),
                    ("RAM drains (least free)", "تصريف الذاكرة (أقل متاح)", |s| match s.least_free_mb {
                        Some(mb) => format!("{} ({mb} MB)", s.drains),
                        None => s.drains.to_string(),
                    }),
                    ("Errors", "الأخطاء", |s| if s.crashed { format!("{} ⚠", s.errors) } else { s.errors.to_string() }),
                ];
                let rtl = l == "ar";
                let mut head = vec!["", "Sunline 5.0", "Sunline 4.0", "CNF", "Darner"];
                if rtl {
                    head.reverse();
                }
                for h in head {
                    ui.strong(h);
                }
                ui.end_row();
                for (en, ar, f) in rows {
                    let mut cells: Vec<String> = vec![tr(&l, en, ar)];
                    cells.extend(self.sessions.iter().map(|s| s.1.as_ref().map(f).unwrap_or_else(|| "—".into())));
                    if rtl {
                        cells.reverse();
                    }
                    for c in cells {
                        ui.label(c);
                    }
                    ui.end_row();
                }
            });
            });
            if self.sessions.iter().any(|s| s.1.as_ref().is_some_and(|s| s.crashed)) {
                ui.label(RichText::new(tr(&l, "A session ended in a crash: its log is in the logs folder.", "انتهت إحدى الجلسات بانهيار: سجلّها في مجلد logs.")).color(Color32::from_rgb(255, 150, 120)));
            }
        });
    }

    fn guide(&mut self, ui: &mut egui::Ui, running: bool) {
        let l = self.s.lang.clone();
        let ready = self.s.ready_to_play();
        let was = self.s.build;
        // Darner and CNF are out of Sunline while their sources are offline (kept in "OLD ENGINE");
        // to bring one back, put its line back here:
        //   (Build::Cnf, "cnf", "Sunline CNF Engine  ·  Stable"),
        //   (Build::Nvidia, "darner", "Sunline Darner Engine  ·  Old"),
        let shaders_of = if self.s.engine5() { "sunline5" } else { "vodka" };
        // On a Radeon only the engine plays: an engine chosen before falls back to it.
        if !self.s.engine_on_this_card(self.s.build) {
            self.s.build = Build::Sunline;
        }
        if self.shader_sizes.as_ref().is_none_or(|s| s.len() != 1) {
            self.shader_sizes = Some(vec![shaders::size_mb(&shaders::dir(shaders_of))]);
        }
        let size = self.shader_sizes.as_ref().and_then(|s| s.first().copied()).unwrap_or(0);
        let rtl = l == "ar";
        let align = text_align(&l);
        // The picture: the player's own if chosen, else Sunline's sunset (assets/hero.jpg).
        let wrong = self.files.lock().unwrap().bad.as_ref().map_or(0, |b| b.iter().filter(|b| b.fault != gamecheck::Fault::Changed).count());
        let below = if running || (ready && wrong == 0) { 112.0 } else { 290.0 };
        let height = (ui.available_height() - below).clamp(260.0, 620.0);
        let (hero, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
        let sunset = picture(ui.ctx(), "sunset", include_bytes!("../assets/hero.jpg"));
        {
            let t = self.bg.as_ref().unwrap_or(&sunset);
            let ts = t.size_vec2();
            let scale = (hero.width() / ts.x).max(hero.height() / ts.y);
            let seen = egui::vec2(hero.width() / (ts.x * scale), hero.height() / (ts.y * scale));
            // The sunset is kept from its left side, where the palms and the sun are.
            let ours = sunset.id() == t.id();
            let uv = egui::Rect::from_center_size(egui::pos2(if ours { seen.x / 2.0 } else { 0.5 }, 0.5), seen);
            egui::Image::new((t.id(), hero.size())).uv(uv).rounding(16.0).paint_at(ui, hero);
        }
        // It fades into the page under the words.
        let fade = |a: f32| Color32::from_rgba_unmultiplied(SUNSET_BG.r(), SUNSET_BG.g(), SUNSET_BG.b(), (a * 255.0) as u8);
        let mut shade = egui::Mesh::default();
        let mid = hero.top() + hero.height() * 0.30;
        shade.colored_vertex(egui::pos2(hero.left(), mid), fade(0.0));
        shade.colored_vertex(egui::pos2(hero.right(), mid), fade(0.0));
        shade.colored_vertex(hero.right_bottom(), fade(0.97));
        shade.colored_vertex(hero.left_bottom(), fade(0.97));
        shade.add_triangle(0, 1, 2);
        shade.add_triangle(0, 2, 3);
        ui.painter().add(egui::Shape::mesh(shade));
        let mut words = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(hero.left() + 28.0, hero.bottom() - 190.0), egui::pos2(hero.right() - 28.0, hero.bottom()))).layout(egui::Layout::top_down(align)));
        {
            let ui = &mut words;
            let (status, tint) = if running {
                (tr(&l, "Running", "اللعبة تعمل"), SUNSET_PEACH)
            } else if ready && wrong > 0 {
                (tr(&l, "Game files incomplete", "ملفات اللعبة ناقصة"), SUNSET_PEACH)
            } else if ready {
                (tr(&l, "Ready to play", "جاهزة للعب"), READY_GREEN)
            } else {
                (tr(&l, "Setup needed", "يلزم الإعداد"), SUNSET_PEACH)
            };
            egui::Frame::none().fill(Color32::from_rgba_unmultiplied(20, 14, 29, 200)).rounding(13.0).inner_margin(egui::Margin::symmetric(12.0, 3.0)).show(ui, |ui| {
                ui.label(bold(status, 13.0).color(tint));
            });
            ui.label(bold("Grand Theft Auto VI", 36.0));
            ui.add_space(6.0);
            row(ui, &l, |ui| {
                ui.set_min_height(46.0);
                if running {
                    if quiet_button(ui, tr(&l, "Stop", "إيقاف"), 46.0).clicked() {
                        self.stop();
                    }
                } else if ready {
                    if main_button(ui, true, tr(&l, "Play", "تشغيل"), egui::vec2(170.0, 46.0)).clicked() {
                        self.start("play", ui.ctx().clone());
                    }
                } else if main_button(ui, true, tr(&l, "Finish the setup", "أكمل الإعداد"), egui::vec2(170.0, 46.0)).clicked() {
                    self.page = Page::Setup;
                }
                if quiet_button(ui, tr(&l, "Graphics settings", "إعدادات الرسوم"), 46.0).clicked() {
                    if !running {
                        self.s.adopt_menu();
                    }
                    self.page = Page::Game;
                }
            });
            if !running {
                self.saves_line(ui);
            }
        }
        ui.add_space(14.0);
        if !ready && !running {
            // What is missing, in the order the setup asks for it.
            ui.with_layout(egui::Layout::top_down(align), |ui| {
                card(ui, &tr(&l, "Still missing", "ينقصك"), |ui| {
                    for (missing, en, ar) in [
                        (!Path::new(self.s.game_dir.trim()).is_dir(), "Choose the game folder", "اختر مجلد اللعبة"),
                        (Path::new(self.s.game_dir.trim()).is_dir() && !exe_there(&self.s.game_exe), "The game's EXE (game_scarlett_master.exe) is not in the game folder", "ملف تشغيل اللعبة (game_scarlett_master.exe) غير موجود في مجلد اللعبة"),
                        (!self.s.gpu_confirmed, "Choose the graphics card", "اختر كرت الرسوميات"),
                        (!(self.s.build == Build::Nvidia || self.s.build_current()), "The engine is missing: download Sunline again", "المحرك غير موجود: نزّل Sunline من جديد"),
                    ] {
                        if missing {
                            ui.label(RichText::new(tr(&l, &format!("• {en}"), &format!("• {ar}"))).color(SUNSET_PEACH));
                        }
                    }
                });
            });
        }
        // The game's files, when the check found some missing or cut short.
        if wrong > 0 && !running {
            ui.with_layout(egui::Layout::top_down(align), |ui| {
                card(ui, "", |ui| {
                    row(ui, &l, |ui| {
                        ui.label(RichText::new(tr(&l, &format!("Game files missing or unfinished: {wrong}"), &format!("ملفات اللعبة الناقصة أو غير المكتملة: {wrong}"))).color(SUNSET_PEACH));
                        if ui.button(tr(&l, "Show and repair", "عرض وإصلاح")).clicked() {
                            self.page = Page::Advanced;
                            self.tab = 3;
                        }
                    });
                });
            });
        }
        // Three doors: the engine, the translation, playing together.
        let dir = if rtl { egui::Layout::right_to_left(egui::Align::Min) } else { egui::Layout::left_to_right(egui::Align::Min) };
        // The translation's state is a small file of the game folder: read every few seconds.
        let now = ui.input(|i| i.time);
        if self.arabic_seen.is_none_or(|(at, _)| now - at > 4.0) {
            self.arabic_seen = Some((now, run::arabic_installed(&self.s.game_dir)));
        }
        let arabic = self.arabic_seen.is_some_and(|(_, on)| on);
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 84.0), dir, |ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let w = (ui.available_width() - 24.0) / 3.0;
            let built = self.s.build_current();
            let about = if built { tr(&l, &format!("Ready · shaders {size} MB"), &format!("جاهز · الشيدرز {size} MB")) } else { tr(&l, "Missing", "غير موجود") };
            let engine = home_card(ui, w, Icon::Chip, self.s.engine_name().into(), about, if built { READY_GREEN } else { SUNSET_PEACH });
            if self.s.engine5() {
                new_tag(ui, engine.rect, rtl);
            }
            if engine.clicked() {
                self.page = Page::Advanced;
                self.tab = 0;
            }
            let dialect = dialect::find(&self.s.arabic_dialect).filter(|d| !arabic && self.arabic_seen.is_some() && d.ready());
            let (about, tint) = if let Some(d) = dialect {
                (if d.id == "saudi" { tr(&l, "Saudi dialect", "اللهجة السعودية") } else { tr(&l, "Egyptian dialect", "اللهجة المصرية") }, READY_GREEN)
            } else if arabic { (tr(&l, "In the game", "مركّب في اللعبة"), READY_GREEN) } else { (tr(&l, "Not installed", "غير مركّب"), QUIET) };
            if home_card(ui, w, Icon::Letters, tr(&l, "Arabic translation", "التعريب"), about, tint).clicked() {
                self.page = Page::Arabic;
            }
            if home_card(ui, w, Icon::People, tr(&l, "Online", "الأونلاين"), tr(&l, "Play with your friends", "العب مع أصدقائك"), QUIET).clicked() {
                self.page = Page::Online;
            }
        });
        if self.s.build != was {
            let _ = saves::Store::new().keep("engine");
            self.shader_delete = None;
        }
    }

    fn pick_game_dir(&mut self) {
        if let Some(p) = rfd::FileDialog::new().pick_folder() {
            self.s.game_dir = p.to_string_lossy().into_owned();
            self.s.find_game(true);
        }
    }

    /// What is ready, the last start of this session and why it failed, and the logs.
    /// What is ready, the last start of the game (when, how long, how it ended), each engine's
    /// last session side by side, the logs, and tips.
    fn diagnostics(&mut self, ui: &mut egui::Ui, running: bool) {
        let l = self.s.lang.clone();
        let (failed, message, phase) = {
            let p = self.progress.lock().unwrap();
            (p.failed, p.finished_msg.clone(), p.phase.clone())
        };
        ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| {
            page_title(ui, tr(&l, "Diagnostics", "التشخيص"), None);
            ui.add_space(6.0);
            card(ui, &tr(&l, "Ready to play", "جاهزية التشغيل"), |ui| {
                let engine = self.s.engine_name();
                for (valid, en, ar) in [
                    (Path::new(self.s.game_dir.trim()).is_dir(), "Game folder", "مجلد اللعبة"),
                    (exe_there(&self.s.game_exe), "Game EXE", "ملف تشغيل اللعبة"),
                    (self.s.gpu_confirmed, "Graphics card", "كرت الرسوميات"),
                    (self.s.build == Build::Nvidia || self.s.build_current(), engine, engine),
                ] {
                    row(ui, &l, |ui| {
                        opt_label(ui, tr(&l, en, ar));
                        let (text, colour) = if valid { (tr(&l, "✔ Ready", "جاهز ✔"), READY_GREEN) } else { (tr(&l, "Check setup", "راجع الإعداد"), SUNSET_PEACH) };
                        ui.label(RichText::new(text).strong().color(colour));
                    });
                }
                if let Some(error) = &self.save_error {
                    ui.label(RichText::new(tr(&l, "Could not save settings", "تعذّر حفظ الإعدادات")).color(SUNSET_PEACH)).on_hover_text(error.as_str());
                }
                ui.add_space(4.0);
                row(ui, &l, |ui| {
                    if ui.add_enabled(!running, egui::Button::new(tr(&l, "Game setup", "إعداد اللعبة"))).clicked() {
                        self.page = Page::Setup;
                    }
                    if ui.button(tr(&l, "Open logs", "فتح السجلات")).clicked() {
                        self.open_logs();
                    }
                });
            });
            self.last_play_card(ui, running, failed, &message, &phase);
            if !running {
                self.sessions_card(ui);
            }
        card(ui, &tr(&l, "Good to know", "نصائح مهمة"), |ui| {
            ui.label(tr(&l, "•  NVIDIA Control Panel > Shader Cache Size > Unlimited.", "•  لوحة تحكم NVIDIA > Shader Cache Size > Unlimited."));
            ui.label(tr(&l, "•  Windows paging file: 16 to 48 GB on an SSD.", "•  ملف ترحيل الصفحات في ويندوز: من 16 إلى 48 غيغابايت على قرص SSD."));
            ui.label(tr(&l, "•  Close the browser and Discord while playing.", "•  أغلق المتصفح وديسكورد أثناء اللعب."));
            ui.label(tr(&l, "•  The first session after a change builds shaders: missing shapes for a minute are normal.", "•  أول جلسة بعد أي تغيير تبني الشيدرز، لذا فغياب بعض العناصر لمدة دقيقة أمر طبيعي."));
        });
        });
    }

    /// The newest session of any engine: which engine, when it ended and how long the game ran,
    /// and how it ended (this run's message when Sunline started it).
    fn last_play_card(&mut self, ui: &mut egui::Ui, running: bool, failed: bool, message: &str, phase: &str) {
        let l = self.s.lang.clone();
        let logs = Path::new(&self.s.logs_dir);
        let names = [ENGINE5, ENGINE4, "Sunline CNF Engine", "Sunline Darner Engine"];
        let newest = SESSION_LOGS
            .iter()
            .enumerate()
            .filter_map(|(i, f)| std::fs::metadata(logs.join(f)).and_then(|m| m.modified()).ok().map(|t| (t, i)))
            .max();
        card(ui, &tr(&l, "Last start", "آخر تشغيل"), |ui| {
            if running {
                ui.label(RichText::new(tr(&l, "The game is running now", "اللعبة تعمل الآن")).strong().color(READY_GREEN));
                return;
            }
            let Some((when, i)) = newest else {
                ui.label(RichText::new(tr(&l, "The game has not been started yet", "لم تُشغَّل اللعبة بعد")).color(Color32::GRAY));
                return;
            };
            if self.sessions[i].0 != Some(when) {
                self.sessions[i] = (Some(when), summary::read(&logs.join(SESSION_LOGS[i])));
            }
            let ago = when.elapsed().map(|d| d.as_secs()).unwrap_or(0);
            let ago = if ago < 3600 {
                tr(&l, &format!("{} min ago", ago / 60), &format!("قبل {} دقيقة", ago / 60))
            } else if ago < 86400 {
                tr(&l, &format!("{} h ago", ago / 3600), &format!("قبل {} ساعة", ago / 3600))
            } else {
                tr(&l, &format!("{} days ago", ago / 86400), &format!("قبل {} يوم", ago / 86400))
            };
            let played = self.sessions[i].1.as_ref().map(|s| s.seconds).unwrap_or(0);
            let played = if played >= 3600 {
                tr(&l, &format!("{} h {} min", played / 3600, played % 3600 / 60), &format!("{} ساعة و{} دقيقة", played / 3600, played % 3600 / 60))
            } else {
                tr(&l, &format!("{} min", played / 60), &format!("{} دقيقة", played / 60))
            };
            for (en, ar, value) in [("Engine", "المحرك", names[i].to_owned()), ("Ended", "انتهى", ago), ("Played", "مدة اللعب", played)] {
                row(ui, &l, |ui| {
                    opt_label(ui, RichText::new(tr(&l, en, ar)).color(Color32::GRAY));
                    ui.label(RichText::new(value).strong());
                });
            }
            let crashed = self.sessions[i].1.as_ref().is_some_and(|s| s.crashed);
            let (text, colour) = if !message.is_empty() {
                (message.to_owned(), if failed { SUNSET_PEACH } else { READY_GREEN })
            } else if crashed {
                (tr(&l, "It ended with a crash: open the logs", "انتهت بتعطّل: افتح السجلات"), SUNSET_PEACH)
            } else {
                (tr(&l, "Ended normally", "انتهت بشكل طبيعي"), READY_GREEN)
            };
            row(ui, &l, |ui| {
                opt_label(ui, RichText::new(tr(&l, "Result", "النتيجة")).color(Color32::GRAY));
                ui.label(RichText::new(text).strong().color(colour));
            });
            if failed && !phase.is_empty() {
                desc_label(ui, &l, phase.to_owned());
            }
        });
    }

    /// SUNLINE_SHOTS: one picture per page, tab and language, saved as PNG; the language is
    /// put back after. The window is closed when the last one is saved.
    fn take_shots(&mut self, ctx: &egui::Context) {
        let Some(mut shots) = self.shots.take() else { return };
        const PAGES: [(&str, Page, bool, usize); 11] = [
            ("home", Page::Home, false, 0), ("graphics-quick", Page::Game, false, 0), ("graphics-all", Page::Game, true, 0),
            ("arabic", Page::Arabic, false, 0), ("settings-files", Page::Advanced, false, 3), ("settings-engine", Page::Advanced, false, 0),
            ("settings-graphics", Page::Advanced, false, 2), ("settings-fixes", Page::Advanced, false, 1), ("diagnostics", Page::Diagnostics, false, 0),
            ("setup", Page::Setup, false, 0), ("saves", Page::Saves, false, 0),
        ];
        if shots.lang.is_empty() {
            shots.lang = self.s.lang.clone();
            let _ = std::fs::create_dir_all(&shots.dir);
        }
        let total = PAGES.len() * 2;
        let saved = ctx.input(|i| i.raw.events.iter().find_map(|e| match e {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        }));
        if let Some(image) = saved {
            let (name, ..) = PAGES[shots.step % PAGES.len()];
            let lang = if shots.step < PAGES.len() { "ar" } else { "en" };
            let file = shots.dir.join(format!("{:02}-{lang}-{name}.png", shots.step + 1));
            let [w, h] = image.size;
            let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
            if let Some(buffer) = image::RgbaImage::from_raw(w as u32, h as u32, bytes) {
                let _ = buffer.save(&file);
            }
            shots.step += 1;
            shots.wait = 0;
        }
        if shots.step >= total {
            self.s.lang = shots.lang.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let (_, page, all, tab) = PAGES[shots.step % PAGES.len()];
        self.s.lang = if shots.step < PAGES.len() { "ar".into() } else { "en".into() };
        self.page = page;
        self.all_graphics = all;
        self.tab = tab;
        shots.wait += 1;
        // A few frames for the page to settle, then one picture.
        if shots.wait == 8 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
        ctx.request_repaint();
        self.shots = Some(shots);
    }

    fn open_logs(&self) {
        if std::fs::create_dir_all(&self.s.logs_dir).is_ok() {
            let _ = Command::new("explorer").arg(&self.s.logs_dir).spawn();
        }
    }

    fn stop(&mut self) {
        self.progress.lock().unwrap().stopped = true;
        if let Some(mut c) = self.child.lock().unwrap().take() {
            // Only stop this session and the children of its launcher.
            let mut k = Command::new("taskkill");
            k.args(["/f", "/t", "/pid", &c.id().to_string()]).stdout(Stdio::null()).stderr(Stdio::null());
            #[cfg(windows)]
            k.creation_flags(CREATE_NO_WINDOW);
            let _ = k.status();
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    fn load_bg(&mut self, ctx: &egui::Context) {
        if self.bg_loaded_for == self.s.background {
            return;
        }
        self.bg_loaded_for = self.s.background.clone();
        self.bg = None;
        if self.s.background.is_empty() {
            return;
        }
        if let Ok(img) = image::open(&self.s.background) {
            let img = img.to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let c = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            self.bg = Some(ctx.load_texture("bg", c, egui::TextureOptions::LINEAR));
        }
    }
}

/// English or Arabic; Arabic is shaped (joined letters) and laid out right to left,
/// which egui does not do by itself.
/// As [`tr`], for long Arabic text: broken into lines of at most `width` characters before it is
/// shaped, so each line reads right to left in order (egui's own wrapping would cut the visual
/// order and put the end of the sentence on the first line).
/// A short description under an option: Arabic keeps the lines `tr_wrap` made (egui's own wrapping
/// would reorder them); English wraps as usual.
fn desc_label(ui: &mut egui::Ui, lang: &str, text: String) {
    let label = egui::Label::new(RichText::new(text).color(Color32::from_gray(150)));
    if lang == "ar" {
        ui.add(label.wrap_mode(egui::TextWrapMode::Extend));
    } else {
        ui.add(label);
    }
}

fn tr_wrap(lang: &str, en: &str, ar: &str, width: usize) -> String {
    if lang != "ar" {
        return en.to_string();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in ar.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    // Each line shaped on its own: shaped together, the line break moves to the start of the line.
    lines.iter().map(|line| tr(lang, en, line)).collect::<Vec<_>>().join("\n")
}

fn tr(lang: &str, en: &str, ar: &str) -> String {
    if lang != "ar" {
        return en.to_string();
    }
    let shaped = ar_reshaper::ArabicReshaper::default().reshape(ar);
    let bidi = unicode_bidi::BidiInfo::new(&shaped, Some(unicode_bidi::Level::rtl()));
    let mut visual = String::with_capacity(shaped.len());
    for (i, para) in bidi.paragraphs.iter().enumerate() {
        if i != 0 {
            visual.push('\n');
        }
        let (levels, runs) = bidi.visual_runs(para, para.range.clone());
        for run in runs {
            if levels[run.start].is_rtl() {
                visual.extend(shaped[run].chars().rev().map(|c| match c {
                    '(' => ')',
                    ')' => '(',
                    '[' => ']',
                    ']' => '[',
                    '{' => '}',
                    '}' => '{',
                    '«' => '»',
                    '»' => '«',
                    _ => c,
                }));
            } else {
                // The mark that keeps "/pvp" in its order is not drawn.
                visual.extend(shaped[run].chars().filter(|c| *c != '\u{200E}'));
            }
        }
    }
    visual
}

#[cfg(test)]
mod localization_tests {
    use super::{nr_risk, tr, BTreeMap};

    #[test]
    fn dlss5_is_risky_only_beside_frames_the_unlocker_makes() {
        let pick = |fg: &str, by: &str| BTreeMap::from([("neural_rendering", "on"), ("frame_generation", fg), ("frame_generator", by)].map(|(k, v)| (k.to_owned(), v.to_owned())));
        for (card, risky) in [("GeForce RTX 3050", [true, true]), ("GeForce RTX 4070 Ti", [false, true]), ("GeForce RTX 5070", [false, false])] {
            assert_eq!(["2x", "4x"].map(|fg| nr_risk(&pick(fg, "dlss"), card)), risky, "{card}");
            assert!(!nr_risk(&pick("2x", "fsr"), card));
        }
    }

    #[test]
    fn mirrors_parentheses_without_reversing_the_f1_shortcut() {
        assert!(tr("ar", "", "إعدادات اللعبة (F1)").starts_with("(F1) "));
        let console = tr("ar", "", "Series X (تفاصيل أكثر)");
        assert!(console.starts_with('('));
        assert!(console.ends_with(") Series X"));
        assert_eq!(tr("en", "Game settings (F1)", ""), "Game settings (F1)");
        assert!(tr("ar", "", "القتال بعد \u{200E}/pvp").starts_with("/pvp "));
    }
}

/// The game's EXE is there, in the folder chosen for the game.
fn exe_there(exe: &str) -> bool {
    !exe.trim().is_empty() && Path::new(exe.trim()).is_file()
}

/// What the game needs beside its EXE: its package's config and its 12 archives. Without them
/// the engines stop at the start (Darner says so; CNF and the engine see title 00000000 and the game
/// stops itself, 0x80000003).
const GAME_FILES: [&str; 13] = [
    "MicrosoftGame.config", "anim.rpf", "appdata0.rpf", "audio.rpf", "common.rpf", "data.rpf", "levels.rpf",
    "movies.rpf", "navmeshes.rpf", "packs.rpf", "script.rpf", "shaders.rpf", "textures.rpf",
];

/// The files of [`GAME_FILES`] missing beside the game EXE (none when no EXE is chosen yet).
fn missing_game_files(exe: &str) -> Vec<&'static str> {
    let Some(dir) = Path::new(exe.trim()).parent().filter(|_| !exe.trim().is_empty()) else { return Vec::new() };
    GAME_FILES.into_iter().filter(|f| !dir.join(f).is_file()).collect()
}

fn missing_files_text(l: &str, missing: &[&str]) -> String {
    let names = missing.join(", ");
    tr(l, &format!("The game's files are incomplete. Missing: {names}."), &format!("ملفات اللعبة ناقصة، والمفقود: {names}."))
}

fn no_exe_text(l: &str) -> String {
    tr(l, "The game's EXE (game_scarlett_master.exe) is not in the game folder", "ملف تشغيل اللعبة (game_scarlett_master.exe) غير موجود في مجلد اللعبة")
}

/// The game EXE in a folder, if there is one (the known name first, then any .exe at its top).
fn find_exe(dir: &Path) -> Option<PathBuf> {
    let known = dir.join("game_scarlett_master.exe");
    if known.is_file() {
        return Some(known);
    }
    std::fs::read_dir(dir).ok()?.filter_map(Result::ok).map(|e| e.path()).find(|p| {
        p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"))
            && p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with("game"))
    })
}

/// The graphics cards Windows lists; NVIDIA first if there is one (an AMD
/// processor's own graphics is listed too on many PCs).
/// The card, if it has been found yet: never waits (the window's thread must not).
/// See [`Settings::nr_risky`]. RTX 40 makes 2x by itself, RTX 20 and 30 none, RTX 50 all.
fn nr_risk(chosen: &BTreeMap<String, String>, card: &str) -> bool {
    let is = |key: &str, any: &[&str]| any.contains(&cnf_settings::value(chosen, key));
    let old = card.contains("RTX 20") || card.contains("RTX 30");
    is("neural_rendering", &["on"])
        && is("frame_generation", if old { &["2x", "3x", "4x"] } else { &["3x", "4x"] })
        && is("frame_generator", &["default", "dlss"])
        && !card.contains("RTX 50")
}

fn gpu_found() -> Option<Option<(Gpu, String)>> {
    GPU_FOUND.get().cloned()
}

static GPU_FOUND: std::sync::OnceLock<Option<(Gpu, String)>> = std::sync::OnceLock::new();

fn detect_gpu() -> Option<(Gpu, String)> {
    // Asked once per run and never longer than a few seconds: Windows' WMI can take
    // a long time (or not answer) on some PCs, and this runs on the window's thread,
    // which then showed a white window that did not answer.
    GPU_FOUND.get_or_init(detect_gpu_once).clone()
}

fn detect_gpu_once() -> Option<(Gpu, String)> {
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController).Name"]);
    cmd.stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let mut child = cmd.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut stdout, &mut text);
        text
    });
    let began = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if began.elapsed() < std::time::Duration::from_secs(4) => std::thread::sleep(std::time::Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let names = reader.join().ok()?;
    let lines: Vec<&str> = names.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if let Some(n) = lines.iter().find(|l| l.to_lowercase().contains("nvidia")) {
        return Some((Gpu::Nvidia, n.to_string()));
    }
    if let Some(n) = lines.iter().find(|l| { let l = l.to_lowercase(); l.contains("amd") || l.contains("radeon") }) {
        return Some((Gpu::Amd, n.to_string()));
    }
    None
}

/// The card, its memory, the RAM and the screen, as one line.
fn hardware_line(l: &str) -> String {
    // Asked in the background at start; until then the line says so instead of waiting.
    let (Some(hw), Some(card)) = (hardware::peek(), gpu_found()) else {
        return tr(l, "Checking this PC…", "جارٍ فحص الجهاز…");
    };
    let card = card.map(|(_, n)| n).unwrap_or_else(|| tr(l, "Card not known", "الكرت غير معروف"));
    let mut parts = vec![card];
    if let Some(v) = hw.vram_gb {
        parts.push(tr(l, &format!("{v} GB card memory"), &format!("ذاكرة الكرت {v} غيغابايت")));
    }
    if let Some(r) = hw.ram_gb {
        parts.push(tr(l, &format!("{r} GB RAM"), &format!("الذاكرة {r} غيغابايت")));
    }
    if let Some((w, h)) = hw.screen {
        parts.push(tr(l, &format!("screen {w}x{h}"), &format!("الشاشة {w}x{h}")));
    }
    parts.join(" · ")
}

/// A path inside the Sunline folder (next to Sunline.exe), so the folder can live anywhere.
fn here(rel: &str) -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(rel)))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| rel.to_string())
}

/// One typeface for Arabic and English (IBM Plex Sans Arabic, assets/fonts, SIL OFL 1.1), and its
/// heavier cut for titles and buttons; egui's own fonts stay behind it for symbols.
fn fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let mut bold = defs.families[&egui::FontFamily::Proportional].clone();
    for (name, bytes) in [
        ("plex", &include_bytes!("../assets/fonts/IBMPlexSansArabic-Regular.ttf")[..]),
        ("plex-bold", &include_bytes!("../assets/fonts/IBMPlexSansArabic-SemiBold.ttf")[..]),
    ] {
        defs.font_data.insert(name.into(), egui::FontData::from_static(bytes));
    }
    bold.insert(0, "plex-bold".into());
    bold.push("Hack".into()); // for ▲ ▼ and the like
    defs.families.insert(egui::FontFamily::Name("bold".into()), bold);
    let usual = defs.families.entry(egui::FontFamily::Proportional).or_default();
    usual.insert(0, "plex".into());
    usual.push("Hack".into());
    defs.families.entry(egui::FontFamily::Monospace).or_default().push("plex".into());
    ctx.set_fonts(defs);
}

/// Text in the heavier cut.
fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(egui::FontId::new(size, egui::FontFamily::Name("bold".into()))).color(TEXT)
}

/// A page's title and the quiet line under it.
fn page_title(ui: &mut egui::Ui, title: String, about: Option<String>) {
    ui.add_space(6.0);
    let title = ui.label(bold(title, 30.0)).rect;
    anchor(ui, HINT_TITLE, title);
    if let Some(about) = about {
        ui.label(RichText::new(about).color(QUIET));
    }
    ui.add_space(8.0);
}

/// The line drawings of the menu and the home cards, all of one weight.
#[derive(Clone, Copy, PartialEq)]
enum Icon {
    Home,
    Sliders,
    Letters,
    Puzzle,
    Bolt,
    People,
    Gear,
    Pulse,
    Refresh,
    Download,
    Chip,
    Person,
    Car,
    Shield,
    Target,
    Coin,
    Trophy,
    Gauge,
    Camera,
    Screen,
    Sun,
    Contrast,
    Bulb,
    Drop,
    Keyboard,
    Save,
    Bottle,
    Cactus,
    Sunset,
    Link,
}

/// A picture that is in Sunline itself, read once.
fn picture(ctx: &egui::Context, name: &'static str, bytes: &[u8]) -> egui::TextureHandle {
    let id = egui::Id::new(("picture", name));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t;
    }
    let img = image::load_from_memory(bytes).map(|i| i.to_rgba8()).unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    let pixels = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    let t = ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

fn draw_icon(p: &egui::Painter, c: egui::Pos2, kind: Icon, color: Color32) {
    let s = Stroke::new(1.6_f32, color);
    let at = |x: f32, y: f32| c + egui::vec2(x, y);
    let line = |pts: &[(f32, f32)], closed: bool| {
        let pts: Vec<egui::Pos2> = pts.iter().map(|(x, y)| at(*x, *y)).collect();
        p.add(if closed { egui::Shape::closed_line(pts, s) } else { egui::Shape::line(pts, s) });
    };
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| {
        let pts: Vec<egui::Pos2> = (0..=20).map(|i| (from + (to - from) * i as f32 / 20.0).to_radians()).map(|a| at(x + r * a.cos(), y + r * a.sin())).collect();
        p.add(egui::Shape::line(pts, s));
    };
    match kind {
        Icon::Home => {
            line(&[(-8.0, -0.5), (0.0, -7.5), (8.0, -0.5)], false);
            line(&[(-6.0, -2.0), (-6.0, 7.5), (6.0, 7.5), (6.0, -2.0)], false);
            line(&[(-2.0, 7.5), (-2.0, 2.5), (2.0, 2.5), (2.0, 7.5)], false);
        }
        Icon::Sliders => {
            for (y, x) in [(-5.0, 3.0), (0.0, -3.0), (5.0, 1.0)] {
                line(&[(-8.0, y), (x - 2.2, y)], false);
                line(&[(x + 2.2, y), (8.0, y)], false);
                p.circle_stroke(at(x, y), 2.2, s);
            }
        }
        Icon::Letters => {
            p.circle_stroke(c, 7.8, s);
            line(&[(-7.8, 0.0), (7.8, 0.0)], false);
            let half: Vec<(f32, f32)> = (0..=16).map(|i| (i as f32 / 16.0 * 180.0 - 90.0_f32).to_radians()).map(|a| (3.6 * a.cos(), 7.8 * a.sin())).collect();
            line(&half, false);
            line(&half.iter().map(|(x, y)| (-x, *y)).collect::<Vec<_>>(), false);
        }
        Icon::Puzzle => {
            for (x, y) in [(-4.3, -4.3), (-4.3, 4.3), (4.3, 4.3)] {
                p.rect_stroke(egui::Rect::from_center_size(at(x, y), egui::vec2(6.4, 6.4)), 1.5, s);
            }
            line(&[(4.3, -8.2), (8.2, -4.3), (4.3, -0.4), (0.4, -4.3)], true);
        }
        Icon::Bolt => line(&[(2.0, -8.0), (-6.0, 1.5), (-0.5, 1.5), (-2.0, 8.0), (6.0, -1.8), (0.5, -1.8)], true),
        Icon::People => {
            p.circle_stroke(at(-2.5, -3.6), 3.2, s);
            arc(-2.5, 7.6, 5.8, 180.0, 360.0);
            arc(3.4, -3.6, 3.2, -80.0, 80.0);
            arc(3.0, 7.6, 5.8, 290.0, 360.0);
        }
        Icon::Gear => {
            p.circle_stroke(c, 2.6, s);
            let teeth: Vec<(f32, f32)> = (0..32).map(|i| {
                let a = (i as f32 * 11.25).to_radians();
                let r = if i % 4 < 2 { 8.0 } else { 5.8 };
                (r * a.cos(), r * a.sin())
            }).collect();
            line(&teeth, true);
        }
        Icon::Pulse => line(&[(-8.5, 1.0), (-4.5, 1.0), (-2.0, -6.5), (2.0, 7.0), (4.2, 1.0), (8.5, 1.0)], false),
        Icon::Refresh => {
            arc(0.0, 0.0, 7.0, 200.0, 335.0);
            arc(0.0, 0.0, 7.0, 20.0, 155.0);
            line(&[(7.3, -7.3), (7.0, -2.8), (2.6, -3.4)], false);
            line(&[(-7.3, 7.3), (-7.0, 2.8), (-2.6, 3.4)], false);
        }
        Icon::Download => {
            line(&[(0.0, -7.5), (0.0, 3.0)], false);
            line(&[(-4.0, -1.0), (0.0, 3.0), (4.0, -1.0)], false);
            line(&[(-7.0, 7.0), (7.0, 7.0)], false);
        }
        Icon::Person => {
            p.circle_stroke(at(0.0, -3.8), 3.6, s);
            arc(0.0, 8.0, 6.8, 180.0, 360.0);
        }
        Icon::Car => {
            line(&[(-8.5, 4.0), (-8.5, 0.0), (-5.5, -1.0), (-3.2, -5.0), (3.2, -5.0), (5.5, -1.0), (8.5, 0.0), (8.5, 4.0)], true);
            line(&[(-5.5, -1.0), (5.5, -1.0)], false);
            for x in [-4.6, 4.6] {
                p.circle(at(x, 4.2), 2.2, SUNSET_PANEL, s);
            }
        }
        Icon::Shield => line(&[(0.0, -8.0), (6.8, -5.4), (6.8, 0.0), (4.4, 4.8), (0.0, 8.0), (-4.4, 4.8), (-6.8, 0.0), (-6.8, -5.4)], true),
        Icon::Target => {
            p.circle_stroke(c, 6.0, s);
            for (a, b) in [((0.0, -9.0), (0.0, -3.4)), ((0.0, 9.0), (0.0, 3.4)), ((-9.0, 0.0), (-3.4, 0.0)), ((9.0, 0.0), (3.4, 0.0))] {
                line(&[a, b], false);
            }
        }
        Icon::Coin => {
            p.circle_stroke(c, 7.8, s);
            p.text(c, egui::Align2::CENTER_CENTER, "$", egui::FontId::new(11.5, egui::FontFamily::Name("bold".into())), color);
        }
        Icon::Trophy => {
            line(&[(-4.6, -7.5), (4.6, -7.5), (4.4, -2.0), (2.4, 1.2), (0.0, 2.2), (-2.4, 1.2), (-4.4, -2.0)], true);
            line(&[(-4.6, -5.6), (-8.0, -5.6), (-7.2, -2.0), (-4.0, -0.6)], false);
            line(&[(4.6, -5.6), (8.0, -5.6), (7.2, -2.0), (4.0, -0.6)], false);
            line(&[(0.0, 2.2), (0.0, 7.0)], false);
            line(&[(-4.0, 7.2), (4.0, 7.2)], false);
        }
        Icon::Gauge => {
            arc(0.0, 2.0, 8.2, 150.0, 390.0);
            line(&[(0.0, 2.0), (3.8, -2.6)], false);
            p.circle_filled(at(0.0, 2.0), 1.8, color);
        }
        Icon::Camera => {
            p.rect_stroke(egui::Rect::from_center_size(at(-2.0, 0.0), egui::vec2(12.0, 10.0)), 2.0, s);
            line(&[(4.0, -1.4), (8.4, -4.2), (8.4, 4.2), (4.0, 1.4)], false);
        }
        Icon::Screen => {
            p.rect_stroke(egui::Rect::from_center_size(at(0.0, -1.6), egui::vec2(16.0, 11.0)), 1.8, s);
            line(&[(0.0, 4.0), (0.0, 7.2)], false);
            line(&[(-4.0, 7.4), (4.0, 7.4)], false);
        }
        Icon::Sun => {
            p.circle_stroke(c, 3.6, s);
            for i in 0..8 {
                let (y, x) = (i as f32 * 45.0).to_radians().sin_cos();
                line(&[(x * 6.0, y * 6.0), (x * 8.4, y * 8.4)], false);
            }
        }
        Icon::Contrast => {
            p.circle_stroke(c, 7.4, s);
            for y in [-4.5_f32, -1.5, 1.5, 4.5] {
                line(&[(0.0, y), ((7.0_f32 * 7.0 - y * y).sqrt(), y)], false);
            }
            line(&[(0.0, -7.4), (0.0, 7.4)], false);
        }
        Icon::Bulb => {
            arc(0.0, -2.0, 5.6, 130.0, 410.0);
            line(&[(-3.4, 2.4), (-2.6, 4.6), (2.6, 4.6), (3.4, 2.4)], false);
            line(&[(-2.0, 7.4), (2.0, 7.4)], false);
        }
        Icon::Drop => {
            arc(0.0, 2.2, 5.4, -20.0, 200.0);
            line(&[(-5.1, 0.4), (0.0, -8.0), (5.1, 0.4)], false);
        }
        Icon::Keyboard => {
            p.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(17.0, 11.0)), 2.0, s);
            for x in [-5.0, -1.7, 1.7, 5.0] {
                p.circle_filled(at(x, -2.0), 0.9, color);
            }
            line(&[(-4.0, 2.4), (4.0, 2.4)], false);
        }
        Icon::Save => {
            line(&[(-7.5, -7.5), (4.5, -7.5), (7.5, -4.5), (7.5, 7.5), (-7.5, 7.5)], true);
            line(&[(-3.6, -7.5), (-3.6, -3.4), (2.6, -3.4), (2.6, -7.5)], false);
            line(&[(-4.2, 7.5), (-4.2, 1.4), (4.2, 1.4), (4.2, 7.5)], false);
        }
        Icon::Bottle => {
            line(&[(-1.9, -8.5), (1.9, -8.5), (1.9, -4.0), (4.4, -0.8), (4.4, 8.5), (-4.4, 8.5), (-4.4, -0.8), (-1.9, -4.0)], true);
            line(&[(-4.4, 1.6), (4.4, 1.6)], false);
            line(&[(-4.4, 5.4), (4.4, 5.4)], false);
        }
        Icon::Cactus => {
            line(&[(-2.2, 8.0), (-2.2, -5.8)], false);
            arc(0.0, -5.8, 2.2, 180.0, 360.0);
            line(&[(2.2, -5.8), (2.2, 8.0)], false);
            line(&[(-2.2, 2.6), (-6.6, 2.6), (-6.6, -2.2)], false);
            line(&[(2.2, 0.4), (6.6, 0.4), (6.6, -4.2)], false);
            line(&[(-6.0, 8.2), (6.0, 8.2)], false);
        }
        Icon::Sunset => {
            arc(0.0, 3.0, 5.6, 180.0, 360.0);
            line(&[(-9.0, 3.0), (9.0, 3.0)], false);
            line(&[(-6.0, 6.4), (6.0, 6.4)], false);
            for (a, b) in [((0.0, -8.6), (0.0, -6.0)), ((-7.6, -5.4), (-5.9, -3.6)), ((7.6, -5.4), (5.9, -3.6))] {
                line(&[a, b], false);
            }
        }
        Icon::Link => {
            line(&[(-2.4, 2.4), (2.4, -2.4)], false);
            arc(4.0, -4.0, 3.9, -150.0, 60.0);
            arc(-4.0, 4.0, 3.9, 30.0, 240.0);
        }
        Icon::Chip => {
            p.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(11.0, 11.0)), 2.0, s);
            p.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(4.5, 4.5)), 1.0, s);
            for o in [-3.0, 3.0] {
                for (a, b) in [((o, -5.5), (o, -8.5)), ((o, 5.5), (o, 8.5)), ((-5.5, o), (-8.5, o)), ((5.5, o), (8.5, o))] {
                    line(&[a, b], false);
                }
            }
        }
    }
}

/// A line of the side menu: its drawing on the reading side, then its name.
fn nav_item(ui: &mut egui::Ui, tall: f32, selected: bool, icon: Icon, text: String) -> egui::Response {
    let rtl = ui.layout().horizontal_align() == egui::Align::RIGHT;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), tall), egui::Sense::click());
    let fill = if selected { SUNSET_SELECTED } else if response.hovered() { Color32::from_rgb(38, 27, 53) } else { Color32::TRANSPARENT };
    ui.painter().rect_filled(rect, 10.0, fill);
    let color = if selected { TEXT } else { Color32::from_rgb(190, 179, 205) };
    let (x, tx, side) = if rtl { (rect.right() - 22.0, rect.right() - 44.0, egui::Align2::RIGHT_CENTER) } else { (rect.left() + 22.0, rect.left() + 44.0, egui::Align2::LEFT_CENTER) };
    draw_icon(ui.painter(), egui::pos2(x, rect.center().y), icon, if selected { SUNSET_ACTION } else { color });
    let family = if selected { egui::FontFamily::Name("bold".into()) } else { egui::FontFamily::Proportional };
    ui.painter().text(egui::pos2(tx, rect.center().y), side, text, egui::FontId::new(15.0, family), color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The one button that matters on a page.
fn main_button(ui: &mut egui::Ui, enabled: bool, text: String, size: egui::Vec2) -> egui::Response {
    ui.add_enabled(enabled, egui::Button::new(bold(text, 18.0).color(SUNSET_BG)).fill(SUNSET_ACTION).rounding(size.y / 2.0).min_size(size))
}

/// The quiet ones beside it.
fn quiet_button(ui: &mut egui::Ui, text: String, height: f32) -> egui::Response {
    ui.add(egui::Button::new(bold(text, 15.0)).fill(Color32::from_rgba_unmultiplied(30, 20, 44, 190)).stroke(Stroke::new(1.0_f32, Color32::from_rgb(112, 92, 134))).rounding(height / 2.0).min_size(egui::vec2(0.0, height)))
}

/// "NEW" in a card's upper far corner.
fn new_tag(ui: &egui::Ui, card: egui::Rect, rtl: bool) {
    let at = if rtl { card.left_top() + egui::vec2(12.0, 10.0) } else { card.right_top() + egui::vec2(-52.0, 10.0) };
    let tag = egui::Rect::from_min_size(at, egui::vec2(40.0, 18.0));
    ui.painter().rect_filled(tag, 9.0, READY_GREEN);
    ui.painter().text(tag.center(), egui::Align2::CENTER_CENTER, "NEW", egui::FontId::new(11.0, egui::FontFamily::Name("bold".into())), SUNSET_BG);
}

/// A card of the home page: a drawing, a title and a quiet line; the whole of it is one button.
fn home_card(ui: &mut egui::Ui, width: f32, icon: Icon, title: String, about: String, tint: Color32) -> egui::Response {
    let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 84.0), egui::Sense::click());
    ui.painter().rect_filled(rect, 14.0, if response.hovered() { Color32::from_rgb(44, 31, 62) } else { SUNSET_PANEL });
    let flip = |x: f32| if rtl { rect.right() - x } else { rect.left() + x };
    let tile = egui::Rect::from_center_size(egui::pos2(flip(38.0), rect.center().y), egui::vec2(44.0, 44.0));
    ui.painter().rect_filled(tile, 10.0, Color32::from_rgb(52, 37, 72));
    draw_icon(ui.painter(), tile.center(), icon, SUNSET_PEACH);
    let side = if rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
    let clip = ui.painter().with_clip_rect(rect.shrink(6.0));
    clip.text(egui::pos2(flip(74.0), rect.center().y - 12.0), side, title, egui::FontId::new(16.0, egui::FontFamily::Name("bold".into())), TEXT);
    clip.text(egui::pos2(flip(74.0), rect.center().y + 13.0), side, about, egui::FontId::proportional(13.0), tint);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A page's main switch: an icon, its name and state, and the switch on the far side. True when it was changed.
fn banner(ui: &mut egui::Ui, l: &str, icon: Icon, title: String, state: String, tint: Color32, on: &mut bool) -> bool {
    let rtl = l == "ar";
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 84.0), egui::Sense::hover());
    let edge = if *on { Stroke::new(1.0_f32, Color32::from_rgb(134, 76, 96)) } else { Stroke::NONE };
    ui.painter().rect(rect, 14.0, if *on { Color32::from_rgb(52, 32, 60) } else { SUNSET_PANEL }, edge);
    let flip = |x: f32| if rtl { rect.right() - x } else { rect.left() + x };
    let tile = egui::Rect::from_center_size(egui::pos2(flip(40.0), rect.center().y), egui::vec2(46.0, 46.0));
    ui.painter().rect_filled(tile, 11.0, if *on { SUNSET_ACTION } else { Color32::from_rgb(52, 37, 72) });
    draw_icon(ui.painter(), tile.center(), icon, if *on { SUNSET_BG } else { QUIET });
    let side = if rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
    let name = ui.painter().text(egui::pos2(flip(78.0), rect.center().y - 13.0), side, title, egui::FontId::new(18.0, egui::FontFamily::Name("bold".into())), TEXT);
    anchor(ui, HINT_TITLE, name);
    ui.painter().text(egui::pos2(flip(78.0), rect.center().y + 14.0), side, state, egui::FontId::proportional(14.0), tint);
    let trail = if rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
    let mut far = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(20.0, 0.0))).layout(trail));
    toggle(&mut far, on).changed()
}

/// One of a page's ways, as a tile: its icon, name and one line; the chosen one is lit.
fn tab_tile(ui: &mut egui::Ui, l: &str, width: f32, icon: Icon, title: String, line: String, on: bool) -> egui::Response {
    let rtl = l == "ar";
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 66.0), egui::Sense::click());
    let lit = ui.is_enabled() || on;
    let fill = if on { Color32::from_rgb(92, 50, 84) } else if response.hovered() && ui.is_enabled() { Color32::from_rgb(44, 31, 62) } else { SUNSET_PANEL };
    ui.painter().rect(rect, 14.0, fill, if on { Stroke::new(1.0_f32, SUNSET_ACTION) } else { Stroke::NONE });
    let flip = |x: f32| if rtl { rect.right() - x } else { rect.left() + x };
    draw_icon(ui.painter(), egui::pos2(flip(28.0), rect.center().y), icon, if on { SUNSET_ACTION } else { QUIET });
    let side = if rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
    let clip = ui.painter().with_clip_rect(rect.shrink(6.0));
    clip.text(egui::pos2(flip(52.0), rect.center().y - 11.0), side, title, egui::FontId::new(15.5, egui::FontFamily::Name("bold".into())), if lit { TEXT } else { QUIET });
    clip.text(egui::pos2(flip(52.0), rect.center().y + 12.0), side, line, egui::FontId::proportional(13.0), QUIET);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Something to send to friends: what it is above it, itself large, and Copy, which answers for a moment.
fn copy_box(ui: &mut egui::Ui, l: &str, name: String, value: &str) {
    let rtl = l == "ar";
    ui.label(RichText::new(name).size(13.5).color(QUIET));
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), egui::Sense::hover());
    ui.painter().rect(rect, 10.0, Color32::from_rgb(18, 12, 27), Stroke::new(1.0_f32, Color32::from_rgb(134, 76, 96)));
    let (x, side) = if rtl { (rect.right() - 16.0, egui::Align2::RIGHT_CENTER) } else { (rect.left() + 16.0, egui::Align2::LEFT_CENTER) };
    ui.painter().text(egui::pos2(x, rect.center().y), side, value, egui::FontId::new(20.0, egui::FontFamily::Name("bold".into())), SUNSET_PEACH);
    let id = egui::Id::new(("copied", value));
    let now = ui.input(|i| i.time);
    let copied = ui.data(|d| d.get_temp::<f64>(id)).is_some_and(|t| now - t < 2.0);
    let far = if rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(7.0, 6.0))).layout(far));
    let text = if copied { tr(l, "Copied", "تم النسخ") } else { tr(l, "Copy", "نسخ") };
    if inside.add(egui::Button::new(bold(text, 14.0).color(SUNSET_BG)).fill(if copied { READY_GREEN } else { SUNSET_ACTION }).rounding(8.0).min_size(egui::vec2(86.0, 34.0))).clicked() {
        ui.ctx().copy_text(value.to_owned());
        ui.data_mut(|d| d.insert_temp(id, now));
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(2100));
    }
    ui.add_space(4.0);
}

/// Short facts on one quiet line, a dot between them, in the page's own direction.
fn dots(ui: &mut egui::Ui, l: &str, facts: &[String]) {
    row(ui, l, |ui| {
        for (i, f) in facts.iter().enumerate() {
            if i > 0 {
                ui.label(RichText::new("·").color(QUIET));
            }
            ui.label(RichText::new(f).size(14.0).color(QUIET));
        }
    });
}

/// A player in the lobby: the first letter of the name in a circle, the name, and where they are.
fn player_row(ui: &mut egui::Ui, l: &str, name: &str, playing: bool) {
    let rtl = l == "ar";
    let tint = if playing { READY_GREEN } else { SUNSET_PEACH };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::hover());
    let flip = |x: f32| if rtl { rect.right() - x } else { rect.left() + x };
    let (near, far) = if rtl { (egui::Align2::RIGHT_CENTER, egui::Align2::LEFT_CENTER) } else { (egui::Align2::LEFT_CENTER, egui::Align2::RIGHT_CENTER) };
    let y = rect.center().y;
    ui.painter().circle(egui::pos2(flip(16.0), y), 15.0, Color32::from_rgb(52, 37, 72), Stroke::new(1.5_f32, tint));
    let first = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    ui.painter().text(egui::pos2(flip(16.0), y), egui::Align2::CENTER_CENTER, first, egui::FontId::new(14.0, egui::FontFamily::Name("bold".into())), TEXT);
    ui.painter().text(egui::pos2(flip(42.0), y), near, name, egui::FontId::proportional(15.5), TEXT);
    ui.painter().text(egui::pos2(flip(rect.width()), y), far, if playing { tr(l, "in the game", "داخل اللعبة") } else { tr(l, "waiting", "في الانتظار") }, egui::FontId::proportional(13.5), tint);
}

/// One choice of a list, the whole row pressed to pick it; `button` on its far side. Returns (picked, button pressed).
fn pick_row(ui: &mut egui::Ui, l: &str, name: &str, on: bool, button: Option<String>) -> (bool, bool) {
    let rtl = l == "ar";
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::click());
    let fill = if on { SUNSET_SELECTED } else if response.hovered() { Color32::from_rgb(44, 31, 62) } else { Color32::from_rgb(38, 27, 53) };
    ui.painter().rect_filled(rect, 10.0, fill);
    let flip = |x: f32| if rtl { rect.right() - x } else { rect.left() + x };
    let dot = egui::pos2(flip(20.0), rect.center().y);
    ui.painter().circle_stroke(dot, 7.0, Stroke::new(1.5_f32, if on { SUNSET_ACTION } else { QUIET }));
    if on {
        ui.painter().circle_filled(dot, 3.8, SUNSET_ACTION);
    }
    let side = if rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
    ui.painter().text(egui::pos2(flip(38.0), rect.center().y), side, name, egui::FontId::proportional(15.0), if ui.is_enabled() { TEXT } else { QUIET });
    let far = if rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(6.0, 5.0))).layout(far));
    let pressed = button.is_some_and(|b| inside.add(egui::Button::new(RichText::new(b).size(13.0)).rounding(7.0)).clicked());
    (response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked(), pressed)
}

/// A mod's card: its icon, name, one line about it and its switch; what `body` draws goes under them.
fn mod_card(ui: &mut egui::Ui, l: &str, icon: Icon, title: String, line: String, on: &mut bool, body: impl FnOnce(&mut egui::Ui)) {
    let rtl = l == "ar";
    let edge = Stroke::new(1.0_f32, if *on { Color32::from_rgb(134, 76, 96) } else { SUNSET_PANEL });
    egui::Frame::none().fill(SUNSET_PANEL).stroke(edge).rounding(14.0).inner_margin(egui::Margin::symmetric(16.0, 12.0)).show(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), egui::Sense::hover());
        let flip = |x: f32| if rtl { rect.right() - x } else { rect.left() + x };
        let tile = egui::Rect::from_center_size(egui::pos2(flip(23.0), rect.center().y), egui::vec2(44.0, 44.0));
        ui.painter().rect_filled(tile, 11.0, if *on { SUNSET_ACTION } else { Color32::from_rgb(52, 37, 72) });
        draw_icon(ui.painter(), tile.center(), icon, if *on { SUNSET_BG } else { QUIET });
        let side = if rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
        ui.painter().text(egui::pos2(flip(60.0), rect.center().y - 11.0), side, title, egui::FontId::new(16.5, egui::FontFamily::Name("bold".into())), TEXT);
        ui.painter().text(egui::pos2(flip(60.0), rect.center().y + 13.0), side, line, egui::FontId::proportional(13.5), QUIET);
        let trail = if rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
        toggle(&mut ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(trail)), on);
        body(ui);
    });
}

/// The thin line between a mod's name and what is under it.
fn body_line(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0_f32, Color32::from_rgb(48, 36, 64)));
    ui.add_space(4.0);
}

/// A row's name in the colour of a warning.
fn warn_name(l: &str, en: &str, ar: &str) -> egui::text::LayoutJob {
    egui::text::LayoutJob::simple_singleline(tr(l, en, ar), egui::FontId::proportional(14.5), Color32::from_rgb(255, 190, 120))
}

/// The height a cheat's row takes, with the space under it.
const CHEAT_ROW: f32 = 40.0;

/// A group of switches: its icon and name, how many of them are on, and its rows in at least `height`.
fn group_card(ui: &mut egui::Ui, l: &str, icon: Icon, title: String, (lit, all): (usize, usize), height: f32, add: impl FnOnce(&mut egui::Ui)) {
    let rtl = l == "ar";
    egui::Frame::none().fill(SUNSET_PANEL).rounding(14.0).inner_margin(egui::Margin::symmetric(16.0, 12.0)).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        let (head, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 34.0), egui::Sense::hover());
        let flip = |x: f32| if rtl { head.right() - x } else { head.left() + x };
        let (near, far) = if rtl { (egui::Align2::RIGHT_CENTER, egui::Align2::LEFT_CENTER) } else { (egui::Align2::LEFT_CENTER, egui::Align2::RIGHT_CENTER) };
        draw_icon(ui.painter(), egui::pos2(flip(11.0), head.center().y), icon, SUNSET_PEACH);
        ui.painter().text(egui::pos2(flip(32.0), head.center().y), near, title, egui::FontId::new(16.5, egui::FontFamily::Name("bold".into())), TEXT);
        if lit > 0 && all > 1 {
            ui.painter().text(egui::pos2(flip(head.width()), head.center().y), far, format!("{lit}/{all}"), egui::FontId::proportional(13.5), SUNSET_PEACH);
        }
        ui.painter().hline(head.x_range(), head.bottom() + 2.0, Stroke::new(1.0_f32, Color32::from_rgb(48, 36, 64)));
        ui.add_space(4.0);
        let top = ui.cursor().top();
        add(ui);
        ui.add_space((height - (ui.cursor().top() - top)).max(0.0));
    });
}

/// A cheat's row: its name, what it does on the mark, and its switch.
fn cheat_row(ui: &mut egui::Ui, l: &str, target: &Path, c: &mods::Cheat, on: bool) {
    let mut v = on;
    let mut changed = false;
    let meaning = if c.about.0.is_empty() { String::new() } else { tr_wrap(l, c.about.0, c.about.1, 50) };
    opt_row(ui, l, opt_name(l, c.en, c.ar, false), meaning, |ui| changed = toggle(ui, &mut v).changed());
    if changed {
        mods::set_cheats(target, &[(c.key, v)]);
    }
}

/// The title bar's colour: the header band's own background.
const TITLE_BG: Color32 = Color32::from_rgb(14, 12, 24);
const SUNSET_BG: Color32 = Color32::from_rgb(20, 14, 29);
/// Titles and names, and the quiet lines under them.
const TEXT: Color32 = Color32::from_rgb(246, 240, 250);
const QUIET: Color32 = Color32::from_rgb(168, 156, 184);
const SUNSET_PANEL: Color32 = Color32::from_rgb(33, 23, 46);
const SUNSET_SELECTED: Color32 = Color32::from_rgb(67, 41, 72);
const SUNSET_ACTION: Color32 = Color32::from_rgb(255, 142, 137);
const SUNSET_PEACH: Color32 = Color32::from_rgb(255, 173, 134);
const READY_GREEN: Color32 = Color32::from_rgb(133, 222, 169);

fn text_align(lang: &str) -> egui::Align {
    if lang == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT }
}

/// A tyre of our own drawing turning in place at `center` while Sunline works, on fire: a dark
/// tyre with tread blocks round it, a five-spoke rim and its hub, flames flickering up from
/// behind it. `time` in seconds.
fn spinning_tyre(painter: &egui::Painter, center: egui::Pos2, radius: f32, time: f64) {
    use std::f32::consts::TAU;
    let angle = (time * 4.0) as f32;
    let at = |a: f32, r: f32| center + egui::vec2(a.cos(), a.sin()) * r;
    // Fire behind the tyre: tongues that rise from its top and back and flicker in length,
    // a hotter yellow core inside each, and a few embers floating up.
    let flicker = |k: f32, speed: f64| 0.75 + 0.25 * ((time * speed + k as f64 * 1.7).sin() as f32) * ((time * speed * 0.53 + k as f64).cos() as f32);
    for (layer, colour, scale) in [(0, Color32::from_rgba_unmultiplied(220, 60, 30, 210), 1.0_f32), (1, Color32::from_rgba_unmultiplied(255, 150, 40, 230), 0.72), (2, Color32::from_rgba_unmultiplied(255, 225, 120, 240), 0.45)] {
        for k in 0..7 {
            let k = k as f32;
            // From the back (left) round over the top, leaning back and up.
            let base = std::f32::consts::PI * (0.95 + k * 0.09);
            let len = radius * (1.1 + 0.5 * (1.0 - (k - 3.0).abs() / 3.0)) * flicker(k + layer as f32 * 3.0, 9.0) * scale;
            let lean = egui::vec2(-0.55, -1.0).normalized();
            let root = at(base, radius * 0.7);
            let side = egui::vec2(-lean.y, lean.x) * radius * 0.28 * scale;
            let tip = root + lean * (radius * 0.3 + len) + egui::vec2(((time * 11.0 + k as f64).sin() as f32) * 1.5, 0.0);
            painter.add(egui::Shape::convex_polygon(vec![root - side, root + side, tip], colour, Stroke::NONE));
        }
    }
    for k in 0..4 {
        let f = ((time * 0.9 + k as f64 * 0.27) % 1.0) as f32;
        let ember = center + egui::vec2(-radius * 0.6 - f * radius * 0.8 + (k as f32 - 1.5) * 2.0, -radius * 1.2 - f * radius * 1.4);
        painter.circle_filled(ember, 1.2, Color32::from_rgba_unmultiplied(255, 190, 80, ((1.0 - f) * 230.0) as u8));
    }
    // The tyre, and its tread: short blocks round the outside that turn with it.
    painter.circle_filled(center, radius, Color32::from_rgb(38, 30, 48));
    for k in 0..16 {
        let a = angle + k as f32 * TAU / 16.0;
        painter.line_segment([at(a, radius - 1.5), at(a, radius + 1.0)], Stroke::new(2.4_f32, Color32::from_rgb(58, 46, 72)));
    }
    // The rim and five spokes.
    let rim = radius * 0.62;
    painter.circle_filled(center, rim, Color32::from_rgb(28, 22, 38));
    painter.circle_stroke(center, rim, Stroke::new(1.6_f32, SUNSET_PEACH));
    for k in 0..5 {
        let a = angle + k as f32 * TAU / 5.0;
        painter.line_segment([at(a, rim * 0.25), at(a, rim - 1.0)], Stroke::new(2.0_f32, SUNSET_PEACH));
    }
    painter.circle_filled(center, rim * 0.28, SUNSET_ACTION);
    painter.circle_filled(center, rim * 0.1, Color32::from_rgb(28, 22, 38));
}

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    let accent = Color32::from_rgb(255, 92, 160);
    v.panel_fill = SUNSET_BG;
    v.window_fill = Color32::from_rgb(22, 18, 36);
    v.extreme_bg_color = Color32::from_rgb(10, 8, 18);
    v.widgets.inactive.bg_fill = Color32::from_rgb(51, 38, 70);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(51, 38, 70);
    v.widgets.hovered.bg_fill = Color32::from_rgb(68, 50, 92);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(68, 50, 92);
    v.widgets.active.bg_fill = accent;
    v.selection.bg_fill = Color32::from_rgb(99, 42, 82);
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.hyperlink_color = SUNSET_PEACH;
    v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(220, 211, 230);
    v.widgets.noninteractive.bg_stroke.color = Color32::from_rgb(48, 36, 64);
    v.widgets.inactive.fg_stroke.color = Color32::from_rgb(232, 224, 240);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.rounding = egui::Rounding::same(9.0);
    }
    // The same dark colours whatever Windows' light or dark mode is: one style for both,
    // and the dark one always used.
    ctx.options_mut(|o| o.theme_preference = egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);
    let mut st = (*ctx.style()).clone();
    st.spacing.item_spacing = egui::vec2(10.0, 8.0);
    st.spacing.button_padding = egui::vec2(14.0, 7.0);
    // Text is not selectable: a launcher's labels need no selecting, and labels that took
    // clicks and drags under the pointer made egui 0.29's hit test panic (the diagnostics page).
    st.interaction.selectable_labels = false;
    for (_, f) in st.text_styles.iter_mut() {
        f.size *= 1.12;
    }
    ctx.set_style_of(egui::Theme::Dark, st.clone());
    ctx.set_style_of(egui::Theme::Light, st);
}

/// Our own title bar (Windows' own one takes the system colours, and Windows 10 cannot
/// colour it): the icon and name, dragging and double-click to maximize, and the three
/// window buttons on the right.
fn title_bar(ctx: &egui::Context, logo: &Option<egui::TextureHandle>) {
    egui::TopBottomPanel::top("title_bar")
        .exact_height(34.0)
        .show_separator_line(false)
        .frame(egui::Frame::none().fill(TITLE_BG))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            let drag = ui.interact(rect, ui.id().with("title_drag"), egui::Sense::click_and_drag());
            if drag.double_clicked() {
                let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
            } else if drag.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            let painter = ui.painter();
            let mut x = rect.left() + 12.0;
            if let Some(logo) = logo {
                painter.image(logo.id(), egui::Rect::from_center_size(egui::pos2(x + 9.0, rect.center().y), egui::vec2(18.0, 18.0)), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                x += 26.0;
            }
            painter.text(egui::pos2(x, rect.center().y), egui::Align2::LEFT_CENTER, "Sunline", egui::FontId::proportional(14.0), Color32::from_rgb(218, 209, 235));
            // The buttons, right to left: close, maximize or restore, minimize.
            let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            let mut right = rect.right();
            for (kind, hover) in [(0, Color32::from_rgb(196, 43, 28)), (1, Color32::from_rgb(52, 38, 70)), (2, Color32::from_rgb(52, 38, 70))] {
                let button = egui::Rect::from_min_max(egui::pos2(right - 46.0, rect.top()), egui::pos2(right, rect.bottom()));
                right -= 46.0;
                let response = ui.interact(button, ui.id().with(("title_button", kind)), egui::Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(button, 0.0, hover);
                }
                let c = button.center();
                let stroke = Stroke::new(1.2_f32, Color32::from_rgb(232, 222, 240));
                match kind {
                    0 => {
                        ui.painter().line_segment([c + egui::vec2(-5.0, -5.0), c + egui::vec2(5.0, 5.0)], stroke);
                        ui.painter().line_segment([c + egui::vec2(-5.0, 5.0), c + egui::vec2(5.0, -5.0)], stroke);
                        if response.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    1 => {
                        if max {
                            ui.painter().rect_stroke(egui::Rect::from_center_size(c + egui::vec2(-1.5, 1.5), egui::vec2(8.0, 8.0)), 0.0, stroke);
                            ui.painter().line_segment([c + egui::vec2(-2.5, -5.5), c + egui::vec2(5.5, -5.5)], stroke);
                            ui.painter().line_segment([c + egui::vec2(5.5, -5.5), c + egui::vec2(5.5, 2.5)], stroke);
                        } else {
                            ui.painter().rect_stroke(egui::Rect::from_center_size(c, egui::vec2(10.0, 10.0)), 0.0, stroke);
                        }
                        if response.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                        }
                    }
                    _ => {
                        ui.painter().line_segment([c + egui::vec2(-5.0, 0.0), c + egui::vec2(5.0, 0.0)], stroke);
                        if response.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    }
                }
            }
        });
}

/// Without Windows' frame the window is resized from its edges by hand: the pointer near an
/// edge or corner shows the resize arrow, and pressing there starts Windows' own resize.
fn resize_edges(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let screen = ctx.screen_rect();
    const EDGE: f32 = 6.0;
    let (l, r) = (pos.x - screen.left() < EDGE, screen.right() - pos.x < EDGE);
    // The top edge under the window buttons (top right) is theirs, not a resize edge.
    let (t, b) = (pos.y - screen.top() < EDGE && pos.x < screen.right() - 3.0 * 46.0, screen.bottom() - pos.y < EDGE);
    use egui::viewport::ResizeDirection as D;
    let (dir, cursor) = match (l, r, t, b) {
        (true, _, true, _) => (D::NorthWest, egui::CursorIcon::ResizeNwSe),
        (_, true, _, true) => (D::SouthEast, egui::CursorIcon::ResizeNwSe),
        (_, true, true, _) => (D::NorthEast, egui::CursorIcon::ResizeNeSw),
        (true, _, _, true) => (D::SouthWest, egui::CursorIcon::ResizeNeSw),
        (true, ..) => (D::West, egui::CursorIcon::ResizeHorizontal),
        (_, true, ..) => (D::East, egui::CursorIcon::ResizeHorizontal),
        (_, _, true, _) => (D::North, egui::CursorIcon::ResizeVertical),
        (_, _, _, true) => (D::South, egui::CursorIcon::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

/// The game's own options that nothing in the game reads: not offered.
const DEAD_OPTIONS: [&str; 4] = ["desired_fps", "graphics_quality_preset", "texture_quality", "sharpen_intensity"];

/// The sections of All settings.
const GRAPHICS_PAGES: [(Icon, &str, &str); 13] = [
    (Icon::Screen, "Picture", "الصورة"),
    (Icon::Gauge, "Smoothness", "السلاسة"),
    (Icon::Bolt, "DLSS 5", "DLSS 5"),
    (Icon::Sun, "HDR", "HDR"),
    (Icon::Sliders, "Colours and effects", "الألوان والمؤثرات"),
    (Icon::Contrast, "Shadows", "الظلال"),
    (Icon::Bulb, "Light and reflections", "الإضاءة والانعكاسات"),
    (Icon::Puzzle, "Textures", "الخامات"),
    (Icon::Target, "View distance", "مسافة الرؤية"),
    (Icon::Drop, "Water", "الماء"),
    (Icon::People, "World and people", "العالم والناس"),
    (Icon::Camera, "Controls and menus", "التحكم والقوائم"),
    (Icon::Gear, "Advanced", "متقدم"),
];
const ADVANCED_PAGE: usize = 12;

/// The section of an option.
fn graphics_page(i: &cnf_settings::CnfItem) -> usize {
    match i.key {
        "frame_rate" | "reflex" | "anti_lag" | "sync_interval" => 1,
        "first_person" | "first_person_fov" => 11,
        "scaling_mode" | "taa" => 0,
        "texture_detail" => 7,
        "draw_scale" | "lod_scale" | "grass_lod" | "small_cull_threshold" | "imposter_quality" | "vehicle_lod_bias" | "vehicle_hd_count" => 8,
        k if k.starts_with("water_") => 9,
        _ => match i.section {
            0 => 0,
            1 => 1,
            8 => 2,
            9 => 3,
            2 => 4,
            3 => 5,
            4 => 6,
            5 => 7,
            6 => 10,
            10 => 11,
            _ => ADVANCED_PAGE,
        },
    }
}

/// A ready set as a tile: its name, a few words on it, and whether it is the one for this PC.
fn preset_tile(ui: &mut egui::Ui, l: &str, width: f32, title: String, line: String, on: bool, best: bool) -> egui::Response {
    let rtl = l == "ar";
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 88.0), egui::Sense::click());
    let fill = if on { Color32::from_rgb(92, 50, 84) } else if response.hovered() && ui.is_enabled() { Color32::from_rgb(44, 31, 62) } else { SUNSET_PANEL };
    ui.painter().rect(rect, 14.0, fill, if on { Stroke::new(1.0_f32, SUNSET_ACTION) } else { Stroke::NONE });
    let (x, side) = if rtl { (rect.right() - 16.0, egui::Align2::RIGHT_CENTER) } else { (rect.left() + 16.0, egui::Align2::LEFT_CENTER) };
    let clip = ui.painter().with_clip_rect(rect.shrink(6.0));
    clip.text(egui::pos2(x, rect.top() + 22.0), side, title, egui::FontId::new(16.0, egui::FontFamily::Name("bold".into())), TEXT);
    clip.text(egui::pos2(x, rect.top() + 45.0), side, line, egui::FontId::proportional(13.0), QUIET);
    if best {
        clip.text(egui::pos2(x, rect.top() + 68.0), side, tr(l, "★ For this PC", "★ مناسب لجهازك"), egui::FontId::proportional(13.0), SUNSET_PEACH);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A key of the keyboard, as it looks.
fn keycap(ui: &mut egui::Ui, key: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 26.0), egui::Sense::hover());
    ui.painter().rect(rect, 6.0, Color32::from_rgb(52, 37, 72), Stroke::new(1.0_f32, Color32::from_rgb(112, 92, 134)));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, key, egui::FontId::new(13.5, egui::FontFamily::Name("bold".into())), TEXT);
}

/// An option's row. Its control follows its choices: a switch for on and off, buttons side by side when they fit, else a
/// list. Returns the value picked.
fn choice_row(ui: &mut egui::Ui, l: &str, id: &str, name: (&str, &str), meaning: String, values: &'static [(&'static str, &'static str, &'static str)], now: &str) -> Option<&'static str> {
    let job = opt_name(l, name.0, name.1, false);
    let room = ui.available_width() - ui.fonts(|f| f.layout_job(job.clone())).size().x - 24.0;
    let at = values.iter().position(|v| v.0 == now);
    let mut picked = None;
    opt_row(ui, l, job, meaning, |ui| {
        if values.iter().all(|v| matches!(v.1, "On" | "Off")) {
            let was = at.is_some_and(|i| values[i].1 == "On");
            let mut on = was;
            toggle(ui, &mut on);
            if on != was {
                picked = values.iter().find(|v| (v.1 == "On") == on).map(|v| v.0);
            }
            return;
        }
        let names: Vec<String> = values.iter().map(|v| tr(l, v.1, v.2)).collect();
        if names.len() <= 6 {
            if let Some(i) = segments(ui, l, id, &names, at, room) {
                picked = i.map(|i| values[i].0);
                return;
            }
        }
        let shown = at.map(|i| names[i].clone()).unwrap_or_else(|| now.to_owned());
        egui::ComboBox::from_id_salt(id).width(190.0).selected_text(shown).show_ui(ui, |ui| {
            for (v, name) in values.iter().zip(&names) {
                if ui.selectable_label(v.0 == now, name.as_str()).clicked() && v.0 != now {
                    picked = Some(v.0);
                }
            }
        });
    });
    picked
}

/// Choices side by side in one bar, the chosen one lit. `None` when they do not fit in `room`; else the one pressed.
fn segments(ui: &mut egui::Ui, l: &str, id: &str, names: &[String], now: Option<usize>, room: f32) -> Option<Option<usize>> {
    let font = egui::FontId::proportional(14.0);
    let wide: Vec<f32> = names.iter().map(|n| ui.fonts(|f| f.layout_no_wrap(n.clone(), font.clone(), TEXT)).size().x + 24.0).collect();
    let total = wide.iter().sum::<f32>() + 6.0;
    if total > room {
        return None;
    }
    let (rect, _) = ui.allocate_exact_size(egui::vec2(total, 32.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 9.0, Color32::from_rgb(20, 14, 30));
    let mut pressed = None;
    let mut x = 3.0;
    for (i, name) in names.iter().enumerate() {
        let left = if l == "ar" { rect.right() - x - wide[i] } else { rect.left() + x };
        let part = egui::Rect::from_min_size(egui::pos2(left, rect.top() + 3.0), egui::vec2(wide[i], 26.0));
        x += wide[i];
        let response = ui.interact(part, ui.id().with((id, i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let on = now == Some(i);
        if on {
            ui.painter().rect(part, 7.0, Color32::from_rgb(92, 50, 84), Stroke::new(1.0_f32, SUNSET_ACTION));
        } else if response.hovered() && ui.is_enabled() {
            ui.painter().rect_filled(part, 7.0, Color32::from_rgb(44, 31, 62));
        }
        ui.painter().text(part.center(), egui::Align2::CENTER_CENTER, name, font.clone(), if on { TEXT } else { QUIET });
        if response.clicked() && !on {
            pressed = Some(i);
        }
    }
    Some(pressed)
}

/// An on/off switch that slides.
fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let size = egui::vec2(46.0, 24.0);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let radius = rect.height() / 2.0;
    let fill = if *on { SUNSET_ACTION } else { Color32::from_rgb(60, 48, 80) };
    ui.painter().rect(rect, radius, fill, Stroke::new(1.0_f32, Color32::from_rgb(78, 60, 102)));
    let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    ui.painter().circle_filled(egui::pos2(x, rect.center().y), radius - 3.0, Color32::WHITE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A choice shown as a button: lit when chosen.
fn chip(ui: &mut egui::Ui, text: String, on: bool, width: f32) -> egui::Response {
    let button = egui::Button::new(bold(text, 14.5).color(if on { TEXT } else { QUIET }))
        .fill(if on { Color32::from_rgb(92, 50, 84) } else { Color32::from_rgb(43, 31, 59) })
        .stroke(if on { Stroke::new(1.0_f32, SUNSET_ACTION) } else { Stroke::NONE })
        .rounding(17.0)
        .min_size(egui::vec2(width, 34.0));
    ui.add(button)
}

/// A settings row: the name (its meaning on the mark beside it) and, on the far side, its control.
fn opt_row(ui: &mut egui::Ui, l: &str, name: egui::text::LayoutJob, meaning: String, control: impl FnOnce(&mut egui::Ui)) {
    let rtl = l == "ar";
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::hover());
    let name = ui.fonts(|f| f.layout_job(name));
    let wide = name.size().x;
    let x = if rtl { rect.right() - name.size().x } else { rect.left() };
    let color = if ui.is_enabled() { TEXT } else { QUIET };
    ui.painter().galley(egui::pos2(x, rect.center().y - name.size().y / 2.0), name, color);
    anchor(ui, HINT_LINE, egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(wide, rect.height())));
    if !meaning.is_empty() {
        hint(ui, l, meaning);
    }
    let trail = if rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
    let mut side = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(trail));
    side.spacing_mut().interact_size.y = 34.0; // a box is placed by this height: level with the name
    control(&mut side);
}

/// The people and traffic of an online server, in a few words.
fn online_world_text(l: &str, world: bool, shared: bool) -> String {
    if !world {
        tr(l, "players only", "لاعبون فقط")
    } else if shared {
        tr(l, "shared people and traffic", "ناس وزحمة مشتركة")
    } else {
        tr(l, "people and traffic", "ناس وزحمة")
    }
}

/// An option's name in a fixed width, on the reading side of its box.
fn opt_label(ui: &mut egui::Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
    let layout = if rtl { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    let width = (ui.available_width() * 0.42).clamp(140.0, 220.0);
    ui.allocate_ui_with_layout(egui::vec2(width, 28.0), layout, |ui| {
        ui.set_min_size(egui::vec2(width, 28.0));
        ui.add(egui::Label::new(text).truncate())
    }).inner
}

/// Text a person wrote (typed here, or a server's name): Arabic joined and right to left, the rest as it is.
fn typed_text(t: &str) -> String {
    if t.chars().any(|c| ('\u{600}'..='\u{6FF}').contains(&c)) { tr("ar", "", t) } else { t.to_owned() }
}

/// A box to write in: its name above it, a hint while it is empty, a lit edge while it is written in, and
/// a button inside its far end. Gives the text's response, and whether the button was pressed.
fn field(ui: &mut egui::Ui, l: &str, name: &str, text: &mut String, hint: &str, secret: bool, button: Option<String>) -> (egui::Response, bool) {
    if !name.is_empty() {
        let name = ui.label(RichText::new(name).size(13.5).color(QUIET)).rect;
        anchor(ui, HINT_LINE, name);
    }
    let rtl = l == "ar";
    let id = egui::Id::new(("field", name));
    let (rect, back) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), egui::Sense::click());
    let edge = if ui.memory(|m| m.has_focus(id)) {
        Stroke::new(1.6_f32, SUNSET_ACTION)
    } else if back.hovered() && ui.is_enabled() {
        Stroke::new(1.0_f32, Color32::from_rgb(128, 104, 156))
    } else {
        Stroke::new(1.0_f32, Color32::from_rgb(78, 60, 102))
    };
    ui.painter().rect(rect, 10.0, Color32::from_rgb(18, 12, 27), edge);
    let dir = if rtl { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(6.0, 5.0))).layout(dir));
    let pressed = button.is_some_and(|b| inside.add(egui::Button::new(RichText::new(b).size(13.0)).rounding(7.0).min_size(egui::vec2(0.0, 30.0))).clicked());
    // Typed Arabic is shown joined and right to left (egui draws it letter by letter).
    let mut joined = |ui: &egui::Ui, t: &str, _wrap: f32| {
        let shown = if secret { "•".repeat(t.chars().count()) } else { typed_text(t) };
        ui.fonts(|f| f.layout_no_wrap(shown, egui::FontId::proportional(16.0), TEXT))
    };
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .layouter(&mut joined)
        .hint_text(RichText::new(hint).size(14.5).color(Color32::from_rgb(120, 106, 140)))
        .horizontal_align(if rtl { egui::Align::Max } else { egui::Align::Min })
        .vertical_align(egui::Align::Center)
        .frame(false)
        .margin(egui::Margin::symmetric(8.0, 0.0))
        .min_size(egui::vec2(0.0, 32.0))
        .desired_width(f32::INFINITY);
    let typed = inside.add(edit);
    if back.clicked() {
        typed.request_focus();
    }
    (typed, pressed)
}

/// A section's bar on the full settings view: its name on the reading side, an arrow on the other.
fn section_bar(ui: &mut egui::Ui, l: &str, title: &str, open: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 38.0), egui::Sense::click());
    let fill = if open { SUNSET_SELECTED } else if response.hovered() { Color32::from_rgb(45, 32, 62) } else { SUNSET_PANEL };
    ui.painter().rect(rect, 8.0, fill, Stroke::new(1.0_f32, Color32::from_rgb(58, 46, 81)));
    let arrow = if open { "⏶" } else { "⏷" };
    let font = egui::FontId::proportional(16.0);
    if l == "ar" {
        ui.painter().text(egui::pos2(rect.right() - 14.0, rect.center().y), egui::Align2::RIGHT_CENTER, title, font.clone(), SUNSET_PEACH);
        ui.painter().text(egui::pos2(rect.left() + 14.0, rect.center().y), egui::Align2::LEFT_CENTER, arrow, font, Color32::from_gray(200));
    } else {
        ui.painter().text(egui::pos2(rect.left() + 14.0, rect.center().y), egui::Align2::LEFT_CENTER, title, font.clone(), SUNSET_PEACH);
        ui.painter().text(egui::pos2(rect.right() - 14.0, rect.center().y), egui::Align2::RIGHT_CENTER, arrow, font, Color32::from_gray(200));
    }
    ui.add_space(2.0);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A row that reads right to left in Arabic.
/// A row of chips that wraps onto more lines when the page is narrow.
fn row_wrap<R>(ui: &mut egui::Ui, l: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 34.0), dir.with_main_wrap(true), add).inner
}

fn row<R>(ui: &mut egui::Ui, l: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    let row = ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 26.0), dir, add);
    anchor(ui, HINT_LINE, row.response.rect);
    row.inner
}

/// Where the last title and the last line ended: `about` and `hint` put their mark beside them.
const HINT_TITLE: &str = "hint: title";
const HINT_LINE: &str = "hint: line";

fn anchor(ui: &egui::Ui, which: &'static str, rect: egui::Rect) {
    ui.data_mut(|d| d.insert_temp(egui::Id::new(which), rect));
}

/// What the page or card is for: a mark beside its title, the text shown when pointed at.
fn about(ui: &mut egui::Ui, l: &str, text: String) {
    mark(ui, l, HINT_TITLE, text);
}

/// The same for the line just drawn (a row's name), with no mark: its text shows when the mouse rests on it.
fn hint(ui: &mut egui::Ui, l: &str, text: String) {
    let Some(line) = ui.data(|d| d.get_temp::<egui::Rect>(egui::Id::new(HINT_LINE))) else { return };
    if text.is_empty() {
        return;
    }
    let response = ui.interact(line, egui::Id::new((HINT_LINE, &text)), egui::Sense::hover());
    let tip = |ui: &mut egui::Ui| tip(ui, l, text.clone());
    response.on_hover_ui(tip).on_disabled_hover_ui(tip);
}

/// A description's text in its tooltip, its lines set on the reading side.
fn tip(ui: &mut egui::Ui, l: &str, text: String) {
    let mut job = egui::text::LayoutJob::simple(text, egui::FontId::proportional(14.5), TEXT, if l == "ar" { f32::INFINITY } else { 420.0 });
    job.halign = text_align(l);
    let galley = ui.fonts(|f| f.layout_job(job));
    let (space, _) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    ui.painter().galley(if l == "ar" { space.right_top() } else { space.left_top() }, galley, TEXT);
}

/// A small exclamation mark in a circle at the end of `which`, taking no room of its own; its text shows at once
/// when the mouse is on it, also while the card is locked.
fn mark(ui: &mut egui::Ui, l: &str, which: &'static str, text: String) {
    let Some(line) = ui.data(|d| d.get_temp::<egui::Rect>(egui::Id::new(which))) else { return };
    let x = if l == "ar" { line.left() - 14.0 } else { line.right() + 14.0 };
    let rect = egui::Rect::from_center_size(egui::pos2(x, line.center().y + 1.0), egui::vec2(22.0, 22.0));
    anchor(ui, which, line.union(rect));
    let response = ui.interact(rect, egui::Id::new((which, &text)), egui::Sense::hover());
    let on = response.contains_pointer();
    // Quiet until it is pointed at.
    let color = if on { SUNSET_ACTION } else { Color32::from_rgb(104, 90, 124) };
    ui.painter().circle_stroke(rect.center(), 6.5, Stroke::new(1.0_f32, color));
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "!", egui::FontId::new(9.5, egui::FontFamily::Name("bold".into())), color);
    if on {
        egui::show_tooltip_for(ui.ctx(), ui.layer_id(), response.id, &rect, |ui| tip(ui, l, text));
    }
}

/// Steam is kept away from the game (see steamnet); this stays for a PC where Steam Input still takes
/// the controller.
fn steam_pad_note(ui: &mut egui::Ui, l: &str) {
    let asked = ui.label(RichText::new(tr(l, "Controller not working online?", "يد التحكم لا تعمل في الأونلاين؟")).color(QUIET)).rect;
    anchor(ui, HINT_LINE, asked);
    mark(ui, l, HINT_LINE, tr_wrap(l, "In Steam: Settings → Controller → turn off Steam Input for Xbox controllers (and for PlayStation ones), then open Sunline again.", "في Steam: الإعدادات ← وحدة التحكم ← أطفئ Steam Input لأيدي Xbox (ولأيدي بلايستيشن)، ثم افتح Sunline من جديد.", 60));
}

/// One server of the public list: its name and lock, how full it is, its version, and Join.
fn server_tile(ui: &mut egui::Ui, l: &str, sv: &online::Public, named: bool) -> bool {
    let full = sv.max > 0 && sv.players >= sv.max;
    let same = sv.version == online::VERSION;
    let mut join = false;
    egui::Frame::none()
        .fill(Color32::from_rgb(42, 29, 60))
        .rounding(10.0)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(78, 60, 102)))
        .inner_margin(egui::Margin::symmetric(12.0, 9.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let lead = if l == "ar" { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
            let trail = if l == "ar" { egui::Layout::left_to_right(egui::Align::Center) } else { egui::Layout::right_to_left(egui::Align::Center) };
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 46.0), lead, |ui| {
                // Players: a round badge with the count, coloured by how full the server is.
                let ratio = if sv.max > 0 { sv.players as f32 / sv.max as f32 } else { 0.0 };
                let tint = if full { Color32::from_rgb(235, 95, 95) } else if ratio >= 0.7 { Color32::from_rgb(255, 180, 90) } else { Color32::from_rgb(110, 210, 140) };
                let (r, _) = ui.allocate_exact_size(egui::vec2(42.0, 42.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 20.0, Color32::from_rgb(30, 21, 43));
                ui.painter().circle_stroke(r.center(), 20.0, Stroke::new(2.0_f32, tint));
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, sv.players.to_string(), egui::FontId::proportional(16.0), Color32::WHITE);
                ui.add_space(8.0);
                // The name and details take what is left once Join's room is kept.
                let w = (ui.available_width() - 108.0).max(120.0);
                let col = if l == "ar" { egui::Layout::top_down(egui::Align::Max) } else { egui::Layout::top_down(egui::Align::Min) };
                ui.allocate_ui_with_layout(egui::vec2(w, 44.0), col, |ui| {
                    ui.set_width(w);
                    let lock = if sv.locked { "🔒 " } else { "" };
                    ui.add(egui::Label::new(RichText::new(typed_text(&format!("{lock}{}", sv.name))).strong().size(15.5).color(Color32::WHITE)).truncate());
                    ui.allocate_ui_with_layout(egui::vec2(w, 18.0), lead, |ui| {
                        ui.label(RichText::new(tr(l, &format!("{} / {} players", sv.players, sv.max), &format!("{} من {} لاعب", sv.players, sv.max))).size(12.5).color(tint));
                        ui.label(RichText::new("·").color(Color32::GRAY));
                        let (ven, var, vc) = if same { (format!("v{}", sv.version), format!("v{}", sv.version), Color32::GRAY) } else { (format!("v{} (another version)", sv.version), format!("v{} (إصدار مختلف)", sv.version), Color32::from_rgb(255, 180, 90)) };
                        ui.label(RichText::new(tr(l, &ven, &var)).size(12.5).color(vc));
                        if sv.locked {
                            ui.label(RichText::new("·").color(Color32::GRAY));
                            ui.label(RichText::new(tr(l, "password", "بكلمة سر")).size(12.5).color(Color32::GRAY));
                        }
                    });
                });
                ui.with_layout(trail, |ui| {
                    let (text, fill) = if full { (tr(l, "Full", "ممتلئ"), Color32::from_rgb(60, 45, 80)) } else { (tr(l, "▶ Join", "▶ ادخل"), SUNSET_ACTION) };
                    let button = egui::Button::new(RichText::new(text).strong().color(if full { Color32::GRAY } else { SUNSET_BG })).fill(fill).rounding(8.0).min_size(egui::vec2(92.0, 34.0));
                    let tip = if !named { tr(l, "Write your name above first.", "اكتب اسمك في الأعلى أولًا.") } else { sv.addr.clone() };
                    join = ui.add_enabled(named && !full, button).on_hover_text(tip).on_disabled_hover_text(tr(l, "Write your name above first.", "اكتب اسمك في الأعلى أولًا.")).clicked();
                });
            });
        });
    ui.add_space(6.0);
    join
}

fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(SUNSET_PANEL)
        .rounding(14.0)
        .inner_margin(egui::Margin::symmetric(18.0, 14.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if !title.is_empty() {
                let title = ui.label(bold(title, 17.0)).rect;
                anchor(ui, HINT_TITLE, title);
                ui.add_space(6.0);
            }
            add(ui);
        });
    ui.add_space(6.0);
}

/// Text as the search compares it: small letters, and Arabic without its marks and with one form
/// of alef, yaa and taa marbuta.
fn search_text(t: &str) -> String {
    t.trim()
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\u{64B}'..='\u{652}' | '\u{640}' | '\u{200E}' | '\u{200F}'))
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            c => c,
        })
        .collect()
}

/// An option's name; a changed one (not the default) gets a dot and a warm colour.
fn opt_name(l: &str, en: &str, ar: &str, changed: bool) -> egui::text::LayoutJob {
    let font = egui::FontId::proportional(15.0);
    let mut job = egui::text::LayoutJob::default();
    let put = |job: &mut egui::text::LayoutJob, t: &str, c: Color32| job.append(t, 0.0, egui::TextFormat::simple(font.clone(), c));
    // Changed from the default: the same name with a mark beside it (on its far side in both).
    if changed && l == "ar" {
        put(&mut job, "• ", SUNSET_ACTION);
    }
    put(&mut job, &tr(l, en, ar), if changed { TEXT } else { Color32::from_rgb(205, 195, 217) });
    if changed && l != "ar" {
        put(&mut job, " •", SUNSET_ACTION);
    }
    job
}

/// The saved settings, key by key: a key whose type changed between versions (or that is
/// broken) keeps its default instead of resetting every other setting.
fn settings_from(text: &str) -> Settings {
    if let Ok(s) = serde_json::from_str(text) {
        return s;
    }
    let Ok(serde_json::Value::Object(saved)) = serde_json::from_str::<serde_json::Value>(text) else {
        return Settings::default();
    };
    let Ok(serde_json::Value::Object(mut merged)) = serde_json::to_value(Settings::default()) else {
        return Settings::default();
    };
    for (key, value) in saved {
        let before = merged.insert(key.clone(), value);
        if serde_json::from_value::<Settings>(serde_json::Value::Object(merged.clone())).is_err() {
            match before {
                Some(v) => merged.insert(key, v),
                None => merged.remove(&key),
            };
        }
    }
    serde_json::from_value(serde_json::Value::Object(merged)).unwrap_or_default()
}

fn pick_file(target: &mut String, what: &str, ext: &[&str]) {
    let mut d = rfd::FileDialog::new().add_filter(what, ext);
    if let Some(dir) = Path::new(target.as_str()).parent() {
        d = d.set_directory(dir);
    }
    if let Some(p) = d.pick_file() {
        *target = p.to_string_lossy().into_owned();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.load_bg(ctx);
        self.take_shots(ctx);
        self.watch_files(ctx);
        self.saves_question(ctx);
        let running = self.progress.lock().unwrap().running;
        // Discord: shown from the game's start (after the shaders) to its end.
        let playing = running && self.progress.lock().unwrap().game_started;
        if playing && self.s.discord && self.presence.is_none() {
            let engine = self.s.engine_name();
            self.presence = Some(discord::start(engine));
        } else if !playing || !self.s.discord {
            if let Some(on) = self.presence.take() {
                on.store(false, std::sync::atomic::Ordering::Relaxed);
            }
        }
        // The card is found by itself; choosing it by hand stays as a backup (the setup page).
        if !self.s.gpu_confirmed && !self.gpu_tried && gpu_found().is_some() {
            self.gpu_tried = true;
            self.detect();
        }
        // Once: the preset for this PC's card, RAM and screen, for both engines.
        if !running && !self.s.hw_preset_applied && self.s.gpu_confirmed {
            if let Some(best) = Preset::for_this_pc_ready() {
                self.s.apply_preset(best);
                self.s.hw_preset_applied = true;
            }
        }
        title_bar(ctx, &self.logo);
        resize_edges(ctx);
        // The home page has Play in its picture: there the bar comes only when it has something to say.
        let on_home = self.page == Page::Home && !self.s.lang.is_empty();
        let bar = !on_home || running || self.save_error.is_some() || !self.progress.lock().unwrap().finished_msg.is_empty();
        egui::TopBottomPanel::bottom("bottom").show_separator_line(false).frame(egui::Frame::none().fill(SUNSET_BG).inner_margin(egui::Margin { left: 20.0, right: 20.0, top: 8.0, bottom: 14.0 })).show_animated(ctx, bar, |ui| {
            let l = self.s.lang.clone();
            if let Some(error) = &self.save_error {
                ui.label(tr(&l, "Could not save settings", "تعذّر حفظ الإعدادات")).on_hover_text(error.as_str());
            }
            if l.is_empty() {
                return;
            }
            let failed = {
                let p = self.progress.lock().unwrap();
                // On the reading side, and the bar fills from it (right to left in Arabic).
                ui.with_layout(egui::Layout::top_down(text_align(&l)), |ui| {
                    if p.running && p.game_started {
                        ui.label(tr(&l, "Game session", "جلسة اللعب"));
                    } else if p.running && !p.phase.is_empty() {
                        let frac = if p.total > 0 { (p.done as f32 / p.total as f32).clamp(0.0, 1.0) } else { 0.0 };
                        let phase = if p.step.is_empty() { p.phase.clone() } else { format!("{} ({})", p.phase, p.step) };
                        let label = if p.total > 0 {
                            let pct = (frac * 100.0) as u32;
                            // The phase is already laid out for its language: joined as is, the numbers
                            // on the far side (left in Arabic, which reads from the right).
                            if l == "ar" {
                                format!("{pct}%  ·  {} / {}  ·  {phase}", p.total, p.done)
                            } else {
                                format!("{phase}  ·  {} / {}  ({pct}%)", p.done, p.total)
                            }
                        } else {
                            p.phase.clone()
                        };
                        ui.label(RichText::new(label).strong());
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(520.0), 10.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 5.0, Color32::from_rgb(40, 30, 58));
                        let w = if p.total > 0 { rect.width() * frac } else { rect.width() * 0.25 };
                        let fill = if l == "ar" {
                            egui::Rect::from_min_max(egui::pos2(rect.right() - w, rect.top()), rect.right_bottom())
                        } else {
                            egui::Rect::from_min_max(rect.left_top(), egui::pos2(rect.left() + w, rect.bottom()))
                        };
                        ui.painter().rect_filled(fill, 5.0, SUNSET_ACTION);
                        if let Some(file) = p.play_now.as_ref().filter(|_| p.total > 0) {
                            if ui.button(tr(&l, "Play now, the rest after the game", "العب الآن، والبقية بعد إغلاق اللعبة")).clicked() {
                                let _ = std::fs::write(file, "play");
                            }
                        }
                    }
                    if p.running && p.native_off {
                        ui.label(RichText::new(tr(&l, "Native could not start on this PC: the engine goes on the usual way.", "تعذّر تشغيل Native على جهازك: يكمل المحرك بالطريقة العادية.")).color(SUNSET_PEACH));
                    }
                    // A tyre turning in the bottom left corner while Sunline works, so it is plain
                    // that it has not stopped (only while the game's window is not up yet).
                    if p.running && !p.game_started {
                        let (strip, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 52.0), egui::Sense::hover());
                        spinning_tyre(ui.painter(), egui::pos2(strip.left() + 34.0, strip.bottom() - 16.0), 14.0, ui.input(|i| i.time));
                        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
                    }
                    // The engine's own line (English) only when the bar has no count to show.
                    if !p.line.is_empty() && p.total == 0 {
                        ui.label(RichText::new(&p.line).monospace().size(12.0).weak());
                    }
                    if !p.running && !p.finished_msg.is_empty() {
                        let colour = if p.failed { Color32::from_rgb(255, 180, 110) } else { Color32::from_rgb(145, 220, 175) };
                        ui.label(RichText::new(&p.finished_msg).color(colour));
                        if p.failed && !p.phase.is_empty() {
                            ui.label(&p.phase);
                        }
                    }
                });
                p.failed
            };
            // The play button stays in the bottom right corner in both languages.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if running {
                    if ui.add_sized([160.0, 44.0], egui::Button::new(tr(&l, "Stop", "إيقاف"))).clicked() {
                        self.stop();
                    }
                } else {
                    let ready = self.s.ready_to_play();
                    // On the Online page it says plainly that it is the story, without friends.
                    let (en, ar) = match self.page { Page::Setup => ("Finish setup", "إنهاء الإعداد"), Page::Online => ("Play alone", "العب وحدك"), _ => ("Play", "تشغيل") };
                    let pressed = if on_home {
                        false
                    } else if self.page == Page::Online {
                        ready && quiet_button(ui, tr(&l, en, ar), 44.0).clicked()
                    } else {
                        main_button(ui, ready, tr(&l, en, ar), egui::vec2(180.0, 44.0)).clicked()
                    };
                    if pressed {
                        if self.page == Page::Setup {
                            self.s.setup_done = true;
                            self.page = Page::Home;
                        } else {
                            self.start("play", ctx.clone());
                        }
                    }
                    if !ready && !on_home && self.page != Page::Setup && quiet_button(ui, tr(&l, "Open setup", "فتح الإعداد"), 40.0).clicked() {
                        self.page = Page::Setup;
                    }
                }
                if failed && ui.button(tr(&l, "View problem", "عرض سبب التعثّر")).clicked() {
                    self.page = Page::Diagnostics;
                }
            });
        });
        self.navigation(ctx, running);
        egui::CentralPanel::default().frame(
            egui::Frame::none().fill(ctx.style().visuals.panel_fill).inner_margin(egui::Margin { left: 20.0, right: 20.0, top: 8.0, bottom: 8.0 }),
        ).show(ctx, |ui| {
            if self.s.lang.is_empty() {
                ui.add_space(30.0);
                card(ui, &tr("ar", "", "Language · اللغة"), |ui| {
                    ui.label(RichText::new("Choose your language").size(18.0));
                    ui.label(RichText::new(tr("ar", "", "اختر لغتك")).size(18.0));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new(tr("ar", "", "العربية")).size(22.0)).min_size(egui::vec2(180.0, 56.0))).clicked() {
                            self.s.lang = "ar".into();
                        }
                        if ui.add(egui::Button::new(RichText::new("English").size(22.0)).min_size(egui::vec2(180.0, 56.0))).clicked() {
                            self.s.lang = "en".into();
                        }
                    });
                });
                return;
            }
            let scroll_section = (self.page == Page::Advanced).then_some(self.tab);
            // The bar beside the cards, not over their edge.
            ui.spacing_mut().scroll.floating_allocated_width = 10.0;
            egui::ScrollArea::vertical().id_salt((self.page, scroll_section)).auto_shrink([false, false]).show(ui, |ui| {
            if self.page == Page::Setup {
                ui.add_enabled_ui(!running, |ui| self.startup(ui));
            } else if self.page == Page::Home {
                self.guide(ui, running);
            } else if self.page == Page::Game {
                self.game_card(ui, running);
            } else if self.page == Page::Diagnostics {
                self.diagnostics(ui, running);
            } else if self.page == Page::Arabic {
                self.arabic_card(ui, running, ctx);
            } else if self.page == Page::Mods {
                self.mods_card(ui, running, ctx);
            } else if self.page == Page::Cheats {
                self.cheats_card(ui, running);
            } else if self.page == Page::Online {
                self.online_card(ui, running, ctx);
            } else if self.page == Page::Saves {
                self.saves_page(ui, running);
            } else {
            {
                let lang = self.s.lang.clone();
                self.settings_tabs(ui);
                ui.with_layout(egui::Layout::top_down(text_align(&lang)), |ui| ui.add_enabled_ui(!running, |ui| match self.tab {
                    0 => {
                        if self.s.build == Build::Nvidia { card(ui, &tr(&lang, "Shaders", "تهيئة الشيدرز"), |ui| {
                            if ui.add_enabled(self.checks().is_empty(), egui::Button::new(tr(&self.s.lang, "Build all shaders", "بناء كل الشيدرز"))).clicked() {
                                self.start("all", ctx.clone());
                            }
                        }); }
                        self.engine_card(ui);
                        self.shaders_card(ui);
                        card(ui, &tr(&lang, "Discord", "ديسكورد"), |ui| {
                            row(ui, &lang, |ui| {
                                let on = self.s.discord;
                                let label = tr(&lang, if on { "✔ Show the game on Discord" } else { "Show the game on Discord" }, if on { "إظهار اللعبة في ديسكورد ✔" } else { "إظهار اللعبة في ديسكورد" });
                                if chip(ui, label, on, 230.0).clicked() {
                                    self.s.discord = !on;
                                }
                            });
                        });
                        if self.s.build == Build::Nvidia && Path::new(&self.s.victory_exe()).is_file() {
            card(ui, &tr(&lang, "Performance lab", "مختبر الأداء"), |ui| {
                ui.label(tr(&lang, "Plays the game by itself from the same save and route once per engine variant (the write-watch switches, split sending, the engine's fast settings) and shows which is fastest on this PC. It takes over the PC: close other programs and leave it. Results: logs\\lab-results.md.", "يشغّل اللعبة تلقائيًا من الحفظ نفسه وعلى المسار نفسه مرةً لكل تركيبة من إعدادات المحرك (مفاتيح استعلام الذاكرة، وتقسيم الإرسال، والإعدادات السريعة للمحرك)، ثم يعرض أسرعها على جهازك. يستحوذ على الجهاز بالكامل، فأغلق البرامج الأخرى واتركه يعمل. النتائج في logs\\lab-results.md."));
                ui.horizontal(|ui| {
                    let own = self.s.nv_cache.trim();
                    let cache = if own.is_empty() || own.ends_with(r"darner\cache-sunline") { shaders::dir("darner").to_string_lossy().into_owned() } else { own.to_owned() };
                    if ui.button(tr(&lang, "Quick (6 runs, ~30 min)", "سريع (6 تشغيلات، ~30 دقيقة)")).clicked() {
                        run_lab(self.s.nv_repo.trim(), &self.s.game_exe, &cache, true);
                    }
                    if ui.button(tr(&lang, "Full (9 runs, ~45 min)", "كامل (9 تشغيلات، ~45 دقيقة)")).clicked() {
                        run_lab(self.s.nv_repo.trim(), &self.s.game_exe, &cache, false);
                    }
                });
            });
        }


                    }
                    1 => {
                        let side = if lang == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
                        let build = self.s.build;
                        let engine = self.s.engine_name();
                        card(ui, &tr(&lang, &format!("Our fixes on {engine}"), &format!("إصلاحاتنا على {engine}")), |ui| { ui.with_layout(egui::Layout::top_down(side), |ui| {
                            about(ui, &lang, tr_wrap(&lang, "A change applies at the next start. Built in: always on.", "يُطبَّق التغيير في التشغيل التالي. «مدمج»: يعمل دائمًا.", 60));
                            ui.add_space(4.0);
                            // Sunline's own: on every engine.
                            let mut drain = self.s.drain_on;
                            row(ui, &lang, |ui| {
                                if ui.checkbox(&mut drain, RichText::new(tr(&lang, "RAM drain when it runs low", "تصريف الرام عند امتلائها")).strong()).changed() {
                                    self.s.drain_on = drain;
                                }
                            });
                            hint(ui, &lang, tr_wrap(&lang, "Gives unused memory back to Windows when less than 4 GB is free.", "يعيد الذاكرة غير المستخدمة إلى ويندوز عندما يقل المتاح عن 4 غيغابايت.", 60));
                            ui.add_space(6.0);
                            if build != Build::Nvidia {
                                let mut first = self.s.shaders_first;
                                row(ui, &lang, |ui| {
                                    if ui.checkbox(&mut first, RichText::new(tr(&lang, "Shaders before the game", "تجهيز الشيدرز قبل ظهور اللعبة")).strong()).changed() {
                                        self.s.shaders_first = first;
                                    }
                                });
                                hint(ui, &lang, tr_wrap(&lang, "The game shows once its shaders are ready.", "لا تظهر اللعبة حتى تجهز الشيدرز.", 60));
                                ui.add_space(6.0);
                            }
                            let line = ui.label(RichText::new(format!("✔ {} · {}", tr(&lang, "The Arabic game's executable is recognised", "التعرف على ملف اللعبة المعرّبة"), tr(&lang, "built in", "مدمج"))).strong()).rect;
                                anchor(ui, HINT_LINE, line);
                            ui.add_space(8.0);
                            for patch in PATCHES {
                                let name = tr(&lang, patch.en, patch.ar);
                                let support = game_settings::on_engine(build == Build::Nvidia, build.is_sunline(), patch.key);
                                match support {
                                    game_settings::Support::BuiltIn => {
                                        let line = ui.label(RichText::new(format!("✔ {name} · {}", tr(&lang, "built in", "مدمج"))).strong()).rect;
                                anchor(ui, HINT_LINE, line);
                                    }
                                    // Not for this engine: not shown.
                                    game_settings::Support::No => continue,
                                    game_settings::Support::Switch => {
                                        let mut on = game_settings::patch_on(&self.s.patches, patch.key);
                                        let text = if patch.risky { RichText::new(format!("⚠ {name}")).color(Color32::from_rgb(255, 190, 90)) } else { RichText::new(name.clone()).strong() };
                                        row(ui, &lang, |ui| {
                                            if ui.checkbox(&mut on, text).changed() {
                                                self.s.patches.insert(patch.key.into(), on);
                                            }
                                            if build == Build::Nvidia && game_settings::NEW_PATCHES.contains(&patch.key) {
                                                ui.label(RichText::new(tr(&lang, " NEW ", " جديد ")).small().strong().color(Color32::BLACK).background_color(Color32::from_rgb(110, 220, 130)));
                                            }
                                        });
                                    }
                                }
                                let (en, ar) = cnf_settings::brief(patch.key, patch.desc_en, patch.desc_ar);
                                hint(ui, &lang, tr_wrap(&lang, en, ar, 60));
                                ui.add_space(6.0);
                            }
                            if ui.button(tr(&lang, "Back to the recommended fixes", "استعادة الإصلاحات الموصى بها")).clicked() {
                                self.s.patches.clear();
                                self.s.drain_on = true;
                                self.s.shaders_first = true;
                            }
                        }); });
                        if build == Build::Nvidia {
                            card(ui, &tr(&lang, "Built into the engine (always on)", "مدمجة في المحرك (مفعّلة دائمًا)"), |ui| { ui.with_layout(egui::Layout::top_down(side), |ui| {
                                for (en, ar, desc_en, desc_ar) in BUILT_IN {
                                    let line = ui.label(RichText::new(format!("✔ {}", tr(&lang, en, ar))).strong()).rect;
                                anchor(ui, HINT_LINE, line);
                                    hint(ui, &lang, tr_wrap(&lang, desc_en, desc_ar, 60));
                                    ui.add_space(4.0);
                                }
                            }); });
                        }
                    }
                    2 => {
                        if ui.button(tr(&self.s.lang, "Open the graphics settings", "فتح إعدادات الرسوميات")).clicked() {
                            self.s.adopt_menu();
                            self.page = Page::Game;
                        }
                        self.profiles_ui(ui);
                        card(ui, &tr(&self.s.lang, "Advanced launch options", "خيارات تشغيل متقدمة"), |ui| {
                            ui.label(tr(&self.s.lang, "Extra variables, separated by spaces: DARNER_NAME=value for Darner (VICTORY_ also works), LARP_NAME=value for CNF", "متغيرات إضافية تفصل بينها مسافات: DARNER_NAME=value لـ Darner (وتعمل VICTORY_ أيضًا)، وLARP_NAME=value لـ CNF"));
                            ui.text_edit_singleline(&mut self.s.extra);
                        });
                    }
                    3 => {
                        if ui.button(tr(&self.s.lang, "Open game setup", "فتح إعداد اللعبة")).clicked() {
                            self.page = Page::Setup;
                        }
                        card(ui, &tr(&lang, "Game folder", "مجلد اللعبة"), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "Folder", "المجلد"));
                                ui.text_edit_singleline(&mut self.s.game_dir);
                                if ui.button(tr(&lang, "Choose…", "اختيار…")).clicked() {
                                    self.pick_game_dir();
                                }
                            });
                        });
                        self.files_card(ui, running);
                        card(ui, &tr(&lang, "Look", "المظهر"), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "Home page picture (your own image):", "صورة الصفحة الرئيسية"));
                                ui.text_edit_singleline(&mut self.s.background);
                                if ui.button(tr(&lang, "Browse…", "استعراض…")).clicked() {
                                    pick_file(&mut self.s.background, "Image", &["png", "jpg", "jpeg"]);
                                }
                            });
                        });
                        card(ui, &tr(&lang, "Logs", "سجلات التشغيل"), |ui| {
                            ui.text_edit_singleline(&mut self.s.logs_dir);
                            if ui.button(tr(&lang, "Open logs folder", "فتح مجلد السجلات")).clicked() {
                                self.open_logs();
                            }
                        });
                        card(ui, &tr(&lang, "Reset", "إعادة الضبط"), |ui| {
                            if ui.add_enabled(!running, egui::Button::new(tr(&lang, "Reset all settings", "إعادة ضبط كل الإعدادات"))).clicked() {
                                self.confirm_reset = true;
                            }
                        });
                    }
                    _ => {}
                }));
            }
            }
            });
        });
        let running = self.progress.lock().unwrap().running;
        self.reset_dialog(ctx, running);
        self.memory_dialog(ctx, running);
        // While the game runs Sunline is minimized and draws once every 2 s: a launcher
        // that drew 4 times a second with its own Direct3D 12 device beside the game made
        // Windows move the game's card memory budget up and down (2,096 times in a session).
        // Sunline stays up while shaders are built and minimizes once the game itself starts.
        let started = self.progress.lock().unwrap().game_started;
        if running && started && !self.hidden_for_game {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            self.hidden_for_game = true;
        } else if !running && self.hidden_for_game {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            self.hidden_for_game = false;
        }
        if running {
            let every = if self.hidden_for_game { 2000 } else { 250 };
            ctx.request_repaint_after(std::time::Duration::from_millis(every));
        }
        // Only acknowledge a settings snapshot after it reaches disk.
        if let Ok(now) = serde_json::to_string(&self.s) {
            if now != self.saved {
                match self.s.save() {
                    Ok(()) => {
                        self.saved = now;
                        self.save_error = None;
                    }
                    Err(err) => {
                        let message = err.to_string();
                        if self.save_error.as_ref() != Some(&message) {
                            self.save_error = Some(message);
                            ctx.request_repaint();
                        }
                    }
                }
            }
        }
    }

    fn on_exit(&mut self) {
        let _ = self.s.save();
        online::stop(&self.online);
        // A game still loading its shaders has no window yet: closing Sunline ends it too,
        // instead of leaving it to show up later on its own.
        let (running, started) = {
            let p = self.progress.lock().unwrap();
            (p.running, p.game_started)
        };
        if running && !started {
            self.stop();
        }
    }
}

fn icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon256.png"))
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

fn main() -> eframe::Result<()> {
    // The hidden Sunline that reaches Steam for the online game (steamnet): before the lock and the update.
    if steamnet::child() {
        return Ok(());
    }
    if single::update_in_place() {
        return Ok(());
    }
    let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
    let Some(_lock) = single::lock(&dir) else {
        let ar = Settings::load().lang == "ar";
        rfd::MessageDialog::new()
            .set_title("Sunline")
            .set_description(if ar { "Sunline مفتوح بالفعل. أغلق النافذة الأخرى أولًا." } else { "Sunline is already open. Close the other window first." })
            .show();
        return Ok(());
    };
    // Steam's DLL is sunline_steam.dll now: the old steam_api64.dll (an older Sunline had it
    // open, so its updater could not write over it) goes into old files.
    let old_steam = dir.join("steam_api64.dll");
    if old_steam.is_file() && dir.join("sunline_steam.dll").is_file() {
        let to = dir.join("old files");
        let _ = std::fs::create_dir_all(&to);
        let _ = std::fs::rename(&old_steam, to.join("steam_api64.dll"));
    }
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 780.0])
            .with_min_inner_size([860.0, 620.0])
            .with_title("Sunline")
            .with_decorations(false)
            .with_icon(icon()),
        // Drawn with Direct3D 12 (Vulkan if not): on some PCs OpenGL stopped after the
        // first frame and the window stayed white and did not answer.
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            supported_backends: eframe::egui_wgpu::wgpu::Backends::DX12 | eframe::egui_wgpu::wgpu::Backends::VULKAN,
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native("Sunline", opts, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

/// Darner's own folder (`DARNER_HOME`, else `%LOCALAPPDATA%\darner`): its F1 settings file, caches and logs.
fn darner_home() -> PathBuf {
    if let Ok(h) = std::env::var("DARNER_HOME") {
        if !h.trim().is_empty() {
            return PathBuf::from(h.trim());
        }
    }
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("darner")
}


#[cfg(test)]
mod settings_tests {
    #[test]
    fn a_changed_type_keeps_the_other_settings() {
        let s = super::settings_from(r#"{"nv_repo":"O:\\Darner","arabic_videos":"","setup_done":true}"#);
        assert_eq!(s.nv_repo, "O:\\Darner");
        assert!(s.setup_done);
        assert!(!s.arabic_videos);
    }
}


#[cfg(test)]
mod game_files_tests {
    #[test]
    fn missing_archives_are_named_and_a_complete_folder_passes() {
        let d = std::env::temp_dir().join(format!("sunline-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let exe = d.join("game_scarlett_master.exe");
        std::fs::write(&exe, "").unwrap();
        let exe = exe.to_string_lossy().into_owned();
        assert_eq!(super::missing_game_files(&exe).len(), 13);
        for f in super::GAME_FILES {
            std::fs::write(d.join(f), "").unwrap();
        }
        assert!(super::missing_game_files(&exe).is_empty());
        std::fs::remove_file(d.join("common.rpf")).unwrap();
        assert_eq!(super::missing_game_files(&exe), vec!["common.rpf"]);
        assert!(super::missing_game_files("").is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod field_tests {
    use super::*;

    /// A click anywhere in the box writes in it, and its button is pressed without losing the text.
    #[test]
    fn a_field_takes_typing_and_its_button() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0));
        let (mut text, mut presses, mut time) = (String::new(), 0, 0.0);
        let mut frame = |text: &mut String, events: Vec<egui::Event>| {
            time += 0.1;
            let input = egui::RawInput { screen_rect: Some(screen), time: Some(time), events, focused: true, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                    presses += field(ui, "ar", "", text, "hint", true, Some("Show".to_owned())).1 as u32;
                });
            });
        };
        let click = |x: f32, y: f32, pressed| {
            let pos = egui::pos2(x, y);
            vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }]
        };
        frame(&mut text, vec![]);
        // The very edge of the box, outside the text itself.
        frame(&mut text, click(200.0, 2.0, true));
        frame(&mut text, click(200.0, 2.0, false));
        frame(&mut text, vec![egui::Event::Text("abc".to_owned())]);
        frame(&mut text, vec![egui::Event::Paste("1.2".to_owned())]);
        assert_eq!(text, "abc1.2");
        frame(&mut text, click(15.0, 21.0, true));
        frame(&mut text, click(15.0, 21.0, false));
        assert_eq!(text, "abc1.2");
        drop(frame);
        assert_eq!(presses, 1);
    }
}

#[cfg(test)]
mod hint_tests {
    use super::*;

    /// A row whose name has a text: the switch on its far side is pressed.
    #[test]
    fn a_row_with_a_text_is_still_pressed() {
        let ctx = egui::Context::default();
        let mut on = false;
        let pos = egui::pos2(576.0, 18.0);
        for pressed in [None, Some(true), Some(false)] {
            let mut events = vec![egui::Event::PointerMoved(pos)];
            events.extend(pressed.map(|pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }));
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), events, ..Default::default() };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                    opt_row(ui, "en", opt_name("en", "Fighting", "", false), "what off does".into(), |ui| { toggle(ui, &mut on); });
                });
            });
        }
        assert!(on);
    }

    /// Choices side by side: the one pressed is picked, read from the right in Arabic; on and off are a switch.
    #[test]
    fn the_choice_pressed_is_picked() {
        const SIZES: &[(&str, &str, &str)] = &[("default", "AAAA", "AAAA"), ("b", "BBBB", "BBBB"), ("c", "CCCC", "CCCC")];
        const SWITCH: &[(&str, &str, &str)] = &[("default", "On", "تشغيل"), ("off", "Off", "إيقاف"), ("on", "On", "تشغيل")];
        let press = |l: &str, values: &'static [(&'static str, &'static str, &'static str)], x: f32| {
            let ctx = egui::Context::default();
            fonts(&ctx);
            let mut picked = None;
            for pressed in [None, None, Some(true), Some(false)] {
                let pos = egui::pos2(x, 18.0);
                let mut events = vec![egui::Event::PointerMoved(pos)];
                events.extend(pressed.map(|pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() }));
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), events, ..Default::default() };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                        picked = picked.or(choice_row(ui, l, "id", ("Name", "Name"), String::new(), values, "default"));
                    });
                });
            }
            picked
        };
        // The last choice is at the row's far end: the right in English, the left in Arabic.
        assert_eq!(press("en", SIZES, 580.0), Some("c"));
        assert_eq!(press("ar", SIZES, 20.0), Some("c"));
        assert_eq!(press("en", SWITCH, 580.0), Some("off"));
    }

    /// The file of every Sunline before build 30 reads whole and is written with the same names.
    #[test]
    fn the_settings_file_keeps_its_names() {
        let old = r#"{"build":"Vodka2","vodka_repo":"C:\\S\\Vodka","vodka_game":{"rt":"off"},"profiles":{"mine":{"game":{},"cnf":{},"vodka":{"rt":"on"}}}}"#;
        let s = settings_from(old);
        assert!(s.engine_game["rt"] == "off" && s.profiles["mine"].engine["rt"] == "on" && s.engine_dir().ends_with("Vodka2"));
        assert_eq!(settings_from(r#"{"build":"Vodka"}"#).build, Build::Sunline);
        let (new, old): (serde_json::Value, serde_json::Value) = (serde_json::to_value(&s).unwrap(), serde_json::from_str(old).unwrap());
        assert!(old.as_object().unwrap().iter().all(|(k, v)| new[k] == *v));
    }

    /// The mark sits beside the title, takes no room, and opens its text only while it is pointed at, on a locked card too.
    #[test]
    fn a_mark_shows_its_text_when_pointed_at() {
        let ctx = egui::Context::default();
        style(&ctx);
        fonts(&ctx);
        let height = |marked: bool, pointer: egui::Pos2| {
            let mut used = 0.0;
            let mut tips = 0;
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), events: vec![egui::Event::PointerMoved(pointer)], ..Default::default() };
                let out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
                        ui.add_enabled_ui(false, |ui| {
                            page_title(ui, "Mods".into(), None);
                            if marked {
                                about(ui, "en", "what it is".into());
                            }
                        });
                        used = ui.min_rect().height();
                    });
                });
                tips = out.shapes.iter().filter(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "what it is")).count();
            }
            (used, tips)
        };
        let title: egui::Rect = { height(false, egui::pos2(500.0, 300.0)); ctx.data(|d| d.get_temp(egui::Id::new(HINT_TITLE))).unwrap() };
        let away = height(true, egui::pos2(500.0, 300.0));
        let on = height(true, egui::pos2(title.right() + 17.0, title.center().y));
        assert_eq!(height(false, egui::pos2(500.0, 300.0)).0, away.0);
        assert_eq!((away.1, on.1), (0, 1));
    }
}
