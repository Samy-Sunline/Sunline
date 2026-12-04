// Sunline: a launcher for VIctory builds (personal use).
// Reads the game folder only; it never writes into it. Settings live next to
// the launcher in launcher.json; logs go to the logs folder chosen below.
#![windows_subsystem = "windows"]

use eframe::egui::{self, Color32, RichText, Stroke};
use serde::{Deserialize, Serialize};
mod game_settings;
mod menu_music;
mod navigation;

use game_settings::{BUILT_IN, GAME_ITEMS, PATCHES, S_MODES, SECTIONS};
use menu_music::{MenuMusic, DEFAULT_VOLUME, MAX_VOLUME};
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
/// Microsoft's D3D12 Agility SDK 1.620.2 (the version the build exports in D3D12SDKVersion).
const AGILITY_URL: &str = "https://www.nuget.org/api/v2/package/Microsoft.Direct3D.D3D12/1.620.2";

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
enum Build {
    Main,
    New,
    /// Darner (formerly VIctory-NVIDIA) + our fixes: DLSS, Series X 1440p, frame generation.
    Nvidia,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
enum Gpu {
    Nvidia,
    Amd,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
struct Settings {
    game_exe: String,
    game_dir: String,
    gpu: Gpu,
    setup_done: bool,
    gpu_confirmed: bool,
    main_exe: String,
    new_exe: String,
    logs_dir: String,
    background: String,
    menu_music_file: String,
    menu_music_volume: u8,
    menu_music_enabled: bool,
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
    warm_before: bool,
    warm_after: bool,
    extra: String,
    main_cache: String,
    new_cache: String,
    /// The Darner repository (its own launcher script is used).
    nv_repo: String,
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
    dev_mode: bool,
    tests: Vec<TestProfile>,
}

/// A developer test: the current settings plus switches of its own.
#[derive(Clone, Serialize, Deserialize, Debug, Default)]
#[serde(default)]
struct TestProfile {
    name: String,
    notes: String,
    extra: String,
}

impl Default for Settings {
    fn default() -> Self {
        let mut s = Settings {
            game_exe: String::new(),
            game_dir: String::new(),
            gpu: Gpu::Nvidia,
            setup_done: false,
            gpu_confirmed: false,
            main_exe: here(r"victory\main\target\diag\victory.exe"),
            new_exe: here(r"victory\victory.exe"),
            logs_dir: here("logs"),
            background: String::new(),
            menu_music_file: String::new(),
            menu_music_volume: DEFAULT_VOLUME,
            menu_music_enabled: false,
            build: Build::New,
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
            warm_before: true,
            warm_after: true,
            extra: String::new(),
            main_cache: Settings::home_cache("main"),
            new_cache: Settings::home_cache("new"),
            nv_repo: here("Darner"),
            nv_cache: std::env::var("LOCALAPPDATA").map(|l| format!(r"{l}\darner\cache-sunline")).unwrap_or_default(),
            dlss: "performance".into(),
            frame_gen: true,
            game: BTreeMap::new(),
            pending_game: BTreeSet::new(),
            patches: BTreeMap::new(),
            dev_mode: false,
            tests: vec![
                TestProfile { name: "Test 1".into(), notes: "Free slot for the next change".into(), extra: String::new() },
                TestProfile { name: "Test 2".into(), notes: "Free slot for the next change".into(), extra: String::new() },
            ],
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
    Quality,
    Ultra,
}

impl Preset {
    const ALL: [Preset; 5] = [Preset::Weak, Preset::Performance, Preset::Balanced, Preset::Quality, Preset::Ultra];

    /// Name and description (English, Arabic).
    fn text(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Preset::Weak => ("Weak cards", "كروت ضعيفة",
                "For 6-8 GB cards: Series S at 960x540 with DLSS Performance, the lightest engine settings (detail 0.25, shadows 1024, low fog, small far objects hidden), light estimate without reflections, 60 fps cap, gray stand-in for late textures.",
                "لكروت 6-8 جيجا: Series S بدقة 960x540 مع DLSS أداء، وأخف إعدادات للمحرك (التفاصيل 0.25، الظلال 1024، ضباب منخفض، إخفاء الأشياء الصغيرة البعيدة)، إضاءة تقديرية بدون انعكاسات، حد 60 فريم، وتكستر رمادي بدل المتأخر."),
            Preset::Performance => ("Max performance", "أقصى أداء",
                "The most frames: Series S at 960x540 with DLSS Performance, lighter engine settings (detail 0.35, shadows 1280, low fog, simpler far objects), light estimate with reflections, frame generation.",
                "أعلى فريمات: Series S بدقة 960x540 مع DLSS أداء، وإعدادات محرك أخف (التفاصيل 0.35، الظلال 1280، ضباب منخفض، أشياء بعيدة أبسط)، إضاءة تقديرية مع انعكاسات، وتوليد إطارات."),
            Preset::Balanced => ("Balanced", "متوازن",
                "Series S at 1280x720 with DLSS Quality, the game's detail with shadows at 1536, light estimate with reflections, frame generation.",
                "Series S بدقة 1280x720 مع DLSS جودة، تفاصيل اللعبة نفسها مع ظلال 1536، إضاءة تقديرية مع انعكاسات، وتوليد إطارات."),
            Preset::Quality => ("Quality", "الجودة",
                "Series X at 2560x1440 with DLSS Balanced, the game's own engine settings, brighter light estimate, frame generation.",
                "Series X بدقة 2560x1440 مع DLSS متوازن، إعدادات المحرك نفسها حق اللعبة، إضاءة تقديرية أفتح، وتوليد إطارات."),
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
        if self.build != Build::Nvidia {
            let build = self.build;
            self.recommended_classic();
            self.build = build;
            self.own_upscaler = matches!(preset, Preset::Weak | Preset::Performance);
            return;
        }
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
        self.build = Build::New;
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
        self.warm_before = true;
        self.warm_after = true;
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
            _ => true,
        }
    }

    fn ready_to_play(&self) -> bool {
        self.gpu_confirmed
            && !self.game_dir.trim().is_empty()
            && Path::new(self.game_dir.trim()).is_dir()
            && exe_state(&self.game_exe, &self.game_dir) == ExeState::Ok
            && Path::new(&self.victory_exe()).is_file()
    }

    fn victory_exe(&self) -> String {
        match self.build {
            Build::Main => self.main_exe.clone(),
            Build::New => self.new_exe.clone(),
            Build::Nvidia => Path::new(self.nv_repo.trim()).join("target").join("release").join("darner.exe").to_string_lossy().into_owned(),
        }
    }

    /// The VIctory cache (translated shaders, the pipeline book) of the build;
    /// empty: VIctory's own default.
    fn cache_dir(&self) -> String {
        match self.build {
            Build::Main => self.main_cache.clone(),
            Build::New => self.new_cache.clone(),
            Build::Nvidia => self.nv_cache.clone(),
        }
    }

    fn file() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("launcher.json")))
            .unwrap_or_else(|| PathBuf::from("launcher.json"))
    }

