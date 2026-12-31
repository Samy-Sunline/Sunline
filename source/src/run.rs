//! Running the engine: a step with its log and progress, what the game is started with, and the page file check.

use super::*;
use crate::arabic::hidden;

/// Runs `prog args` in `cwd`, its lines read for the progress bar and written to `tee`. False: it could not start, or
/// it ended with an error.
pub(crate) fn run_step(
    name: &str,
    prog: &Path,
    args: &[String],
    cwd: &Path,
    env: &BTreeMap<String, String>,
    tee: &Path,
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
    }
    ctx.request_repaint();
    let mut cmd = Command::new(prog);
    // Sunline opened from Steam (added there as a game) has Steam's variables in its environment,
    // SDL's controller lists among them (only Steam's virtual pad
    // allowed). The game would inherit them and its SDL would see no controller: they stay out.
    let steam: Vec<String> = std::env::vars_os()
        .filter_map(|(k, _)| k.into_string().ok())
        .filter(|k| {
            let u = k.to_ascii_uppercase();
            u.starts_with("STEAM") || u.starts_with("SDL_") || u == "ENABLECONFIGURATORSUPPORT"
        })
        .collect();
    for k in &steam {
        cmd.env_remove(k);
    }
    hidden(cmd.args(args).current_dir(cwd).envs(env)).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut starting = progress.lock().unwrap();
    if starting.stopped {
        return false;
    }
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(tee).ok();
    if let (Some(f), false) = (file.as_mut(), steam.is_empty()) {
        let _ = writeln!(f, "Sunline: kept out of the game's environment: {}", steam.join(", "));
    }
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
        let ended = format!("The game ended ({exit})");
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

/// A line for the player about this start: what Sunline did, or left out (the Diagnostics page lists them).
fn note(progress: &Arc<Mutex<Progress>>, text: String) {
    progress.lock().unwrap().notes.push(text);
}

/// Why the game does not start, in the player's words. Always false.
fn fail(progress: &Arc<Mutex<Progress>>, text: String) -> bool {
    progress.lock().unwrap().why = text;
    false
}

/// Puts NVIDIA's shader heap for the engine's EXE into the driver's settings (without it the card can stop): the
/// engine's own `nvprofile` does it, again as administrator when it needs that. True: it is set.
pub(crate) fn nv_heap(exe: &Path) -> bool {
    let run = |c: &mut Command| hidden(c).stdout(Stdio::null()).stderr(Stdio::null()).status().ok().and_then(|s| s.code());
    match run(Command::new(exe).arg("nvprofile")) {
        Some(2) => {
            let exe = exe.display().to_string().replace('\'', "''");
            let arg = format!("$p = Start-Process -Wait -PassThru -WindowStyle Hidden -Verb RunAs -FilePath '{exe}' -ArgumentList 'nvprofile'; exit $p.ExitCode");
            run(Command::new("powershell").args(["-NoProfile", "-Command", &arg])) == Some(0)
        }
        code => code == Some(0),
    }
}

/// The mark in the data folder: the heap was asked for once for this engine ("done", or "refused").
pub(crate) fn nv_mark(five: bool) -> PathBuf {
    f10::data_dir().join(if five { "sunline-nvprofile5.txt" } else { "sunline-nvprofile.txt" })
}

