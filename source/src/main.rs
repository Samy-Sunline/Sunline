// Sunline: a launcher for VIctory builds (personal use).
// Reads the game folder only; it never writes into it. Settings live next to
// the launcher in launcher.json; logs go to the logs folder chosen below.
#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, RichText, Stroke};
use serde::{Deserialize, Serialize};
mod game_settings;
mod navigation;
mod arabic;
mod cnf_settings;
mod run;
use run::*;
mod single;
mod summary;
mod backup;
mod hardware;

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
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
enum Gpu {
    Nvidia,
    Amd,
}

/// A named set of graphics choices for both engines.
#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
struct Profile {
    game: BTreeMap<String, String>,
    cnf: BTreeMap<String, String>,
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
    /// Menus, objectives and help in English, dialogue and phone in Arabic.
    arabic_english_ui: bool,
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
    /// Graphics profiles the player saved by name.
    profiles: BTreeMap<String, Profile>,
    /// The preset for this PC ([`Preset::for_this_pc`]) was put in once.
    hw_preset_applied: bool,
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
            arabic_english_ui: false,
            build: Build::Nvidia,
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
            profiles: BTreeMap::new(),
            hw_preset_applied: false,
            nv_cache: std::env::var("LOCALAPPDATA").map(|l| format!(r"{l}\darner\cache-sunline")).unwrap_or_default(),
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

/// The ready sets of the top bar ([`Settings::apply_preset`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Preset {
    Weak,
    Performance,
    Balanced,
    SeriesS,
    Quality,
    Ultra,
}

impl Preset {
    /// The preset for this PC: by the card's memory, one lower under 32 GB of RAM.
    fn for_this_pc() -> Preset {
        let hw = hardware::get();
        let vram = hw.vram_gb.unwrap_or(8);
        let ram = hw.ram_gb.unwrap_or(16);
        let by_card = match vram {
            0..=7 => Preset::Weak,
            8..=9 => Preset::Performance,
            10..=11 => Preset::Balanced,
            12..=15 => Preset::Quality,
            _ => Preset::Ultra,
        };
        if ram < 16 {
            Preset::Weak
        } else if ram < 32 {
            by_card.lower()
        } else {
            by_card
        }
    }

    fn lower(self) -> Preset {
        match self {
            Preset::Ultra => Preset::Quality,
            Preset::Quality => Preset::Balanced,
            Preset::Balanced => Preset::Performance,
            _ => Preset::Weak,
        }
    }

    const ALL: [Preset; 6] = [Preset::Weak, Preset::Performance, Preset::Balanced, Preset::SeriesS, Preset::Quality, Preset::Ultra];

    /// Name and description (English, Arabic).
    fn text(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Preset::Weak => ("Weak cards", "بطاقات ضعيفة",
                "For 6-8 GB cards: Series S at 960x540 with DLSS Performance, the lightest engine settings (detail 0.25, shadows 1024, low fog, small far objects hidden), light estimate without reflections, 60 fps cap, gray stand-in for late textures.",
                "لبطاقات 6-8 غيغابايت: Series S بدقة 960x540 مع DLSS الأداء، وأخف إعدادات المحرك (التفاصيل 0.25، والظلال 1024، وضباب منخفض، وإخفاء العناصر الصغيرة البعيدة)، وإضاءة تقديرية دون انعكاسات، وحد 60 إطارًا، وخامة رمادية بدل المتأخرة."),
            Preset::Performance => ("Max performance", "أقصى أداء",
                "The most frames: Series S at 960x540 with DLSS Performance, lighter engine settings (detail 0.35, shadows 1280, low fog, simpler far objects), light estimate with reflections, frame generation.",
                "أعلى فريمات: Series S بدقة 960x540 مع DLSS أداء، وإعدادات محرك أخف (التفاصيل 0.35، الظلال 1280، ضباب منخفض، أشياء بعيدة أبسط)، إضاءة تقديرية مع انعكاسات، وتوليد إطارات."),
            Preset::Balanced => ("Balanced", "متوازن",
                "Series S at 1280x720 with DLSS Quality, the game's detail with shadows at 1536, light estimate with reflections, frame generation.",
                "Series S بدقة 1280x720 مع DLSS الجودة، وتفاصيل اللعبة الأصلية مع ظلال 1536، وإضاءة تقديرية مع انعكاسات، وتوليد الإطارات."),
            Preset::SeriesS => ("Series S", "Series S",
                "As the Xbox Series S: the game in its Series S mode with all its own settings (none of ours lighter), a 1920x1080 picture from 1280x720 with DLSS Quality, frame generation.",
                "مثل جهاز Xbox Series S: اللعبة في وضع Series S بكل إعداداتها الأصلية (دون أي تخفيف من عندنا)، وصورة 1920x1080 تُرسم من 1280x720 مع DLSS الجودة، وتوليد الإطارات."),
            Preset::Quality => ("Quality", "الجودة",
                "Series X at 2560x1440 with DLSS Balanced, the game's own engine settings, brighter light estimate, frame generation.",
                "Series X بدقة 2560x1440 مع DLSS المتوازن، وإعدادات المحرك الأصلية للعبة، وإضاءة تقديرية أفتح، وتوليد الإطارات."),
            Preset::Ultra => ("Ultra: above the console", "ألترا: أعلى من الإكس بوكس",
                "Series X at 2560x1440 with DLSS Quality, more than the console gives: detail 1.00, shadows 2048, ultra trees, lit water, frame generation. Heaviest.",
                "Series X بدقة 2560x1440 مع DLSS جودة، وأعلى من إعدادات الإكس بوكس: التفاصيل 1.00، الظلال 2048، أشجار ألترا، إضاءة الماء، وتوليد إطارات. الأثقل."),
        }
    }
}

