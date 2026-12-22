//! PRIVATE build: vicki-voice as a module of protagonist_swap.dll (see `start` and `GATE`; the
//! rest is vicki-voice's code as it was, its `crate::` paths now `crate::voice::`).
//!
//! vicki-voice.dll: plays Lucia's dialogue in Vicki's voice by splicing same-size re-encoded
//! Opus data into the game's reads of story000.rpf, in memory. Game files are never touched.
//!
//! VODKA loads it from its `mods` folder (any DLL there is loaded; no exports needed). Beside the
//! DLL: `vicki-voice.ini` (settings, read once), `vicki-voice.pack` (the data, PACK-FORMAT.md)
//! and `vicki-voice.log`.
//!
//! Plan: research\voice\inject\LOADING-PLAN.md; formats: PACK-FORMAT.md.

#![allow(clippy::missing_safety_doc, clippy::too_many_arguments)]

mod crc;
mod cutmap;
mod guard;
mod hooks;
mod ini;
pub(crate) mod logring;
// PRIVATE build: some of the pack's fields are read only by vicki-voice's own tests and
// parser checks; as a crate root vicki-voice exported them, nested here they would warn.
#[allow(dead_code)]
mod pack;
mod splice;
mod stats;
mod win;
#[cfg(test)]
mod xcheck_real;

use std::ffi::c_void;
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering::*};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::Storage::FileSystem::QueryDosDeviceW;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_PIN};
use windows_sys::Win32::System::Memory::{VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS};
use windows_sys::Win32::System::ProcessStatus::K32GetMappedFileNameW;
use windows_sys::Win32::System::Threading::{CreateThread, GetCurrentProcess, GetCurrentProcessId};

use pack::Pack;
use win::FileId;

const DLL_VERSION: &str = "0.1.0";
const BUILD_ID: &str = env!("CARGO_PKG_VERSION");

/// The game: game_scarlett_master.exe of the Xbox version 1.0.2.1, by its PE header (as in
/// vicki-jumpsuit).
const GAME_MACHINE: u16 = 0x8664;
const GAME_TIMESTAMP: u32 = 0x6AF7_83D4;
pub(crate) const GAME_SIZE_OF_IMAGE: u32 = 0x0B06_D000;
/// Code that tells the mapped image from a copy of the file (whose bytes sit 0xC00 lower):
/// `mov r13, [rip+0x647F729]` at +0x314240 (the load of the ReadFile slot +0x6793970), and the
/// three prologues vicki-jumpsuit checks (another mod may have detoured those, hence "any").
const SIGS: [(usize, &[u8]); 4] = [
    (0x0031_4240, &[0x4C, 0x8B, 0x2D, 0x29, 0xF7, 0x47, 0x06, 0x4C, 0x89, 0xCF, 0x49, 0x89, 0xD6, 0x31, 0xF6]),
    (0x0277_8520, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xEC, 0x08, 0x01, 0x00, 0x00]),
    (0x00dc_3fb0, &[0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x60]),
    (0x0267_38d0, &[0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0xC0, 0x01, 0x00, 0x00]),
];

/// What the hooks read. Published once (CTX) after the pack and the guard; never freed.
pub struct Ctx {
    pub cfg: ini::Cfg,
    pub pack: Option<Pack>,
    pub story_id: Option<FileId>,
    pub audio_id: Option<FileId>,
    /// SPLICE count per line (for "the first 3 per line" at log level 2).
    pub line_hits: Box<[AtomicU32]>,
    /// Distinct lines spliced.
    pub line_bits: Box<[AtomicU64]>,
    /// DECODER lines written per line and class.
    pub dec_written: Box<[AtomicU32]>,
}