/// The game through Sunline's engine: what it needs is put in place (saves, settings, mods, the online files), then
/// it runs until the player closes it.
pub(crate) fn run_game(s: &Settings, progress: &Arc<Mutex<Progress>>, slot: &Arc<Mutex<Option<Child>>>, ctx: &egui::Context) -> bool {
    let l = s.lang.clone();
    let five = !s.engine4;
    let name = s.engine_name();
    let exe = s.engine_exe();
    let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    if !exe.is_file() {
        return fail(progress, tr(&l, &format!("{name} is missing from this Sunline folder: download Sunline again and extract all of it."), &format!("{name} غير موجود في مجلد Sunline: نزّل Sunline من جديد وفك الملف كاملًا.")));
    }
    let game_dir = if !s.game_dir.trim().is_empty() {
        s.game_dir.trim().to_string()
    } else {
        Path::new(&s.game_exe).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
    };
    if let Some(problem) = exe_problem(&l, &s.game_exe, &game_dir) {
        return fail(progress, problem);
    }
    if let Some(warning) = (!s.memory_ack).then(|| memory_guard(&l)).flatten() {
        let mut p = progress.lock().unwrap();
        p.memory_warning = Some(warning);
        p.stopped = true;
        ctx.request_repaint();
        return false;
    }
    let data = f10::data_dir();
    if s.gpu == Gpu::Nvidia && !nv_mark(five).is_file() {
        progress.lock().unwrap().phase = tr(&l, "Setting NVIDIA's shader memory: accept Windows' question", "ضبط ذاكرة الشيدرز في تعريف NVIDIA: وافق على سؤال ويندوز");
        ctx.request_repaint();
        let done = nv_heap(&exe);
        if !done {
            note(progress, tr(&l, "NVIDIA's shader memory was not set: the button for it is in Settings, Engine.", "لم تُضبط ذاكرة الشيدرز في تعريف NVIDIA: زرها في الإعدادات، صفحة المحرك."));
        }
        let _ = std::fs::create_dir_all(&data);
        let _ = std::fs::write(nv_mark(five), if done { "done" } else { "refused" });
    }
    // The saves of an engine an older Sunline played with, when there are none here yet.
    let title = data.join("7952987A");
    if !title.exists() {
        let local = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default());
        if let Some(from) = ["larp", "darner"].iter().map(|d| local.join(d).join("data").join("7952987A")).find(|d| d.is_dir()) {
            let _ = copy_tree(&from, &title);
            let _ = std::fs::remove_file(title.join("settings.ini"));
            note(progress, tr(&l, "The saves of an older Sunline were copied here", "نُسخت ملفات الحفظ من إصدار أقدم من Sunline"));
        }
    }
    let native = s.native && s.online_server.is_empty() && s.native_ready();
    let mark = match (five, native) {
        (true, true) => "sunline-native5.txt",
        (true, false) => "sunline-engine5.txt",
        (false, true) => "sunline-native.txt",
        (false, false) => "sunline-engine.txt",
    };
    if crate::saves::Store::new().before_engine(&data.join(mark), if five { ENGINE5_BUILD } else { ENGINE_BUILD }) {
        note(progress, tr(&l, "New engine: your saves were backed up first", "محرك جديد: أُخذت نسخة احتياطية من ملفات الحفظ أولًا"));
    }
    let logs = PathBuf::from(&s.logs_dir);
    let _ = std::fs::create_dir_all(&logs);
    let log = logs.join(SESSION_LOGS[usize::from(s.engine4)]);
    let _ = std::fs::remove_file(&log);
    if s.arabic_start {
        match arabic_profile(&title, &game_dir) {
            ArabicProfile::Put => note(progress, tr(&l, "The game starts in Arabic, with subtitles and speaker names", "اللعبة تبدأ بالعربية مع ترجمة الحوارات واسم المتحدث")),
            ArabicProfile::NewPlayer => note(progress, tr(&l, "First start: pick Arabic once in the game (Settings, Language)", "التشغيل الأول: اختر العربية مرة واحدة من إعدادات اللعبة ← اللغة")),
            ArabicProfile::No => {}
        }
    }
    let mut env: BTreeMap<String, String> = BTreeMap::new();
    let mut set = |k: &str, v: String| _ = env.insert(k.to_owned(), v);
    if arabic_exe(&s.game_exe, &game_dir) {
        set("SUNLINE_ARABIC_EXE", "1".into());
    }
    set("LARP_GAME_DIR", game_dir.clone());
    set("LARP_DATA_DIR", data.to_string_lossy().into_owned());
    // The engine's own panels in the game (F9, F10, its notices) in Sunline's colours.
    set("LARP_OVERLAY_THEME", OVERLAY_THEME.into());
    // And in Arabic: the engine reads the texts from this file (our patch).
    if l == "ar" && s.overlay_arabic {
        let texts = crate::arabic::folder().join("overlay-ar.txt");
        let _ = std::fs::create_dir_all(crate::arabic::folder());
        if std::fs::write(&texts, include_str!("../assets/overlay-ar.txt")).is_ok() {
            set("SUNLINE_OVERLAY_AR", texts.to_string_lossy().into_owned());
        }
    }
    // The shaders in the engine's own folder (one an earlier Sunline put beside it is moved back).
    let engine = if five { "sunline5" } else { "vodka" };
    if shaders::adopt(engine) == Some(true) {
        note(progress, tr(&l, "The shaders moved back to the engine's own folder", "أُعيدت الشيدرز إلى مجلد المحرك نفسه"));
    }
    if shaders::fit_card(engine, if s.gpu == Gpu::Amd { "amd" } else { "nvidia" }) {
        note(progress, tr(&l, "Another graphics card than last time: its old shaders were deleted and are built again for this one", "كرت رسوميات مختلف عن السابق: حُذفت الشيدرز القديمة وتُبنى من جديد لهذا الكرت"));
    }
    set("LARP_CACHE_DIR", shaders::dir(engine).to_string_lossy().into_owned());
    if !s.rtx {
        // The ray tracing switch off: the engine traces against an empty structure (no rays' cost).
        set("LARP_RT", "off".into());
    }
    // The engine's second (async) compute queue made the card stop as the world started, every
    // time, on an RTX 4070 Ti / Windows 10 (device removed, an invalid call): off. The
    // player's own LARP_ASYNC_COMPUTE in the extra options still wins (they come after).
    // Native's queues are its own: there it stays as its makers have it.
    if !native {
        set("LARP_ASYNC_COMPUTE", "0".into());
    }
    if s.gpu == Gpu::Amd {
        // AMD's FSR on a Radeon.
        let fsr = exe_dir.join("fsr");
        if fsr.join("amd_fidelityfx_loader_dx12.dll").is_file() {
            set("LARP_FSR_PATH", fsr.to_string_lossy().into_owned());
        }
        if s.amd_water_fix {
            // The sea's black or pixelated blocks on AMD.
            set("LARP_PROMOTE_BINDINGS", "0".into());
        }
    } else if exe_dir.join("streamline").join("sl.interposer.dll").is_file() {
        // NVIDIA's Streamline and DLSS: the versions the engine is made for, beside it.
        set("LARP_STREAMLINE_DIR", exe_dir.join("streamline").to_string_lossy().into_owned());
        if exe_dir.join("dlss").join("nvngx_dlss.dll").is_file() {
            set("LARP_DLSS_PATH", exe_dir.join("dlss").to_string_lossy().into_owned());
        }
    }
    // Memory given back to Windows, a little at a time, when under 4 GB is free (our patch).
    if s.drain_on {
        for (k, v) in [("", "soft"), ("_FREE_MB", "4096"), ("_SET_MB", "1048576"), ("_SHADER_IDLE_S", "600"), ("_GRADUAL", "1"), ("_PAUSE", "0"), ("_WARN_MIN", "0")] {
            set(&format!("LARP_RAM_TRIM{k}"), v.into());
        }
    }
    // The F10 options: into its settings.ini (a switch would fix them against F10).
    let items = s.items();
    let mut chosen = s.engine_game.clone();
    // DLSS 5: only on NVIDIA; it needs DLSS (or FSR) upscaling, and its file beside the engine.
    if s.gpu == Gpu::Amd {
        chosen.remove("neural_rendering");
    } else if chosen.get("neural_rendering").is_some_and(|v| v != "default") {
        if !matches!(chosen.get("upscaler").map(String::as_str), Some("dlss" | "fsr")) {
            chosen.insert("upscaler".into(), "dlss".into());
            note(progress, tr(&l, "DLSS 5 needs upscaling: DLSS turned on.", "DLSS 5 يحتاج رفع الدقة: شُغّل DLSS."));
        }
        if !crate::dlss5::ready(&exe_dir) {
            {
                let mut p = progress.lock().unwrap();
                p.phase = tr(&l, "Downloading DLSS 5 (once), MB", "تنزيل DLSS 5 (مرة واحدة)، بالميغابايت");
                p.total = (crate::dlss5::ZIP_SIZE / 1_000_000) as usize;
            }
            let tick = |n: u64| {
                progress.lock().unwrap().done = (n / 1_000_000) as usize;
                ctx.request_repaint();
            };
            let got = crate::dlss5::install(&exe_dir, &tick, &|| progress.lock().unwrap().stopped);
            {
                let mut p = progress.lock().unwrap();
                (p.done, p.total) = (0, 0);
                if p.stopped {
                    return false;
                }
            }
            if let Err(e) = got {
                chosen.insert("neural_rendering".into(), "default".into());
                let (en, ar) = error_words(&e);
                note(progress, tr(&l, &format!("DLSS 5 could not be downloaded, the game started without it: {en}"), &format!("تعذّر تنزيل DLSS 5، فبدأت اللعبة بدونه: {ar}")));
            }
        }
    }
    // Local Achievements opens its menu with F7 too: the engine's first-person key steps aside.
    if s.mods_on.get(crate::mods::GOALS).copied().unwrap_or(false) {
        chosen.insert("first_person_key".into(), "off".into());
        // (5.0 has no option for it: our patch.)
        set("SUNLINE_F7_FREE", "1".into());
    }
    // 5.0 leaves the game at its own 30 unless told: 60, as on 4.0.
    if five && f10::value(&chosen, "frame_rate") == "default" {
        chosen.insert("frame_rate".into(), "60".into());
    }
    let ini = f10::file(&data);
    let old = std::fs::read_to_string(&ini).unwrap_or_default();
    let _ = std::fs::create_dir_all(&title);
    if let Err(e) = std::fs::write(&ini, f10::write(&old, &chosen, items)) {
        note(progress, tr(&l, &format!("The graphics settings could not be written: {e}"), &format!("تعذّرت كتابة إعدادات الرسوم: {e}")));
    }
    // The engine takes the output size only at the launch (LARP_RESOLUTION): from its settings.ini it
    // is ignored, and the game ran at its own saved size (4K on a 4K screen) whatever was chosen.
    if let Some(size) = chosen.get("resolution").filter(|v| v.as_str() != "default") {
        set("LARP_RESOLUTION", size.clone());
    }
    let card = crate::detect_gpu().map(|(_, card)| card).unwrap_or_default();
    let by = f10::value(&chosen, "frame_generator");
    let mfg = PathBuf::from(here("mfg-unlocker")).join("MFGUnlocker.dll");
    if s.gpu != Gpu::Amd && mfg.is_file() && unlocker_on(s.mfg(), &card, f10::value(&chosen, "frame_generation"), by) {
        set("LARP_MFG_UNLOCKER", mfg.to_string_lossy().into_owned());
    }
    // (5.0 has no such switch.)
    if !five && s.gpu != Gpu::Amd && dlss_frames_ready(&card, by) {
        // DLSS frame generation is loaded at every start: 2x goes on and off in F10 with no restart.
        set("LARP_SL_PRELOAD", "1".into());
    }
    if s.nr_risky() {
        // DLSS 5 goes on beside MFG Unlocker's frames: the graphics page has warned the player.
        set("LARP_NR_DIRECT_LEGACY", "1".into());
    }
    if s.vsync {
        set("LARP_VSYNC", "1".into());
    }
    if s.f9_start {
        set("LARP_PERF_OVERLAY", "simple".into());
    }
    if s.f9_line {
        // Our patch: F9 is one small line with these figures.
        set("SUNLINE_LINE", s.line_shows.clone());
    }
    for (k, v) in s.extra.split_whitespace().filter_map(|pair| pair.split_once('=')).filter(|(k, _)| k.starts_with("LARP_")) {
        set(k, v.into());
    }
    let mut args: Vec<String> = vec!["run".into(), s.game_exe.clone(), "--console".into(), s.console().into(), "--execute".into()];
    // Shaders before the game: the engine holds the game at its menu until the pipelines of earlier
    // sessions are made. With SUNLINE_QUIET_HOLD (our patch) its window stays hidden meanwhile,
    // the progress comes here, and the window shows when they are made.
    if s.shaders_first {
        set("SUNLINE_QUIET_HOLD", "1".into());
        progress.lock().unwrap().preload = true;
    }
    // Native: the engine's other renderer, with the same saves, settings and mods. It prepares what it misses by
    // itself. Online stays with the usual renderer.
    let (mut program, mut cwd) = (exe.clone(), s.engine_dir());
    if five {
        // Its Native is in the same EXE, which goes on with the usual renderer by itself where Native cannot start.
        set("LARP_ENGINE", if native { "native" } else { "classic" }.into());
    }
    if five && native {
        // Its panels are written in English and put into Arabic as they are drawn (our patch).
        set("LARP_LANGUAGE", "en".into());
        // The videos before the menu are left out (one of them could stay open and hold the game).
        set("LARP_SKIP_BINK", "1".into());
        set("LARP_SKIP_INTRO", "1".into());
        // It no longer frees textures early when the card's memory runs short, as its makers' launcher has it: players saw stutter from that.
        if !s.extra.contains("LARP_MEMORY_GOVERNOR=") {
            set("LARP_MEMORY_GOVERNOR", "watch".into());
        }
        // What it prepares is told here, with no window of its own; "play" in the file there leaves the rest for later.
        let state = native_state();
        let _ = std::fs::create_dir_all(&state);
        set("TEQUILA_NATIVE_EMBED_DIR", state.to_string_lossy().into_owned());
        if !exe_dir.join("native").join("render.pack").is_file() {
            note(progress, tr(&l, "Native: its first start converts the game's shaders (about 10 minutes), then the game opens.", "Native: يحوّل أول تشغيل شيدرز اللعبة (نحو 10 دقائق)، ثم تُفتح اللعبة."));
        }
    } else if native {
        program = exe_dir.join("native").join("vodka-native.exe");
        cwd = exe_dir.clone();
        args = vec!["play".into(), game_dir.clone(), "--hosted".into()];
        if s.gpu != Gpu::Amd {
            args.push("--nvidia".into());
        }
        set("LARP_CONSOLE", s.console().into());
        set("VODKA_NATIVE_ROOT", shaders::dir("native").to_string_lossy().into_owned());
        progress.lock().unwrap().preload = true;
        if !shaders::dir("native").is_dir() {
            note(progress, tr(&l, "Native: at its first start the game opens once to find its shaders. Start the story; it closes by itself, prepares the rest and opens again.", "Native: في أول تشغيل تُفتح اللعبة مرة لمعرفة الشيدرز التي تحتاجها. ابدأ القصة، وستُغلق وحدها وتجهّز البقية ثم تُفتح من جديد."));
        }
    }
    let mods_dir = exe_dir.join("mods");
    // Online too: the cheats go in first, and VI:MP then runs on their ViceHook (online::place).
    let word = |en: &str, ar: &str| if l == "ar" { ar.to_owned() } else { en.to_owned() };
    // (Protagonist Swap goes in once more after it was turned off: that is not said.)
    let placed = crate::mods::place(&mods_dir, &s.mods_on);
    let mut on: Vec<String> = placed.iter().filter(|id| s.mods_on.get(*id) == Some(&true)).map(|id| crate::mods::title(id)).map(|(en, ar)| word(en, ar)).collect();
    if placed.iter().any(|id| id == crate::mods::CHEATS) {
        crate::mods::cheats_language(&mods_dir, l == "ar");
    }
    if let Some(d) = crate::dialect::find(&s.arabic_dialect).filter(|d| d.ready()) {
        // Never beside the translation in the game's own files.
        if !arabic_exe(&s.game_exe, &s.game_dir) && crate::dialect::place(&mods_dir, d, s.arabic_english_ui) {
            on.push(if d.id == "saudi" { word("Saudi dialect", "اللهجة السعودية") } else { word("Egyptian dialect", "اللهجة المصرية") });
        } else {
            note(progress, tr(&l, "The dialect did not go in: see the Arabic page", "لم تدخل اللهجة: راجع صفحة التعريب"));
        }
    }
    // Lucia's lines in Mandy's voice: only while Protagonist Swap is on.
    let voiced = s.voice_on && s.mods_on.get(crate::mods::SWAP).copied().unwrap_or(false);
    if crate::voice::place(&mods_dir, voiced) {
        on.push(word("Mandy's voice", "صوت ماندي"));
    }
    // Online (the Online page): VI:MP's client in, its variables, and the game on a copy of the
    // saves, so the online game's saves stay out of the story's.
    let mut ini = ini;
    if !s.online_server.is_empty() {
        match crate::online::saves_for_play(&data, &s.online_save) {
            Ok(copy) => {
                ini = f10::file(&copy);
                set("LARP_DATA_DIR", copy.to_string_lossy().into_owned());
            }
            Err(e) => return fail(progress, tr(&l, &format!("Online: the copy of the saves failed ({e})"), &format!("الأونلاين: تعذّر نسخ ملفات الحفظ ({e})"))),
        }
        if !crate::online::place(&mods_dir) {
            return fail(progress, tr(&l, "Online: the online files could not go into the engine's mods folder", "الأونلاين: تعذّر وضع ملفات الأونلاين في مجلد مودات المحرك"));
        }
        for (k, v) in crate::online::env(&s.online_server, &s.online_name, &s.online_password_now, s.online_story_now, s.online_police_now) {
            set(&k, v);
        }
        on.push(word("Online", "الأونلاين"));
    }
    if !on.is_empty() {
        note(progress, tr(&l, &format!("In the game: {}", on.join(", ")), &format!("داخل اللعبة: {}", on.join("، "))));
    }
    // What F10 changes from now on is the player's (Sunline takes it when the game closes).
    let _ = std::fs::copy(&ini, ini.with_file_name(f10::OURS));
    progress.lock().unwrap().ini = Some(ini);
    let ok = run_step(
        &tr(&l, &format!("{name}: preparing the shaders, then the game"), &format!("{name}: تجهيز الشيدرز ثم اللعبة")),
        &program,
        &args,
        &cwd,
        &env,
        &log,
        progress,
        slot,
        ctx,
    );
    crate::mods::take_back(&mods_dir);
    ok
}