    /// Default shader cache: next to Sunline.exe, in cache\main or cache\new.
    fn home_cache(which: &str) -> String {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("cache").join(which)))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// Where VIctory kept the cache before Sunline had its own.
    fn old_cache(build: Build) -> PathBuf {
        let l = std::env::var("LOCALAPPDATA").unwrap_or_default();
        match build {
            Build::Main => PathBuf::from(&l).join("victory").join("cache"),
            Build::New => PathBuf::from(&l).join("VIctory").join("cache-new"),
            Build::Nvidia => PathBuf::from(&l).join("VIctory").join("cache-nv"),
        }
    }

    fn load() -> Settings {
        let mut s: Settings = std::fs::read_to_string(Self::file())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        s.menu_music_volume = s.menu_music_volume.min(MAX_VOLUME);
        // Old defaults (empty, or VIctory's own folders) move to the Sunline folder.
        let old_new = Self::old_cache(Build::New).to_string_lossy().into_owned();
        if s.main_cache.trim().is_empty() {
            s.main_cache = Self::home_cache("main");
        }
        if s.new_cache.trim().is_empty() || s.new_cache.eq_ignore_ascii_case(&old_new) {
            s.new_cache = Self::home_cache("new");
        }
        if s.game.is_empty() {
            s.game_defaults();
        }
        // VIctory-NVIDIA became Darner: the old folder and cache move to the new ones.
        if s.nv_repo.trim().ends_with(concat!("VIctory", "-NVIDIA")) {
            if let Some(parent) = Path::new(s.nv_repo.trim()).parent() {
                s.nv_repo = parent.join("Darner").to_string_lossy().into_owned();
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

    /// What each switch means to VIctory, for the chosen build.
    fn env(&self, test: Option<&TestProfile>) -> BTreeMap<String, String> {
        let mut e: BTreeMap<String, String> = BTreeMap::new();
        let mut set = |k: &str, v: &str| {
            e.insert(k.to_string(), v.to_string());
        };
        // The base play set (scripts\play.ps1).
        for (k, v) in [
            ("VICTORY_TEXTURE_NO_WAIT", "1"),
            ("VICTORY_RELAY", "2"),
            ("VICTORY_WIDE_BACK", "1"),
            ("VICTORY_CARD_REHASH_RUNS", "1"),
            ("VICTORY_JOIN_COPIES", "1"),
            ("VICTORY_INDIRECT_WINDOW", "1"),
            ("VICTORY_RELAY_COPY", "1"),
            ("VICTORY_CARD_STEPS", "2"),
            ("VICTORY_INDIRECT_BATCH", "2"),
            ("VICTORY_MAP_THREADS", "1"),
            ("VICTORY_TITLE_PRIORITIES", "0"),
            ("VICTORY_CARD_AWAKE", "1"),
            ("VICTORY_SHOW_AFTER", "1"),
            ("VICTORY_D3D12_DRED", "light"),
            ("VICTORY_SKIP_PIPELINES", "none"),
            ("VICTORY_CARD_BUFFERS_MIN_MB", "1"),
            // Every title buffer's copy in card memory, 2 GB of it (victory-sley-fork; measured
            // here: copying back 22 -> 13 ms a frame, 14.2 -> 22 fps)
            ("VICTORY_CARD_BUFFERS_MIN_KB", "64"),
            ("VICTORY_CARD_BUFFERS_MB", "2048"),
            ("VICTORY_PIPELINE_WAIT_MS", "50"),
            ("VICTORY_PIPELINE_BOOK", "1"),
        ] {
            set(k, v);
        }
        if self.gpu == Gpu::Nvidia {
            // NVIDIA's view heap holds 1,000,000 views: more dynamic slots, fewer refused tables.
            set("VICTORY_DYNAMIC_SLOTS", "524288");
        }
        if self.safe_paths {
            set("VICTORY_UNDER_WIDE", "0");
            set("VICTORY_LAND_ECHO", "0");
        } else {
            set("VICTORY_THIN", "1");
            set("VICTORY_JOIN_PARTS", "8");
            set("VICTORY_UPLOAD_AHEAD", "1");
        }
        set("VICTORY_AMBIENT", &format!("{:.2}", self.ambient));
        set("VICTORY_BVH_MISS", if self.bvh_miss { "1" } else { "0" });
        let output = if self.series_s { "1920x1080".to_string() } else { self.output.clone() };
        set("VICTORY_OUTPUT", &output);
        if !self.series_s && self.render_scale != 67 {
            set("VICTORY_RENDER_SCALE", &format!("{:.2}", self.render_scale as f32 / 100.0));
        }
        set("VICTORY_PLANES", if self.planes { "1" } else { "0" });
        let b = |v: bool| if v { "1" } else { "0" };
        set("VICTORY_PORT_CONSTANTS", b(self.port_constants));
        set("VICTORY_PORT_DESCRIPTORS", b(self.port_descriptors));
        set("VICTORY_SYNC_IN_PLACE", b(self.port_descriptors));
        set("VICTORY_PORT_GUARD", b(self.port_guard));
        if !self.view_bytes {
            set("VICTORY_VIEW_BYTES", "0");
        }
        if self.own_upscaler {
            set("VICTORY_UPSCALER", "6");
        }
        if self.texture_store && self.build == Build::New && !self.texture_store_dir.trim().is_empty() {
            set("VICTORY_TEXTURE_STORE", self.texture_store_dir.trim());
        }
        if self.build == Build::New {
            set("VICTORY_PORT_CBV", b(self.port_cbv && self.port_constants));
            set("VICTORY_PORT_JOURNAL", b(self.port_journal));
            set("VICTORY_PORT_COPIES", b(self.port_copies && self.port_descriptors));
        }
        let cache = self.cache_dir();
        if !cache.trim().is_empty() {
            set("VICTORY_CACHE_DIR", cache.trim());
        }
        if !self.game_dir.trim().is_empty() {
            set("VICTORY_GAME_DIR", self.game_dir.trim());
        } else if let Some(dir) = Path::new(&self.game_exe).parent() {
            set("VICTORY_GAME_DIR", &dir.to_string_lossy());
        }
        let test_extra = test.map(|t| t.extra.clone()).unwrap_or_default();
        for pair in self.extra.split_whitespace().chain(test_extra.split_whitespace()) {
            if let Some((k, v)) = pair.split_once('=') {
                if k.starts_with("VICTORY_") {
                    set(k, v);
                }
            }
        }
        e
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
}

struct App {
    s: Settings,
    progress: Arc<Mutex<Progress>>,
    child: Arc<Mutex<Option<Child>>>,
    bg: Option<egui::TextureHandle>,
    bg_loaded_for: String,
    menu_music: MenuMusic,
    music_error: Option<u32>,
    save_error: Option<String>,
    confirm_reset: bool,
    tab: usize,
    page: Page,
    detected: String,
    saved: String,
    /// Sunline minimized itself for the running game (and comes back when it ends).
    hidden_for_game: bool,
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
            menu_music: MenuMusic::default(),
            music_error: None,
            save_error: None,
            confirm_reset: false,
            tab: 3,
            page,
            detected: String::new(),
            saved: String::new(),
            hidden_for_game: false,
        }
    }

    fn checks(&self) -> Vec<String> {
        let l = &self.s.lang;
        let mut bad = Vec::new();
        match exe_state(&self.s.game_exe, &self.s.game_dir) {
            ExeState::Ok => {}
            ExeState::Missing => bad.push(tr(l, "Game EXE not found: choose where it is", "لم يتم العثور على ملف اللعبة: اختر مكانه")),
            ExeState::Outside => bad.push(tr(l, "The game EXE is not inside the game folder", "ملف اللعبة ليس داخل مجلد اللعبة")),
        }
        if !self.s.game_dir.trim().is_empty() && !Path::new(self.s.game_dir.trim()).is_dir() {
            bad.push(tr(l, "Game folder not found", "لم يتم العثور على مجلد اللعبة"));
        }
        if !Path::new(&self.s.victory_exe()).is_file() {
            bad.push(tr(l, "VIctory is not built yet", "VIctory غير جاهز بعد"));
        }
        bad
    }

    /// Runs the steps one after another on a thread: warm --used, the game,
    /// warm --used again. Only VIctory's own files and the logs are written.
    fn start(&mut self, mode: &'static str, test: Option<usize>, ctx: egui::Context) {
        self.menu_music.stop();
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
            if s.build == Build::Nvidia {
                let success = run_nvidia(&s, mode, &progress, &slot, &ctx);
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
            let l = s.lang.clone();
            let exe = s.victory_exe();
            let profile = test.and_then(|i| s.tests.get(i).cloned());
            let env = s.env(profile.as_ref());
            // A source build (repo\target\diag\victory.exe) runs from its repo; the ready
            // package (Sunline\victory\victory.exe) runs from its own folder.
            let exe_dir = Path::new(&exe).parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
            let work = if exe.to_lowercase().contains("\\target\\") {
                exe_dir.parent().and_then(|p| p.parent()).map(Path::to_path_buf).unwrap_or_else(|| exe_dir.clone())
            } else {
                exe_dir.clone()
            };
            // Windows 10 needs Microsoft's D3D12 Agility runtime next to victory.exe:
            // fetched once from nuget.org (curl and tar ship with Windows 10).
            if !exe_dir.join("D3D12").join("D3D12Core.dll").is_file() {
                {
                    let mut p = progress.lock().unwrap();
                    p.phase = tr(&l, "Downloading Microsoft's D3D12 runtime (once, ~35 MB)", "تنزيل مكتبة D3D12 من مايكروسوفت (مرة واحدة، ~35 ميجا)");
                }
                ctx.request_repaint();
                let tmp = std::env::temp_dir().join("sunline-agility");
                let _ = std::fs::create_dir_all(&tmp);
                let pkg = tmp.join("agility.nupkg");
                let quiet = |c: &mut Command| {
                    c.creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                };
                let mut c = Command::new("curl");
                c.args(["-L", "-s", "-o"]).arg(&pkg).arg(AGILITY_URL);
                quiet(&mut c);
                let _ = c.status();
                let mut t = Command::new("tar");
                t.arg("-xf").arg(&pkg).arg("-C").arg(&tmp);
                quiet(&mut t);
                let _ = t.status();
                let bin = tmp.join("build").join("native").join("bin").join("x64");
                let dst = exe_dir.join("D3D12");
                let _ = std::fs::create_dir_all(&dst);
                for f in ["D3D12Core.dll", "D3D12StateObjectCompiler.dll"] {
                    let _ = std::fs::copy(bin.join(f), dst.join(f));
                }
                if !dst.join("D3D12Core.dll").is_file() {
                    let mut p = progress.lock().unwrap();
                    p.log.push(tr(&l, "Could not download the D3D12 runtime - check the internet connection and press PLAY again.", "تعذر تنزيل مكتبة D3D12 - تأكد من الإنترنت واضغط تشغيل مرة ثانية."));
                    p.running = false;
                    ctx.request_repaint();
                    return;
                }
            }
            let console = if s.series_s { "series-s" } else { "series-x" };
            let logs = PathBuf::from(&s.logs_dir);
            let _ = std::fs::create_dir_all(&logs);
            let tag = match (&profile, s.build) {
                (Some(t), _) => t.name.replace(' ', "-").to_lowercase(),
                (None, Build::Main) => "main".to_string(),
                (None, Build::New) => "new".to_string(),
                (None, Build::Nvidia) => "nvidia".to_string(),
            };
            let mut steps: Vec<(String, Vec<String>, Option<PathBuf>)> = Vec::new();
            // A cache folder of our own choosing gets its shaders translated once.
            let cache = s.cache_dir();
            // First use of the Sunline cache folder: bring the old cache along, so the
            // shaders and pipelines already built are not lost (no cold, black start).
            let old = Settings::old_cache(s.build);
            if !cache.trim().is_empty() && !Path::new(cache.trim()).join("shaders").is_dir() && old.join("shaders").is_dir() {
                {
                    let mut p = progress.lock().unwrap();
                    p.phase = tr(&l, "Moving the old shader cache into the Sunline folder (once)", "نقل الشيدرات القديمة إلى مجلد Sunline (مرة واحدة)");
                }
                ctx.request_repaint();
                let _ = Command::new("robocopy")
                    .arg(&old)
                    .arg(cache.trim())
                    .args(["/E", "/R:1", "/W:1", "/NFL", "/NDL", "/NJH", "/NJS"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            if !cache.trim().is_empty() && !Path::new(cache.trim()).join("shaders").is_dir() {
                steps.push((tr(&l, "Translating shaders into the chosen folder (first time, a few minutes)", "ترجمة الشيدرات في المجلد المختار (أول مرة، بضع دقائق)"), vec!["shaders".into()], Some(logs.join(format!("{tag}-shaders.log")))));
            }
            match mode {
                "play" => {
                    if s.warm_before {
                        steps.push((tr(&l, "Preparing the shaders of places already played", "تجهيز شيدرات الأماكن التي لعبت فيها"), vec!["warm".into(), "--used".into()], None));
                    }
                    steps.push((
                        tr(&l, "Playing", "اللعب جارٍ"),
                        vec!["run".into(), s.game_exe.clone(), "--console".into(), console.into(), "--execute".into()],
                        Some(logs.join(format!("{tag}-run.log"))),
                    ));
                    if s.warm_after {
                        steps.push((tr(&l, "Building the shaders this session met", "بناء الشيدرات الجديدة من هذه الجلسة"), vec!["warm".into(), "--used".into()], None));
                    }
                }
                "all" => steps.push((tr(&l, "Building every shader the game ever created", "بناء كل شيدرات اللعبة"), vec!["warm".into()], None)),
                _ => {}
            }
            for (name, args, log) in steps {
                {
                    let mut p = progress.lock().unwrap();
                    p.phase = name.clone();
                    p.done = 0;
                    p.total = 0;
                    p.line.clear();
                    p.log.push(format!("== {name}"));
                }
                ctx.request_repaint();
                let mut cmd = Command::new(&exe);
                cmd.args(&args).current_dir(&work).envs(&env).stdin(Stdio::null());
                #[cfg(windows)]
                cmd.creation_flags(CREATE_NO_WINDOW);
                let piped = log.is_none();
                if let Some(path) = &log {
                    match std::fs::File::create(path) {
                        Ok(f) => {
                            let f2 = f.try_clone().ok();
                            cmd.stdout(Stdio::from(f));
                            if let Some(f2) = f2 {
                                cmd.stderr(Stdio::from(f2));
                            }
                        }
                        Err(e) => {
                            progress.lock().unwrap().log.push(format!("cannot write the log: {e}"));
                        }
                    }
                } else {
                    cmd.stdout(Stdio::piped()).stderr(Stdio::null());
                }
                let child = match cmd.spawn() {
                    Ok(c) => c,
                    Err(e) => {
                        let mut p = progress.lock().unwrap();
                        p.log.push(format!("could not start VIctory: {e}"));
                        p.running = false;
                        ctx.request_repaint();
                        return;
                    }
                };
                *slot.lock().unwrap() = Some(child);
                if piped {
                    let out = slot.lock().unwrap().as_mut().and_then(|c| c.stdout.take());
                    if let Some(mut out) = out {
                        let mut buf = [0u8; 4096];
                        let mut cur = String::new();
                        while let Ok(n) = out.read(&mut buf) {
                            if n == 0 {
                                break;
                            }
                            for ch in String::from_utf8_lossy(&buf[..n]).chars() {
                                if ch == '\r' || ch == '\n' {
                                    if !cur.trim().is_empty() {
                                        take_line(&progress, &cur);
                                        ctx.request_repaint();
                                    }
                                    cur.clear();
                                } else {
                                    cur.push(ch);
                                }
                            }
                        }
                    }
                }
                let status = loop {
                    let mut g = slot.lock().unwrap();
                    match g.as_mut() {
                        Some(c) => match c.try_wait() {
                            Ok(Some(st)) => break Some(st),
                            Ok(None) => {}
                            Err(_) => break None,
                        },
                        None => break None, // stopped by the user
                    }
                    drop(g);
                    std::thread::sleep(std::time::Duration::from_millis(300));
                };
                *slot.lock().unwrap() = None;
                let stopped = status.is_none();
                progress.lock().unwrap().log.push(match status {
                    Some(st) => format!("   ended: {st}"),
                    None => "   stopped".into(),
                });
                ctx.request_repaint();
                if stopped {
                    break;
                }
            }
            let mut p = progress.lock().unwrap();
            p.running = false;
            p.finished_msg = tr(&s.lang, "Done", "تم");
            ctx.request_repaint();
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
            ui.label(tr(&l, "Choose your game files and graphics card to get started.", "اختر ملفات اللعبة وكرت الشاشة للبدء."));
        });

        let dir_ok = Path::new(self.s.game_dir.trim()).is_dir();
        card(ui, &tr(&l, "1 · Game folder", "1 · مجلد اللعبة"), |ui| {
            step(ui, dir_ok, &tr(&l, "Choose the game folder", "اختر مجلد اللعبة"), &tr(&l, "The folder of your game dump (the one with the game's files). VIctory reads the game's data from here.", "مجلد نسخة اللعبة (الذي فيه ملفات اللعبة). يقرأ VIctory بيانات اللعبة منه."));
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
            step(ui, exe_ok, &tr(&l, "Choose the original game EXE", "اختر ملف EXE الأصلي للعبة"), &tr(&l, "The game's own program (game_scarlett_master.exe), inside the game folder. It is never changed.", "برنامج اللعبة نفسه (game_scarlett_master.exe) داخل مجلد اللعبة. لا يتم تعديله أبداً."));
            match state {
                ExeState::Ok => {}
                ExeState::Missing => {
                    ui.label(RichText::new(tr(&l, "No game EXE found. Choose where it is:", "لم يتم العثور على ملف EXE. اختر مكانه:")).color(bad_c));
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

        card(ui, &tr(&l, "3 · Graphics card", "3 · كرت الشاشة"), |ui| {
            step(ui, self.s.gpu_confirmed, &tr(&l, "NVIDIA or AMD", "NVIDIA أو AMD"), &tr(&l, "Each card gets the settings that work best on it.", "كل كرت يأخذ الإعدادات الأنسب له."));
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
        card(ui, &tr(&l, "4 · VIctory", "4 · VIctory"), |ui| {
            step(ui, build_ok, &tr(&l, "Build VIctory (one time)", "بناء VIctory (مرة واحدة)"), &tr(&l, "Builds the compatibility layer with our fixes, in a window of its own: about 10-15 minutes the first time.", "يبني طبقة التوافق مع إصلاحاتنا في نافذة مستقلة: حوالي 10 إلى 15 دقيقة أول مرة."));
            if built && !build_ok {
                ui.label(RichText::new(tr(&l, "A newer Darner with our fixes is ready to build: press Update.", "فيه نسخة أحدث من Darner مع إصلاحاتنا جاهزة للبناء: اضغط تحديث.")).color(Color32::from_rgb(230, 170, 60)));
            }
            if !build_ok && ui.button(if built { tr(&l, "Update the build", "حدّث البناء") } else { tr(&l, "Build it now", "ابنه الآن") }).clicked() {
                run_setup(match self.s.build { Build::Nvidia => "setup-nv.bat", Build::Main if Path::new(&here("setup")).join("setup-main.bat").is_file() => "setup-main.bat", _ => "setup-new.bat" }, if self.s.build == Build::Nvidia { self.s.nv_repo.trim() } else { "" });
            }
        });

        if self.s.build == Build::Nvidia && built {
            card(ui, &tr(&l, "Performance lab", "مختبر الأداء"), |ui| {
                ui.label(tr(&l, "Plays the game by itself from the same save and route once per engine variant (the write-watch switches, split sending, the engine's fast settings) and shows which is fastest on this PC. It takes over the PC: close other programs and leave it. Results: logs\\lab-results.md.", "يشغّل اللعبة لحاله من نفس الحفظ ونفس المسار مرة لكل نسخة من إعدادات المحرك (مفاتيح سؤال الذاكرة، تقسيم الإرسال، إعدادات المحرك السريعة) ويوريك أيها الأسرع على جهازك. ياخذ الجهاز كامل: سكّر البرامج الثانية واتركه. النتائج في logs\\lab-results.md."));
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
            ui.label(tr(&l, "•  Windows paging file: 16 to 48 GB on an SSD.", "•  ملف الصفحات في ويندوز: من 16 إلى 48 جيجا على قرص SSD."));
            ui.label(tr(&l, "•  Close the browser and Discord while playing.", "•  أغلق المتصفح وديسكورد أثناء اللعب."));
            ui.label(tr(&l, "•  The first session after a change builds shaders: missing shapes for a minute are normal.", "•  أول جلسة بعد أي تغيير تبني الشيدرات: نقص بعض الأشكال لدقيقة أمر طبيعي."));
        });

    }

    fn detect(&mut self) {
        let l = self.s.lang.clone();
        match detect_gpu() {
            Some((g, name)) => {
                self.set_gpu(g);
                self.detected = format!("{} {name}", tr(&l, "Found:", "تم العثور على:"));
            }
            None => self.detected = tr(&l, "Could not tell - choose it yourself", "لم يتم التعرف عليه - اختره بنفسك"),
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
    fn game_card(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let align = if l == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
        let sections: Vec<(&str, &str, Vec<&game_settings::GameItem>)> = SECTIONS
            .iter()
            .enumerate()
            .map(|(i, (en, ar))| (*en, *ar, GAME_ITEMS.iter().filter(|item| item.section as usize == i).collect()))
            .collect();
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            ui.heading(tr(&l, "Game settings", "إعدادات اللعبة"));
            ui.label(tr(&l, "These choices apply next time you play. Press F1 during gameplay to open the same options.", "تطبّق الخيارات في التشغيل التالي. اضغط F1 أثناء اللعب لفتح نفس الخيارات."));
        });
        ui.add_space(8.0);
        for (en, ar, items) in sections {
            ui.with_layout(egui::Layout::top_down(align), |ui| card(ui, &tr(&l, en, ar), |ui| {
                if en.starts_with("Engine") {
                    desc_label(ui, &l, tr_wrap(&l, "The game's own graphics settings, changed in its code before it starts (from VIctory-Hydra, checked against this game's file). Not in the F1 menu. The game's: as the console has it.", "إعدادات الرسوم حق اللعبة نفسها، تتغيّر في كودها قبل ما تبدأ (من VIctory-Hydra، ومتحقق منها على ملف لعبتك). مو موجودة في قائمة F1. «حق اللعبة»: زي ما هي في الإكس بوكس.", 90));
                }
                for item in items {
                    if !game_settings::option_visible(&self.s.game, item.var) {
                        continue;
                    }
                    let dir = if l == "ar" {
                        egui::Layout::right_to_left(egui::Align::Center)
                    } else {
                        egui::Layout::left_to_right(egui::Align::Center)
                    };
                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 30.0), dir, |ui| {
                        ui.add_sized([192.0, 28.0], egui::Label::new(tr(&l, item.en, item.ar)))
                            .on_hover_text(tr_wrap(&l, item.desc_en, item.desc_ar, 46));
                        let now = self.s.game_value(item.var);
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
            }));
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

    fn music_card(&mut self, ui: &mut egui::Ui) {
        let l = self.s.lang.clone();
        let align = if l == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
        ui.with_layout(egui::Layout::top_down(align), |ui| {
            card(ui, &tr(&l, "Menu music", "موسيقى المنيو"), |ui| {
                ui.label(tr(
                    &l,
                    "Choose a local MP3 or WAV to play in the Sunline menu.",
                    "اختر ملف MP3 أو WAV من جهازك لتشغيله في منيو Sunline.",
                ));
                if let Some(name) = Path::new(&self.s.menu_music_file).file_name() {
                    ui.label(RichText::new(name.to_string_lossy()).strong())
                        .on_hover_text(self.s.menu_music_file.as_str());
                }
                let row = if l == "ar" {
                    egui::Layout::right_to_left(egui::Align::Center)
                } else {
                    egui::Layout::left_to_right(egui::Align::Center)
                };
                ui.with_layout(row, |ui| {
                    let mut file = self.s.menu_music_file.clone();
                    if ui.button(tr(&l, "Choose file…", "اختر ملفًا…")).clicked() {
                        pick_file(&mut file, "Audio (MP3, WAV)", &["mp3", "wav"]);
                        if file != self.s.menu_music_file {
                            self.menu_music.stop();
                            self.music_error = None;
                            self.s.menu_music_file = file;
                        }
                    }
                });
            });
        });
    }

    fn music_controls(&mut self, ui: &mut egui::Ui, l: &str) {
        let label = if self.s.menu_music_enabled {
            tr(l, "Stop music", "إيقاف الموسيقى")
        } else {
            tr(l, "Play music", "تشغيل الموسيقى")
        };
        if ui.button(label).clicked() {
            self.music_error = None;
            if self.s.menu_music_enabled {
                self.s.menu_music_enabled = false;
                self.menu_music.stop();
            } else if self.s.menu_music_file.is_empty() {
                self.page = Page::Music;
            } else {
                self.s.menu_music_enabled = true;
            }
        }
        let mut volume = self.s.menu_music_volume;
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = 74.0;
            let slider = egui::Slider::new(&mut volume, 0..=MAX_VOLUME).suffix("%");
            if ui.add(slider).on_hover_text(tr(l, "Menu volume", "مستوى صوت المنيو")).changed() {
                self.s.menu_music_volume = volume;
            }
        });
    }

    fn update_music(&mut self, ctx: &egui::Context, running: bool) {
        if running || !self.s.menu_music_enabled || self.s.menu_music_file.is_empty() {
            self.menu_music.stop();
            return;
        }
        if self.music_error.is_some() {
            return;
        }
        let volume = self.s.menu_music_volume;
        let result = if self.menu_music.is_playing() {
            self.menu_music.set_volume(volume).and_then(|()| self.menu_music.keep_looping())
        } else {
            self.menu_music.play(Path::new(&self.s.menu_music_file), volume)
        };
        if let Err(code) = result {
            self.menu_music.stop();
            self.music_error = Some(code);
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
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
                    "This clears the saved paths, language, music and game preferences.",
                    "بيرجع اختيار اللغة والمسارات والموسيقى وإعدادات اللعبة للوضع الافتراضي.",
                ));
                ui.horizontal(|ui| {
                    if ui.button(tr(&l, "Cancel", "إلغاء")).clicked() {
                        self.confirm_reset = false;
                    }
                    if ui.add_enabled(!running, egui::Button::new(tr(&l, "Reset all", "إعادة ضبط الكل"))).clicked() {
                        self.menu_music.stop();
                        self.music_error = None;
                        self.s = Settings::default();
                        self.s.pending_game.extend(GAME_ITEMS.iter().map(|item| item.var.to_owned()));
                        self.page = Page::Setup;
                        self.tab = 3;
                        self.confirm_reset = false;
                    }
                });
            });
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
                        (Page::Game, "Game settings (F1)", "إعدادات اللعبة (F1)"),
                        (Page::Music, "Menu music", "موسيقى المنيو"),
                        (Page::Advanced, "Advanced", "إعدادات متقدمة"),
                    ] {
                        if page == Page::Game && self.s.build != Build::Nvidia {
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
                        if !self.s.dev_mode && self.tab == 4 {
                            self.tab = 3;
                        }
                        for (i, en, ar) in [
                            (3, "Files", "الملفات"),
                            (0, "Engine", "المحرك"),
                            (2, "Graphics", "إعدادات الرسوم"),
                            (1, "Patches", "الإصلاحات"),
                            (4, "Tests", "الاختبارات"),
                        ] {
                            if i == 4 && !self.s.dev_mode {
                                continue;
                            }
                            if nav_button(ui, self.tab == i, tr(&l, en, ar)).clicked() {
                                self.tab = i;
                            }
                        }
                    }
                });
            });
    }

    /// The simple view: what is ready, and the one thing to do next.
    fn guide(&mut self, ui: &mut egui::Ui, running: bool) {
        let l = self.s.lang.clone();
        let todo_c = Color32::from_rgb(255, 190, 90);
        let dir_ok = Path::new(self.s.game_dir.trim()).is_dir();
        let state = exe_state(&self.s.game_exe, &self.s.game_dir);
        let exe_ok = state == ExeState::Ok;
        let gpu_ok = self.s.gpu_confirmed;
        let built = Path::new(&self.s.victory_exe()).is_file();
        let build_ok = self.s.build_current();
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
                ui.label(tr(&l, "Keep Sunline open while the session runs.", "خلّ نافذة Sunline مفتوحة أثناء اللعب."));
            } else if !dir_ok {
                ui.label(title(tr(&l, "Choose the game folder", "اختر مجلد اللعبة")));
                ui.label(tr(&l, "The folder of your game dump - the one with the game's files.", "مجلد نسخة اللعبة - الذي فيه ملفات اللعبة."));
                if ui.button(RichText::new(tr(&l, "📁  Choose the game folder…", "📁  اختر مجلد اللعبة…")).size(17.0)).clicked() {
                    self.pick_game_dir();
                }
            } else if !exe_ok {
                ui.label(title(tr(&l, "Choose the game EXE", "اختر ملف اللعبة EXE")));
                ui.label(match state {
                    ExeState::Outside => tr(&l, "The EXE you chose is not inside the game folder. Choose the one inside it.", "الملف الذي اخترته ليس داخل مجلد اللعبة. اختر الملف الموجود بداخله."),
                    _ => tr(&l, "No game EXE was found in the game folder. Choose where it is.", "لم يتم العثور على ملف اللعبة داخل المجلد. اختر مكانه."),
                });
                if ui.button(RichText::new(tr(&l, "🎮  Choose the game EXE…", "🎮  اختر ملف اللعبة…")).size(17.0)).clicked() {
                    self.pick_game_exe();
                }
            } else if !gpu_ok {
                ui.label(title(tr(&l, "Tell Sunline your graphics card", "حدد كرت الشاشة")));
                ui.label(tr(&l, "Each card gets the settings that work best on it.", "كل كرت يأخذ الإعدادات الأنسب له."));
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
                    ui.label(title(tr(&l, "Update VIctory", "تحديث VIctory")));
                    ui.label(tr(&l, "You can play now or update VIctory to the recommended version.", "تقدر تلعب الآن أو تحدّث VIctory للنسخة الموصى بها."));
                } else {
                    ui.label(title(tr(&l, "Build VIctory (one time)", "بناء VIctory (مرة واحدة)")));
                    ui.label(tr(&l, "A window opens with a progress bar and the time left: about 10-15 minutes. Come back when it says the build is ready.", "تفتح نافذة فيها شريط تقدم والوقت المتبقي: حوالي 10 إلى 15 دقيقة. ارجع هنا عندما تقول إن البناء جاهز."));
                }
                if ui.button(RichText::new(if built { tr(&l, "🔧  Update now", "🔧  حدّث الآن") } else { tr(&l, "🔧  Build it now", "🔧  ابنه الآن") }).size(17.0)).clicked() {
                    run_setup(match self.s.build { Build::Nvidia => "setup-nv.bat", Build::Main if Path::new(&here("setup")).join("setup-main.bat").is_file() => "setup-main.bat", _ => "setup-new.bat" }, if self.s.build == Build::Nvidia { self.s.nv_repo.trim() } else { "" });
                }
            } else {
                ui.label(tr(&l, "Sunline prepares the shaders and opens the game.", "يجهّز Sunline الشيدرز ويفتح اللعبة."));
            }
        });
        card(ui, &tr(&l, "Tips", "نصائح للتشغيل"), |ui| {
            ui.label(tr(&l, "On NVIDIA, set Shader Cache Size to Unlimited in NVIDIA Control Panel.", "في لوحة تحكم NVIDIA، اضبط حجم ذاكرة الشيدرز المؤقتة على غير محدود."));
            ui.label(tr(&l, "Use an SSD for the game and the Windows paging file.", "يفضّل وضع اللعبة وملف ترحيل ويندوز على قرص SSD."));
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

/// A path inside the Sunline folder (next to Sunline.exe), so the folder can live anywhere.
fn here(rel: &str) -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(rel)))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| rel.to_string())
}