static CTX: AtomicPtr<Ctx> = AtomicPtr::new(std::ptr::null_mut());
/// 0 OFF, 1 DRYRUN, 2 ARMED; OFF until the guard has passed.
pub(crate) static STATE: AtomicU8 = AtomicU8::new(splice::OFF);
pub(crate) static GAME_BASE: AtomicUsize = AtomicUsize::new(0);
static SELF_PATH: OnceLock<PathBuf> = OnceLock::new();
static CFG: OnceLock<ini::Cfg> = OnceLock::new();
static START: OnceLock<Instant> = OnceLock::new();
/// The game image (base, when found), set by the finder thread; GAME_SEARCH_DONE once it gave up
/// or found it.
static GAME_FOUND: OnceLock<(usize, Instant)> = OnceLock::new();
static GAME_SEARCH_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[inline]
pub(crate) fn ctx() -> Option<&'static Ctx> {
    let p = CTX.load(Acquire);
    if p.is_null() {
        None
    } else {
        Some(unsafe { &*p })
    }
}

// ---- PRIVATE build: living inside protagonist_swap.dll ------------------------------------
//
// vicki-voice.dll had its own DllMain; here Protagonist Swap's worker thread (started by its
// DllMain, so it runs as soon as the loader lock is released, as vicki-voice's own worker did)
// calls `start` first thing. The ini, the pack and the log are still `vicki-voice.ini`,
// `vicki-voice.pack` and `vicki-voice.log` beside the DLL.

/// The user's switch, as Protagonist Swap's settings make it (vicki_voice on, the mod on and Lucia
/// playing as Vicki): checked by H1 and H2 on every read and again right before a splice. Off:
/// the read passes through untouched. Never touches CTX or STATE (the guard's verdict).
pub(crate) static GATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[inline]
pub(crate) fn gate_on() -> bool {
    GATE.load(Relaxed)
}

/// A separate vicki-voice.dll in this process (by either of its file names): if so the built-in
/// voice places no hooks, so the two never splice the same read.
pub(crate) fn separate_dll() -> Option<&'static str> {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    ["vicki-voice.dll", "vicki_voice.dll"].into_iter().find(|n| {
        let w = win::wide(n);
        !unsafe { GetModuleHandleW(w.as_ptr()) }.is_null()
    })
}

/// Called once by Protagonist Swap's worker: what vicki-voice's DllMain did on attach (pin the
/// module, note this DLL's path, start the clock, start the worker).
pub(crate) fn start(self_path: PathBuf) {
    // Pinned: never unloaded while the slots and our threads point into it.
    let mut pinned: HMODULE = std::ptr::null_mut();
    unsafe {
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, start as *const () as *const u16, &mut pinned);
    }
    let _ = SELF_PATH.set(self_path);
    let _ = START.set(Instant::now());
    unsafe {
        CreateThread(std::ptr::null(), 0, Some(worker), std::ptr::null(), 0, std::ptr::null_mut());
    }
}

fn uptime() -> u64 {
    START.get().map_or(0, |s| s.elapsed().as_secs())
}

fn distinct(c: &Ctx) -> u64 {
    c.line_bits.iter().map(|w| w.load(Relaxed).count_ones() as u64).sum()
}

fn beside_dll(name: &str) -> PathBuf {
    match SELF_PATH.get() {
        Some(p) => p.with_file_name(name),
        None => PathBuf::from(name),
    }
}

fn resolve(p: &str) -> PathBuf {
    let pb = PathBuf::from(p);
    if pb.is_absolute() {
        pb
    } else {
        beside_dll(p)
    }
}

/// Unix seconds -> "YYYY-MM-DD HH:MM:SS" (UTC).
fn utc_text(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3600, rem / 60 % 60, rem % 60)
}