/// Whether MFG Unlocker goes in: when asked for (`1`), and by itself on an RTX 40 card when more than 2x by DLSS is
/// chosen (NVIDIA stops at 2x there) and on RTX 20/30 with DLSS frame generation (they have none of their own).
fn unlocker_on(asked: &str, card: &str, fg: &str, by: &str) -> bool {
    let dlss = matches!(by, "dlss" | "default");
    let above_2x = dlss && matches!(fg, "3x" | "4x") && card.contains("RTX 40");
    let old = dlss && fg != "off" && (card.contains("RTX 20") || card.contains("RTX 30"));
    asked == "1" || asked != "0" && (above_2x || old)
}

/// Copies a folder and everything in it.
/// With the Arabic translation in the game, an engine that has no player settings yet starts
/// with Arabic chosen, the dialogue subtitles on and the speaker's name shown: the game's own
/// settings file as it saves them (assets\arabic-profile), so the player does not pick them
/// in the game. Settings already there are the player's and stay as they are.
/// Whether the Arabic translation is in the game folder (its `arabic-mod-backup\state.json`).
/// Also when the translation changed the EXE (its journal of the change is in the backup),
/// whatever state.json says: the engines must take that EXE as the retail one.
pub(crate) fn arabic_installed(game_dir: &str) -> bool {
    let backup = Path::new(game_dir).join("arabic-mod-backup");
    let state = std::fs::read_to_string(backup.join("state.json")).unwrap_or_default();
    let state: String = state.chars().filter(|c| !c.is_whitespace()).collect();
    state.contains("\"core\":true") || backup.join("game_scarlett_master.exe.journal").is_file()
}

