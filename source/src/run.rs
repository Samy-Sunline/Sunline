//! Running the engines: a step with its log and progress, Darner's and CNF's runs, the page
//! file check, and the setup and lab scripts.

use super::*;

/// One step of a start: `prog args` in `cwd`, its lines read for the progress
/// bar and written to `tee` (if given). Whether to go on (false: it could not
/// start, or the user stopped it).
pub(crate) fn run_step(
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
    cmd.args(args).current_dir(cwd).envs(env).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let mut starting = progress.lock().unwrap();
    if starting.stopped {
        return false;
    }
    let mut file = tee.and_then(|path| std::fs::OpenOptions::new().create(true).append(true).open(path).ok());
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
pub(crate) fn run_nvidia(s: &Settings, mode: &str, progress: &Arc<Mutex<Progress>>, slot: &Arc<Mutex<Option<Child>>>, ctx: &egui::Context) -> bool {
    let l = s.lang.clone();
    let repo = PathBuf::from(s.nv_repo.trim());
    let exe = PathBuf::from(s.victory_exe());
    if !exe.is_file() {
        progress.lock().unwrap().log.push(tr(&l, "The engine is not built yet: Files > Set up.", "المحرك غير مبني بعد: الملفات > إعداد."));
        return false;
    }
    // darner.exe itself: Task Manager shows "Sunline Engine" from its version resource (our patch), and the
    // display driver keeps its shader cache, which it keys on the program's path. An earlier copy goes.
    let _ = std::fs::remove_file(exe.with_file_name("Sunline Engine.exe"));
    if mode == "play" {
        let game_dir = if !s.game_dir.trim().is_empty() { s.game_dir.trim().to_string() } else { Path::new(&s.game_exe).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default() };
        if let Some(problem) = exe_problem(&l, &s.game_exe, &game_dir) {
            progress.lock().unwrap().log.push(problem);
            return false;
        }
    }
    if let Some(warning) = (mode == "play" && !s.memory_ack).then(|| memory_guard(&l)).flatten() {
        let mut p = progress.lock().unwrap();
        p.log.push(warning.clone());
        p.memory_warning = Some(warning);
        p.stopped = true;
        ctx.request_repaint();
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
    if s.arabic_start {
        match arabic_profile(&darner_home().join("data").join("7952987A"), &game_dir) {
            ArabicProfile::Put => progress.lock().unwrap().log.push(tr(&l, "Sunline Darner Engine: the game starts in Arabic, with subtitles and speaker names", "Sunline Darner Engine: اللعبة تبدأ بالعربية مع ترجمة الحوارات واسم المتحدث")),
            ArabicProfile::NewPlayer => progress.lock().unwrap().log.push(new_player_line(&l, "Sunline Darner Engine")),
            ArabicProfile::No => {}
        }
    }
    // The translation's EXE is the retail build: the engine is told so, whatever the
    // translation's version (each one changes the EXE's hash).
    if arabic_exe(&s.game_exe, &game_dir) {
        env.insert("SUNLINE_ARABIC_EXE".into(), "1".into());
    }
    if s.vsync {
        // Darner's nearest to VSync: no tearing, each frame waits for the screen's refresh.
        env.insert("DARNER_TEARING".into(), "0".into());
    }
    env.insert("DARNER_GAME_DIR".into(), game_dir);
    // The shaders in Darner's own folder (one an earlier Sunline put beside it is moved back);
    // a folder of the player's own stays theirs.
    let own = s.nv_cache.trim();
    let cache = if own.is_empty() || own.ends_with(r"darner\cache-sunline") {
        if shaders::adopt("darner") == Some(true) {
            progress.lock().unwrap().log.push(tr(&l, "The shaders moved back to the engine's own folder", "أُعيدت الشيدرز إلى مجلد المحرك نفسه"));
        }
        shaders::fit_card("darner", if s.gpu == Gpu::Amd { "amd" } else { "nvidia" });
        shaders::dir("darner").to_string_lossy().into_owned()
    } else {
        own.to_owned()
    };
    env.insert("DARNER_CACHE_DIR".into(), cache.clone());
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
    let preloaded = Path::new(&cache).join("sunline-preloaded.txt");
    // `--all`: every pipeline the game is known to make, not only those earlier runs drew with
    // (with only those, the second session still stopped 16 times for 1.1-1.3 s in new places).
    let mark = format!("{NV_SHADERS} all");
    if std::fs::read_to_string(&preloaded).map(|t| t.trim() != mark).unwrap_or(true) {
        if !run_step(&tr(&l, "Building every shader before the game (once per update, 10-30 minutes)", "بناء كل الشيدرز قبل اللعبة (مرة واحدة بعد كل تحديث، من 10 إلى 30 دقيقة)"), &exe, &["preload".into(), "--all".into()], &repo, &env, Some(&log), progress, slot, ctx) {
            return false;
        }
        let _ = std::fs::create_dir_all(&cache);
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
    let warn = s.drain_warn.then_some(s.drain_warn_min);
    for (k, v) in game_settings::drain_env(s.drain_on, s.drain_mode, warn, s.drain_shader_min) {
        set(k, &v);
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
    let mods_dir = darner_home().join("mods");
    let on = crate::mods::place(&mods_dir, &s.mods_on, true);
    if !on.is_empty() {
        progress.lock().unwrap().log.push(tr(&l, &format!("Mods: {}", on.join(", ")), &format!("المودات: {}", on.join("، "))));
    }
    let ok = run_step(
        &tr(&l, "Preparing shaders and starting the game", "تجهيز الشيدرز وتشغيل اللعبة"),
        &exe,
        &args,
        &repo,
        &env,
        Some(&log),
        progress,
        slot,
        ctx,
    );
    crate::mods::take_back(&mods_dir);
    ok
}

/// Plays with CNF (larp): `larp.exe run <game> --console … --execute`, the picture settings as
/// `LARP_*` switches ([`game_settings::cnf_env`]). Its log goes to logs\cnf-run.log.
/// CNF or Sunline's engine (with its own F10 keys): the same start, each with its own folder,
/// settings.ini and data (the engine's under %LOCALAPPDATA%\\vodka through LARP_DATA_DIR).
pub(crate) fn run_cnf(s: &Settings, mode: &str, progress: &Arc<Mutex<Progress>>, slot: &Arc<Mutex<Option<Child>>>, ctx: &egui::Context) -> bool {
    let l = s.lang.clone();
    let own_engine = s.build.is_sunline();
    let five = s.engine5();
    let name = s.engine_name();
    let root = if own_engine { "vodka" } else { "larp" };
    let repo = if own_engine { s.engine_dir() } else { PathBuf::from(s.cnf_repo.trim()) };
    let exe = PathBuf::from(s.victory_exe());
    if !exe.is_file() {
        progress.lock().unwrap().log.push(tr(&l, &format!("{name} is missing from this Sunline folder: download Sunline again and extract all of it."), &format!("{name} غير موجود في مجلد Sunline: نزّل Sunline من جديد وفك الملف كاملًا.")));
        return false;
    }
    if mode != "play" {
        // CNF builds its shaders at the first start itself, while the game waits.
        return true;
    }
    {
        let game_dir = if !s.game_dir.trim().is_empty() { s.game_dir.trim().to_string() } else { Path::new(&s.game_exe).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default() };
        if let Some(problem) = exe_problem(&l, &s.game_exe, &game_dir) {
            progress.lock().unwrap().log.push(problem);
            return false;
        }
    }
    if let Some(warning) = (!s.memory_ack).then(|| memory_guard(&l)).flatten() {
        let mut p = progress.lock().unwrap();
        p.log.push(warning.clone());
        p.memory_warning = Some(warning);
        p.stopped = true;
        ctx.request_repaint();
        return false;
    }
    // NVIDIA: CNF wants the driver's shader heap for larp.exe raised (else the card can be
    // removed, 0x887A0005). Set once, through Windows' administrator prompt.
    let data = cnf_settings::data_dir(root);
    if s.gpu == Gpu::Nvidia && own_engine {
        // The engine's `nvprofile` puts the heap into its own EXE's driver profile itself; exit 2 asks
        // for administrator rights. Once for each engine: a mark in its data folder.
        let mark = data.join(if five { "sunline-nvprofile5.txt" } else { "sunline-nvprofile.txt" });
        if !mark.is_file() {
            let mut q = Command::new(&exe);
            q.arg("nvprofile").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            #[cfg(windows)]
            q.creation_flags(CREATE_NO_WINDOW);
            if q.status().ok().and_then(|c| c.code()) == Some(2) {
                progress.lock().unwrap().log.push(tr(&l, &format!("{name}: setting NVIDIA's shader heap (accept the administrator prompt)"), &format!("{name}: ضبط ذاكرة الشيدرز في تعريف NVIDIA (وافق على طلب صلاحيات المسؤول)")));
                let arg = format!("Start-Process -Wait -Verb RunAs -FilePath '{}' -ArgumentList 'nvprofile'", exe.display());
                let mut e = Command::new("powershell");
                e.args(["-NoProfile", "-Command", &arg]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
                #[cfg(windows)]
                e.creation_flags(CREATE_NO_WINDOW);
                let _ = e.status();
            }
            let _ = std::fs::create_dir_all(&data);
            let _ = std::fs::write(&mark, "done");
        }
    }
    if s.gpu == Gpu::Nvidia && !own_engine {
        let mut q = Command::new(&exe);
        q.arg("nv-profile").stdin(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        q.creation_flags(CREATE_NO_WINDOW);
        let said = q.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        if said.contains("not set") {
            let card = detect_gpu().map(|(_, n)| n).unwrap_or_default();
            let mb = if ["4070", "4080", "4090", "5070", "5080", "5090", "3060", "3080 Ti", "3090", "7900", "9070"].iter().any(|c| card.contains(c)) { 2048 } else { 1024 };
            progress.lock().unwrap().log.push(tr(&l, &format!("Sunline CNF Engine: setting NVIDIA's shader heap to {mb} MB (accept the administrator prompt)"), &format!("Sunline CNF Engine: ضبط ذاكرة الشيدرز في تعريف NVIDIA على {mb} ميغابايت (وافق على طلب صلاحيات المسؤول)")));
            let arg = format!(
                "Start-Process -Wait -Verb RunAs -FilePath '{}' -ArgumentList 'nv-profile','--mb','{mb}'",
                exe.display()
            );
            let mut e = Command::new("powershell");
            e.args(["-NoProfile", "-Command", &arg]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            #[cfg(windows)]
            e.creation_flags(CREATE_NO_WINDOW);
            let _ = e.status();
        }
    }
    // The saves: the first start takes another engine's (CNF's, else Darner's), so every engine
    // starts from the same place.
    let theirs = data.join("7952987A");
    let others = [cnf_settings::data_dir("larp").join("7952987A"), darner_home().join("data").join("7952987A")];
    if !theirs.exists() {
        if let Some(from) = others.iter().find(|d| **d != theirs && d.is_dir()) {
            let _ = copy_tree(from, &theirs);
            let _ = std::fs::remove_file(theirs.join("settings.ini"));
            progress.lock().unwrap().log.push(tr(&l, &format!("{name}: the saves were copied from the other engine"), &format!("{name}: نُسخت ملفات الحفظ من المحرك الآخر")));
        }
    }
    let native = own_engine && s.native && s.online_server.is_empty() && s.native_ready();
    let mark = match (five, native) {
        (true, true) => "sunline-native5.txt",
        (true, false) => "sunline-engine5.txt",
        (false, true) => "sunline-native.txt",
        (false, false) => "sunline-engine.txt",
    };
    if own_engine && crate::saves::Store::new().before_engine(&data.join(mark), if five { ENGINE5_BUILD } else { ENGINE_BUILD }) {
        progress.lock().unwrap().log.push(tr(&l, "New engine: your saves were backed up first", "محرك جديد: أُخذت نسخة احتياطية من ملفات الحفظ أولًا"));
    }
    let logs = PathBuf::from(&s.logs_dir);
    let _ = std::fs::create_dir_all(&logs);
    let log = logs.join(if five { "engine5-run.log" } else if own_engine { "engine-run.log" } else { "cnf-run.log" });
    let _ = std::fs::remove_file(&log);
    let game_dir = if !s.game_dir.trim().is_empty() {
        s.game_dir.trim().to_string()
    } else {
        Path::new(&s.game_exe).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default()
    };
    if s.arabic_start {
        match arabic_profile(&theirs, &game_dir) {
            ArabicProfile::Put => progress.lock().unwrap().log.push(tr(&l, &format!("{name}: the game starts in Arabic, with subtitles and speaker names"), &format!("{name}: اللعبة تبدأ بالعربية مع ترجمة الحوارات واسم المتحدث"))),
            ArabicProfile::NewPlayer => progress.lock().unwrap().log.push(new_player_line(&l, name)),
            ArabicProfile::No => {}
        }
    }
    let mut env: BTreeMap<String, String> = BTreeMap::new();
    if arabic_exe(&s.game_exe, &game_dir) {
        env.insert("SUNLINE_ARABIC_EXE".into(), "1".into());
    }
    env.insert("LARP_GAME_DIR".into(), game_dir);
    // The engine's own panels in the game (F9, F10, its notices) in Sunline's colours.
    env.insert("LARP_OVERLAY_THEME".into(), OVERLAY_THEME.into());
    // And in Arabic: the engine reads the texts from this file (our patch).
    if own_engine && l == "ar" && s.overlay_arabic {
        let texts = crate::arabic::folder().join("overlay-ar.txt");
        let _ = std::fs::create_dir_all(crate::arabic::folder());
        if std::fs::write(&texts, include_str!("../assets/overlay-ar.txt")).is_ok() {
            env.insert("SUNLINE_OVERLAY_AR".into(), texts.to_string_lossy().into_owned());
        }
    }
    // The shaders in the engine's own folder (one an earlier Sunline put beside it is moved back).
    let engine = if five { "sunline5" } else if own_engine { "vodka" } else { "cnf" };
    if shaders::adopt(engine) == Some(true) {
        progress.lock().unwrap().log.push(tr(&l, "The shaders moved back to the engine's own folder", "أُعيدت الشيدرز إلى مجلد المحرك نفسه"));
    }
    if shaders::fit_card(engine, if s.gpu == Gpu::Amd { "amd" } else { "nvidia" }) {
        progress.lock().unwrap().log.push(tr(&l, "Another graphics card than last time: its old shaders were deleted and are built again for this one", "كرت رسوميات مختلف عن السابق: حُذفت الشيدرز القديمة وتُبنى من جديد لهذا الكرت"));
    }
    env.insert("LARP_CACHE_DIR".into(), shaders::dir(engine).to_string_lossy().into_owned());
    if own_engine && !s.rtx {
        // The ray tracing switch off: the engine traces against an empty structure (no rays' cost).
        env.insert("LARP_RT".into(), "off".into());
    }
    if own_engine {
        env.insert("LARP_DATA_DIR".into(), data.to_string_lossy().into_owned());
        // The engine's second (async) compute queue made the card stop as the world started, every
        // time, on an RTX 4070 Ti / Windows 10 (device removed, an invalid call): off. The
        // player's own LARP_ASYNC_COMPUTE in the extra options still wins (they come after).
        // Native's queues are its own: there it stays as its makers have it.
        if !native {
            env.insert("LARP_ASYNC_COMPUTE".into(), "0".into());
        }
        // The engine's replacement shaders: a build from source leaves them in target\shader-replace,
        // which it does not look in by itself (only beside vodka.exe, as its release zip has them).
        // (5.0 has its own in shader-replace5 beside it, and finds them.)
        let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        let built = s.engine_dir().join("target").join("shader-replace");
        if !five && !native && !exe_dir.join("shader-replace").is_dir() && built.is_dir() {
            env.insert("LARP_SHADER_REPLACE".into(), built.to_string_lossy().into_owned());
        }
        let fsr = exe_dir.join("fsr");
        if s.gpu == Gpu::Amd {
            // AMD's FSR on a Radeon: the engine for AMD has it in fsr\ (and no NVIDIA files).
            if fsr.join("amd_fidelityfx_loader_dx12.dll").is_file() {
                env.insert("LARP_FSR_PATH".into(), fsr.to_string_lossy().into_owned());
            }
        } else {
            // NVIDIA's Streamline and DLSS: the engine's own versions beside vodka.exe (streamline\,
            // dlss\: Streamline 2.14.16 and DLSS 310.9.16, which it is made for; Darner's older
            // ones made the card stop once DLSS started). Darner's only when the engine's are not there.
            let own_sl = exe_dir.join("streamline");
            if own_sl.join("sl.interposer.dll").is_file() {
                env.insert("LARP_STREAMLINE_DIR".into(), own_sl.to_string_lossy().into_owned());
                if exe_dir.join("dlss").join("nvngx_dlss.dll").is_file() {
                    env.insert("LARP_DLSS_PATH".into(), exe_dir.join("dlss").to_string_lossy().into_owned());
                }
            } else {
                let sl = Path::new(s.nv_repo.trim()).join("nvidia-sdk").join("Streamline").join("bin").join("x64");
                if sl.join("sl.interposer.dll").is_file() {
                    env.insert("LARP_STREAMLINE_DIR".into(), sl.to_string_lossy().into_owned());
                    env.insert("LARP_DLSS_PATH".into(), sl.to_string_lossy().into_owned());
                }
            }
        }
    }
    for (k, v) in game_settings::cnf_env(&s.game, own_engine) {
        env.insert(k.into(), v);
    }
    for (k, v) in game_settings::cnf_patches(&s.patches) {
        env.insert(k.into(), v.into());
    }
    // Our RAM drain, ported to CNF (patch c2).
    // The RAM drain: a little at a time when RAM runs low (no pause drain or notice any more).
    for (k, v) in game_settings::cnf_drain_env(s.drain_on, game_settings::DrainMode::Play, None, s.drain_shader_min) {
        env.insert(k, v);
    }
    // CNF's F10 options: into its settings.ini (a switch would fix them against F10).
    let ini = cnf_settings::file(root);
    let items = s.f10().0;
    let mut chosen = if own_engine { s.engine_game.clone() } else { s.cnf_game.clone() };
    if chosen.is_empty() {
        chosen.extend(game_settings::cnf_seed(&s.game).into_iter().map(|(k, v)| (k.to_owned(), v)));
    }
    // DLSS 5: only on NVIDIA; it needs DLSS (or FSR) upscaling, and its file beside vodka.exe.
    if own_engine && chosen.get("neural_rendering").is_some_and(|v| v == "on" || v == "force on") {
        let exe_dir = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        if s.gpu == Gpu::Amd {
            chosen.insert("neural_rendering".into(), "default".into());
            progress.lock().unwrap().log.push(tr(&l, "DLSS 5 works on NVIDIA RTX cards only: left off.", "DLSS 5 يعمل على كروت NVIDIA RTX فقط: تُرك مطفأ."));
        } else {
            if !matches!(chosen.get("upscaler").map(String::as_str), Some("dlss" | "fsr")) {
                chosen.insert("upscaler".into(), "dlss".into());
                progress.lock().unwrap().log.push(tr(&l, "DLSS 5 needs upscaling: DLSS turned on.", "DLSS 5 يحتاج رفع الدقة: شُغّل DLSS."));
            }
            if !crate::dlss5::ready(&exe_dir) {
                let line = {
                    let mut p = progress.lock().unwrap();
                    p.log.push(tr(&l, "Downloading DLSS 5 (once, ~745 MB)...", "تنزيل DLSS 5 (مرة واحدة، نحو 745 ميغابايت)..."));
                    p.log.len() - 1
                };
                let tick = |n: u64| {
                    let pct = n * 100 / crate::dlss5::ZIP_SIZE;
                    if let Some(x) = progress.lock().unwrap().log.get_mut(line) {
                        *x = tr(&l, &format!("Downloading DLSS 5 (once): {pct}%"), &format!("تنزيل DLSS 5 (مرة واحدة): {pct}%"));
                    }
                    ctx.request_repaint();
                };
                match crate::dlss5::install(&exe_dir, &tick) {
                    Ok(()) => progress.lock().unwrap().log.push(tr(&l, "DLSS 5 is ready.", "DLSS 5 جاهز.")),
                    Err(e) => {
                        chosen.insert("neural_rendering".into(), "default".into());
                        progress.lock().unwrap().log.push(tr(&l, &format!("DLSS 5 could not be downloaded ({e}): the game starts without it."), &format!("تعذّر تنزيل DLSS 5 ({e}): تبدأ اللعبة بدونه.")));
                    }
                }
            }
        }
    }
    // Local Achievements opens its menu with F7 too: the engine's first-person key steps aside.
    if own_engine && s.mods_on.get(crate::mods::GOALS).copied().unwrap_or(false) {
        chosen.insert("first_person_key".into(), "off".into());
    }
    // 5.0 leaves the game at its own 30 unless told: 60, as on 4.0.
    if five && cnf_settings::value(&chosen, "frame_rate") == "default" {
        chosen.insert("frame_rate".into(), "60".into());
    }
    let old = std::fs::read_to_string(&ini).unwrap_or_default();
    if let Some(dir) = ini.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&ini, cnf_settings::write(&old, &chosen, items)) {
        progress.lock().unwrap().log.push(format!("settings.ini: {e}"));
    }
    // The engine takes the output size only at the launch (LARP_RESOLUTION): from its settings.ini it
    // is ignored, and the game ran at its own saved size (4K on a 4K screen) whatever was chosen.
    if own_engine {
        if let Some(size) = chosen.get("resolution").filter(|v| v.as_str() != "default") {
            env.insert("LARP_RESOLUTION".into(), size.clone());
        }
    }
    let mfg = PathBuf::from(here("mfg-unlocker")).join("MFGUnlocker.dll");
    // MFG Unlocker: when asked for (On), and by itself (Auto) on an RTX 40 card when more than 2x
    // by DLSS is chosen (NVIDIA stops at 2x there) and on RTX 20/30 with DLSS frame generation.
    let unlocker = game_settings::value(&s.game, "VICTORY_MFG_UNLOCKER");
    let menu = if own_engine { &s.engine_game } else { &s.cnf_game };
    let fg = menu.get("frame_generation").map(String::as_str).unwrap_or("default");
    let by = menu.get("frame_generator").map(String::as_str).unwrap_or("default");
    let above_2x = matches!(fg, "3x" | "4x" | "5x" | "6x") && matches!(by, "dlss" | "default");
    let card = crate::detect_gpu().map(|(_, card)| card).unwrap_or_default();
    let rtx40 = card.contains("RTX 40");
    // RTX 20/30 have no DLSS frame generation of their own: with DLSS chosen as the generator
    // the Unlocker is what makes any of it.
    let rtx20_30 = (card.contains("RTX 20") || card.contains("RTX 30")) && fg != "off" && matches!(by, "dlss" | "default");
    if s.gpu != Gpu::Amd && (unlocker == "1" || (unlocker != "0" && ((above_2x && rtx40) || rtx20_30))) {
        if own_engine {
            // The engine takes the DLL's path in LARP_MFG_UNLOCKER itself.
            if mfg.is_file() {
                env.insert("LARP_MFG_UNLOCKER".into(), mfg.to_string_lossy().into_owned());
            }
        } else {
            env.insert("LARP_MFG_UNLOCKER".into(), "1".into());
            if mfg.is_file() {
                env.insert("LARP_MFG_UNLOCKER_DLL".into(), mfg.to_string_lossy().into_owned());
            }
        }
    }
    // (5.0 has no such switch.)
    if own_engine && !five && s.gpu != Gpu::Amd && dlss_frames_ready(&card, by) {
        // DLSS frame generation is loaded at every start: 2x goes on and off in F10 with no restart.
        env.insert("LARP_SL_PRELOAD".into(), "1".into());
    }
    if own_engine && s.nr_risky() {
        // DLSS 5 goes on beside MFG Unlocker's frames: the graphics page has warned the player.
        env.insert("LARP_NR_DIRECT_LEGACY".into(), "1".into());
    }
    if own_engine && s.vsync {
        env.insert("LARP_VSYNC".into(), "1".into());
    }
    if own_engine && s.gpu == Gpu::Amd && s.amd_water_fix {
        // The sea's black or pixelated blocks on AMD.
        env.insert("LARP_PROMOTE_BINDINGS".into(), "0".into());
    }
    for pair in s.extra.split_whitespace() {
        if let Some((k, v)) = pair.split_once('=') {
            if k.starts_with("LARP_") {
                env.insert(k.into(), v.into());
            }
        }
    }
    let args: Vec<String> = vec![
        "run".into(),
        s.game_exe.clone(),
        "--console".into(),
        game_settings::cnf_console(&s.game).into(),
        "--execute".into(),
    ];
    // Shaders before the game: CNF holds the game at its menu until the pipelines of earlier
    // sessions are made. With SUNLINE_QUIET_HOLD (patch c9) its window stays hidden meanwhile,
    // the progress comes here, and the window shows when they are made.
    if s.shaders_first {
        env.insert("SUNLINE_QUIET_HOLD".into(), "1".into());
        progress.lock().unwrap().preload = true;
    }
    // Native: a program of its own in the engine's folder, with the same saves, settings and mods. It prepares what it
    // misses by itself and shows that in a window of its own. Online stays with the usual renderer.
    let (mut program, mut args, mut cwd) = (exe.clone(), args, repo.clone());
    if five {
        // Its Native is in the same EXE, which goes on with the usual renderer by itself where Native cannot start.
        env.insert("LARP_ENGINE".into(), if native { "native" } else { "classic" }.into());
    }
    if five && native {
        // Its panels are written in English and put into Arabic as they are drawn (our patch).
        env.insert("LARP_LANGUAGE".into(), "en".into());
        // What it prepares is told here, with no window of its own; "play" in the file there leaves the rest for later.
        let state = native_state();
        let _ = std::fs::create_dir_all(&state);
        env.insert("TEQUILA_NATIVE_EMBED_DIR".into(), state.to_string_lossy().into_owned());
        let mut p = progress.lock().unwrap();
        if !exe.with_file_name("native").join("render.pack").is_file() {
            p.log.push(tr(&l, "Native: its first start converts the game's shaders (about 10 minutes), then the game opens.", "Native: يحوّل أول تشغيل شيدرز اللعبة (نحو 10 دقائق)، ثم تُفتح اللعبة."));
        }
    } else if native {
        program = exe.with_file_name("native").join("vodka-native.exe");
        cwd = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        args = vec!["play".into(), env["LARP_GAME_DIR"].clone(), "--hosted".into()];
        if s.gpu != Gpu::Amd {
            args.push("--nvidia".into());
        }
        env.insert("LARP_CONSOLE".into(), game_settings::cnf_console(&s.game).into());
        env.insert("VODKA_NATIVE_ROOT".into(), shaders::dir("native").to_string_lossy().into_owned());
        let first = !shaders::dir("native").is_dir();
        let mut p = progress.lock().unwrap();
        p.preload = true;
        if first {
            p.log.push(tr(&l, "Native: at its first start the game opens once to find its shaders. Start the story; it closes by itself, prepares the rest and opens again.", "Native: في أول تشغيل تُفتح اللعبة مرة لمعرفة الشيدرز التي تحتاجها. ابدأ القصة، ثم تُغلق وحدها وتُجهَّز البقية وتُفتح من جديد."));
        }
    }
    let mods_dir = exe.parent().map(|d| d.join("mods")).unwrap_or_default();
    // Online too: the cheats go in first, and VI:MP then runs on their ViceHook (online::place).
    let mut on = crate::mods::place(&mods_dir, &s.mods_on, false);
    if let Some(c) = on.iter_mut().find(|n| *n == crate::mods::CHEATS) {
        crate::mods::cheats_language(&mods_dir, l == "ar");
        *c = tr(&l, "Cheats (F4 / L1+R1+L3+R3)", "الغش (F4 / L1+R1+L3+R3)");
    }
    if let Some(d) = crate::dialect::find(&s.arabic_dialect).filter(|d| own_engine && d.ready()) {
        // Never beside the translation in the game's own files.
        if !arabic_exe(&s.game_exe, &s.game_dir) && crate::dialect::place(&mods_dir, d, s.arabic_english_ui) {
            on.push(if d.id == "saudi" { tr(&l, "Saudi dialect", "اللهجة السعودية") } else { tr(&l, "Egyptian dialect", "اللهجة المصرية") });
        } else {
            progress.lock().unwrap().log.push(tr(&l, "The dialect did not go in: see the Arabic page", "لم تدخل اللهجة: راجع صفحة التعريب"));
        }
    }
    // Lucia's lines in Mandy's voice: only while Protagonist Swap is on.
    let voiced = s.voice_on && s.mods_on.get(crate::mods::SWAP).copied().unwrap_or(false);
    if own_engine && crate::voice::place(&mods_dir, voiced) {
        on.push(tr(&l, "Mandy's voice", "صوت ماندي"));
    }
    // Online (the Online page): VI:MP's client in, its variables, and the game on a copy of the
    // saves, so the online game's saves stay out of the story's.
    let online = own_engine && !s.online_server.is_empty();
    if online {
        match crate::online::saves_for_play(&data, &s.online_save) {
            Ok(copy) => {
                env.insert("LARP_DATA_DIR".into(), copy.to_string_lossy().into_owned());
            }
            Err(e) => {
                progress.lock().unwrap().log.push(tr(&l, &format!("Online: the copy of the saves failed ({e})"), &format!("الأونلاين: تعذّر نسخ ملفات الحفظ ({e})")));
                return false;
            }
        }
        if !crate::online::place(&mods_dir) {
            progress.lock().unwrap().log.push(tr(&l, "Online: the online files could not go into the engine's mods folder", "الأونلاين: تعذّر وضع ملفات الأونلاين في مجلد مودات المحرك"));
            return false;
        }
        for (k, v) in crate::online::env(&s.online_server, &s.online_name, &s.online_password, s.online_story_now, s.online_police_now) {
            env.insert(k, v);
        }
        on.push(tr(&l, &format!("Online: {}", s.online_server), &format!("الأونلاين: {}", s.online_server)));
    }
    if !on.is_empty() {
        progress.lock().unwrap().log.push(tr(&l, &format!("Mods: {}", on.join(", ")), &format!("المودات: {}", on.join("، "))));
    }
    let ok = run_step(
        &tr(&l, &format!("{name}: preparing the shaders, then the game"), &format!("{name}: تجهيز الشيدرز ثم اللعبة")),
        &program,
        &args,
        &cwd,
        &env,
        Some(&log),
        progress,
        slot,
        ctx,
    );
    crate::mods::take_back(&mods_dir);
    ok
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
/// translation changed it) stops every engine: Sunline's at once with "unknown build", Darner on the
/// first loading screen. `None`: fine; else the words to show.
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

/// The line for a new player: Arabic is picked once in the game.
pub(crate) fn new_player_line(l: &str, name: &str) -> String {
    tr(l, &format!("{name}: first start: pick Arabic once in the game (Settings, Language)"), &format!("{name}: التشغيل الأول: اختر العربية مرة واحدة من إعدادات اللعبة ← اللغة"))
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
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", &arg]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.spawn() {
        Ok(_) => tr(l, "Page file fix started: accept the administrator prompt, then restart the PC.", "بدأ إصلاح ملف التبديل: وافق على طلب المسؤول، وبعدها أعد تشغيل الجهاز."),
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
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", q]).stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = String::from_utf8_lossy(&cmd.output().ok()?.stdout).trim().to_string();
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

/// A switch's name as darner.exe reads it (`VICTORY_X` is `DARNER_X`).
pub(crate) fn darner_key(k: &str) -> String {
    match k.strip_prefix("VICTORY_") {
        Some(rest) => format!("DARNER_{rest}"),
        None => k.to_string(),
    }
}

/// Sunline's colours by the engine's names for them (`larp-overlay`'s theme.rs).
const OVERLAY_THEME: &str = "bg=#140e1d;bg-elevated=#21172e;surface=#2c1f3d;surface-hover=#3a2950;border=#3b2c50;border-strong=#705c86;fg=#f6f0fa;fg-muted=#b3a6c4;fg-subtle=#85759c;accent=#ff8e89;accent-fg=#140e1d;ok=#85dea9;warn=#ffbe5a;danger=#ff5c78";

/// Whether the card makes DLSS frames by itself (RTX 40 and 50) and no other generator is chosen.
fn dlss_frames_ready(card: &str, generator: &str) -> bool {
    (card.contains("RTX 40") || card.contains("RTX 50")) && matches!(generator, "dlss" | "default")
}

/// The Darner commit and our patch's version this Sunline is made for (setup\\setup-nv.bat builds it).
pub(crate) const NV_COMMIT: &str = "aed329fad64cbb6f27219affd465728a5af74adf p16g";
/// CNF's commit and our patch (setup-cnf.bat writes the same into sunline-build.txt).
pub(crate) const CNF_COMMIT: &str = "01a5913403c77f5f86823079791e963f92998daf c11";
/// Sunline Engine 4.0: its source with our patch, for NVIDIA and AMD (setup-engine.bat).
pub(crate) const ENGINE_BUILD: &str = "vodka-continued-1.1.4 v3b";
/// Sunline Engine 5.0: its source with our patch (setup-engine5.bat).
pub(crate) const ENGINE5_BUILD: &str = "tequila-1.0.0 s1";
/// The build whose shaders the preload marker stands for: p16b changed no shader translation, so the
/// shaders built for p16 stay (no new preload).
pub(crate) const NV_SHADERS: &str = "aed329fad64cbb6f27219affd465728a5af74adf p16";

/// The performance lab (setup\\lab.bat) in a window of its own.
pub(crate) fn run_lab(repo: &str, game_exe: &str, cache: &str, quick: bool) {
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        let bat = dir.join("setup").join("lab.bat");
        let _ = Command::new("cmd")
            .arg("/c").arg("start").arg("").arg(bat)
            .arg(repo).arg(game_exe).arg(if cache.is_empty() { "-" } else { cache })
            .arg(if quick { "quick" } else { "full" })
            .spawn();
    }
}


/// Where 5.0's Native says how far it is, and hears what the player wants of it.
fn native_state() -> PathBuf {
    std::env::temp_dir().join("sunline-native")
}

pub(crate) fn take_line(progress: &Arc<Mutex<Progress>>, line: &str) {
    let mut p = progress.lock().unwrap();
    let t = line.trim();
    // darner.exe says where the title was mapped once the game itself starts.
    // "mapped at" comes before CNF's menu hold: there only "Shaders ready" counts.
    // (5.0's Native names its program and its log as it starts it.)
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

#[cfg(test)]
mod native_tests {
    use super::*;
    #[test]
    fn natives_progress_and_its_start_are_read() {
        let p = Arc::new(Mutex::new(Progress { preload: true, ..Default::default() }));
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
    use super::{dlss_frames_ready, memory_guard_parse};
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