unsafe extern "system" fn worker(_: *mut c_void) -> u32 {
    let host = win::module_path(std::ptr::null_mut());
    let ini_path = beside_dll("vicki-voice.ini");
    let (cfg, warnings, ini_found) = match std::fs::read_to_string(&ini_path) {
        Ok(t) => {
            let (c, w) = ini::parse(&t);
            (c, w, true)
        }
        Err(_) => (ini::Cfg::default(), Vec::new(), false),
    };
    logring::init(&beside_dll("vicki-voice.log"), cfg.log_ring as usize);
    std::thread::spawn(logring::writer_thread);
    logring::text(format!(
        "VV {DLL_VERSION} build {BUILD_ID}-{} loaded; host {} (pid {})",
        option_env!("VV_BUILD_TAG").unwrap_or("dev"),
        host.display(),
        GetCurrentProcessId()
    ));
    logring::text(format!(
        "VV built into Protagonist Swap (PRIVATE build); gate {} until Protagonist Swap's settings are read (vicki_voice on + mod on + Lucia as Vicki)",
        if gate_on() { "ON" } else { "OFF" }
    ));
    if let Some(name) = separate_dll() {
        let line = format!("VV a separate {name} is loaded in this process: the built-in voice places NO hooks (remove one of the two)");
        logring::text(line.clone());
        crate::log(&format!("vicki voice: {line}"));
    }
    if !ini_found {
        logring::text(format!("INI {} not found: all defaults", ini_path.display()));
    }
    for w in warnings {
        logring::text(w);
    }
    if !cfg.enabled {
        logring::text("VV disabled by ini");
        return 0;
    }
    logring::text(format!(
        "INI enabled=1 dry_run={} h1={} h2={} h4={} log_level={} log_reads={} verify={} partial={} verify_ranges={} splice_async={} watchdog_max_reswaps={} pack={} archive={} pack_load={} verify_pack_blob={} xapu_layout={}",
        cfg.dry_run as u8,
        cfg.hook_h1 as u8,
        cfg.hook_h2 as u8,
        cfg.hook_h4 as u8,
        cfg.log_level,
        cfg.log_reads as u8,
        cfg.verify as u8,
        cfg.partial as u8,
        cfg.verify_ranges as u8,
        cfg.splice_async as u8,
        cfg.watchdog_max_reswaps,
        resolve(&cfg.pack).display(),
        if cfg.archive.is_empty() { "auto".to_string() } else { cfg.archive.clone() },
        if cfg.pack_ram { "ram" } else { "map" },
        cfg.verify_pack_blob as u8,
        cfg.xapu_layout.map_or("none".to_string(), |(a, b)| format!("0x{a:x},0x{b:x}"))
    ));
    // Phase 0 log build: cutscene read logging (off unless cut_window is set).
    match cfg.cut_window {
        None => logring::text("CUT logging off (cut_window not set)"),
        Some((lo, hi)) => {
            let map = if cfg.cut_map.is_empty() {
                "none".to_string()
            } else {
                let p = resolve(&cfg.cut_map);
                match cutmap::load(&p) {
                    Ok(n) => format!("{} ({n} rows)", p.display()),
                    Err(e) => format!("{} FAILED: {e} (scene names off)", p.display()),
                }
            };
            logring::text(format!(
                "CUT logging ON (log only, gate on or off): story000 window [0x{lo:x}, 0x{hi:x}) cut_log={} map={map}; CUTSTATS every {} s",
                cfg.cut_log, cfg.summary_secs
            ));
        }
    }
    let _ = CFG.set(cfg);
    let cfg: &'static ini::Cfg = CFG.get().unwrap();

    // The game image is looked for at once (the archive path may come from it); the hooks go in
    // only after the pack, the guard and the range check have armed splicing (no hooks at all
    // when the state stays OFF: the game runs untouched).
    std::thread::spawn(|| {
        if let Some(found) = find_game_logged(300_000) {
            let _ = GAME_FOUND.set(found);
        }
        GAME_SEARCH_DONE.store(true, Release);
    });
    logring::text(match cfg.xapu_layout {
        None => "DECODER layout unknown; dump only".to_string(),
        Some((a, b)) => format!("DECODER layout ptr_off=0x{a:x} len_off=0x{b:x}"),
    });

    // The pack.
    let pack = load_pack(cfg);

    // The archives and the guard.
    let mut state = splice::OFF;
    let mut off_reason = String::new();
    let mut story_id = None;
    let mut audio_id = None;
    match archive_path(cfg.archive.as_str(), r"pack\story000\story000.rpf") {
        None => {
            logring::text("ARCHIVE FAIL story000 auto: no game folder (set archive= in the ini)");
            off_reason = "no archive path".into();
        }
        Some(path) => match open_archive(&path) {
            Err(e) => {
                logring::text(format!("ARCHIVE FAIL story000 {} error {e}", path.display()));
                off_reason = "archive open".into();
            }
            Ok((file, size, id)) => {
                logring::text(format!("ARCHIVE story000 {} size {size} fileid {id}", path.display()));
                story_id = Some(id);
                match &pack {
                    None => off_reason = "no pack".into(),
                    Some(p) => {
                        if size == p.header.archive_size {
                            logring::text(format!("GUARD story000 size ok {size}"));
                        }
                        let t0 = Instant::now();
                        let r = guard::check(p, size, cfg.dry_run, |o, b| read_full(&file, o, b));
                        match r {
                            Ok(s) => {
                                logring::text(format!("GUARD {n}/{n} CRC ok {} ms", t0.elapsed().as_millis(), n = p.guards.len()));
                                if cfg.verify_ranges {
                                    let t1 = Instant::now();
                                    match guard::check_ranges(p, |o, b| read_full(&file, o, b)) {
                                        Ok(bytes) => {
                                            logring::text(format!("RANGES {n}/{n} original CRC ok ({bytes} bytes) {} ms", t1.elapsed().as_millis(), n = p.ranges.len()));
                                            state = s;
                                        }
                                        Err(e) => {
                                            logring::text(e.log_line());
                                            off_reason = e.reason().into();
                                        }
                                    }
                                } else {
                                    logring::text("RANGES check off by ini (partial splices are not CRC-checked)");
                                    state = s;
                                }
                            }
                            Err(e) => {
                                logring::text(e.log_line());
                                off_reason = e.reason().into();
                            }
                        }
                    }
                }
            }
        },
    }
    match archive_path(cfg.audio_archive.as_str(), "audio.rpf") {
        None => logring::text("ARCHIVE FAIL audio auto: no game folder (audio stats off)"),
        Some(path) => match open_archive(&path) {
            Ok((_f, size, id)) => {
                logring::text(format!("ARCHIVE audio {} size {size} fileid {id}", path.display()));
                audio_id = Some(id);
            }
            Err(e) => logring::text(format!("ARCHIVE FAIL audio {} error {e} (audio stats off)", path.display())),
        },
    }

    let lines = pack.as_ref().map_or(0, |p| p.lines.len());
    let boxed = Box::new(Ctx {
        cfg: cfg.clone(),
        pack,
        story_id,
        audio_id,
        line_hits: (0..lines).map(|_| AtomicU32::new(0)).collect(),
        line_bits: (0..lines.div_ceil(64)).map(|_| AtomicU64::new(0)).collect(),
        dec_written: (0..lines * 3).map(|_| AtomicU32::new(0)).collect(),
    });
    STATE.store(state, Release);
    CTX.store(Box::into_raw(boxed), Release);
    logring::text(match state {
        splice::ARMED => "STATE ARMED".to_string(),
        splice::DRYRUN => "STATE DRYRUN".to_string(),
        _ => format!("STATE OFF: {off_reason}"),
    });

    // The hooks, only now and only when armed (or a dry run).
    let separate = separate_dll();
    if state == splice::OFF {
        logring::text("HOOKS not installed (state OFF): the game runs untouched");
    } else if let Some(name) = separate {
        let line = format!("HOOKS not installed: a separate {name} is loaded in this process (the built-in voice stays inert)");
        logring::text(line.clone());
        crate::log(&format!("vicki voice: {line}"));
    } else {
        if cfg.hook_h2 {
            hooks::install_h2();
        } else {
            logring::text("HOOK H2 off by ini");
        }
        if cfg.hook_h1 || cfg.hook_h4 {
            std::thread::spawn(move || game_and_slots(cfg));
        } else {
            logring::text("HOOK H1 off by ini");
            logring::text("HOOK H4 off by ini");
        }
    }

    // Summaries and totals.
    let c = ctx().unwrap();
    let mut next_summary = cfg.summary_secs;
    let mut next_total = cfg.total_secs;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let t = uptime();
        if t >= next_summary {
            next_summary = t + cfg.summary_secs;
            for l in stats::summary_lines(t) {
                logring::text(l);
            }
            if cfg.cut_window.is_some() {
                for l in stats::cut_lines(t) {
                    logring::text(l);
                }
            }
            for l in hooks::watchdog_lines() {
                logring::text(l);
            }
        }
        if t >= next_total {
            next_total = t + cfg.total_secs;
            logring::text(stats::total_line(t, distinct(c)));
        }
    }
}