/// The game EXE's BLAKE3 as the engine knows it: Xbox Series 1.0.2.1 as sold.
const RETAIL: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
/// The EXE as the Arabic translation leaves it, by its version: 1.0.3 and 1.0.8-beta (which adds its
/// `.arabic` section to it). Known by itself, also when the translation's backup folder is not there
/// (a game copied with the translation in).
const ARABIC: [&str; 2] = [
    "809f1192863fbcc1045da1b013b753cf2306bdb01a39c55b06c505d44a9b7169",
    "72cf8b80c3ac2303d3ea191511c5b8bb90b4b185bac79ed435104fb68560a382",
];

fn exe_hash(game_exe: &str) -> Option<String> {
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(std::fs::File::open(game_exe).ok()?).ok()?;
    Some(hasher.finalize().to_hex().to_string())
}

/// The game's EXE is the original 1.0.2.1.
pub(crate) fn exe_is_original(game_exe: &str) -> bool {
    exe_hash(game_exe).is_some_and(|h| h == RETAIL)
}

/// The game's EXE is one the Arabic translation made: the engines take it as the retail build
/// (SUNLINE_ARABIC_EXE).
pub(crate) fn arabic_exe(game_exe: &str, game_dir: &str) -> bool {
    arabic_installed(game_dir) || exe_hash(game_exe).is_some_and(|h| ARABIC.contains(&h.as_str()))
}