/// One step of a start: `prog args` in `cwd`, its lines read for the progress
/// bar and written to `tee` (if given). Whether to go on (false: it could not
/// start, or the user stopped it).
fn run_step(
    name: &str,
    prog: &Path,
    args: &[String],
    cwd: &Path,
    env: &BTreeMap<String, String>,
    tee: Option<&Path>,
    progress: &Arc<Mutex<Progress>>,
    slot: &Arc<Mutex<Option<Child>>>,
    ctx: &egui::Context,
) -> bool {
    {
        let mut p = progress.lock().unwrap();
        p.phase = name.to_string();
        p.done = 0;
        p.total = 0;
        p.line.clear();
        p.log.push(format!("== {name}"));
    }
    ctx.request_repaint();
    let mut cmd = Command::new(prog);
    cmd.args(args).current_dir(cwd).envs(env).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let mut starting = progress.lock().unwrap();
    if starting.stopped {
        return false;
    }
    let mut file = tee.and_then(|path| std::fs::OpenOptions::new().create(true).append(true).open(path).ok());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            starting.line = format!("{}: {e}", prog.display());
            if let Some(file) = file.as_mut() {
                let _ = writeln!(file, "{}", starting.line);
            }
            return false;
        }
    };
    let out = child.stdout.take();
    let err = child.stderr.take();
    *slot.lock().unwrap() = Some(child);
    drop(starting);
    let file = Arc::new(Mutex::new(file));
    let pump = |stream: Option<Box<dyn Read + Send>>| {
        let (progress, ctx, file) = (progress.clone(), ctx.clone(), file.clone());
        std::thread::spawn(move || {
            let Some(mut stream) = stream else { return };
            let mut buf = [0u8; 4096];
            let mut cur = String::new();
            while let Ok(n) = stream.read(&mut buf) {
                if n == 0 {
                    break;
                }
                for ch in String::from_utf8_lossy(&buf[..n]).chars() {
                    if ch == '\r' || ch == '\n' {
                        if !cur.trim().is_empty() {
                            take_line(&progress, &cur);
                            if let Some(f) = file.lock().unwrap().as_mut() {
                                let _ = writeln!(f, "{cur}");
                            }
                            ctx.request_repaint();
                        }
                        cur.clear();
                    } else {
                        cur.push(ch);
                    }
                }
            }
        })
    };
    let a = pump(out.map(|o| Box::new(o) as Box<dyn Read + Send>));
    let b = pump(err.map(|e| Box::new(e) as Box<dyn Read + Send>));
    let status = loop {
        let mut g = slot.lock().unwrap();
        match g.as_mut() {
            Some(c) => match c.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) => {}
                Err(_) => break None,
            },
            None => break None,
        }
        drop(g);
        std::thread::sleep(std::time::Duration::from_millis(300));
    };
    *slot.lock().unwrap() = None;
    let _ = (a.join(), b.join());
    if let Some(exit) = status {
        let ended = format!("{name} ({exit})");
        if !exit.success() {
            progress.lock().unwrap().line = ended.clone();
        }
        if let Some(file) = file.lock().unwrap().as_mut() {
            let _ = writeln!(file, "{ended}");
        }
    }
    ctx.request_repaint();
    status.is_some_and(|exit| exit.success())
}