fn load_pack(cfg: &ini::Cfg) -> Option<Pack> {
    let mut path = resolve(&cfg.pack);
    let t0 = Instant::now();
    // One-file build: with no pack file beside the DLL, use the pack carried inside the DLL.
    let inside = !path.exists() && SELF_PATH.get().is_some();
    if inside {
        path = SELF_PATH.get().unwrap().clone();
    }
    let loaded = if inside { win::embedded_pack(&path) } else { win::load_pack(&path, cfg.pack_ram) };
    let data = match loaded {
        Ok(d) => d,
        Err(e) => {
            logring::text(format!("PACK FAIL {} {e}", path.display()));
            return None;
        }
    };
    let p = match Pack::parse(data) {
        Ok(p) => p,
        Err(e) => {
            logring::text(format!("PACK FAIL {e}"));
            return None;
        }
    };
    if !cfg.pack_ram || inside {
        win::prefault(data);
    }
    let h = &p.header;
    if h.flags != 0 {
        logring::text(format!("PACK flags 0x{:x} has bits this version does not know; carrying on", h.flags));
    }
    logring::text(format!(
        "PACK {}{} v1.{} id {:08x} lines {} ranges {} guards {} probes {} blob {} bytes built {}Z load {} {} ms",
        path.display(),
        if inside { " (inside the DLL)" } else { "" },
        h.ver_minor,
        h.header_crc32,
        p.lines.len(),
        p.ranges.len(),
        p.guards.len(),
        p.probes.len(),
        h.blob_size,
        utc_text(h.build_time as u64),
        if cfg.pack_ram { "ram" } else { "map" },
        t0.elapsed().as_millis()
    ));
    if cfg.verify_pack_blob {
        if let Err(e) = p.check_blob() {
            logring::text(format!("PACK FAIL {e}"));
            return None;
        }
        logring::text("PACK blob crc ok");
    }
    Some(p)
}