impl Settings {
    /// The set measured best so far on this PC (Ryzen 7 7700X, RTX 4070 Ti, 32 GB).
    /// Quality: the sharpest picture with the best frame rate measured.
    fn recommended(&mut self) {
        self.recommended_classic();
        // Darner + our fixes: DLSS Quality at 2560x1440 (Series X), sharp, no crashes
        // (2026-11-28); the water's dark squares left out.
        self.build = Build::Nvidia;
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

    /// A ready set of game settings and patches ([`Preset`]). The light estimate stands in for
    /// the game's ray tracing in every one but [`Preset::Ultra`].
    fn apply_preset(&mut self, preset: Preset) {
        let amd = self.gpu == Gpu::Amd;
        let card = detect_gpu().map(|(_, n)| n).unwrap_or_default();
        let fg_dlss = card.contains("RTX 40") || card.contains("RTX 50");
        // Frame generation: DLSS on RTX 40/50, FSR 3 2x on older cards, none on AMD (no DLSS there).
        let (fg, fg_type) = if amd { ("0", "auto") } else if fg_dlss { ("2", "dlss") } else { ("2", "fsr") };
        let console = |x: bool| if x && !amd { "series-x" } else { "series-s" };
        let dlss = |mode: &'static str| if amd { "off" } else { mode };
        // Picture, light, then the engine's own settings (LOD, shadows, fog, culling, cars, trees).
        let mut set: Vec<(&str, &str)> = match preset {
            Preset::Weak => vec![
                ("VICTORY_MENU_CONSOLE", "series-s"), ("VICTORY_MENU_S_RES", "540"), ("VICTORY_MENU_DLSS", dlss("performance")),
                ("VICTORY_AMBIENT", "0.8"), ("VICTORY_AMBIENT_SPECULAR", ""), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", ""),
                ("VICTORY_MENU_FPS", "60"),
                ("VICTORY_LOD_SCALE", "0.25"), ("VICTORY_LOW_SHADOWS", "1024"), ("VICTORY_LOW_VOLUMETRIC", "1"), ("VICTORY_SMALL_CULL", "3.0"),
                ("VICTORY_VEHICLE_LOD_BIAS", "1.0"), ("VICTORY_TREE_QUALITY", ""), ("VICTORY_GRASS_SHADOWS", "0"), ("VICTORY_SHADOW_EXTRAS", "0"),
            ],
            Preset::Performance => vec![
                ("VICTORY_MENU_CONSOLE", "series-s"), ("VICTORY_MENU_S_RES", "540"), ("VICTORY_MENU_DLSS", dlss("performance")),
                ("VICTORY_AMBIENT", "0.8"), ("VICTORY_AMBIENT_SPECULAR", "1"), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", ""),
                ("VICTORY_MENU_FPS", "120"),
                ("VICTORY_LOD_SCALE", "0.35"), ("VICTORY_LOW_SHADOWS", "1280"), ("VICTORY_LOW_VOLUMETRIC", "1"), ("VICTORY_SMALL_CULL", "2.0"),
                ("VICTORY_VEHICLE_LOD_BIAS", "0.5"), ("VICTORY_TREE_QUALITY", ""), ("VICTORY_GRASS_SHADOWS", "0"), ("VICTORY_SHADOW_EXTRAS", "0"),
            ],
            Preset::Balanced => vec![
                ("VICTORY_MENU_CONSOLE", "series-s"), ("VICTORY_MENU_S_RES", "720"), ("VICTORY_MENU_DLSS", dlss("quality")),
                ("VICTORY_AMBIENT", "0.8"), ("VICTORY_AMBIENT_SPECULAR", "1"), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", ""),
                ("VICTORY_MENU_FPS", "120"),
                ("VICTORY_LOD_SCALE", ""), ("VICTORY_LOW_SHADOWS", "1536"), ("VICTORY_LOW_VOLUMETRIC", ""), ("VICTORY_SMALL_CULL", "1.5"),
                ("VICTORY_VEHICLE_LOD_BIAS", ""), ("VICTORY_TREE_QUALITY", ""), ("VICTORY_GRASS_SHADOWS", ""), ("VICTORY_SHADOW_EXTRAS", ""),
            ],
            Preset::SeriesS => vec![
                ("VICTORY_MENU_CONSOLE", "series-s"), ("VICTORY_MENU_S_RES", "720"), ("VICTORY_MENU_DLSS", dlss("quality")),
                ("VICTORY_AMBIENT", "1"), ("VICTORY_AMBIENT_SPECULAR", "1"), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", ""),
                ("VICTORY_MENU_FPS", "120"),
                ("VICTORY_LOD_SCALE", ""), ("VICTORY_LOW_SHADOWS", ""), ("VICTORY_LOW_VOLUMETRIC", ""), ("VICTORY_SMALL_CULL", ""),
                ("VICTORY_VEHICLE_LOD_BIAS", ""), ("VICTORY_TREE_QUALITY", ""), ("VICTORY_GRASS_SHADOWS", ""), ("VICTORY_SHADOW_EXTRAS", ""),
            ],
            Preset::Quality => vec![
                ("VICTORY_MENU_CONSOLE", console(true)), ("VICTORY_MENU_RES", "1440"), ("VICTORY_MENU_S_RES", "720"),
                ("VICTORY_MENU_DLSS", dlss("balanced")),
                ("VICTORY_AMBIENT", "1"), ("VICTORY_AMBIENT_SPECULAR", "1"), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", ""),
                ("VICTORY_MENU_FPS", "120"),
                ("VICTORY_LOD_SCALE", ""), ("VICTORY_LOW_SHADOWS", ""), ("VICTORY_LOW_VOLUMETRIC", ""), ("VICTORY_SMALL_CULL", ""),
                ("VICTORY_VEHICLE_LOD_BIAS", ""), ("VICTORY_TREE_QUALITY", ""), ("VICTORY_GRASS_SHADOWS", ""), ("VICTORY_SHADOW_EXTRAS", ""),
            ],
            Preset::Ultra => vec![
                ("VICTORY_MENU_CONSOLE", console(true)), ("VICTORY_MENU_RES", "1440"), ("VICTORY_MENU_S_RES", "1080"),
                ("VICTORY_MENU_DLSS", dlss("quality")),
                ("VICTORY_AMBIENT", "1"), ("VICTORY_AMBIENT_SPECULAR", "1"), ("VICTORY_AMBIENT_AIR", "1"), ("VICTORY_WATER_LIGHT", "1"),
                ("VICTORY_MENU_FPS", "120"),
                ("VICTORY_LOD_SCALE", "1.0"), ("VICTORY_LOW_SHADOWS", "2048"), ("VICTORY_LOW_VOLUMETRIC", ""), ("VICTORY_SMALL_CULL", ""),
                ("VICTORY_VEHICLE_LOD_BIAS", ""), ("VICTORY_TREE_QUALITY", "ultra"), ("VICTORY_GRASS_SHADOWS", ""), ("VICTORY_SHADOW_EXTRAS", ""),
            ],
        };
        set.extend([
            ("VICTORY_MENU_FRAMEGEN", fg), ("VICTORY_MENU_FG_TYPE", fg_type), ("VICTORY_BVH_BUILDER", ""),
            ("VICTORY_DLSS_PRESET", "auto"), ("VICTORY_REFLEX", if amd { "" } else { "on" }),
        ]);
        for (key, value) in set {
            self.game.insert(key.into(), value.into());
            self.pending_game.insert(key.into());
        }
        // The same choice for CNF, in its own settings: the screen's size, DLSS (frame generation
        // by DLSS on RTX 40/50, CNF's own on older cards), Reflex, and lighter shadows and fog
        // in the two lightest sets. The rest stays the game's own.
        let light = matches!(preset, Preset::Weak | Preset::Performance);
        let mode = match preset {
            Preset::Weak | Preset::Performance => "performance",
            Preset::Balanced => "balanced",
            Preset::SeriesS | Preset::Quality | Preset::Ultra => "quality",
        };
        let shadow = |low: &'static str| if light { low } else { "default" };
        for (key, value) in [
            // Series S shows 1920x1080, whatever the screen.
            ("resolution", if preset == Preset::SeriesS { "1920x1080" } else { hardware::cnf_resolution(hardware::get().screen) }),
            ("upscaler", if amd { "off" } else { "dlss" }),
            ("upscaler_mode", if amd { "default" } else { mode }),
            ("frame_generation", if amd { "off" } else { "2x" }),
            ("frame_generator", if fg_dlss { "dlss" } else { "mvfg" }),
            ("reflex", if amd { "default" } else { "on" }),
            ("directional_shadow_quality", shadow("medium")),
            ("local_shadow_quality", shadow("low")),
            ("volumetrics_quality", shadow("low")),
        ] {
            self.cnf_game.insert(key.into(), value.into());
        }
        let weak = preset == Preset::Weak;
        for (key, on) in [
            ("gray_stand_in", weak),
            ("steady_vram", true),
            ("present_sent", true),
            ("skip_intro", true),
            ("ring_guard", true),
            ("hw_rt", false),
            ("submit_split", false),
        ] {
            self.patches.insert(key.into(), on);
        }
        self.sync_game();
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
        }
    }

    fn ready_to_play(&self) -> bool {
        self.gpu_confirmed
            && !self.game_dir.trim().is_empty()
            && Path::new(self.game_dir.trim()).is_dir()
            && exe_state(&self.game_exe, &self.game_dir) == ExeState::Ok
            && Path::new(&self.victory_exe()).is_file()
            // CNF built from an older patch would run without what Sunline asks of it
            // (the hidden shader preload among it): build it first.
            && (self.build != Build::Cnf || self.build_current())
    }

    fn victory_exe(&self) -> String {
        match self.build {
            Build::Nvidia => Path::new(self.nv_repo.trim()).join("target").join("release").join("darner.exe").to_string_lossy().into_owned(),
            Build::Cnf => Path::new(self.cnf_repo.trim()).join("target").join("release").join("larp.exe").to_string_lossy().into_owned(),
        }
    }

    /// The setup script of the chosen engine and its arguments.
    fn setup(&self) -> (&'static str, Vec<String>) {
        match self.build {
            Build::Nvidia => ("setup-nv.bat", vec![self.nv_repo.trim().to_owned()]),
            Build::Cnf => ("setup-cnf.bat", vec![self.cnf_repo.trim().to_owned(), self.nv_repo.trim().to_owned()]),
        }
    }