/// The Darner start: Microsoft's D3D12 runtime (its script), NVIDIA's DLSS files (its script,
/// once), then `darner.exe play` itself, which carries Darner's tested settings, makes every
/// shader on the first start of a new build, and reads the F1 menu's file Sunline writes. Our
/// patches and the engine's quality settings go in as `--set` (they win over the menu's file).
fn run_nvidia(s: &Settings, mode: &str, progress: &Arc<Mutex<Progress>>, slot: &Arc<Mutex<Option<Child>>>, ctx: &egui::Context) -> bool {
    let l = s.lang.clone();
    let repo = PathBuf::from(s.nv_repo.trim());
    let exe = PathBuf::from(s.victory_exe());
    if !exe.is_file() {
        progress.lock().unwrap().log.push(tr(&l, "Darner is not built yet: Files > Set up.", "Darner غير مبني بعد: الملفات > إعداد."));
        return false;
    }
    let logs = PathBuf::from(&s.logs_dir);
    let _ = std::fs::create_dir_all(&logs);
    let log = logs.join("nvidia-run.log");
    let _ = std::fs::remove_file(&log);
    let mut env: BTreeMap<String, String> = BTreeMap::new();
    let game_dir = if !s.game_dir.trim().is_empty() {
        s.game_dir.trim().to_string()
    } else {
        Path::new(&s.game_exe).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
    };
    env.insert("DARNER_GAME_DIR".into(), game_dir);
    if !s.nv_cache.trim().is_empty() {
        env.insert("DARNER_CACHE_DIR".into(), s.nv_cache.trim().into());
    }
    let streamline = repo.join("nvidia-sdk").join("Streamline").join("bin").join("x64");
    env.insert("DARNER_STREAMLINE_DIR".into(), streamline.to_string_lossy().into_owned());
    let ps = PathBuf::from("powershell");
    let script = |name: &str| -> Vec<String> {
        vec![
            "-NoProfile".into(),
            "-ExecutionPolicy".into(),
            "Bypass".into(),
            "-File".into(),
            repo.join("scripts").join(name).to_string_lossy().into_owned(),
        ]
    };
    if !run_step(&tr(&l, "Checking Microsoft's D3D12 runtime", "التحقق من مكتبة D3D12"), &ps, &script("get-d3d12.ps1"), &repo, &env, Some(&log), progress, slot, ctx) {
        return false;
    }
    if !streamline.is_dir()
        && !run_step(&tr(&l, "Downloading NVIDIA's DLSS files (once, ~70 MB)", "تنزيل ملفات DLSS من NVIDIA (مرة واحدة)"), &ps, &script("get-nvidia-sdks.ps1"), &repo, &env, Some(&log), progress, slot, ctx)
    {
        return false;
    }
    // MFG Unlocker (RTX 20/30): shipped beside Sunline (nothing is downloaded).
    let mfg = PathBuf::from(here("mfg-unlocker"));
    let mfg_dll = mfg.join("MFGUnlocker.dll");
    if mode == "all" {
        return run_step(&tr(&l, "Building all shaders", "بناء كل الشيدرز"), &exe, &["preload".into()], &repo, &env, Some(&log), progress, slot, ctx);
    }
    // Every shader made before the first start of each build (about 10 minutes, once): with
    // Sunline's own cache folder darner.exe does not do it by itself, and the first session of
    // p15 stopped 68 times for over half a second (up to 5 s) while the world's pipelines were
    // made as it played.
    let preloaded = Path::new(s.nv_cache.trim()).join("sunline-preloaded.txt");
    // `--all`: every pipeline the game is known to make, not only those earlier runs drew with
    // (with only those, the second session still stopped 16 times for 1.1-1.3 s in new places).
    let mark = format!("{NV_COMMIT} all");
    if !s.nv_cache.trim().is_empty() && std::fs::read_to_string(&preloaded).map(|t| t.trim() != mark).unwrap_or(true) {
        if !run_step(&tr(&l, "Building every shader before the game (once per update, 10-30 minutes)", "بناء كل الشيدرات قبل اللعبة (مرة وحدة بعد كل تحديث، 10 إلى 30 دقيقة)"), &exe, &["preload".into(), "--all".into()], &repo, &env, Some(&log), progress, slot, ctx) {
            return false;
        }
        let _ = std::fs::create_dir_all(s.nv_cache.trim());
        let _ = std::fs::write(&preloaded, &mark);
    }
    // The F1 menu's file: Sunline's picture choices, read by darner.exe at the start.
    if let Err(e) = s.write_menu() {
        progress.lock().unwrap().log.push(format!("darner-settings.txt: {e}"));
    }
    let g = |k: &str| game_settings::value(&s.game, k).to_string();
    let series_s = g("VICTORY_MENU_CONSOLE") == "series-s";
    let dlss = match g("VICTORY_MENU_DLSS").as_str() {
        d @ ("dlaa" | "quality" | "balanced" | "performance" | "ultraperformance" | "off") => d.to_string(),
        _ => "quality".into(),
    };
    let mut args: Vec<String> = vec!["play".into(), s.game_exe.clone()];
    if series_s {
        args.push("--series-s".into());
    }
    let res = g("VICTORY_MENU_RES");
    if matches!(res.as_str(), "1440" | "1080to1440" | "4k") {
        args.extend(["--res".into(), res]);
    }
    args.extend(["--dlss".into(), dlss.clone()]);
    let fg = g("VICTORY_MENU_FRAMEGEN");
    if dlss != "off" && matches!(fg.as_str(), "2" | "3" | "4" | "5" | "6") {
        args.extend(["--framegen".into(), fg]);
        let fg_type = g("VICTORY_MENU_FG_TYPE");
        if matches!(fg_type.as_str(), "auto" | "dlss" | "fsr" | "fsr4") {
            args.extend(["--fg-type".into(), fg_type]);
        }
    }
    let fps = g("VICTORY_MENU_FPS");
    if fps.parse::<u32>().is_ok_and(|f| (1..=1000).contains(&f)) {
        args.extend(["--fps".into(), fps]);
    }
    let mut set = |k: &str, v: &str| args.extend(["--set".into(), format!("{}={v}", darner_key(k))]);
    for (k, v) in game_settings::fixed(&s.patches) {
        set(k, v);
    }
    for (k, v) in game_settings::engine_quality(&s.game) {
        set(k, &v);
    }
    if g("VICTORY_MFG_UNLOCKER") != "0" && mfg_dll.is_file() {
        let card = detect_gpu().map(|(_, n)| n).unwrap_or_default();
        if g("VICTORY_MFG_UNLOCKER") == "1" || card.contains("RTX 20") || card.contains("RTX 30") {
            set("DARNER_MFG_UNLOCKER", "1");
            set("DARNER_MFG_UNLOCKER_DLL", &mfg_dll.to_string_lossy());
        }
    }
    for pair in s.extra.split_whitespace() {
        if let Some((k, v)) = pair.split_once('=') {
            if k.starts_with("VICTORY_") || k.starts_with("DARNER_") {
                set(k, v);
            }
        }
    }
    run_step(
        &tr(&l, "Preparing shaders and starting the game", "تجهيز الشيدرز وتشغيل اللعبة"),
        &exe,
        &args,
        &repo,
        &env,
        Some(&log),
        progress,
        slot,
        ctx,
    )
}