/// The game's EXE as the engines take it: Xbox Series 1.0.2.1 as sold, an Arabic translation's, or
/// one the Arabic translation installed by Sunline changed. Any other (a patch or another
/// translation changed it) stops them at once with "unknown build". `None`: fine; else the words to show.
pub(crate) fn exe_problem(l: &str, game_exe: &str, game_dir: &str) -> Option<String> {
    (exe_kind(game_exe, game_dir)? == Exe::Changed).then(|| tr(
        l,
        "The game's EXE (game_scarlett_master.exe) is not the original 1.0.2.1: a patch, a mod or another translation changed it, and the engine cannot run it. Press \"Repair the EXE\" in Settings, Files: Sunline looks for the original on this PC and puts it back.",
        "ملف تشغيل اللعبة (game_scarlett_master.exe) ليس الأصلي 1.0.2.1: عدّله باتش أو مود أو تعريب آخر، ولا يستطيع المحرك تشغيله. اضغط «إصلاح ملف التشغيل» في الإعدادات ← الملفات، فيبحث Sunline عن الأصلي في جهازك ويعيده.",
    ))
}

/// What the game's EXE is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Exe {
    Original,
    /// Changed by the Arabic translation: the engines know it.
    Translated,
    Changed,
}

/// `None`: there is none, or it cannot be read.
pub(crate) fn exe_kind(game_exe: &str, game_dir: &str) -> Option<Exe> {
    let hex = exe_hash(game_exe)?;
    Some(if hex == RETAIL {
        Exe::Original
    } else if ARABIC.contains(&hex.as_str()) || arabic_installed(game_dir) {
        Exe::Translated
    } else {
        Exe::Changed
    })
}