/// `explicit` if set; else `<game dir>\<rel>`, the game dir taken from game-dir.txt beside the
/// host exe (VODKA writes it), or from the game image's mapped file name.
fn archive_path(explicit: &str, rel: &str) -> Option<PathBuf> {
    if !explicit.is_empty() {
        return Some(PathBuf::from(explicit));
    }
    game_dir().map(|d| d.join(rel))
}

/// The first line of a game-dir.txt, if it names a folder that exists.
fn dir_from_file(file: &Path) -> Option<PathBuf> {
    let t = std::fs::read_to_string(file).ok()?;
    let d = t.trim().trim_start_matches('\u{feff}').lines().next().unwrap_or("").trim();
    (!d.is_empty() && Path::new(d).is_dir()).then(|| PathBuf::from(d))
}

fn host_is_vodka(host: &Path) -> bool {
    host.file_name().is_some_and(|n| n.eq_ignore_ascii_case("vodka.exe"))
}

/// The game dir from files and the environment only (no waiting):
/// 1. game-dir.txt beside the host exe (VODKA writes it; as before, and the only step on VODKA);
/// 2. CNF / larp-more-better: the exe is `<root>\bin\larp*.exe` and game-dir.txt is in `<root>`;
/// 3. Darner: DARNER_GAME_DIR (its start .cmd sets it).
fn game_dir_from_files() -> Option<(PathBuf, &'static str)> {
    let host = win::module_path(std::ptr::null_mut());
    if let Some(d) = dir_from_file(&host.with_file_name("game-dir.txt")) {
        return Some((d, "game-dir.txt beside the host exe"));
    }
    if host_is_vodka(&host) {
        return None;
    }
    if let Some(bin) = host.parent().filter(|b| b.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin"))) {
        if let Some(d) = bin.parent().and_then(|root| dir_from_file(&root.join("game-dir.txt"))) {
            return Some((d, "game-dir.txt in the folder above bin"));
        }
    }
    if let Ok(v) = std::env::var("DARNER_GAME_DIR") {
        let d = v.trim().trim_matches('"');
        if !d.is_empty() && Path::new(d).is_dir() {
            return Some((PathBuf::from(d), "DARNER_GAME_DIR"));
        }
    }
    None
}