/// A switch's name as darner.exe reads it (`VICTORY_X` is `DARNER_X`).
fn darner_key(k: &str) -> String {
    match k.strip_prefix("VICTORY_") {
        Some(rest) => format!("DARNER_{rest}"),
        None => k.to_string(),
    }
}

/// The Darner commit and our patch's version this Sunline is made for (setup\\setup-nv.bat builds it).
const NV_COMMIT: &str = "e3dc83a1d3b8fd16de2302d496d4cb11b25bc38f p15";

/// The performance lab (setup\\lab.bat) in a window of its own.
fn run_lab(repo: &str, game_exe: &str, cache: &str, quick: bool) {
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        let bat = dir.join("setup").join("lab.bat");
        let _ = Command::new("cmd")
            .arg("/c").arg("start").arg("").arg(bat)
            .arg(repo).arg(game_exe).arg(if cache.is_empty() { "-" } else { cache })
            .arg(if quick { "quick" } else { "full" })
            .spawn();
    }
}

fn run_setup(file: &str, arg: &str) {
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        let bat = dir.join("setup").join(file);
        let mut c = Command::new("cmd");
        c.arg("/c").arg("start").arg("").arg(bat);
        if !arg.is_empty() {
            c.arg(arg);
        }
        let _ = c.spawn();
    }
}