/// What [`arabic_profile`] did.
#[derive(PartialEq)]
pub(crate) enum ArabicProfile {
    /// The settings in Arabic were put in.
    Put,
    /// A new player (no saves yet): nothing put in. In an empty save the settings alone hold the
    /// game on an empty screen at its first start; the player picks Arabic in the game once.
    NewPlayer,
    /// Nothing to do (no translation, or settings already there).
    No,
}

pub(crate) fn arabic_profile(title: &Path, game_dir: &str) -> ArabicProfile {
    if !arabic_installed(game_dir) {
        return ArabicProfile::No;
    }
    let user = title.join("saves").join("0009000000000001").join("00000000-0000-0000-0000-00007952987a");
    let names: Vec<String> = std::fs::read_dir(&user)
        .map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    if names.is_empty() {
        return ArabicProfile::NewPlayer;
    }
    if names.iter().any(|n| n.starts_with("SettingsProfileSettings")) {
        return ArabicProfile::No;
    }
    let dir = user.join("SettingsProfileSettings~0b4e25fca06268d0").join("v23");
    let files: [(&str, &[u8]); 3] = [
        ("0", include_bytes!("../assets/arabic-profile/0")),
        ("1", include_bytes!("../assets/arabic-profile/1")),
        ("manifest", include_bytes!("../assets/arabic-profile/manifest")),
    ];
    if std::fs::create_dir_all(&dir).is_ok() && files.iter().all(|(name, bytes)| std::fs::write(dir.join(name), bytes).is_ok()) {
        ArabicProfile::Put
    } else {
        ArabicProfile::No
    }
}

pub(crate) fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_tree(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

/// Starts setup\fix-pagefile.ps1 elevated (Windows asks the player for administrator rights).
pub(crate) fn fix_pagefile(l: &str) -> String {
    let Some(script) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("setup").join("fix-pagefile.ps1"))) else {
        return tr(l, "fix-pagefile.ps1 not found", "لم يُعثر على fix-pagefile.ps1");
    };
    if !script.is_file() {
        return tr(l, "setup\\fix-pagefile.ps1 not found", "لم يُعثر على setup\\fix-pagefile.ps1");
    }
    let arg = format!(
        "Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','\"{}\"'",
        script.display()
    );
    match hidden(&mut Command::new("powershell")).args(["-NoProfile", "-Command", &arg]).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(_) => tr(l, "Page file fix started: accept the administrator prompt, then restart the PC.", "بدأ إصلاح ملف الترحيل: وافق على طلب المسؤول، وبعدها أعد تشغيل الجهاز."),
        Err(e) => format!("{}: {e}", tr(l, "Could not start the page file fix", "تعذّر بدء إصلاح ملف الترحيل")),
    }
}