    fn file() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("launcher.json")))
            .unwrap_or_else(|| PathBuf::from("launcher.json"))
    }



    fn load() -> Settings {
        let mut s: Settings = std::fs::read_to_string(Self::file()).map(|t| settings_from(&t)).unwrap_or_default();
        s.drain_warn_min = s.drain_warn_min.clamp(5, 120);
        s.drain_shader_min = s.drain_shader_min.clamp(1, 60);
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

struct App {
    s: Settings,
    progress: Arc<Mutex<Progress>>,
    child: Arc<Mutex<Option<Child>>>,
    bg: Option<egui::TextureHandle>,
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
    arabic_asked: bool,
    /// The open page of the graphics settings (`game_settings::SECTIONS`).
    game_tab: usize,
    /// When CNF's settings.ini was last read (F10 writes it while the game runs).
    cnf_seen: Option<std::time::SystemTime>,
    /// The last session of Darner and of CNF, read again when its log changes.
    sessions: [(Option<std::time::SystemTime>, Option<summary::Summary>); 2],
    /// What the last build press found missing (Git, Rust, C++ tools, dxc, disk space).
    tool_problems: Vec<String>,
    backup_msg: String,
    profile_name: String,
}

impl App {
    fn new(cc: &eframe::CreationContext) -> App {
        style(&cc.egui_ctx);
        fonts(&cc.egui_ctx);
        let s = Settings::load();
        let page = Page::initial(s.setup_done, s.ready_to_play());
        App {
            s,
            progress: Arc::new(Mutex::new(Progress::default())),
            child: Arc::new(Mutex::new(None)),
            bg: None,
            bg_loaded_for: String::new(),
            save_error: None,
            confirm_reset: false,
            tab: 3,
            page,
            detected: String::new(),
            saved: String::new(),
            hidden_for_game: false,
            arabic: Arc::new(Mutex::new(arabic::Job::default())),
            arabic_asked: false,
            game_tab: 0,
            cnf_seen: None,
            sessions: Default::default(),
            tool_problems: Vec::new(),
            backup_msg: String::new(),
            profile_name: String::new(),
        }
    }

    fn checks(&self) -> Vec<String> {
        let l = &self.s.lang;
        let mut bad = Vec::new();
        match exe_state(&self.s.game_exe, &self.s.game_dir) {
            ExeState::Ok => {}
            ExeState::Missing => bad.push(tr(l, "Game EXE not found: choose where it is", "لم يُعثر على ملف اللعبة: حدّد مكانه")),
            ExeState::Outside => bad.push(tr(l, "The game EXE is not inside the game folder", "ملف اللعبة ليس داخل مجلد اللعبة")),
        }
        if !self.s.game_dir.trim().is_empty() && !Path::new(self.s.game_dir.trim()).is_dir() {
            bad.push(tr(l, "Game folder not found", "لم يُعثر على مجلد اللعبة"));
        }
        if !Path::new(&self.s.victory_exe()).is_file() {
            bad.push(tr(l, "VIctory is not built yet", "المحرك غير جاهز بعد"));
        }
        bad
    }

    /// Runs the steps one after another on a thread: warm --used, the game,
    /// warm --used again. Only VIctory's own files and the logs are written.
    fn start(&mut self, mode: &'static str, ctx: egui::Context) {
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
        {
            let mut p = progress.lock().unwrap();
            *p = Progress { running: true, ..Default::default() };
        }
        std::thread::spawn(move || {
            if matches!(s.build, Build::Nvidia | Build::Cnf) {
                let success = if s.build == Build::Cnf { run_cnf(&s, mode, &progress, &slot, &ctx) } else { run_nvidia(&s, mode, &progress, &slot, &ctx) };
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

    fn startup(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let ok_c = Color32::from_rgb(120, 230, 150);
        let bad_c = Color32::from_rgb(255, 120, 120);
        let step = |ui: &mut egui::Ui, ok: bool, title: &str, what: &str| {
            let (mark, c) = if ok { ("✔", ok_c) } else { ("●", bad_c) };
            ui.label(RichText::new(format!("{mark}  {title}")).size(18.0).strong().color(c));
            if !what.is_empty() {
                ui.label(RichText::new(what).weak());
            }
        };
        card(ui, &tr(&l, "Game setup", "إعداد اللعبة"), |ui| {
            ui.label(tr(&l, "Choose your game files and graphics card to get started.", "اختر ملفات اللعبة وبطاقة الرسوم للبدء."));
        });

        let dir_ok = Path::new(self.s.game_dir.trim()).is_dir();
        card(ui, &tr(&l, "1 · Game folder", "1 · مجلد اللعبة"), |ui| {
            step(ui, dir_ok, &tr(&l, "Choose the game folder", "اختر مجلد اللعبة"), &tr(&l, "The folder of your game dump (the one with the game's files). VIctory reads the game's data from here.", "مجلد نسخة اللعبة (الذي يحتوي ملفات اللعبة)، ومنه يقرأ المحرك بياناتها."));
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.s.game_dir);
                if ui.button(tr(&l, "Choose folder…", "اختر المجلد…")).clicked() {
                    self.pick_game_dir();
                }
            });
        });

        let state = exe_state(&self.s.game_exe, &self.s.game_dir);
        let exe_ok = state == ExeState::Ok;
        card(ui, &tr(&l, "2 · Game EXE", "2 · ملف تشغيل اللعبة EXE"), |ui| {
            step(ui, exe_ok, &tr(&l, "Choose the original game EXE", "اختر ملف EXE الأصلي للعبة"), &tr(&l, "The game's own program (game_scarlett_master.exe), inside the game folder. It is never changed.", "ملف تشغيل اللعبة (game_scarlett_master.exe) داخل مجلدها، ولا يُعدَّل أبدًا."));
            match state {
                ExeState::Ok => {}
                ExeState::Missing => {
                    ui.label(RichText::new(tr(&l, "No game EXE found. Choose where it is:", "لم يُعثر على ملف EXE. حدّد مكانه:")).color(bad_c));
                }
                ExeState::Outside => {
                    ui.label(RichText::new(tr(&l, "This EXE is not inside the game folder. Choose the one inside it:", "هذا الملف ليس داخل مجلد اللعبة. اختر الملف الذي بداخله:")).color(bad_c));
                }
            }
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.s.game_exe);
                if ui.button(tr(&l, "Choose EXE…", "اختر الملف…")).clicked() {
                    self.pick_game_exe();
                }
            });
        });

        card(ui, &tr(&l, "3 · Graphics card", "3 · بطاقة الرسوم"), |ui| {
            step(ui, self.s.gpu_confirmed, &tr(&l, "NVIDIA or AMD", "NVIDIA أو AMD"), &tr(&l, "Each card gets the settings that work best on it.", "تحصل كل بطاقة على الإعدادات الأنسب لها."));
            ui.horizontal(|ui| {
                if ui.button(tr(&l, "Detect", "اكتشاف تلقائي")).clicked() {
                    self.detect();
                }
                if ui.selectable_label(self.s.gpu_confirmed && self.s.gpu == Gpu::Nvidia, "NVIDIA").clicked() {
                    self.set_gpu(Gpu::Nvidia);
                }
                if ui.selectable_label(self.s.gpu_confirmed && self.s.gpu == Gpu::Amd, "AMD").clicked() {
                    self.set_gpu(Gpu::Amd);
                }
            });
            if !self.detected.is_empty() {
                ui.label(RichText::new(&self.detected).color(ok_c));
            }
        });

        let built = Path::new(&self.s.victory_exe()).is_file();
        let build_ok = self.s.build_current();
        card(ui, &tr(&l, "4 · Engine", "4 · المحرك"), |ui| {
            step(ui, build_ok, &tr(&l, "Build the engine (one time)", "بناء المحرك (مرة واحدة)"), &tr(&l, "Builds the compatibility layer with our fixes, in a window of its own: about 10-15 minutes the first time.", "يبني طبقة التوافق مع إصلاحاتنا في نافذة مستقلة، ويستغرق نحو 10 إلى 15 دقيقة في المرة الأولى."));
            if built && !build_ok {
                ui.label(RichText::new(tr(&l, "A newer engine with our fixes is ready to build: press Update.", "تتوفر نسخة أحدث من المحرك مع إصلاحاتنا جاهزة للبناء: اضغط «تحديث».")).color(Color32::from_rgb(230, 170, 60)));
            }
            if !build_ok && ui.button(if built { tr(&l, "Update the build", "حدّث البناء") } else { tr(&l, "Build it now", "ابنِه الآن") }).clicked() {
                self.build_engine();
            }
            self.tool_problems_ui(ui);
        });

        if self.s.build == Build::Nvidia && built {
            card(ui, &tr(&l, "Performance lab", "مختبر الأداء"), |ui| {
                ui.label(tr(&l, "Plays the game by itself from the same save and route once per engine variant (the write-watch switches, split sending, the engine's fast settings) and shows which is fastest on this PC. It takes over the PC: close other programs and leave it. Results: logs\\lab-results.md.", "يشغّل اللعبة تلقائيًا من الحفظ نفسه وعلى المسار نفسه مرةً لكل تركيبة من إعدادات المحرك (مفاتيح استعلام الذاكرة، وتقسيم الإرسال، والإعدادات السريعة للمحرك)، ثم يعرض أسرعها على جهازك. يستحوذ على الجهاز بالكامل، فأغلق البرامج الأخرى واتركه يعمل. النتائج في logs\\lab-results.md."));
                ui.horizontal(|ui| {
                    let cache = self.s.nv_cache.trim().to_string();
                    if ui.button(tr(&l, "Quick (6 runs, ~30 min)", "سريع (6 تشغيلات، ~30 دقيقة)")).clicked() {
                        run_lab(self.s.nv_repo.trim(), &self.s.game_exe, &cache, true);
                    }
                    if ui.button(tr(&l, "Full (9 runs, ~45 min)", "كامل (9 تشغيلات، ~45 دقيقة)")).clicked() {
                        run_lab(self.s.nv_repo.trim(), &self.s.game_exe, &cache, false);
                    }
                });
            });
        }

        card(ui, &tr(&l, "5 · Good to know", "5 · نصائح مهمة"), |ui| {
            ui.label(tr(&l, "•  NVIDIA Control Panel > Shader Cache Size > Unlimited.", "•  لوحة تحكم NVIDIA > Shader Cache Size > Unlimited."));
            ui.label(tr(&l, "•  Windows paging file: 16 to 48 GB on an SSD.", "•  ملف ترحيل الصفحات في ويندوز: من 16 إلى 48 غيغابايت على قرص SSD."));
            ui.label(tr(&l, "•  Close the browser and Discord while playing.", "•  أغلق المتصفح وديسكورد أثناء اللعب."));
            ui.label(tr(&l, "•  The first session after a change builds shaders: missing shapes for a minute are normal.", "•  أول جلسة بعد أي تغيير تبني الشيدرز، لذا فغياب بعض العناصر لمدة دقيقة أمر طبيعي."));
        });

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

    /// The game's F1 menu, here: chosen before the game starts, written to the menu's file at PLAY
    /// (and read back from it at start, so a change made in F1 shows here too).
    /// The graphics pages for CNF: its F10 menu, and the Darner settings it takes by switches.
    fn cnf_card(&mut self, ui: &mut egui::Ui, running: bool) {
        use cnf_settings::{CNF_ITEMS, CNF_SECTIONS};
        let l = self.s.lang.clone();
        // What F10 wrote since: it wins (the player changed it in the game).
        let file = cnf_settings::file();
        let modified = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
        if modified.is_some() && modified != self.cnf_seen {
            self.cnf_seen = modified;
            if let Ok(text) = std::fs::read_to_string(&file) {
                self.s.cnf_game.extend(cnf_settings::read(&text));
            }
        }
        if self.s.cnf_game.is_empty() {
            for (k, v) in game_settings::cnf_seed(&self.s.game) {
                self.s.cnf_game.insert(k.into(), v);
            }
        }
        let align = if l == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
        let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            ui.heading(tr(&l, "Graphics settings (CNF)", "إعدادات الجرافكس (CNF)"));
            if running {
                ui.label(RichText::new(tr(&l, "The game is running: change these from F10 inside the game. Here they unlock when the game closes.", "اللعبة تعمل الآن: غيّر الإعدادات من قائمة F10 داخل اللعبة، وستُتاح هنا بعد إغلاقها.")).color(Color32::from_rgb(230, 170, 60)));
            } else {
                ui.label(tr(&l, "CNF's F10 menu. Saved as you change them, written for CNF when you press Play; what you change in F10 comes back here.", "قائمة F10 الخاصة بـCNF. تُحفظ فور تغييرها وتُكتب لـCNF عند الضغط على «تشغيل»، وما تغيّره في F10 ينعكس هنا."));
            }
        });
        ui.add_space(6.0);
        let mut pages: Vec<(&str, &str)> = CNF_SECTIONS.to_vec();
        pages.push(("From Darner's menu", "من قائمة Darner"));
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            for (r, chunk) in pages.chunks(5).enumerate() {
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 28.0), dir, |ui| {
                    for (k, (en, ar)) in chunk.iter().enumerate() {
                        let i = r * 5 + k;
                        if ui.selectable_label(self.game_tab == i, tr(&l, en, ar)).clicked() {
                            self.game_tab = i;
                        }
                    }
                });
            }
        });
        ui.add_space(8.0);
        let open = self.game_tab.min(pages.len() - 1);
        let (en, ar) = pages[open];
        ui.add_enabled_ui(!running, |ui| {
            ui.with_layout(egui::Layout::top_down(align), |ui| card(ui, &tr(&l, en, ar), |ui| {
                if open < CNF_SECTIONS.len() {
                    if open >= 2 {
                        desc_label(ui, &l, tr_wrap(&l, "The game's own settings, as CNF offers them (its \"untested\" page from Game picture on): their effect on PC was not measured. Default: as the game has it.", "إعدادات اللعبة نفسها كما يعرضها CNF (صفحاته «غير المختبرة» بدءًا من «صورة اللعبة»)، ولم يُقَس أثرها على الكمبيوتر. الافتراضي: كما في اللعبة.", 90));
                    }
                    for item in CNF_ITEMS.iter().filter(|i| i.section as usize == open) {
                        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 30.0), dir, |ui| {
                            let now = cnf_settings::value(&self.s.cnf_game, item.key).to_owned();
                            ui.add_sized([192.0, 28.0], egui::Label::new(opt_name(&l, item.en, item.ar, now != item.values[0].0)))
                                .on_hover_text(tr_wrap(&l, item.desc_en, item.desc_ar, 46));
                            let mut selected = now.clone();
                            let shown = item.values.iter().find(|(v, _, _)| *v == now).map(|(_, en, ar)| tr(&l, en, ar)).unwrap_or_else(|| now.clone());
                            egui::ComboBox::from_id_salt(item.key).width(245.0).selected_text(shown).show_ui(ui, |ui| {
                                for (v, en, ar) in item.values {
                                    ui.selectable_value(&mut selected, v.to_string(), tr(&l, en, ar));
                                }
                            });
                            if selected != now {
                                self.s.cnf_game.insert(item.key.into(), selected);
                            }
                        });
                    }
                    ui.add_space(4.0);
                    if ui.button(tr(&l, "Reset this page", "إعادة هذه الصفحة للافتراضي")).clicked() {
                        for item in CNF_ITEMS.iter().filter(|i| i.section as usize == open) {
                            self.s.cnf_game.remove(item.key);
                        }
                    }
                } else {
                    desc_label(ui, &l, tr_wrap(&l, "Darner's settings that CNF takes by its own switches (it has no F10 option for them).", "إعدادات من قائمة Darner يأخذها CNF عبر مفاتيحه (لا خيار لها في F10).", 90));
                    for item in GAME_ITEMS.iter().filter(|i| game_settings::CNF_FROM_DARNER.contains(&i.var)) {
                        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 30.0), dir, |ui| {
                            let now = self.s.game_value(item.var);
                            ui.add_sized([192.0, 28.0], egui::Label::new(opt_name(&l, item.en, item.ar, now != item.values[0].0)))
                                .on_hover_text(tr_wrap(&l, item.desc_en, item.desc_ar, 46));
                            let mut selected = now.clone();
                            let shown = item.values.iter().find(|(v, _, _)| *v == now).map(|(_, en, ar)| tr(&l, en, ar)).unwrap_or_else(|| now.clone());
                            egui::ComboBox::from_id_salt(("cnf", item.var)).width(245.0).selected_text(shown).show_ui(ui, |ui| {
                                for (v, en, ar) in item.values {
                                    ui.selectable_value(&mut selected, v.to_string(), tr(&l, en, ar));
                                }
                            });
                            if selected != now {
                                self.s.game.insert(item.var.into(), selected);
                                self.s.pending_game.insert(item.var.into());
                            }
                        });
                    }
                    ui.add_space(4.0);
                    if ui.button(tr(&l, "Reset this page", "إعادة هذه الصفحة للافتراضي")).clicked() {
                        for item in GAME_ITEMS.iter().filter(|i| game_settings::CNF_FROM_DARNER.contains(&i.var)) {
                            self.s.game.insert(item.var.into(), item.values[0].0.into());
                            self.s.pending_game.insert(item.var.into());
                        }
                    }
                }
            }));
        });
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            if ui.add_enabled(!running, egui::Button::new(tr(&l, "Back to the defaults", "استعادة الافتراضي"))).clicked() {
                self.s.cnf_game.clear();
            }
        });
        ui.add_enabled_ui(!running, |ui| self.profiles_ui(ui));
    }

    /// Save the graphics choices of both engines under a name, and load or delete them.
    fn profiles_ui(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        card(ui, &tr(&l, "Graphics profiles", "ملفات إعدادات الجرافكس"), |ui| {
            row(ui, &l, |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.profile_name).desired_width(200.0).hint_text(tr(&l, "Profile name", "اسم الملف")));
                let name = self.profile_name.trim().to_owned();
                if ui.add_enabled(!name.is_empty(), egui::Button::new(tr(&l, "Save", "حفظ"))).clicked() {
                    self.s.profiles.insert(name, Profile { game: self.s.game.clone(), cnf: self.s.cnf_game.clone() });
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
                self.s.pending_game.extend(GAME_ITEMS.iter().map(|item| item.var.to_owned()));
                self.s.sync_game();
            }
            if let Some(n) = delete {
                self.s.profiles.remove(&n);
            }
        });
    }

    fn game_card(&mut self, ui: &mut egui::Ui, running: bool) {
        if self.s.build == Build::Cnf {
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
            ui.heading(tr(&l, "Graphics settings", "إعدادات الجرافكس"));
            if running {
                ui.label(RichText::new(tr(&l, "The game is running: change these from F1 inside the game. Here they unlock when the game closes.", "اللعبة تعمل الآن: غيّر الإعدادات من قائمة F1 داخل اللعبة، وستُتاح هنا بعد إغلاقها.")).color(Color32::from_rgb(230, 170, 60)));
            } else {
                ui.label(tr(&l, "Saved as you change them, and used when you press Play. While playing, the same options are in F1 inside the game.", "تُحفظ فور تغييرها وتُطبَّق عند الضغط على «تشغيل»، والخيارات نفسها متاحة أثناء اللعب في قائمة F1."));
            }
        });
        ui.add_space(6.0);
        // One page at a time, as in F1: the page buttons, then its card.
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            let row = if l == "ar" { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
            // Two rows of five, each as tall as a button (a wrapping row took the whole page).
            for (r, chunk) in SECTIONS.chunks(5).enumerate() {
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 28.0), row, |ui| {
                    for (k, (en, ar)) in chunk.iter().enumerate() {
                        let i = r * 5 + k;
                        if ui.selectable_label(self.game_tab == i, tr(&l, en, ar)).clicked() {
                            self.game_tab = i;
                        }
                    }
                });
            }
        });
        ui.add_space(8.0);
        let open = self.game_tab.min(sections.len().saturating_sub(1));
        for (en, ar, items) in sections.into_iter().skip(open).take(1) {
            ui.add_enabled_ui(!running, |ui| {
            ui.with_layout(egui::Layout::top_down(align), |ui| card(ui, &tr(&l, en, ar), |ui| {
                if en.starts_with("Engine") {
                    desc_label(ui, &l, tr_wrap(&l, "The game's own graphics settings, changed in its code before it starts (from VIctory-Hydra, checked against this game's file). Not in the F1 menu. The game's: as the console has it.", "إعدادات الرسوم الأصلية للعبة، تُعدَّل في شفرتها قبل بدء التشغيل (مأخوذة من VIctory-Hydra ومُتحقَّق منها على ملف لعبتك). غير موجودة في قائمة F1. «إعداد اللعبة» يعني كما هو على Xbox.", 90));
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
                        ui.add_sized([192.0, 28.0], egui::Label::new(opt_name(&l, item.en, item.ar, now != item.values[0].0)))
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
            }));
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
        ui.add_enabled_ui(!running, |ui| self.profiles_ui(ui));
    }

    fn arabic_card(&mut self, ui: &mut egui::Ui, running: bool, ctx: &egui::Context) {
        use arabic::{Action, State};
        let l = self.s.lang.clone();
        let game = self.s.game_dir.trim().to_owned();
        if !game.is_empty() && !self.arabic_asked {
            self.arabic_asked = true;
            arabic::run(game.clone(), Action::Status, self.arabic.clone(), ctx.clone());
        }
        let (busy, status, mut note, failed, bar, done) = {
            let j = self.arabic.lock().unwrap();
            (j.running, j.status.clone(), j.note.clone(), j.failed, j.bar.clone(), j.done.clone())
        };
        if note.is_empty() && !busy {
            let (en, ar) = match (&done, failed) {
                (Some(Action::Status) | None, false) => ("", ""),
                (Some(Action::Install { .. }), false) => ("Installed ✔", "تم التثبيت ✔"),
                (Some(Action::Ui { .. }), false) => ("Interface language changed ✔", "تم تغيير لغة الواجهة ✔"),
                (Some(Action::AddVideos), false) => ("Videos added ✔", "تمت إضافة الفيديوهات ✔"),
                (Some(Action::Uninstall), false) => ("Removed: the original files are back ✔", "تمت الإزالة ورجعت الملفات الأصلية ✔"),
                (_, true) => ("It did not finish: make sure the game is closed and there is free space, then try again", "لم يكتمل: تأكد أن اللعبة مغلقة وأن هناك مساحة فارغة، ثم حاول مرة أخرى"),
            };
            note = tr(&l, en, ar);
        }
        let align = if l == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            card(ui, &tr(&l, "Arabic translation", "التعريب"), |ui| {
ui.add_space(6.0);
                let (en, ar) = match status.state {
                    _ if busy => ("Working… (this can take several minutes)", "جارٍ العمل… (قد يستغرق بضع دقائق)"),
                    State::Installed => ("Installed", "مثبّت"),
                    State::NotInstalled => ("Not installed", "غير مثبّت"),
                    State::Broken => ("A past install stopped halfway: remove it first", "لم يكتمل تثبيت سابق: أزل التعريب أولًا"),
                    State::Unsupported => ("These game files are not the original 1.0.2.1", "ملفات اللعبة ليست النسخة الأصلية 1.0.2.1"),
                    State::Unknown => ("Unknown: press Check again", "غير معروفة: اضغط تحديث الحالة"),
                };
                let mut line = tr(&l, en, ar);
                if status.state == State::Installed && !busy {
                    line += &if status.videos { tr(&l, " · with videos", " · مع الفيديوهات") } else { tr(&l, " · no videos", " · بدون الفيديوهات") };
                    line += &if status.english_ui { tr(&l, " · English interface", " · واجهة إنجليزية") } else { tr(&l, " · Arabic interface", " · واجهة عربية") };
                }
                ui.label(RichText::new(format!("{}: {line}", tr(&l, "State", "الحالة"))).strong());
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
                ui.add_space(6.0);
                ui.label(RichText::new(tr(&l, "Interface", "لغة الواجهة")).strong());
                ui.radio_value(&mut self.s.arabic_english_ui, false, tr(&l, "All in Arabic", "كلها بالعربي"));
                ui.radio_value(&mut self.s.arabic_english_ui, true, tr(&l, "Menus, objectives and help in English; dialogue and phone in Arabic", "القوائم والمهام والمساعدة بالإنجليزي، والحوار والهاتف بالعربي"));
                ui.add_space(4.0);
                ui.checkbox(&mut self.s.arabic_videos, tr(&l, "With the translated videos (1.2 GB download)", "مع الفيديوهات المترجمة (تنزيل 1.2 غيغابايت)"));
                ui.add_space(8.0);
                let mut todo: Option<Action> = None;
                ui.add_enabled_ui(!game.is_empty() && !busy && !running, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        match status.state {
                            State::Installed => {
                                if status.english_ui != self.s.arabic_english_ui && ui.button(tr(&l, "Apply interface language", "تطبيق لغة الواجهة")).clicked() {
                                    todo = Some(Action::Ui { english_ui: self.s.arabic_english_ui });
                                }
                                if self.s.arabic_videos && !status.videos && ui.button(tr(&l, "Add the videos", "إضافة الفيديوهات")).clicked() {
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
                                if ui.button(tr(&l, "Install the translation", "تثبيت التعريب")).clicked() {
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
                        backup::take("arabic");
                    }
                    arabic::run(game.clone(), action, self.arabic.clone(), ctx.clone());
                }
                if running {
                    ui.label(RichText::new(tr(&l, "Close the game to change the translation.", "أغلق اللعبة لتغيير التعريب.")).weak());
                }
            });
        });
    }

    fn drain_card(&mut self, ui: &mut egui::Ui) {
        use game_settings::DrainMode;
        let l = self.s.lang.clone();
        let align = if l == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            card(ui, &tr(&l, "RAM drain", "تصريف الرام"), |ui| {
                ui.label(tr(
                    &l,
                    "Memory the game has not touched for a while is handed back to Windows, so a long session does not fill the RAM. It frees RAM, not the page file's share: a crash from a page file that is too small needs the page file fix.",
                    "تُعاد إلى ويندوز الذاكرةُ التي لم تستخدمها اللعبة منذ مدة، كي لا تمتلئ الذاكرة في الجلسات الطويلة. هذا يحرّر الذاكرة (RAM) لا حصة ملف ترحيل الصفحات؛ فالانهيار الناتج عن صغر ملف الترحيل يحتاج إلى إصلاح ملف الترحيل.",
                ));
                ui.add_space(6.0);
                ui.checkbox(&mut self.s.drain_on, tr(&l, "Drain on", "تفعيل التصريف"));
                ui.add_enabled_ui(self.s.drain_on, |ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new(tr(&l, "When to drain", "متى يصرّف")).strong());
                    for (mode, en, ar, den, dar) in [
                        (DrainMode::Both, "During play and at the pause (recommended)", "أثناء اللعب وعند الإيقاف (موصى به)",
                         "A little at a time while you play when free RAM falls under 4 GB, and everything it can when you press Start or open the map.",
                         "تدريجيًا أثناء اللعب عندما تنخفض الذاكرة المتاحة عن 4 غيغابايت، وبأقصى قدر ممكن عند الضغط على Start أو فتح الخريطة."),
                        (DrainMode::Pause, "Only at the pause or the map", "عند الإيقاف أو الخريطة فقط",
                         "Nothing during play, so no hitch from the drain there; Start or the map (Esc or the map key on the keyboard) drains for up to 20 s, until you go back.",
                         "لا يُصرّف أثناء اللعب، فلا يسبب أي تقطيع؛ ويُصرّف عند الضغط على Start أو فتح الخريطة (Esc أو زر الخريطة في لوحة المفاتيح) لمدة تصل إلى 20 ثانية أو حتى تعود إلى اللعب."),
                        (DrainMode::Play, "Only during play", "أثناء اللعب فقط",
                         "As before: a little at a time when free RAM falls under 4 GB.",
                         "كما في السابق: تدريجيًا عندما تنخفض الذاكرة المتاحة عن 4 غيغابايت."),
                    ] {
                        ui.radio_value(&mut self.s.drain_mode, mode, tr(&l, en, ar)).on_hover_text(tr(&l, den, dar));
                    }
                    ui.add_space(6.0);
                    let pause = self.s.drain_mode != DrainMode::Play;
                    ui.add_enabled_ui(pause, |ui| {
                        ui.checkbox(&mut self.s.drain_warn, tr(&l, "Tell me on screen when RAM runs short", "نبّهني على الشاشة عند انخفاض الذاكرة"))
                            .on_hover_text(tr(
                                &l,
                                "\"LOW MEMORY - PRESS START OR OPEN THE MAP\" at the top of the screen; it goes when the drain begins.",
                                "رسالة بالإنجليزية أعلى الشاشة: اضغط Start أو افتح الخريطة للتصريف، وتختفي فور بدء التصريف.",
                            ));
                        ui.add_enabled_ui(self.s.drain_warn, |ui| {
                            ui.add(
                                egui::Slider::new(&mut self.s.drain_warn_min, 5..=120)
                                    .text(tr(&l, "minutes between notices", "دقيقة بين كل تنبيه"))
                                    .step_by(5.0),
                            );
                        });
                    });
                    ui.add_space(6.0);
                    ui.add(
                        egui::Slider::new(&mut self.s.drain_shader_min, 1..=60)
                            .text(tr(&l, "minutes before an unused shader file is drained", "دقائق قبل تصريف ملف شيدر غير مطلوب")),
                    );
                    ui.label(RichText::new(tr(
                        &l,
                        "The log says when each drain begins and ends and how much came back.",
                        "اللوق يسجّل متى بدأ كل تصريف ومتى خلص وكم رجع.",
                    )).weak());
                });
            });
        });
    }

    fn reset_dialog(&mut self, ctx: &egui::Context, running: bool) {
        if !self.confirm_reset {
            return;
        }
        let l = self.s.lang.clone();
        egui::Window::new(tr(&l, "Reset all settings?", "ترجع كل الإعدادات؟"))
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
        egui::Window::new(tr(&l, "Memory may run out in long sessions", "الذاكرة ممكن تخلص في الجلسات الطويلة"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(&text);
                ui.add_space(6.0);
                ui.label(RichText::new(tr(&l,
                    "Fix: Sunline sets the page file (asks for administrator once), then restart the PC.",
                    "الإصلاح: Sunline يضبط ملف التبديل (يطلب صلاحية المسؤول مرة وحدة)، وبعدها أعد تشغيل الجهاز.")).small());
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
        panel.exact_width(172.0).resizable(false)
            .frame(egui::Frame::none().fill(Color32::from_rgb(21, 18, 34)).inner_margin(12.0))
            .show(ctx, |ui| {
                let align = if l == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
                ui.with_layout(egui::Layout::top_down(align), |ui| {
                    for (page, en, ar) in [
                        (Page::Home, "Home", "الرئيسية"),
                        (Page::Game, "Graphics settings", "إعدادات الجرافكس"),
                        (Page::Drain, "RAM drain", "تصريف الرام"),
                        (Page::Arabic, "Arabic translation", "التعريب"),
                        (Page::Advanced, "Advanced", "إعدادات متقدمة"),
                    ] {
                        if page == Page::Game && !matches!(self.s.build, Build::Nvidia | Build::Cnf) {
                            continue;
                        }
                        if nav_button(ui, self.page == page, tr(&l, en, ar)).clicked() {
                            if page == Page::Game && !running {
                                self.s.adopt_menu();
                            }
                            self.page = page;
                        }
                    }
                    if self.page == Page::Advanced {
                        ui.add_space(6.0);
                        ui.separator();
                        for (i, en, ar) in [
                            (3, "Files", "الملفات"),
                            (0, "Engine", "المحرك"),
                            (2, "Graphics", "إعدادات الرسوم"),
                            (1, "Patches", "الإصلاحات"),
                        ] {
                            if nav_button(ui, self.tab == i, tr(&l, en, ar)).clicked() {
                                self.tab = i;
                            }
                        }
                    }
                });
            });
    }

    /// The simple view: what is ready, and the one thing to do next.
    fn backups_card(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        card(ui, &tr(&l, "Save backups", "النسخ الاحتياطية للحفظ"), |ui| {
            ui.label(tr(&l, "Both engines' saves are copied before a build, an engine switch and a translation change. The last 10 are kept in the backups folder.", "تُنسخ ملفات الحفظ للمحركين قبل البناء وتبديل المحرك وتغيير التعريب، ويُحتفظ بآخر 10 نسخ في مجلد backups."));
            row(ui, &l, |ui| {
                if ui.button(tr(&l, "Back up now", "انسخ الآن")).clicked() {
                    self.backup_msg = match backup::take("manual") {
                        Some(_) => tr(&l, "Backed up.", "تم النسخ."),
                        None => tr(&l, "No saves found yet.", "لا توجد ملفات حفظ بعد."),
                    };
                }
                if ui.button(tr(&l, "Open the folder", "افتح المجلد")).clicked() {
                    let dir = backup::root();
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = Command::new("explorer").arg(dir).spawn();
                }
            });
            let mut restore = None;
            for b in backup::list() {
                let name = b.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                row(ui, &l, |ui| {
                    if ui.small_button(tr(&l, "Restore", "استرجاع")).clicked() {
                        restore = Some(b.clone());
                    }
                    ui.label(name);
                });
            }
            if let Some(b) = restore {
                self.backup_msg = match backup::restore(&b) {
                    Ok(()) => tr(&l, "Restored. What was there before is in a new backup.", "تم الاسترجاع، وحُفظ ما كان موجودًا قبله في نسخة جديدة."),
                    Err(e) => format!("{}: {e}", tr(&l, "Restore failed", "تعذّر الاسترجاع")),
                };
            }
            if !self.backup_msg.is_empty() {
                ui.label(RichText::new(&self.backup_msg).color(Color32::LIGHT_GREEN));
            }
        });
    }

    /// Checks the build tools first; the build window opens only when nothing is missing.
    fn build_engine(&mut self) {
        let repo = if self.s.build == Build::Cnf { self.s.cnf_repo.clone() } else { self.s.nv_repo.clone() };
        self.tool_problems = tool_checks(self.s.build, &repo, &self.s.lang);
        if self.tool_problems.is_empty() {
            backup::take("build");
            let (file, args) = self.s.setup();
            run_setup(file, &args);
        }
    }

    fn tool_problems_ui(&self, ui: &mut egui::Ui) {
        if self.tool_problems.is_empty() {
            return;
        }
        let l = &self.s.lang;
        ui.label(RichText::new(tr(l, "Before building, install:", "قبل البناء ثبّت ما يلي:")).strong().color(Color32::from_rgb(255, 150, 120)));
        for p in &self.tool_problems {
            ui.label(RichText::new(format!("• {p}")).color(Color32::from_rgb(255, 190, 160)));
        }
        ui.label(tr(l, "Then press the build button again.", "ثم اضغط زر البناء مرة أخرى."));
    }

    /// The last session of each engine side by side, so the two can be compared.
    fn sessions_card(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let logs = Path::new(&self.s.logs_dir);
        for (i, name) in ["nvidia-run.log", "cnf-run.log"].iter().enumerate() {
            let path = logs.join(name);
            let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
            if modified != self.sessions[i].0 {
                self.sessions[i] = (modified, modified.and_then(|_| summary::read(&path)));
            }
        }
        if self.sessions.iter().all(|s| s.1.is_none()) {
            return;
        }
        card(ui, &tr(&l, "Last session", "آخر جلسة"), |ui| {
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
                let head = ["", "Darner", "CNF"];
                for h in if rtl { [head[2], head[1], head[0]] } else { head } {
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
            if self.sessions.iter().any(|s| s.1.as_ref().is_some_and(|s| s.crashed)) {
                ui.label(RichText::new(tr(&l, "A session ended in a crash: its log is in the logs folder.", "انتهت إحدى الجلسات بانهيار: سجلّها في مجلد logs.")).color(Color32::from_rgb(255, 150, 120)));
            }
        });
    }

    fn guide(&mut self, ui: &mut egui::Ui, running: bool) {
        let l = self.s.lang.clone();
        let todo_c = Color32::from_rgb(255, 190, 90);
        let dir_ok = Path::new(self.s.game_dir.trim()).is_dir();
        let state = exe_state(&self.s.game_exe, &self.s.game_dir);
        let exe_ok = state == ExeState::Ok;
        let gpu_ok = self.s.gpu_confirmed;
        let built = Path::new(&self.s.victory_exe()).is_file();
        let build_ok = self.s.build_current();
        let was = self.s.build;
        card(ui, &tr(&l, "Engine", "المحرك"), |ui| {
            ui.add_enabled_ui(!running, |ui| {
                ui.radio_value(&mut self.s.build, Build::Nvidia, tr(&l, "Darner - DLSS, 1440p, frame generation, our patches and RAM drain (recommended)", "Darner — DLSS ودقة 1440p وتوليد الإطارات مع ترقيعاتنا وتصريف الرام (موصى به)"));
                ui.radio_value(&mut self.s.build, Build::Cnf, tr(&l, "CNF - the graphics memory fed straight to the card (new, to compare)", "CNF — يرسل ذاكرة الرسم للكرت مباشرة (جديد، للمقارنة)"));
            });
            if self.s.build == Build::Cnf {
                desc_label(ui, &l, tr_wrap(&l, "Built from its source in its own folder. It takes the picture settings, the Arabic translation, the patches of ours it supports and the RAM drain. Its menu in the game is F10. The first start builds its shaders while you wait.", "يُبنى من شفرته المصدرية في مجلد مستقل، ويأخذ إعدادات الصورة والتعريب وما يدعمه من ترقيعاتنا وتصريف الذاكرة. قائمته داخل اللعبة F10، وفي أول تشغيل يبني الشيدرز فانتظر قليلًا.", 70));
            }
        });
        if self.s.build != was {
            backup::take("engine");
        }
        card(ui, &tr(&l, "Setup progress", "تقدّم الإعداد"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (done, en, ar) in [
                    (dir_ok, "Game folder", "مجلد اللعبة"),
                    (exe_ok, "Game executable", "ملف تشغيل اللعبة"),
                    (gpu_ok, "Graphics card", "بطاقة الرسوم"),
                    (build_ok, "Engine ready", "المحرك جاهز"),
                ] {
                    let (mark, color) = if done { ("✔", Color32::LIGHT_GREEN) } else { ("●", Color32::GRAY) };
                    ui.label(RichText::new(tr(&l, &format!("{mark} {en}"), &format!("{ar} {mark}"))).color(color));
                }
                if ui.add_enabled(!running, egui::Button::new(tr(&l, "Game setup", "إعداد اللعبة"))).clicked() {
                    self.page = Page::Setup;
                }
            });
        });
        let title = |t: String| RichText::new(t).size(21.0).strong().color(todo_c);
        let heading = if !running && dir_ok && exe_ok && gpu_ok && build_ok {
            tr(&l, "Ready to play", "جاهز للتشغيل")
        } else if running {
            tr(&l, "Session in progress", "الجلسة جارية")
        } else {
            tr(&l, "Next step", "الخطوة التالية")
        };
        card(ui, &heading, |ui| {
            if running {
                ui.label(tr(&l, "Keep Sunline open while the session runs.", "أبقِ نافذة Sunline مفتوحة أثناء اللعب."));
            } else if !dir_ok {
                ui.label(title(tr(&l, "Choose the game folder", "اختر مجلد اللعبة")));
                ui.label(tr(&l, "The folder of your game dump - the one with the game's files.", "مجلد نسخة اللعبة، أي المجلد الذي يحتوي ملفاتها."));
                if ui.button(RichText::new(tr(&l, "📁  Choose the game folder…", "📁  اختر مجلد اللعبة…")).size(17.0)).clicked() {
                    self.pick_game_dir();
                }
            } else if !exe_ok {
                ui.label(title(tr(&l, "Choose the game EXE", "اختر ملف اللعبة EXE")));
                ui.label(match state {
                    ExeState::Outside => tr(&l, "The EXE you chose is not inside the game folder. Choose the one inside it.", "الملف الذي اخترته ليس داخل مجلد اللعبة. اختر الملف الموجود بداخله."),
                    _ => tr(&l, "No game EXE was found in the game folder. Choose where it is.", "لم يُعثر على ملف اللعبة داخل المجلد. حدّد مكانه."),
                });
                if ui.button(RichText::new(tr(&l, "🎮  Choose the game EXE…", "🎮  اختر ملف اللعبة…")).size(17.0)).clicked() {
                    self.pick_game_exe();
                }
            } else if !gpu_ok {
                ui.label(title(tr(&l, "Tell Sunline your graphics card", "حدّد بطاقة الرسوم")));
                ui.label(tr(&l, "Each card gets the settings that work best on it.", "تحصل كل بطاقة على الإعدادات الأنسب لها."));
                ui.horizontal(|ui| {
                    if ui.button(RichText::new(tr(&l, "🔍  Detect", "🔍  اكتشاف تلقائي")).size(17.0)).clicked() {
                        self.detect();
                    }
                    if ui.button("NVIDIA").clicked() {
                        self.set_gpu(Gpu::Nvidia);
                    }
                    if ui.button("AMD").clicked() {
                        self.set_gpu(Gpu::Amd);
                    }
                });
            } else if !build_ok {
                if built {
                    ui.label(title(tr(&l, "Update VIctory", "تحديث المحرك")));
                    ui.label(tr(&l, "You can play now or update VIctory to the recommended version.", "يمكنك اللعب الآن أو تحديث المحرك إلى النسخة الموصى بها."));
                } else {
                    ui.label(title(tr(&l, "Build the engine (one time)", "بناء المحرك (مرة واحدة)")));
                    ui.label(tr(&l, "A window opens with a progress bar and the time left: about 10-15 minutes. Come back when it says the build is ready.", "تُفتح نافذة فيها شريط تقدم والوقت المتبقي، ويستغرق البناء نحو 10 إلى 15 دقيقة. عُد إلى هنا عندما تُعلن النافذة اكتمال البناء."));
                }
                if ui.button(RichText::new(if built { tr(&l, "🔧  Update now", "🔧  حدّث الآن") } else { tr(&l, "🔧  Build it now", "🔧  ابنِه الآن") }).size(17.0)).clicked() {
                    self.build_engine();
                }
                self.tool_problems_ui(ui);
            } else {
                ui.label(tr(&l, "Sunline prepares the shaders and opens the game.", "يجهّز Sunline الشيدرز ويفتح اللعبة."));
            }
        });
        if !running {
            self.sessions_card(ui);
        }
        card(ui, &tr(&l, "Tips", "نصائح للتشغيل"), |ui| {
            ui.label(tr(&l, "On NVIDIA, set Shader Cache Size to Unlimited in NVIDIA Control Panel.", "في لوحة تحكم NVIDIA، اضبط «حجم ذاكرة الشيدرز المؤقتة» على «غير محدود»."));
            ui.label(tr(&l, "Use an SSD for the game and the Windows paging file.", "يُفضَّل وضع اللعبة وملف ترحيل ويندوز على قرص SSD."));
        });
    }

    fn pick_game_dir(&mut self) {
        if let Some(p) = rfd::FileDialog::new().pick_folder() {
            self.s.game_dir = p.to_string_lossy().into_owned();
            if exe_state(&self.s.game_exe, &self.s.game_dir) != ExeState::Ok {
                match find_exe(&p) {
                    Some(e) => self.s.game_exe = e.to_string_lossy().into_owned(),
                    None => self.s.game_exe.clear(),
                }
            }
        }
    }

    fn pick_game_exe(&mut self) {
        let mut d = rfd::FileDialog::new().add_filter("Game EXE", &["exe"]);
        if Path::new(self.s.game_dir.trim()).is_dir() {
            d = d.set_directory(self.s.game_dir.trim());
        }
        if let Some(p) = d.pick_file() {
            self.s.game_exe = p.to_string_lossy().into_owned();
            if exe_state(&self.s.game_exe, &self.s.game_dir) == ExeState::Outside {
                if let Some(parent) = p.parent() {
                    self.s.game_dir = parent.to_string_lossy().into_owned();
                }
            }
        }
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
                    _ => c,
                }));
            } else {
                visual.push_str(&shaped[run]);
            }
        }
    }
    visual
}