/// For Protagonist Swap's host line: the game dir the voice will use, and where it came from.
/// archive= in vicki-voice.ini wins (the installer writes it); else the file lookup above; else
/// it is taken from the game image once mapped (not known at this point).
pub(crate) fn game_dir_for_log() -> (Option<PathBuf>, &'static str) {
    if let Some(p) = crate::SELF_PATH.get() {
        if let Ok(t) = std::fs::read_to_string(p.with_file_name("vicki-voice.ini")) {
            let (c, _) = ini::parse(&t);
            if !c.archive.is_empty() {
                // <game>\pack\story000\story000.rpf -> <game>
                let a = PathBuf::from(&c.archive);
                return (a.ancestors().nth(3).map(Path::to_path_buf), "archive= in vicki-voice.ini");
            }
        }
    }
    match game_dir_from_files() {
        Some((d, from)) => (Some(d), from),
        None => (None, "from the game image once it is mapped"),
    }
}

/// Whether the host exe imports ntdll!NtReadFile (H2's slot). Without it the voice cannot splice.
pub(crate) fn host_imports_ntreadfile() -> bool {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let host = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    host != 0 && win::import_slot(host, "ntdll.dll", "NtReadFile").is_some()
}

/// The runtime settings that change how the game's files are read, when set (empty otherwise).
pub(crate) fn host_env_note() -> String {
    let mut s = String::new();
    for k in ["DARNER_DSTORAGE_IO", "LARP_DSTORAGE_CACHE_GB", "LARP_HOST_NAME"] {
        if let Ok(v) = std::env::var(k) {
            s.push_str(&format!("; {k}={v}"));
            if k == "DARNER_DSTORAGE_IO" && ["overlapped", "direct", "windows"].iter().any(|m| v.trim().eq_ignore_ascii_case(m)) {
                s.push_str(" (WARNING: the voice's read hook misses these reads; use handles)");
            }
        }
    }
    s
}