/// Long sessions reach about 52 GB of commit (game plus the rest of the PC). When Windows cannot
/// grow commit that far (page file fixed and small, or its drive full) the game ends without a
/// message. Returns a warning when the most commit this PC can reach is under 64 GB, or a page
/// file's drive has under 20 GB free. Asks Windows through PowerShell; any failure: no warning.
pub(crate) fn memory_guard(l: &str) -> Option<String> {
    let q = "$c=Get-CimInstance Win32_ComputerSystem; $ram=[math]::Round($c.TotalPhysicalMemory/1GB);\
             $max=0; $low=@(); foreach($p in Get-CimInstance Win32_PageFileUsage){ $d=$p.Name.Substring(0,2);\
             $s=Get-CimInstance Win32_PageFileSetting | Where-Object { $_.Name -eq $p.Name };\
             $free=[math]::Round((Get-PSDrive $d.Substring(0,1)).Free/1GB);\
             if($c.AutomaticManagedPagefile -or -not $s -or $s.MaximumSize -eq 0){ $max+=[math]::Min(3*$ram,$p.AllocatedBaseSize/1024+$free) } else { $max+=[math]::Min($s.MaximumSize/1024,$p.AllocatedBaseSize/1024+$free) };\
             if($free -lt 20){ $low+=$d } };\
             \"$ram|$([math]::Round($max))|$($low -join ',')\"";
    let out = hidden(&mut Command::new("powershell")).args(["-NoProfile", "-Command", q]).stderr(Stdio::null()).output().ok()?;
    let out = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let (ram, pagefile, low) = memory_guard_parse(&out)?;
    let limit = ram + pagefile;
    let mut said = Vec::new();
    if limit < 64 {
        said.push(tr(l,
            &format!("Warning: this PC can reach about {limit} GB of memory ({ram} GB RAM + {pagefile} GB page file); long sessions use up to ~52 GB plus other programs and the game can close. Set the page file to system managed or 32-64 GB on an SSD with room."),
            &format!("تنبيه: يستطيع الجهاز الوصول إلى نحو {limit} غيغابايت من الذاكرة ({ram} ذاكرة RAM + {pagefile} ملف ترحيل)، والجلسات الطويلة تصل إلى ~52 غيغابايت مع البرامج الأخرى وقد تنهار اللعبة. اجعل حجم ملف الترحيل يديره النظام أو 32-64 غيغابايت على قرص SSD فيه مساحة.")));
    }
    if !low.is_empty() {
        said.push(tr(l,
            &format!("Warning: the page file's drive {low} has under 20 GB free; Windows cannot grow it and the game can close. Free some space there."),
            &format!("تنبيه: قرص ملف الترحيل {low} فيه أقل من 20 غيغابايت متاحة، ولا يستطيع ويندوز تكبيره وقد تنهار اللعبة. حرّر مساحة فيه.")));
    }
    (!said.is_empty()).then(|| said.join("\n"))
}

/// "ram|pagefile_max|drives" from [`memory_guard`]'s PowerShell line, in GB.
pub(crate) fn memory_guard_parse(out: &str) -> Option<(u64, u64, String)> {
    let mut it = out.lines().last()?.split('|');
    let ram = it.next()?.trim().parse().ok()?;
    let pagefile = it.next()?.trim().parse().ok()?;
    let low = it.next().unwrap_or("").trim().to_string();
    (ram > 0).then_some((ram, pagefile, low))
}

/// Sunline's colours by the engine's names for them (`larp-overlay`'s theme.rs).
const OVERLAY_THEME: &str = "bg=#140e1d;bg-elevated=#21172e;surface=#2c1f3d;surface-hover=#3a2950;border=#3b2c50;border-strong=#705c86;fg=#f6f0fa;fg-muted=#b3a6c4;fg-subtle=#85759c;accent=#ff8e89;accent-fg=#140e1d;ok=#85dea9;warn=#ffbe5a;danger=#ff5c78";

/// Whether the card makes DLSS frames by itself (RTX 40 and 50) and no other generator is chosen.
fn dlss_frames_ready(card: &str, generator: &str) -> bool {
    (card.contains("RTX 40") || card.contains("RTX 50")) && matches!(generator, "dlss" | "default")
}

/// Sunline Engine 4.0: its source with our patch, for NVIDIA and AMD (setup-engine.bat).
pub(crate) const ENGINE_BUILD: &str = "vodka-continued-1.1.6-beta.1 v3b";
/// Sunline Engine 5.0: its source with our patch (setup-engine5.bat).
pub(crate) const ENGINE5_BUILD: &str = "tequila-1.1.0 s1";
/// Where 5.0's Native says how far it is, and hears what the player wants of it.
fn native_state() -> PathBuf {
    std::env::temp_dir().join("sunline-native")
}

pub(crate) fn take_line(progress: &Arc<Mutex<Progress>>, line: &str) {
    let mut p = progress.lock().unwrap();
    let t = line.trim();
    // The engine's own reason, for the Diagnostics page.
    if t.starts_with("Error: ") {
        p.notes.push(t.to_owned());
    }
    // Where the title was mapped is said once the game itself starts; with the hold at its menu only "Shaders ready"
    // counts. (5.0's Native names its program and its log as it starts it.)
    let native5 = t.strip_prefix("native ").is_some_and(|t| t.contains("tequila.exe (its log: "));
    if t == "Shaders ready. Starting the game." || t == "Starting the game." || native5 || (!p.preload && t.starts_with("mapped at ")) {
        p.game_started = true;
        p.line.clear();
    }
    // 5.0 went on with its usual renderer: nothing of Native's is left to wait for.
    if t.starts_with("engine ") && t.ends_with("classic") || t.contains("native: not used: ") || t.contains("native: classic chosen") {
        p.native_off |= t.contains("not used");
        p.play_now = None;
        p.step.clear();
        (p.done, p.total) = (0, 0);
    }
    // Native's shaders: "PROGRESS 64/25905", and 5.0's "PROGRESS 1234/5678 Building pipelines (step 1 of 2), 21 %"
    if let Some((d, tot)) = t.strip_prefix("PROGRESS ").and_then(|x| x.split_once('/')) {
        let (tot, what) = tot.split_once(' ').unwrap_or((tot, ""));
        // The second step may be left for after the game.
        p.play_now = what.starts_with("Building pipelines").then(|| native_state().join("action.txt"));
        p.step = what.split_once("(step ").and_then(|(_, s)| s.split_once(')')).map(|(s, _)| s.replace(" of ", " / ")).unwrap_or_default();
        p.done = d.parse().unwrap_or(p.done);
        p.total = tot.parse().unwrap_or(p.total);
        p.line = format!("{d} / {tot}");
        return;
    }
    // The shaders before the game: "1234 of 3388, pipelines"
    if let Some((d, tot)) = t.strip_suffix(", pipelines").and_then(|t| t.split_once(" of ")) {
        p.done = d.parse().unwrap_or(p.done);
        p.total = tot.parse().unwrap_or(p.total);
    }
}