#[cfg(test)]
mod localization_tests {
    use super::tr;

    #[test]
    fn mirrors_parentheses_without_reversing_the_f1_shortcut() {
        assert!(tr("ar", "", "إعدادات اللعبة (F1)").starts_with("(F1) "));
        let console = tr("ar", "", "Series X (تفاصيل أكثر)");
        assert!(console.starts_with('('));
        assert!(console.ends_with(") Series X"));
        assert_eq!(tr("en", "Game settings (F1)", ""), "Game settings (F1)");
    }
}

/// Where the game EXE stands against the game folder.
#[derive(PartialEq)]
enum ExeState {
    Ok,
    Missing,
    Outside,
}

fn exe_state(exe: &str, dir: &str) -> ExeState {
    let e = Path::new(exe.trim());
    if exe.trim().is_empty() || !e.is_file() {
        return ExeState::Missing;
    }
    let d = dir.trim();
    if d.is_empty() {
        return ExeState::Ok;
    }
    let norm = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let (e, d) = (norm(e), norm(Path::new(d)));
    if e.starts_with(&format!("{d}\\")) { ExeState::Ok } else { ExeState::Outside }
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
fn detect_gpu() -> Option<(Gpu, String)> {
    // Asked once per run and never longer than a few seconds: Windows' WMI can take
    // a long time (or not answer) on some PCs, and this runs on the window's thread,
    // which then showed a white window that did not answer.
    static FOUND: std::sync::OnceLock<Option<(Gpu, String)>> = std::sync::OnceLock::new();
    FOUND.get_or_init(detect_gpu_once).clone()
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
    let hw = hardware::get();
    let card = detect_gpu().map(|(_, n)| n).unwrap_or_else(|| tr(l, "Card not known", "البطاقة غير معروفة"));
    let mut parts = vec![card];
    if let Some(v) = hw.vram_gb {
        parts.push(tr(l, &format!("{v} GB card memory"), &format!("ذاكرة البطاقة {v} غيغابايت")));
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

fn fonts(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    for name in ["segoeui.ttf", "tahoma.ttf", "arial.ttf"] {
        if let Ok(bytes) = std::fs::read(Path::new(&windir).join("Fonts").join(name)) {
            defs.font_data.insert("arabic".into(), egui::FontData::from_owned(bytes));
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                defs.families.entry(fam).or_default().push("arabic".into());
            }
            break;
        }
    }
    ctx.set_fonts(defs);
}

fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    let accent = Color32::from_rgb(255, 92, 160);
    v.panel_fill = Color32::from_rgb(15, 13, 25);
    v.window_fill = Color32::from_rgb(22, 18, 36);
    v.extreme_bg_color = Color32::from_rgb(10, 8, 18);
    v.widgets.inactive.bg_fill = Color32::from_rgb(36, 30, 58);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(36, 30, 58);
    v.widgets.hovered.bg_fill = Color32::from_rgb(60, 44, 92);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(60, 44, 92);
    v.widgets.active.bg_fill = accent;
    v.selection.bg_fill = Color32::from_rgb(99, 42, 82);
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.hyperlink_color = Color32::from_rgb(255, 170, 90);
    ctx.set_visuals(v);
    let mut st = (*ctx.style()).clone();
    st.spacing.item_spacing = egui::vec2(10.0, 8.0);
    st.spacing.button_padding = egui::vec2(14.0, 7.0);
    for (_, f) in st.text_styles.iter_mut() {
        f.size *= 1.12;
    }
    ctx.set_style(st);
}

fn nav_button(ui: &mut egui::Ui, selected: bool, text: String) -> egui::Response {
    let text = RichText::new(text).color(if selected {
        Color32::from_rgb(255, 207, 227)
    } else {
        Color32::from_rgb(218, 209, 235)
    });
    ui.add_sized([ui.available_width(), 27.0], egui::Button::new(text)
        .fill(if selected { Color32::from_rgb(75, 38, 66) } else { Color32::TRANSPARENT }))
}

/// A row that reads right to left in Arabic.
fn row<R>(ui: &mut egui::Ui, l: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let dir = if l == "ar" { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 26.0), dir, add).inner
}

fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(Color32::from_rgb(27, 23, 43))
        .rounding(12.0)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(58, 46, 81)))
        .inner_margin(11.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(title).strong().size(17.0).color(Color32::from_rgb(255, 170, 90)));
            ui.add_space(4.0);
            add(ui);
        });
    ui.add_space(4.0);
}

/// An option's name; a changed one (not the default) gets a dot and a warm colour.
fn opt_name(l: &str, en: &str, ar: &str, changed: bool) -> RichText {
    if changed {
        RichText::new(tr(l, &format!("● {en}"), &format!("{ar} ●"))).color(Color32::from_rgb(255, 190, 90))
    } else {
        RichText::new(tr(l, en, ar))
    }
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
        let running = self.progress.lock().unwrap().running;
        // Once: the preset for this PC's card, RAM and screen, for both engines.
        if !running && !self.s.hw_preset_applied && self.s.gpu_confirmed {
            self.s.apply_preset(Preset::for_this_pc());
            self.s.hw_preset_applied = true;
        }
        egui::TopBottomPanel::top("top").frame(egui::Frame::none().fill(Color32::from_rgb(14, 12, 24)).inner_margin(egui::Margin { left: 12.0, right: 12.0, top: 12.0, bottom: 6.0 })).show(ctx, |ui| {
            // Header: the user's own picture if chosen, else a gradient band.
            let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 68.0), egui::Sense::hover());
            if let Some(t) = &self.bg {
                let ts = t.size_vec2();
                let scale = (rect.width() / ts.x).max(rect.height() / ts.y);
                let shown = egui::vec2(rect.width() / (ts.x * scale), rect.height() / (ts.y * scale));
                let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), shown);
                ui.painter().image(t.id(), rect, uv, Color32::WHITE);
            } else {
                let mut gradient = egui::Mesh::default();
                gradient.colored_vertex(rect.left_top(), Color32::from_rgb(38, 25, 65));
                gradient.colored_vertex(rect.right_top(), Color32::from_rgb(117, 42, 73));
                gradient.colored_vertex(rect.right_bottom(), Color32::from_rgb(79, 28, 56));
                gradient.colored_vertex(rect.left_bottom(), Color32::from_rgb(24, 20, 42));
                gradient.add_triangle(0, 1, 2);
                gradient.add_triangle(0, 2, 3);
                ui.painter().add(egui::Shape::mesh(gradient));
            }
            if self.bg.is_some() {
                ui.painter().rect_filled(rect, 0.0, Color32::from_black_alpha(140));
            }
            ui.painter().text(
                egui::pos2(rect.left() + 18.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                "SUNLINE",
                egui::FontId::proportional(30.0),
                Color32::WHITE,
            );
            ui.painter().text(
                egui::pos2(rect.right() - 18.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                if matches!(self.s.build, Build::Nvidia | Build::Cnf) { "" } else { "VIctory" },
                egui::FontId::proportional(15.0),
                Color32::from_gray(210),
            );
            if !self.s.lang.is_empty() {
                let l = self.s.lang.clone();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let language = if l == "ar" { "English".to_owned() } else { tr("ar", "", "العربية") };
                    if ui.button(language).clicked() {
                        self.s.lang = if l == "ar" { "en".into() } else { "ar".into() };
                    }
                    if ui.add_enabled(!running, egui::Button::new(tr(&l, "Reset all settings", "إعادة ضبط الإعدادات"))).clicked() {
                        self.confirm_reset = true;
                    }
                    if self.page != Page::Setup && !(self.s.build == Build::Nvidia && self.s.gpu == Gpu::Amd) {
                        ui.add_enabled_ui(!running, |ui| {
                            ui.menu_button(tr(&l, "Presets", "إعدادات جاهزة"), |ui| {
                                let best = Preset::for_this_pc();
                                ui.label(RichText::new(hardware_line(&l)).small().color(Color32::GRAY));
                                let (en, ar, den, dar) = best.text();
                                if ui
                                    .button(RichText::new(tr(&l, &format!("★ Recommended for this PC: {en}"), &format!("★ الموصى به لجهازك: {ar}"))).strong())
                                    .on_hover_text(tr_wrap(&l, den, dar, 46))
                                    .clicked()
                                {
                                    self.s.apply_preset(best);
                                    ui.close_menu();
                                }
                                ui.separator();
                                for preset in Preset::ALL {
                                    let (en, ar, den, dar) = preset.text();
                                    if ui.button(tr(&l, en, ar)).on_hover_text(tr_wrap(&l, den, dar, 46)).clicked() {
                                        self.s.apply_preset(preset);
                                        ui.close_menu();
                                    }
                                }
                            });
                        });
                    }
                });
            }
        });
        egui::TopBottomPanel::bottom("bottom").frame(egui::Frame::none().fill(Color32::from_rgb(18, 14, 30)).inner_margin(12.0)).show(ctx, |ui| {
            let l = self.s.lang.clone();
            if let Some(error) = &self.save_error {
                ui.label(tr(&l, "Could not save settings", "تعذّر حفظ الإعدادات")).on_hover_text(error.as_str());
            }
            if l.is_empty() {
                return;
            }
            let failed = {
                let p = self.progress.lock().unwrap();
                if p.running && p.game_started {
                    ui.label(tr(&l, "Game session", "جلسة اللعب"));
                } else if p.running && !p.phase.is_empty() {
                    let frac = if p.total > 0 { p.done as f32 / p.total as f32 } else { 0.0 };
                    let label = if p.total > 0 {
                        format!("{}  {}/{}", p.phase, p.done, p.total)
                    } else {
                        p.phase.clone()
                    };
                    ui.add(egui::ProgressBar::new(frac).text(label).animate(p.total == 0));
                }
                if !p.line.is_empty() {
                    ui.label(RichText::new(&p.line).monospace().size(12.0).weak());
                }
                if !p.running && !p.finished_msg.is_empty() {
                    let colour = if p.failed { Color32::from_rgb(255, 180, 110) } else { Color32::from_rgb(145, 220, 175) };
                    ui.label(RichText::new(&p.finished_msg).color(colour));
                    if p.failed && !p.phase.is_empty() {
                        ui.label(&p.phase);
                    }
                }
                p.failed
            };
            let nav = if l == "ar" { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
            ui.with_layout(nav, |ui| {
                if running {
                    if ui.add_sized([160.0, 44.0], egui::Button::new(tr(&l, "Stop", "إيقاف"))).clicked() {
                        self.stop();
                    }
                } else {
                    let ready = self.s.ready_to_play();
                    let (en, ar) = if self.page == Page::Setup { ("Finish setup", "إنهاء الإعداد") } else { ("Play", "تشغيل") };
                    let play = egui::Button::new(RichText::new(tr(&l, en, ar)).size(22.0).strong().color(Color32::from_rgb(24, 16, 30)))
                        .fill(Color32::from_rgb(255, 145, 189))
                        .min_size(egui::vec2(200.0, 48.0));
                    if ui.add_enabled(ready, play).clicked() {
                        if self.page == Page::Setup {
                            self.s.setup_done = true;
                            self.page = Page::Home;
                        } else {
                            self.start("play", ctx.clone());
                        }
                    }
                    if !ready && self.page != Page::Setup && ui.button(tr(&l, "Open setup", "فتح الإعداد")).clicked() {
                        self.page = Page::Setup;
                    }
                }
                if failed && ui.button(tr(&l, "Open logs", "فتح السجلات")).clicked() {
                    self.open_logs();
                }
            });
        });
        self.navigation(ctx, running);
        egui::CentralPanel::default().frame(
            egui::Frame::none().fill(ctx.style().visuals.panel_fill).inner_margin(16.0),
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
            egui::ScrollArea::vertical().id_salt((self.page, scroll_section)).auto_shrink([false, false]).show(ui, |ui| {
            if self.page == Page::Setup {
                ui.add_enabled_ui(!running, |ui| self.startup(ui));
            } else if self.page == Page::Home {
                self.guide(ui, running);
            } else if self.page == Page::Game {
                self.game_card(ui, running);
            } else if self.page == Page::Arabic {
                self.arabic_card(ui, running, ctx);
            } else if self.page == Page::Drain {
                ui.add_enabled_ui(!running, |ui| self.drain_card(ui));
            } else {
            {
                let lang = self.s.lang.clone();
                ui.add_enabled_ui(!running, |ui| match self.tab {
                    0 => {
                        if self.s.build == Build::Nvidia { card(ui, &tr(&lang, "Shaders", "تهيئة الشيدرز"), |ui| {
                            if ui.add_enabled(self.checks().is_empty(), egui::Button::new(tr(&self.s.lang, "Build all shaders", "بناء كل الشيدرز"))).clicked() {
                                self.start("all", ctx.clone());
                            }
                        }); }
                        self.backups_card(ui);
                    }
                    1 => {
                        if self.s.build == Build::Cnf {
                            let side = if lang == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
                            card(ui, &tr(&lang, "Our patches on CNF", "ترقيعاتنا على CNF"), |ui| { ui.with_layout(egui::Layout::top_down(side), |ui| {
                                desc_label(ui, &lang, tr_wrap(&lang, "Only those CNF has: built in (always on there) or one of its switches. The rest are Darner's. Our RAM drain is on CNF too (its own page), and the engine quality settings are the game's own settings on the graphics pages.", "ما يتوفر في CNF فقط: مدمج فيه (مفعّل دائمًا هناك) أو متاح عبر مفاتيحه، والباقي خاص بـDarner. وتصريف الذاكرة متاح أيضًا في CNF (في صفحته الخاصة)، وإعدادات جودة المحرك أصبحت إعدادات اللعبة نفسها في صفحات الجرافكس.", 70));
                                ui.add_space(4.0);
                                for patch in PATCHES {
                                    match game_settings::on_cnf(patch.key) {
                                        Some(game_settings::OnCnf::BuiltIn) => {
                                            ui.label(RichText::new(format!("✔ {} · {}", tr(&lang, patch.en, patch.ar), tr(&lang, "built into CNF", "مدمج في CNF"))).strong());
                                        }
                                        Some(game_settings::OnCnf::Switch(_)) => {
                                            let mut on = game_settings::patch_on(&self.s.patches, patch.key);
                                            if ui.checkbox(&mut on, RichText::new(tr(&lang, patch.en, patch.ar)).strong()).changed() {
                                                self.s.patches.insert(patch.key.into(), on);
                                            }
                                        }
                                        None => continue,
                                    }
                                    desc_label(ui, &lang, tr_wrap(&lang, patch.desc_en, patch.desc_ar, 70));
                                    ui.add_space(6.0);
                                }
                            }); });
                            return;
                        }
                        if self.s.build == Build::Nvidia {
                            let side = if lang == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
                            card(ui, &tr(&lang, "Our patches", "ترقيعاتنا"), |ui| { ui.with_layout(egui::Layout::top_down(side), |ui| {
                                desc_label(ui, &lang, tr_wrap(&lang, "Each one can be switched on or off. They apply the next time you play. Off: the engine's own behaviour.", "يمكنك تفعيل كل ترقيعة أو إيقافها، ويُطبَّق ذلك في التشغيل التالي. وعند إيقافها يعود سلوك المحرك الأصلي.", 70));
                                ui.add_space(4.0);
                                for patch in PATCHES {
                                    let mut on = game_settings::patch_on(&self.s.patches, patch.key);
                                    let name = tr(&lang, patch.en, patch.ar);
                                    let text = if patch.risky { RichText::new(format!("⚠ {name}")).color(Color32::from_rgb(255, 190, 90)) } else { RichText::new(name).strong() };
                                    let row = if lang == "ar" { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
                                    // horizontal() keeps the row one line high; the inner layout puts the mark after the name in either language.
                                    ui.horizontal(|ui| ui.with_layout(row, |ui| {
                                        if ui.checkbox(&mut on, text).changed() {
                                            self.s.patches.insert(patch.key.into(), on);
                                        }
                                        if game_settings::NEW_PATCHES.contains(&patch.key) {
                                            ui.label(RichText::new(tr(&lang, " NEW ", " جديد ")).small().strong().color(Color32::BLACK).background_color(Color32::from_rgb(110, 220, 130)));
                                        }
                                    }));
                                    desc_label(ui, &lang, tr_wrap(&lang, patch.desc_en, patch.desc_ar, 70));
                                    ui.add_space(6.0);
                                }
                                if ui.button(tr(&lang, "Back to the recommended patches", "استعادة الترقيعات الموصى بها")).clicked() {
                                    self.s.patches.clear();
                                }
                            }); });
                            card(ui, &tr(&lang, "Built into the engine (always on)", "مدمجة في المحرك (مفعّلة دائمًا)"), |ui| { ui.with_layout(egui::Layout::top_down(side), |ui| {
                                for (en, ar, desc_en, desc_ar) in BUILT_IN {
                                    ui.label(RichText::new(format!("✔ {}", tr(&lang, en, ar))).strong());
                                    desc_label(ui, &lang, tr_wrap(&lang, desc_en, desc_ar, 70));
                                    ui.add_space(4.0);
                                }
                            }); });
                            return;
                        }
                    }
                    2 => {
                        if ui.button(tr(&self.s.lang, "Open the graphics settings", "فتح إعدادات الرسوميات")).clicked() {
                            self.s.adopt_menu();
                            self.page = Page::Game;
                        }
                        card(ui, &tr(&self.s.lang, "Advanced launch options", "خيارات تشغيل متقدمة"), |ui| {
                            ui.label(tr(&self.s.lang, "Extra variables, separated by spaces: DARNER_NAME=value for Darner (VICTORY_ also works), LARP_NAME=value for CNF", "متغيرات إضافية تفصل بينها مسافات: DARNER_NAME=value لـ Darner (وتعمل VICTORY_ أيضًا)، وLARP_NAME=value لـ CNF"));
                            ui.text_edit_singleline(&mut self.s.extra);
                        });
                    }
                    3 => {
                        if ui.button(tr(&self.s.lang, "Open game setup", "فتح إعداد اللعبة")).clicked() {
                            self.page = Page::Setup;
                        }
                        card(ui, &tr(&lang, "Game", "ملفات اللعبة"), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "Folder", "المجلد"));
                                ui.text_edit_singleline(&mut self.s.game_dir);
                                if ui.button(tr(&lang, "Choose…", "اختيار…")).clicked() {
                                    self.pick_game_dir();
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "EXE   ", "ملف التشغيل"));
                                ui.text_edit_singleline(&mut self.s.game_exe);
                                if ui.button(tr(&lang, "Browse…", "استعراض…")).clicked() {
                                    pick_file(&mut self.s.game_exe, "Game", &["exe"]);
                                }
                            });
                            ui.label(RichText::new(tr(&lang, "Read only — the launcher never writes into the game folder.", "مجلد اللعبة للقراءة فقط.")).weak());
                        });
                        card(ui, &tr(&lang, "Look", "المظهر"), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "Header picture (your own image):", "صورة الترويسة"));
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
                    }
                    _ => {}
                });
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
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 760.0])
            .with_min_inner_size([760.0, 600.0])
            .with_title("Sunline")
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