fn game_dir() -> Option<PathBuf> {
    let host = win::module_path(std::ptr::null_mut());
    if let Some((d, _)) = game_dir_from_files() {
        return Some(d);
    }
    // Wait up to a minute for the game image, then ask for its mapped file.
    for _ in 0..240 {
        if GAME_BASE.load(Relaxed) != 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let base = GAME_BASE.load(Relaxed);
    if base == 0 {
        return None;
    }
    let image = mapped_path(base)?;
    // larp keeps a copy of the image under cache\images\larp-image-*: that is not the game folder.
    if !host_is_vodka(&host) && image.to_string_lossy().to_ascii_lowercase().contains("\\cache\\images\\larp-image-") {
        return None;
    }
    image.parent().map(Path::to_path_buf)
}

/// The DOS path of the file mapped at `addr`, if it is a mapped file.
fn mapped_path(addr: usize) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let n = unsafe { K32GetMappedFileNameW(GetCurrentProcess(), addr as *const c_void, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 {
        return None;
    }
    let dev = String::from_utf16_lossy(&buf[..n]);
    for letter in b'A'..=b'Z' {
        let drive = format!("{}:", letter as char);
        let w = win::wide(&drive);
        let mut target = [0u16; 512];
        let m = unsafe { QueryDosDeviceW(w.as_ptr(), target.as_mut_ptr(), target.len() as u32) } as usize;
        if m == 0 {
            continue;
        }
        let end = target[..m].iter().position(|&c| c == 0).unwrap_or(m);
        let t = String::from_utf16_lossy(&target[..end]);
        if !t.is_empty() && dev.len() > t.len() && dev[..t.len()].eq_ignore_ascii_case(&t) && dev.as_bytes()[t.len()] == b'\\' {
            return Some(PathBuf::from(format!("{drive}{}", &dev[t.len()..])));
        }
    }
    None
}

/// Our own read-only handle (sharing read, write and delete, random access), its size and its
/// identity.
fn open_archive(path: &Path) -> Result<(std::fs::File, u64, FileId), String> {
    const FILE_FLAG_RANDOM_ACCESS: u32 = 0x1000_0000;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(7)
        .custom_flags(FILE_FLAG_RANDOM_ACCESS)
        .open(path)
        .map_err(|e| e.raw_os_error().map_or(e.to_string(), |c| c.to_string()))?;
    let size = f.metadata().map_err(|e| e.to_string())?.len();
    let id = win::file_id(f.as_raw_handle()).map_err(|e| format!("{e} (FileIdInfo)"))?;
    Ok((f, size, id))
}

/// Reads exactly `buf.len()` bytes at `off` (OVERLAPPED offset, our own handle).
fn read_full(f: &std::fs::File, off: u64, buf: &mut [u8]) -> Result<(), String> {
    let mut done = 0;
    while done < buf.len() {
        match f.seek_read(&mut buf[done..], off + done as u64) {
            Ok(0) => return Err("short read".into()),
            Ok(n) => done += n,
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

/// Waits for the finder thread, then H1/H4 (slot fill, settle, swap, watchdog). The slot wait
/// (h1_wait_ms) counts from now: the pack and the checks may have taken a while.
fn game_and_slots(cfg: &'static ini::Cfg) {
    loop {
        if let Some(&(game, _)) = GAME_FOUND.get() {
            // PRIVATE build: a separate vicki-voice.dll that came in meanwhile wins.
            if let Some(name) = separate_dll() {
                let line = format!("HOOK H1/H4 not installed: a separate {name} is loaded in this process");
                logring::text(line.clone());
                crate::log(&format!("vicki voice: {line}"));
                return;
            }
            hooks::slot_thread(cfg, game, Instant::now());
            return;
        }
        if GAME_SEARCH_DONE.load(Acquire) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Looks for the game image every 0.25 s; logs the GAME line.
fn find_game_logged(limit_ms: u64) -> Option<(usize, Instant)> {
    let t0 = Instant::now();
    loop {
        if let Some(base) = unsafe { find_game() } {
            GAME_BASE.store(base, Relaxed);
            let image = mapped_path(base).map_or("unknown (not a mapped file)".to_string(), |p| p.display().to_string());
            logring::text(format!("GAME base 0x{base:x} image {image} found after {} ms", START.get().map_or(0, |s| s.elapsed().as_millis())));
            return Some((base, Instant::now()));
        }
        if t0.elapsed().as_millis() as u64 >= limit_ms {
            logring::text(format!("GAME NOT found within {} s (another game version?): H1/H4 not installed", limit_ms / 1000));
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Walks this process's memory for a mapped image whose PE header is the game's (as in
/// vicki-jumpsuit), told from a copy of the file by code at known places.
unsafe fn find_game() -> Option<usize> {
    let mut addr = 0x10000usize;
    let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
    while addr < 0x7FFF_FFFF_0000 {
        if VirtualQuery(addr as *const c_void, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) == 0 {
            break;
        }
        let base = info.BaseAddress as usize;
        let size = info.RegionSize;
        if info.State == MEM_COMMIT && info.Protect & (PAGE_NOACCESS | PAGE_GUARD) == 0 && size >= 0x1000 && is_game_header(base) && is_mapped_image(base) {
            return Some(base);
        }
        let next = base.saturating_add(size);
        if next <= addr {
            break;
        }
        addr = next;
    }
    None
}

fn is_game_header(base: usize) -> bool {
    let mut h = [0u8; 0x400];
    if !win::bytes(base, &mut h) || &h[..2] != b"MZ" {
        return false;
    }
    let pe = u32::from_le_bytes([h[0x3c], h[0x3d], h[0x3e], h[0x3f]]) as usize;
    if pe + 24 + 60 > h.len() || &h[pe..pe + 4] != b"PE\0\0" {
        return false;
    }
    let u16_at = |o: usize| u16::from_le_bytes([h[o], h[o + 1]]);
    let u32_at = |o: usize| u32::from_le_bytes([h[o], h[o + 1], h[o + 2], h[o + 3]]);
    u16_at(pe + 4) == GAME_MACHINE && u32_at(pe + 8) == GAME_TIMESTAMP && u32_at(pe + 24 + 56) == GAME_SIZE_OF_IMAGE
}

fn is_mapped_image(base: usize) -> bool {
    SIGS.iter().any(|(rva, sig)| {
        let mut b = [0u8; 32];
        let b = &mut b[..sig.len()];
        win::bytes(base + rva, b) && b == *sig
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn utc_text_known_dates() {
        assert_eq!(super::utc_text(0), "1970-01-01 00:00:00");
        assert_eq!(super::utc_text(951_782_400), "2000-02-29 00:00:00");
        assert_eq!(super::utc_text(1_765_584_000), "2025-12-13 00:00:00");
    }

    /// The startup sequence on the real files, as the worker runs it: the DLL's own loader and
    /// parser (incl. the builder-parity checks) on the real pack, the guard, and the full range
    /// check (every range's original CRC) on the real story000.rpf, read-only. Ignored by
    /// default (reads ~550 MB): `cargo test --release --offline real_startup_checks -- --ignored
    /// --nocapture`; env VV_PACK overrides the pack path.
    #[test]
    #[ignore]
    fn real_startup_checks() {
        let pack = std::env::var("VV_PACK").unwrap_or_else(|_| r"C:\VIctory\research\voice\inject\out\vicki-voice.pack".into());
        let rpf = std::path::Path::new(r"C:\VIctory\Game files\GTA6.Xbox.v1.0.2.1\pack\story000\story000.rpf");
        let t0 = std::time::Instant::now();
        let data = crate::voice::win::load_pack(std::path::Path::new(&pack), false).expect("load_pack");
        let p = crate::voice::pack::Pack::parse(data).expect("parse (incl. parity checks)");
        p.check_blob().expect("blob crc");
        eprintln!("PACK {pack} id {:08x} lines {} ranges {} parsed+blob crc in {} ms", p.header.header_crc32, p.lines.len(), p.ranges.len(), t0.elapsed().as_millis());
        let (f, size, id) = super::open_archive(rpf).expect("open");
        let t1 = std::time::Instant::now();
        let st = crate::voice::guard::check(&p, size, false, |o, b| super::read_full(&f, o, b)).unwrap_or_else(|e| panic!("{}", e.log_line()));
        assert_eq!(st, crate::voice::splice::ARMED);
        eprintln!("GUARD {n}/{n} ok in {} ms (fileid {id})", t1.elapsed().as_millis(), n = p.guards.len());
        let t2 = std::time::Instant::now();
        let bytes = crate::voice::guard::check_ranges(&p, |o, b| super::read_full(&f, o, b)).unwrap_or_else(|e| panic!("{}", e.log_line()));
        eprintln!("RANGES {n}/{n} original CRC ok ({bytes} bytes) in {} ms", t2.elapsed().as_millis(), n = p.ranges.len());
    }

    /// The guard's own handle on the real story000.rpf (read-only, sharing read/write/delete):
    /// size and identity, and one 4 KiB read at offset 0. Skipped when the file is not there.
    #[test]
    fn real_archive_open_read_only() {
        let p = std::path::Path::new(r"C:\VIctory\Game files\GTA6.Xbox.v1.0.2.1\pack\story000\story000.rpf");
        if !p.exists() {
            eprintln!("skipped: story000.rpf not found");
            return;
        }
        let (f, size, id) = super::open_archive(p).expect("open");
        assert_eq!(size, 20_022_508_672);
        let mut b = vec![0u8; 4096];
        super::read_full(&f, 0, &mut b).expect("read");
        eprintln!("story000.rpf size {size} fileid {id} crc32[0,4096) 0x{:08x}", crate::voice::crc::crc32(&b));
    }
}