#[cfg(test)]
mod native_tests {
    use super::*;
    #[test]
    fn natives_progress_and_its_start_are_read() {
        let p = Arc::new(Mutex::new(Progress { preload: true, ..Default::default() }));
        take_line(&p, "1234 of 3388, pipelines");
        {
            let now = p.lock().unwrap();
            assert_eq!((now.done, now.total), (1234, 3388));
        }
        take_line(&p, "PROGRESS 64/25905");
        {
            let now = p.lock().unwrap();
            assert_eq!((now.done, now.total), (64, 25905));
        }
        take_line(&p, "PROGRESS 1234/5678 Converting the game's shaders (step 1 of 2), 21 %");
        {
            let now = p.lock().unwrap();
            assert_eq!((now.done, now.total, now.step.as_str()), (1234, 5678, "1 / 2"));
            assert!(now.play_now.is_none());
        }
        take_line(&p, "PROGRESS 5/9 Building pipelines (step 2 of 2), 55 %");
        assert!(p.lock().unwrap().play_now.is_some());
        take_line(&p, "engine         native");
        assert!(!p.lock().unwrap().game_started);
        take_line(&p, r"native         C:\S\native\tequila.exe (its log: C:\S\tequila-native.log)");
        assert!(std::mem::take(&mut p.lock().unwrap().game_started));
        take_line(&p, "engine         classic");
        assert!(!p.lock().unwrap().native_off);
        take_line(&p, "engine         native: not used: no card for it");
        assert!(p.lock().unwrap().native_off);
        assert_eq!(p.lock().unwrap().total, 0);
        assert!(!p.lock().unwrap().game_started);
        take_line(&p, "The native game files are missing. Preparing now.");
        assert!(!p.lock().unwrap().game_started);
        take_line(&p, "Starting the game.");
        assert!(p.lock().unwrap().game_started);
    }

    #[test]
    fn native_is_for_the_cards_and_windows_it_runs_on() {
        use crate::hardware::native_runs;
        assert!(native_runs("NVIDIA GeForce RTX 4070 Ti", 19045) && native_runs("AMD Radeon RX 9070 XT", 26100));
        assert!(!native_runs("NVIDIA GeForce RTX 4070 Ti", 19044) && !native_runs("AMD Radeon RX 7900 XTX", 26100));
        assert!(!native_runs("NVIDIA GeForce GTX 1660", 26100) && !native_runs("", 26100));
    }
}

#[cfg(test)]
mod memory_guard_tests {
    use super::{dlss_frames_ready, memory_guard_parse, unlocker_on};
    #[test]
    fn the_unlocker_goes_in_where_the_card_needs_it() {
        let (rtx40, rtx30, rtx50) = ("NVIDIA GeForce RTX 4070 Ti", "NVIDIA GeForce RTX 3080", "NVIDIA GeForce RTX 5080");
        assert!(unlocker_on("", rtx40, "3x", "dlss") && !unlocker_on("", rtx40, "2x", "dlss") && !unlocker_on("0", rtx40, "3x", "dlss"));
        assert!(unlocker_on("", rtx30, "2x", "default") && !unlocker_on("", rtx30, "2x", "fsr") && !unlocker_on("", rtx30, "off", "dlss"));
        assert!(!unlocker_on("", rtx50, "4x", "dlss") && unlocker_on("1", rtx50, "2x", "dlss"));
    }

    #[test]
    fn dlss_frames_are_loaded_only_where_they_run() {
        assert!(dlss_frames_ready("NVIDIA GeForce RTX 4070 Ti", "dlss"));
        assert!(dlss_frames_ready("NVIDIA GeForce RTX 5080", "default"));
        assert!(!dlss_frames_ready("NVIDIA GeForce RTX 4070 Ti", "fsr"));
        assert!(!dlss_frames_ready("NVIDIA GeForce RTX 4070 Ti", "xess"));
        assert!(!dlss_frames_ready("NVIDIA GeForce RTX 3080", "dlss"));
        assert!(!dlss_frames_ready("NVIDIA GeForce GTX 1660", "dlss"));
    }

    #[test]
    fn parses_the_powershell_line() {
        assert_eq!(memory_guard_parse("32|48|"), Some((32, 48, String::new())));
        assert_eq!(memory_guard_parse("noise\n16|8|C:"), Some((16, 8, "C:".into())));
        assert_eq!(memory_guard_parse(""), None);
        assert_eq!(memory_guard_parse("0|0|"), None);
    }
}

