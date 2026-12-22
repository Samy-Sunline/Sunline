//! The Protagonist Swap mod, a standalone DLL (grown out of the Vicky mod): it loads into the
//! runtime (Darner, larp/CNF or VODKA), finds the game's image in memory, places its hooks ("a lead
//! wears", `wears`), reads its settings from `protagonist-swap.ini` (`settings`), and has a
//! menu on F5 (`ui`, with `iat` hiding its keys from the game while it is open, `grid` for the
//! picker's layout, and `pics`, `ttdb` and `bc7` for the characters' pictures). `datapatch`
//! (the Vicky mod's two outfit-data changes in memory) is kept but not used.
//!
//! Two ways in:
//! - as `winmm.dll` beside the runtime's exe (both darner.exe and larp.exe import winmm.dll):
//!   every winmm export is passed on to Windows' own winmm.dll (`exports`);
//! - from Darner's or VODKA's `mods` folder (any name): the exports are then unused.
//!
//! The log is `protagonist-swap.log` beside this DLL.

#![allow(non_snake_case, static_mut_refs, clippy::missing_safety_doc)]

mod bc7;
#[allow(dead_code)]
mod datapatch;
mod exports;
mod grid;
mod hook;
mod iat;
mod mem;
mod pics;
mod profile;
mod registry;
mod roster;
mod settings;
mod ttdb;
mod ui;
/// PRIVATE build: vicki-voice built in (Vicki's own voice on Lucia's lines while she plays as Vicki).
mod voice;
mod watch;
mod wears;

/// Pictures of the menu for looking at, made by its own drawing code (tests only).
#[cfg(test)]
mod shots;

use std::ffi::c_void;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{HMODULE, SYSTEMTIME, TRUE};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::LibraryLoader::{
    DisableThreadLibraryCalls, GetModuleFileNameW, GetProcAddress, LoadLibraryW,
};
use windows_sys::Win32::System::Memory::{
    MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
};
use windows_sys::Win32::System::SystemInformation::{GetLocalTime, GetSystemDirectoryW};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_sys::Win32::System::Threading::{CreateThread, GetCurrentProcess, GetCurrentProcessId};


const VERSION: &str = "alpha 2.5.1 (Sunline, without the voice)";

/// Sunline: whether the built-in voice may start.
pub(crate) const VOICE_IN: bool = false;

/// The hosts the built-in voice starts on. The installer (install.ps1) looks for this exact text
/// in the DLL's bytes before it installs on a host other than VODKA; it is written into the
/// voice's start line below, so it stays in the binary.
const VOICE_HOSTS: &str = "vicki voice hosts: vodka larp darner";

/// The runtime this DLL runs in, by the host exe's file name: `vodka.exe`, `larp*.exe` (CNF /
/// LarpCity, larp-more-better incl. larp-znver5 / larp-alderlake) or `darner*.exe`.
fn host_kind(host: &std::path::Path) -> Option<&'static str> {
    let name = host.file_name()?.to_string_lossy().to_ascii_lowercase();
    if !name.ends_with(".exe") {
        None
    } else if name == "vodka.exe" {
        Some("vodka")
    } else if name.starts_with("larp") {
        Some("larp")
    } else if name.starts_with("darner") {
        Some("darner")
    } else {
        None
    }
}

/// The game this is for: game_scarlett_master.exe of the Xbox version 1.0.2.1, by its PE header.
const GAME_MACHINE: u16 = 0x8664;
const GAME_TIMESTAMP: u32 = 0x6AF7_83D4;
const GAME_SIZE_OF_IMAGE: u32 = 0x0B06_D000;

/// This DLL's own path, and how it came in.
pub(crate) static SELF_PATH: OnceLock<PathBuf> = OnceLock::new();
static mut AS_PROXY: bool = false;

#[no_mangle]
pub unsafe extern "system" fn DllMain(module: HMODULE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        DisableThreadLibraryCalls(module);
        let path = module_path(module);
        let as_proxy = path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("winmm.dll"));
        let _ = SELF_PATH.set(path);
        AS_PROXY = as_proxy;
        if as_proxy {
            // The host calls winmm (timeBeginPeriod) before any thread of ours runs: the real
            // functions must be in place now. Windows' winmm.dll needs nothing unusual to load.
            bind_real();
        }
        // The thread starts once the loader lock is released.
        CreateThread(std::ptr::null(), 0, Some(worker), std::ptr::null(), 0, std::ptr::null_mut());
    }
    TRUE
}