fn take_line(progress: &Arc<Mutex<Progress>>, line: &str) {
    let mut p = progress.lock().unwrap();
    let t = line.trim();
    // darner.exe says where the title was mapped once the game itself starts.
    if t == "Shaders ready. Starting the game." || t.starts_with("mapped at ") {
        p.game_started = true;
        p.line.clear();
    }
    // "[####----] 1234/3388 36.4%  left ..." from the progress bar
    if let Some(rest) = t.strip_prefix('[') {
        if let Some((_, after)) = rest.split_once("] ") {
            if let Some((d, tot)) = after.split_whitespace().next().and_then(|f| f.split_once('/')) {
                p.done = d.parse().unwrap_or(p.done);
                p.total = tot.parse().unwrap_or(p.total);
            }
            p.line = after.to_string();
            return;
        }
    }
    // darner.exe preload: "1200 of 72265, 47 s" (pipelines) and
    // "29 shaders in the cache, file 3 of 34 (8 %, ...)" (translation).
    let pair = |x: &str| -> Option<(u64, u64)> {
        let (d, rest) = x.split_once(" of ")?;
        let d = d.trim().rsplit(' ').next()?.parse().ok()?;
        let tot = rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
        Some((d, tot))
    };
    let found = if let Some(i) = t.find("file ") { pair(&t[i + 5..]) } else if t.chars().next().is_some_and(|c| c.is_ascii_digit()) { pair(t) } else { None };
    if let Some((d, tot)) = found {
        if tot > 0 && d <= tot {
            p.done = d as _;
            p.total = tot as _;
            p.line = t.to_string();
            return;
        }
    }
    // "N pipelines known, M made before (..), K bad; T to make, J processes"
    if t.contains("pipelines known") {
        // (Darner: "...; 19688 made before ..., 0 bad; 60855 to make, 10 processes")
        if let Some(to) = t.split("; ").find(|x| x.contains("to make")).and_then(|x| x.split_whitespace().next()) {
            p.total = to.parse().unwrap_or(0);
            p.done = 0;
        }
    }
    p.log.push(format!("   {t}"));
    if p.log.len() > 300 {
        p.log.drain(..100);
    }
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
                if self.s.build == Build::Nvidia { "Darner" } else { "VIctory" },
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
                            ui.menu_button(tr(&l, "Presets ▾", "إعدادات جاهزة ▾"), |ui| {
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
            if let Some(code) = self.music_error {
                ui.label(tr(&l, "Could not play menu music", "تعذّر تشغيل موسيقى المنيو"))
                    .on_hover_text(format!("Windows audio error {code}"));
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
                            self.start("play", None, ctx.clone());
                        }
                    }
                    self.music_controls(ui, &l);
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
                ui.add_enabled_ui(!running, |ui| self.game_card(ui));
            } else if self.page == Page::Music {
                self.music_card(ui);
            } else {
            {
                let lang = self.s.lang.clone();
                ui.add_enabled_ui(!running, |ui| match self.tab {
                    0 => {
                        card(ui, &tr(&lang, "Build", "نسخة المحرك"), |ui| {
                            ui.radio_value(&mut self.s.build, Build::Main, tr(&lang, "Old (VIctory-7900XTX first build + our fixes) - faster, some flicker", "VIctory-7900XTX القديم — أداء أسرع مع احتمال وميض"));
                            ui.radio_value(&mut self.s.build, Build::New, tr(&lang, "New (latest 7900XTX + all Belobug ports)", "VIctory-7900XTX الأحدث — يشمل إصلاحات Belobug"));
                            ui.radio_value(&mut self.s.build, Build::Nvidia, tr(&lang, "Darner + our fixes - DLSS, 1440p, frame generation (recommended)", "Darner — يدعم DLSS ودقة 1440p وتوليد الإطارات"));
                        });
                        if self.s.build != Build::Nvidia {
                            card(ui, &tr(&lang, "Console profile", "نسخة الجهاز"), |ui| {
                                ui.radio_value(&mut self.s.series_s, true, tr(&lang, "Series S — faces with skin, FSR from 720p (recommended)", "Series S — تصيير بدقة 720p ثم رفعها باستخدام FSR"));
                                ui.radio_value(&mut self.s.series_s, false, tr(&lang, "Series X — more detail, heavier", "Series X — تفاصيل أكثر وحمل أعلى"));
                            });
                        }
                        card(ui, &tr(&lang, "Shaders", "تهيئة الشيدرز"), |ui| {
                            ui.checkbox(&mut self.s.warm_before, tr(&lang, "Build shaders of places already played before the game starts", "جهّز شيدرز المناطق اللي زرتها قبل تشغيل اللعبة"));
                            ui.checkbox(&mut self.s.warm_after, tr(&lang, "Build the shaders the session met after the game closes", "جهّز شيدرز المناطق اللي زرتها بعد إغلاق اللعبة"));
                            if ui.add_enabled(self.checks().is_empty(), egui::Button::new(tr(&self.s.lang, "Build all shaders", "بناء كل الشيدرز"))).clicked() {
                                self.start("all", None, ctx.clone());
                            }
                        });
                    }
                    1 => {
                        if self.s.build == Build::Nvidia {
                            let side = if lang == "ar" { egui::Align::RIGHT } else { egui::Align::LEFT };
                            card(ui, &tr(&lang, "Our patches (Darner)", "ترقيعاتنا (Darner)"), |ui| { ui.with_layout(egui::Layout::top_down(side), |ui| {
                                desc_label(ui, &lang, tr_wrap(&lang, "Each one can be switched on or off. They apply the next time you play. Off: Darner's own behaviour.", "كل ترقيعة تقدر تشغّلها أو توقفها، وتطبّق في التشغيل الجاي. إذا أوقفتها يرجع سلوك Darner الأصلي.", 70));
                                ui.add_space(4.0);
                                for patch in PATCHES {
                                    let mut on = game_settings::patch_on(&self.s.patches, patch.key);
                                    let name = tr(&lang, patch.en, patch.ar);
                                    let text = if patch.risky { RichText::new(format!("⚠ {name}")).color(Color32::from_rgb(255, 190, 90)) } else { RichText::new(name).strong() };
                                    if ui.checkbox(&mut on, text).changed() {
                                        self.s.patches.insert(patch.key.into(), on);
                                    }
                                    desc_label(ui, &lang, tr_wrap(&lang, patch.desc_en, patch.desc_ar, 70));
                                    ui.add_space(6.0);
                                }
                                if ui.button(tr(&lang, "Back to the recommended patches", "رجّع الترقيعات الموصى بها")).clicked() {
                                    self.s.patches.clear();
                                }
                            }); });
                            card(ui, &tr(&lang, "Built into the engine (always on)", "مدمجة في المحرك (دايماً شغّالة)"), |ui| { ui.with_layout(egui::Layout::top_down(side), |ui| {
                                for (en, ar, desc_en, desc_ar) in BUILT_IN {
                                    ui.label(RichText::new(format!("✔ {}", tr(&lang, en, ar))).strong());
                                    desc_label(ui, &lang, tr_wrap(&lang, desc_en, desc_ar, 70));
                                    ui.add_space(4.0);
                                }
                            }); });
                            return;
                        }
                        card(ui, &tr(&lang, "Renderer patches (from Belobug)", "إصلاحات الرسم من Belobug"), |ui| {
                            ui.checkbox(&mut self.s.port_descriptors, tr(&lang, "Patch 2 · DESCRIPTORS — the game reports changed slots (+2 fps) ✔", "إصلاح 2 — تحدد اللعبة خانات الموارد التي تغيّرت"));
                            ui.checkbox(&mut self.s.port_guard, tr(&lang, "Patch 6 · GUARD — shared lock for memory guards (+1.3 fps) ✔", "إصلاح 6 — قفل مشترك لحماية الذاكرة"));
                            ui.checkbox(&mut self.s.port_constants, tr(&lang, "Patch 1 · CONSTANTS — card reads game memory in place (off is faster: 13.4 vs 9.8 fps, card 96% with it)", "إصلاح 1 — قراءة ثوابت اللعبة من موقعها في الذاكرة"));
                            ui.add_enabled_ui(self.s.build == Build::New && self.s.port_constants, |ui| {
                                ui.checkbox(&mut self.s.port_cbv, tr(&lang, "Patch 5 · CBV — shaders read constants in place (needs patch 1, new build)", "إصلاح 5 — قراءة الثوابت مباشرة من الشيدرز. يتطلب إصلاح 1 والمحرك الأحدث"));
                            });
                            ui.add_enabled_ui(self.s.build == Build::New && self.s.port_descriptors, |ui| {
                                ui.checkbox(&mut self.s.port_copies, tr(&lang, "Patch 2 + table copies — fewer missed texture updates (new build) ✔", "إصلاح 2 مع نسخ الجداول — يقلّل تحديثات الخامات الفائتة"));
                            });
                            ui.add_enabled_ui(self.s.build == Build::New, |ui| {
                                ui.checkbox(&mut self.s.port_journal, tr(&lang, "Patch 7 · JOURNAL — fewer lock waits at submit (new build)", "إصلاح 7 — يقلّل انتظار الأقفال عند إرسال أوامر الرسم"));
                            });
                        });
                        card(ui, &tr(&lang, "Other fixes", "إصلاحات إضافية"), |ui| {
                            ui.checkbox(&mut self.s.view_bytes, tr(&lang, "Own copies of off-element buffer views (off = 9.8 fps instead of 5 on the new build)", "إنشاء نسخ مستقلة من مقاطع الذاكرة المؤقتة"));
                            ui.checkbox(&mut self.s.planes, tr(&lang, "Two-plane compose (Series S faces)", "دمج طبقتين لتصحيح عرض الوجوه في Series S"));
                            ui.checkbox(&mut self.s.bvh_miss, tr(&lang, "Skip ray walks (ray tracing off)", "تجاوز حسابات تتبّع الأشعة"));
                            ui.checkbox(&mut self.s.safe_paths, tr(&lang, "Safe paths (off = the fast set that filled the card)", "استخدام مسارات الرسم الأكثر استقرارًا"));
                        });
                    }
                    2 => {
                        if self.s.build == Build::Nvidia {
                            if ui.button(tr(&self.s.lang, "Open game settings", "فتح إعدادات اللعبة")).clicked() {
                                self.s.adopt_menu();
                                self.page = Page::Game;
                            }
                            card(ui, &tr(&self.s.lang, "Advanced launch options", "خيارات تشغيل متقدمة"), |ui| {
                                ui.label(tr(&self.s.lang, "Extra variables (VICTORY_NAME=value, separated by spaces)", "متغيرات إضافية (VICTORY_NAME=value، افصل بينها بمسافة)"));
                                ui.text_edit_singleline(&mut self.s.extra);
                            });
                            return;
                        }
                        card(ui, &tr(&lang, "Resolution", "الدقة"), |ui| {
                            if self.s.series_s {
                                ui.label(tr(&lang, "Series S: output stays 1920x1080 (its FSR4 only has 1080p tables; 720p crashed). It draws 1280x720 inside.", "في Series S، تصيّر اللعبة بدقة 1280 × 720 وتعرض الصورة بدقة 1920 × 1080."));
                            } else {
                                egui::ComboBox::from_label(tr(&lang, "Output", "دقة العرض"))
                                    .selected_text(self.s.output.clone())
                                    .show_ui(ui, |ui| {
                                        for m in ["1280x720", "1664x936", "1920x1080", "2560x1440"] {
                                            ui.selectable_value(&mut self.s.output, m.to_string(), m);
                                        }
                                    });
                                ui.add(egui::Slider::new(&mut self.s.render_scale, 50..=100).suffix(" %").text(tr(&lang, "Render scale (67 = the game's own)", "مقياس التصيير — 67٪ هو إعداد اللعبة")));
                                ui.label(RichText::new(tr(&lang, "Above ~85% the 12 GB card filled up and draws were dropped.", "فوق 85٪ تقريبًا، امتلأت ذاكرة البطاقة 12 جيجابايت في الاختبار.")).weak());
                            }
                        });
                        card(ui, &tr(&lang, "Upscaler", "رفع الدقة"), |ui| {
                            ui.radio_value(&mut self.s.own_upscaler, false, tr(&lang, "FSR4 - sharper picture (13-14 fps)", "FSR4 — صورة أوضح"));
                            ui.radio_value(&mut self.s.own_upscaler, true, tr(&lang, "The game's own - about 16 fps, picture softer / a little blurry", "رافع الدقة المدمج في اللعبة — أداء أعلى وصورة أقل حدّة"));
                        });
                        card(ui, &tr(&lang, "Texture store", "ذاكرة الخامات على القرص"), |ui| {
                            ui.checkbox(&mut self.s.texture_store, tr(&lang, "Keep sharp textures on disk (new build): places seen before are sharp at once. Uses RAM and disk.", "حفظ الخامات على القرص لتحميلها أسرع عند زيارة نفس المكان. يستهلك مساحة وذاكرة."));
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "Folder", "المجلد"));
                                ui.text_edit_singleline(&mut self.s.texture_store_dir);
                            });
                        });
                        card(ui, &tr(&lang, "Lighting", "الإضاءة"), |ui| {
                            ui.add(egui::Slider::new(&mut self.s.ambient, 0.4..=1.5).text(tr(&lang, "Indirect light stand-in", "شدة الإضاءة غير المباشرة")));
                        });
                        card(ui, &tr(&lang, "Advanced", "خيارات متقدمة"), |ui| {
                            ui.label(tr(&lang, "Extra switches (VICTORY_NAME=value, separated by spaces):", "خيارات تشغيل إضافية — افصل القيم بمسافة"));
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
                        card(ui, &tr(&lang, "Set up / update the builds", "تثبيت المحرك أو تحديثه"), |ui| {
                            ui.label(RichText::new(tr(&lang, "Applies our patches and builds VIctory in a console window (minutes). Run once, and after an update.", "يطبّق الإصلاحات ويبني المحرك. شغّل هذا الخيار عند التثبيت أو التحديث.")).weak());
                            ui.horizontal(|ui| {
                                for (label, file) in [(tr(&lang, "Set up Main build", "تثبيت الإصدار القديم"), "setup-main.bat"), (tr(&lang, "Set up New build", "تثبيت الإصدار الأحدث"), "setup-new.bat")] {
                                    if !Path::new(&here("setup")).join(file).is_file() {
                                        continue;
                                    }
                                    if ui.button(label).clicked() {
                                        if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
                                            let bat = dir.join("setup").join(file);
                                            let _ = Command::new("cmd").arg("/c").arg("start").arg("").arg(bat).spawn();
                                        }
                                    }
                                }
                            });
                        });
                        card(ui, &tr(&lang, "VIctory builds", "مسارات المحركات"), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "Main", "الإصدار القديم"));
                                ui.text_edit_singleline(&mut self.s.main_exe);
                                if ui.button(tr(&lang, "Browse…", "استعراض…")).clicked() {
                                    pick_file(&mut self.s.main_exe, "victory.exe", &["exe"]);
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "New ", "الإصدار الأحدث"));
                                ui.text_edit_singleline(&mut self.s.new_exe);
                                if ui.button(tr(&lang, "Browse…", "استعراض…")).clicked() {
                                    pick_file(&mut self.s.new_exe, "victory.exe", &["exe"]);
                                }
                            });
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
                        card(ui, &tr(&lang, "Shader folders (VIctory cache)", "مجلدات ذاكرة الشيدرز المؤقتة"), |ui| {
                            ui.label(RichText::new(tr(&lang, "Translated shaders and the list of pipelines are kept here. Empty = VIctory's default. A new folder is filled on the next PLAY (a few minutes, then the first session builds again).", "هنا تُحفظ الشيدرز المترجمة. اترك المسار فارغًا لاستخدام المجلد الافتراضي.")).weak());
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "Main", "الإصدار القديم"));
                                ui.text_edit_singleline(&mut self.s.main_cache);
                                if ui.button(tr(&lang, "Choose…", "اختيار…")).clicked() {
                                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                        self.s.main_cache = p.to_string_lossy().into_owned();
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(tr(&lang, "New ", "الإصدار الأحدث"));
                                ui.text_edit_singleline(&mut self.s.new_cache);
                                if ui.button(tr(&lang, "Choose…", "اختيار…")).clicked() {
                                    if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                        self.s.new_cache = p.to_string_lossy().into_owned();
                                    }
                                }
                            });
                            ui.label(RichText::new(tr(&lang, "The compiled shaders themselves are kept by the NVIDIA driver: set Shader Cache Size to Unlimited in the NVIDIA Control Panel.", "في لوحة تحكم NVIDIA، اضبط حجم ذاكرة الشيدرز المؤقتة على غير محدود.")).weak());
                        });
                        card(ui, &tr(&lang, "Logs", "سجلات التشغيل"), |ui| {
                            ui.text_edit_singleline(&mut self.s.logs_dir);
                            if ui.button(tr(&lang, "Open logs folder", "فتح مجلد السجلات")).clicked() {
                                self.open_logs();
                            }
                        });
                        card(ui, &tr(&lang, "Developer", "المطوّر"), |ui| {
                            ui.checkbox(&mut self.s.dev_mode, tr(&lang, "Developer mode — show the Tests menu (Test 1, Test 2, …)", "وضع المطوّر — إظهار قائمة الاختبارات"));
                        });
                    }
                    _ => {
                        card(ui, &tr(&lang, "Developer tests", "اختبارات المطوّر"), |ui| {
                            ui.label(RichText::new(tr(&lang, "Each test runs your current settings plus its own switches, with its own log (test-1-run.log, …). New changes are tried here before they go into the normal settings.", "يشغّل كل اختبار إعداداتك الحالية مع خياراته الإضافية ويحفظ النتيجة في سجل مستقل.")).weak());
                        });
                        let mut run: Option<usize> = None;
                        let mut remove: Option<usize> = None;
                        let count = self.s.tests.len();
                        for i in 0..count {
                            let t = &mut self.s.tests[i];
                            card(ui, &t.name.clone(), |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(tr(&lang, "Name", "الاسم"));
                                    ui.text_edit_singleline(&mut t.name);
                                });
                                ui.horizontal(|ui| {
                                    ui.label(tr(&lang, "Notes", "ملاحظات"));
                                    ui.text_edit_singleline(&mut t.notes);
                                });
                                ui.label(tr(&lang, "Switches (VICTORY_NAME=value, separated by spaces):", "خيارات الاختبار — افصل القيم بمسافة"));
                                ui.add(egui::TextEdit::multiline(&mut t.extra).desired_rows(2).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                                ui.horizontal(|ui| {
                                    if ui.add(egui::Button::new(RichText::new(format!("▶  Run {}", t.name)).strong()).fill(Color32::from_rgb(120, 60, 200))).clicked() {
                                        run = Some(i);
                                    }
                                    if count > 1 && ui.button(tr(&lang, "Remove", "حذف")).clicked() {
                                        remove = Some(i);
                                    }
                                });
                            });
                        }
                        if ui.button(tr(&lang, "+ Add a test", "إضافة اختبار")).clicked() {
                            let n = self.s.tests.len() + 1;
                            self.s.tests.push(TestProfile { name: format!("Test {n}"), ..Default::default() });
                        }
                        if let Some(i) = remove {
                            self.s.tests.remove(i);
                        }
                        if let Some(i) = run {
                            if self.checks().is_empty() {
                                self.start("play", Some(i), ctx.clone());
                            }
                        }
                    }
                });
            }
            }
            });
        });
        let running = self.progress.lock().unwrap().running;
        self.reset_dialog(ctx, running);
        self.update_music(ctx, running);
        // While the game runs Sunline is minimized and draws once every 2 s: a launcher
        // that drew 4 times a second with its own Direct3D 12 device beside the game made
        // Windows move the game's card memory budget up and down (2,096 times in a session).
        if running && !self.hidden_for_game {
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
    }
}

fn icon() -> egui::IconData {
    let img = image::load_from_memory(include_bytes!("../assets/icon256.png"))
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1));
    egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

fn main() -> eframe::Result<()> {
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