/// Fills `VS_SLOTS` from Windows' own winmm.dll, by full path (so not this DLL again).
unsafe fn bind_real() {
    let mut dir = [0u16; 260];
    let n = GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32) as usize;
    if n == 0 || n >= dir.len() {
        return;
    }
    let mut path: Vec<u16> = dir[..n].to_vec();
    path.extend("\\winmm.dll".encode_utf16());
    path.push(0);
    let real = LoadLibraryW(path.as_ptr());
    if real.is_null() {
        return;
    }
    for (i, (name, ordinal)) in exports::EXPORTS.iter().enumerate() {
        let proc = if name.is_empty() {
            GetProcAddress(real, *ordinal as usize as *const u8)
        } else {
            let mut z = name.as_bytes().to_vec();
            z.push(0);
            GetProcAddress(real, z.as_ptr())
        };
        exports::VS_SLOTS[i] = proc.map_or(0, |f| f as usize);
    }
}

fn module_path(module: HMODULE) -> PathBuf {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())]))
}

/// One line at a time: the game's thread and the menu's both write.
static LOG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn log(line: &str) {
    let Some(path) = SELF_PATH.get() else { return };
    let file = path.with_file_name("protagonist-swap.log");
    let _held = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}  {line}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
        );
    }
}

unsafe extern "system" fn worker(_: *mut c_void) -> u32 {
    let host = module_path(std::ptr::null_mut());
    // PRIVATE build: the built-in vicki-voice starts first, as vicki-voice.dll's own worker did
    // right after its attach (its own thread: reads vicki-voice.ini, loads the pack, checks the
    // archive; its hooks stay inert until the settings below open the gate). Its read hook (H2)
    // is the host exe's own import of ntdll!NtReadFile, which VODKA, larp (CNF, larp-more-better)
    // and Darner all read the game's files through. VODKA: from its mods folder only (as in the
    // build proven on 0.7.3). larp* and darner*: from a mods folder or as winmm.dll. On every host
    // the exe must import NtReadFile, or the voice is not started.
    let kind = host_kind(&host);
    let has_ntreadfile = voice::host_imports_ntreadfile();
    let voice_why_not: Option<String> = match kind {
        // Sunline: the voice part stays off (no voice pack is shipped, no hook of its is placed).
        _ if !VOICE_IN => Some("not in Sunline's build".to_string()),
        None => Some(format!("host exe {} is not vodka.exe, larp*.exe or darner*.exe", host.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()))),
        Some("vodka") if AS_PROXY => Some("vodka.exe with this DLL as winmm.dll (VODKA: use its mods folder)".to_string()),
        Some(_) if !has_ntreadfile => Some("the host exe does not import ntdll!NtReadFile (the voice's read hook)".to_string()),
        Some(_) => None,
    };
    let voice_host = voice_why_not.is_none();
    if voice_host {
        if let Some(path) = SELF_PATH.get() {
            voice::start(path.clone());
        }
    }
    let how = if AS_PROXY {
        let bound = exports::VS_SLOTS.iter().filter(|&&s| s != 0).count();
        format!("as winmm.dll ({bound} of {} winmm functions passed on)", exports::COUNT)
    } else {
        "from a mods folder".to_string()
    };
    // The log starts anew once it has grown past 4 MB.
    if let Some(path) = SELF_PATH.get() {
        let file = path.with_file_name("protagonist-swap.log");
        if std::fs::metadata(&file).is_ok_and(|m| m.len() > 4 * 1024 * 1024) {
            let _ = std::fs::remove_file(&file);
        }
    }
    log(&format!(
        "Protagonist Swap {VERSION} loaded {how}; host {} (pid {})",
        host.display(),
        GetCurrentProcessId()
    ));
    // One line that says where this runs and which game folder the voice will use.
    let (game_dir, game_dir_from) = voice::game_dir_for_log();
    log(&format!(
        "host: {} ({}, {}); game dir: {} ({game_dir_from}){}",
        kind.unwrap_or("unknown"),
        host.file_name().map_or(String::new(), |n| n.to_string_lossy().into_owned()),
        if AS_PROXY { "as winmm.dll" } else { "from a mods folder" },
        game_dir.as_ref().map_or("not known yet".to_string(), |d| d.display().to_string()),
        voice::host_env_note()
    ));
    if voice_host {
        log(&format!(
            "vicki voice: built in and started on {} ({VOICE_HOSTS}; vicki-voice.ini/.pack/.log beside this DLL); gate OFF until the swap's hooks are in and the settings are read{}",
            kind.unwrap_or("?"),
            match voice::separate_dll() {
                Some(name) => format!("; a separate {name} is loaded: the built-in voice will place NO hooks"),
                None => String::new(),
            }
        ));
    } else {
        log(&format!(
            "vicki voice: not started: {} ({VOICE_HOSTS})",
            voice_why_not.unwrap_or_default()
        ));
    }

    // The game's image: looked for every 0.25 s for up to five minutes (the runtime maps it
    // some time after the start).
    let mut game = 0usize;
    for _ in 0..1200 {
        if let Some(base) = find_game() {
            game = base;
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if game == 0 {
        log("game NOT found within five minutes (another game version?): the mod stays off");
        return 0;
    }
    log(&format!("game found at 0x{game:X} (game_scarlett_master.exe 1.0.2.1)"));
    if let Some(line) = settings::reload() {
        log(&line);
    }

    // The hooks: once the code at every hook's place has been as this build has it for 3 s
    // (the runtime may still be setting the code up right after the image appears).
    let mut steady = 0;
    let mut installed = false;
    for _ in 0..1200 {
        steady = if wears::code_ready(game) { steady + 1 } else { 0 };
        if steady >= 12 {
            match wears::install(game) {
                Ok(()) => {
                    installed = true;
                    // Only now may the voice's gate open (the swap is really in).
                    settings::set_swap_active();
                }
                Err(e) => log(&format!("the hooks were NOT placed, the mod stays off: {e}")),
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if !installed && steady < 12 {
        log("the game's code never looked as this build has it: the mod stays off");
    }

    // Vicki's outfit data in memory (`datapatch`): off in this release. Searching the game's
    // memory took over a minute and changed only copies the game does not dress her from (seen
    // on 2026-12-05); look 14's plain skin comes as its own look 15, by the game's composer, in
    // a later version.
    // The menu (F5), with the menu's keys hidden from the game while it is open.
    if installed {
        log(&iat::install());
        std::thread::spawn(ui::run);
    }

    // From now on: the settings file, read again every second.
    loop {
        if let Some(line) = settings::reload() {
            log(&line);
        }
        // Test 22: what "body: theirs" lent to a character's record goes back after a few seconds.
        wears::body_give_back(None, true);
        // Alpha 2.4 test: the wardrobe profiles are read in once and written here, off the game's thread.
        profile::worker_tick();
        std::thread::sleep(Duration::from_secs(1));
    }
}
/// Walks this process's memory for the start of a mapped image whose PE header is the game's.
/// Headers are read with ReadProcessMemory, so a page that goes away meanwhile is only a failed
/// read.
unsafe fn find_game() -> Option<usize> {
    let process = GetCurrentProcess();
    let mut addr = 0x10000usize;
    let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
    while addr < 0x7FFF_FFFF_0000 {
        if VirtualQuery(addr as *const c_void, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) == 0 {
            break;
        }
        let base = info.BaseAddress as usize;
        let size = info.RegionSize;
        // Not only allocation starts: a runtime may map the image inside a larger reservation.
        if info.State == MEM_COMMIT
            && info.Protect & (PAGE_NOACCESS | PAGE_GUARD) == 0
            && size >= 0x1000
            && is_game_header(process, base)
            // A copy of the file (Darner keeps one) has the same header: only the mapped image
            // has this build's code at the hooks' places.
            && wears::code_ready(base)
        {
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

unsafe fn is_game_header(process: *mut c_void, base: usize) -> bool {
    let mut h = [0u8; 0x400];
    let mut read = 0usize;
    if ReadProcessMemory(process, base as *const c_void, h.as_mut_ptr().cast(), h.len(), &mut read) == 0
        || read != h.len()
    {
        return false;
    }
    if &h[..2] != b"MZ" {
        return false;
    }
    let pe = u32::from_le_bytes([h[0x3c], h[0x3d], h[0x3e], h[0x3f]]) as usize;
    if pe + 24 + 60 > h.len() || &h[pe..pe + 4] != b"PE\0\0" {
        return false;
    }
    let u16_at = |o: usize| u16::from_le_bytes([h[o], h[o + 1]]);
    let u32_at = |o: usize| u32::from_le_bytes([h[o], h[o + 1], h[o + 2], h[o + 3]]);
    u16_at(pe + 4) == GAME_MACHINE
        && u32_at(pe + 8) == GAME_TIMESTAMP
        // At least the game's size: a section added at the end (the Arabic translation's `.arabic`)
        // makes it bigger and moves nothing; the code at the hooks' places is checked anyway.
        && u32_at(pe + 24 + 56) >= GAME_SIZE_OF_IMAGE
}
