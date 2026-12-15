//! mandy-voice: a work-in-progress voice-replacement DLL for GTA VI 1.0.2.1 under vodka/LARP.
//!
//! Today this is the compatibility and instrumentation layer: it finds the mapped game image,
//! verifies the build, reads `mandy-voice.ini`, loads a stub voice map, optionally patches the
//! game's import table to observe (and capture) its audio archive reads, and optionally installs
//! one no-op code hook to prove the callhook path. It does not replace voice audio yet; see
//! `docs/design.md` in the mod folder for the seam that will.
//!
//! Load it from `vodka-win64\mods` (any name ending .dll/.asi), or beside `larp.exe` as
//! `winmm.dll` if you also want the proxy route. Its log and ini live beside the DLL.
//!
//! GPL-3.0-or-later. The hook technique is adapted from Mandy Love (GPL-3.0-or-later); see
//! `LICENSES.md`.

#![allow(non_snake_case, clippy::missing_safety_doc)]

mod filehook;
mod hook;
mod ini;
mod kernel_hook;
mod mem;
mod voice_map;

use std::ffi::c_void;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HMODULE, SYSTEMTIME, TRUE};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleFileNameW, GetModuleHandleW};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_GUARD, PAGE_NOACCESS,
    VirtualProtect, VirtualQuery,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;
use windows_sys::Win32::System::Threading::{CreateMutexW, CreateThread, GetCurrentProcess, GetCurrentProcessId};

const VERSION: &str = "0.1.0-redirect";

/// The game this is for: game_scarlett_master.exe of the Xbox version 1.0.2.1, by its PE header.
const GAME_MACHINE: u16 = 0x8664;
const GAME_TIMESTAMP: u32 = 0x6AF7_83D4;
const GAME_SIZE_OF_IMAGE: u32 = 0x0B06_D000;

/// The archive signature switch in build 1.0.2.1: `mov al,[rdx+8]; test al,1; sete dl; jmp`.
const SIGNATURE_PATTERN: [u8; 9] = [0x8A, 0x42, 0x08, 0xA8, 0x01, 0x0F, 0x94, 0xC2, 0xE9];
const SIGNATURE_RVA: usize = 0x008E_C200;
const SIGNATURE_REPLACEMENT: [u8; 3] = [0x30, 0xD2, 0x90]; // xor dl,dl; nop

/// The "Corrupted or truncated .rpf archive" assertion in build 1.0.2.1: an RPF block lookup
/// returned the not-found sentinel `0x003fffff`, and the check ends in `...; jnz +1; int3`.
/// vicerpf-written archives are structurally valid but smaller than the original, which trips
/// this check; the int3 is diagnostic, so NOP it to keep going. Each entry gives the RVA of the
/// int3, the bytes that must immediately precede it (verified before writing), and their length.
const RPF_ASSERTS: &[(&str, usize, &[u8])] = &[
    // mov eax,[rdi]; not eax; test eax,0x3fffff; jnz +1; int3  (the site in our crash log)
    ("rpf block lookup", 0x029D_EFB1, &[0x8B, 0x07, 0xF7, 0xD0, 0xA9, 0xFF, 0xFF, 0x3F, 0x00, 0x75, 0x01]),
    // test al,al; jnz +1; int3  (the boot-time variant LARP maps to the same cause)
    ("rpf boot check", 0x01CE_6E13, &[0x84, 0xC0, 0x75, 0x01]),
];
const RPF_ASSERT_REPLACEMENT: [u8; 1] = [0x90]; // nop

/// The game's AWC reader, `0x1401107C0` (vicerpf's FORMAT.md), starts with this prologue. It is
/// used to tell the mapped image from a plain copy of the file in the loader's memory.
const AWC_READER: usize = 0x0011_07C0;
const AWC_READER_PROLOGUE: [u8; 10] = [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x20];

/// The demo hook: the game's every-frame `call +0xc4ce10` at `+0x21f1fe4` (Mandy Love's
/// `EVERY_FRAME_SITE`). Redirected to a thunk that only counts calls.
const EVERY_FRAME_SITE: usize = 0x021F_1FE4;
const EVERY_FRAME_TARGET: usize = 0x00C4_CE10;

pub(crate) static SELF_PATH: OnceLock<PathBuf> = OnceLock::new();

#[no_mangle]
pub unsafe extern "system" fn DllMain(module: HMODULE, reason: u32, _reserved: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH {
        // SAFETY: the loader calls this with a module handle of ours.
        unsafe { DisableThreadLibraryCalls(module) };
        let path = module_path(module);
        let _ = SELF_PATH.set(path);
        // One copy per process: two mods folders, a proxy and a plugin, say.
        let name: Vec<u16> = format!("Local\\MandyVoice-{}", unsafe { GetCurrentProcessId() })
            .encode_utf16()
            .chain([0])
            .collect();
        // SAFETY: a named mutex of ours; the name lives for the call.
        let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if !mutex.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            log("another copy of mandy-voice is already running in this game: this one stays off");
            return TRUE;
        }
        // The thread starts once the loader lock is released.
        // SAFETY: our function and no argument.
        unsafe { CreateThread(std::ptr::null(), 0, Some(worker), std::ptr::null(), 0, std::ptr::null_mut()) };
    }
    TRUE
}

/// Diagnostic export: walk the host module's import table and log which file APIs it has, so the
/// probe's PE walk can be checked without the game running. Returns the number of imports seen.
#[no_mangle]
pub extern "system" fn mandy_voice_selftest() -> u32 {
    mandy_voice_selftest_at(unsafe { GetModuleHandleW(std::ptr::null()) } as usize)
}

/// Diagnostic export for a specific mapped module (see [`mandy_voice_selftest`]).
#[no_mangle]
pub extern "system" fn mandy_voice_selftest_at(base: usize) -> u32 {
    match filehook::describe_imports(base) {
        Ok(n) => {
            log(&format!("selftest: parsed {n} imports of the module at {base:#x}"));
            n as u32
        }
        Err(e) => {
            log(&format!("selftest: {e}"));
            0
        }
    }
}

/// Diagnostic export: install the file hooks on an arbitrary mapped module (the probe's own
/// integration test). Returns the number of slots that held our thunk right after install.
#[no_mangle]
pub extern "system" fn mandy_voice_test_install(base: usize, size: usize) -> u32 {
    match filehook::install(base, size) {
        Ok(()) => {
            log(&format!("test: file hooks installed on the module at {base:#x}"));
            filehook::verify_slots() as u32
        }
        Err(e) => {
            log(&format!("test: install failed: {e}"));
            0
        }
    }
}

/// Diagnostic export: how many installed IAT slots still hold our thunk.
#[no_mangle]
pub extern "system" fn mandy_voice_test_verify() -> u32 {
    filehook::verify_slots() as u32
}

pub(crate) fn dll_dir() -> PathBuf {
    SELF_PATH
        .get()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn module_path(module: HMODULE) -> PathBuf {
    let mut buf = [0u16; 1024];
    // SAFETY: a buffer of ours and the module handle the loader gave us.
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())]))
}

/// One line at a time: the game's threads and ours both write.
static LOG_LOCK: Mutex<()> = Mutex::new(());

pub(crate) fn log(line: &str) {
    let Some(path) = SELF_PATH.get() else { return };
    let file = path.with_file_name("mandy-voice.log");
    let _held = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    // SAFETY: a SYSTEMTIME of ours.
    unsafe { GetLocalTime(&mut t) };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}  {line}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
        );
    }
}

static PROBE_CALLS: AtomicU64 = AtomicU64::new(0);

unsafe extern "C" fn probe_before(_: *mut hook::Regs) {
    let n = PROBE_CALLS.fetch_add(1, Relaxed);
    if n == 0 {
        log("probe: the every-frame call hook ran (no-op)");
    }
}

fn install_probe(base: usize) -> Result<(), String> {
    let patch = hook::redirect_call(
        base + EVERY_FRAME_SITE,
        base + EVERY_FRAME_TARGET,
        probe_before,
        false,
        "probe: every-frame call",
    )?;
    hook::write_live(&[patch])
}

unsafe extern "system" fn worker(_: *mut c_void) -> u32 {
    let host = module_path(std::ptr::null_mut());
    log(&format!(
        "mandy-voice {VERSION} loaded into {} (pid {})",
        host.display(),
        unsafe { GetCurrentProcessId() }
    ));
    log("redirect build: it patches the archive signature check and redirects rebuilt files under rpf");
    let loader = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    if let Some((stamp, size)) = pe_facts(loader) {
        log(&format!("loader: base {loader:#x}, PE stamp {stamp:#010x}, image {size:#x}"));
    }
    // The ini exists (and is read) even while the game image is not mapped yet.
    let _ = ini::reload();
    log(&ini::summary());
    // The log starts anew once it has grown past 4 MB.
    if let Some(path) = SELF_PATH.get() {
        let file = path.with_file_name("mandy-voice.log");
        if std::fs::metadata(&file).is_ok_and(|m| m.len() > 4 * 1024 * 1024) {
            let _ = std::fs::remove_file(&file);
        }
    }

    // The game's image: looked for every 0.25 s for up to five minutes (the runtime maps it
    // some time after the start).
    let mut game = 0usize;
    for _ in 0..1200 {
        if let Some(base) = unsafe { find_game() } {
            game = base;
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if game == 0 {
        log("game NOT found within five minutes (another game version?): the mod stays off");
        return 0;
    }
    log(&format!("game found at {game:#x} (game_scarlett_master.exe 1.0.2.1)"));

    // Patch the signature check before LARP mounts any archive. The worker polls for the image,
    // so this runs as soon as it is mapped; the log records the address, then the periodic loop
    // below verifies it is still applied (LARP copies code pages during setup).
    if ini::signature_patch() {
        patch_signature(game);
    } else {
        log("signature patch off (set signature_patch = 1 in mandy-voice.ini and restart)");
    }
    if ini::rpf_assert_patch() {
        patch_rpf_assert(game);
    } else {
        log("rpf assertion patch off (set rpf_assert_patch = 1 in mandy-voice.ini and restart)");
    }

    if let Some(line) = ini::reload() {
        log(&line);
    }
    match voice_map::load(&ini::voice_map_path()) {
        Some((n, skipped)) => log(&format!(
            "voice map: {n} entries from {} ({skipped} lines skipped)",
            ini::voice_map_path().display()
        )),
        None => log(&format!(
            "voice map: {} not found; the map is empty",
            ini::voice_map_path().display()
        )),
    }

    // Initialize the rebuilt-file map before the kernel hook; filehook::install also does this,
    // but the kernel hook must work even when IAT hooking is disabled.
    filehook::setup_redirects();
    // HLE's DirectStorage resolves kernel32!CreateFileW by address, bypassing the game's IAT.
    // Install once from this worker (never under DllMain's loader lock), after the redirect map
    // exists; the module uses an AtomicBool so the polling loop below never re-installs it.
    kernel_hook::install();

    if ini::enabled() && ini::hook_files() {
        match filehook::install(game, GAME_SIZE_OF_IMAGE as usize) {
            Ok(()) => {
                log("file hook installed (enabled in the ini)");
                // A loader may bind the imports just after the image appears; check again.
                std::thread::sleep(Duration::from_millis(1500));
                let kept = filehook::verify_slots();
                if kept < 5 {
                    let fixed = filehook::repatch_slots();
                    log(&format!(
                        "file hook: {kept} of 5 slots still ours after 1.5 s; {fixed} re-patched"
                    ));
                }
            }
            Err(e) => log(&format!("file hook NOT installed: {e}")),
        }
    } else {
        log("file hook off (set hook_files = 1 in mandy-voice.ini and restart to observe reads)");
    }

    if ini::enabled() && ini::probe() {
        match install_probe(game) {
            Ok(()) => log("probe hook installed"),
            Err(e) => log(&format!("probe hook NOT installed: {e}")),
        }
    } else {
        log("probe hook off (set probe = 1 in mandy-voice.ini and restart to prove the callhook path)");
    }

    // From now on: the settings file and the voice map, read again every second. Re-check the
    // signature patch and the file hooks: LARP binds the title's imports after mapping it and may
    // write over early IAT slots and code patches while it finishes.
    let mut sig_ok = false;
    loop {
        if let Some(line) = ini::reload() {
            log(&line);
        }
        if let Some(line) = voice_map::reload_if_changed(&ini::voice_map_path()) {
            log(&line);
        }
        if ini::signature_patch() {
            let still = signature_patched(game);
            if still != sig_ok {
                if still {
                    log("signature patch re-applied after a loader rewrite");
                } else {
                    log("signature patch disappeared (loader rewrote the code page); re-applying");
                }
            }
            if !still {
                patch_signature(game);
            }
            sig_ok = signature_patched(game);
        }
        if ini::rpf_assert_patch() {
            // Idempotent: only writes when the int3 is back (loader rewrote the code page).
            patch_rpf_assert(game);
        }
        if ini::kernel_hook() {
            // The detour cannot call log() (CreateFileW recursion), so report its counters here.
            let (opens, redirects) = kernel_hook::counts();
            if redirects > 0 || opens > 0 {
                log(&format!(
                    "kernel32 hook: {} opens seen, {} redirected to rebuilt RPF",
                    opens, redirects
                ));
            }
        }
        if ini::enabled() && ini::hook_files() {
            // If the first install lost the race with LARP's bind_imports (slots still held
            // unbound hint/name RVAs), install again now that the real addresses are bound.
            if filehook::slot_count() < 5 {
                match filehook::install(game, GAME_SIZE_OF_IMAGE as usize) {
                    Ok(()) => log("file hook: installed on a later retry (LARP had not bound imports)"),
                    Err(_) => {} // slots still unbound; try again next second
                }
            }
            let kept = filehook::verify_slots();
            if kept < filehook::slot_count() && filehook::slot_count() > 0 {
                let fixed = filehook::repatch_slots();
                log(&format!(
                    "file hook: {kept} of {} slots still ours; {fixed} re-patched",
                    filehook::slot_count()
                ));
            }
            if let Some(line) = filehook::reload_redirects() {
                log(&line);
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn pe_facts(base: usize) -> Option<(u32, u32)> {
    let pe = mem::u32(base + 0x3c)? as usize;
    let mut sig = [0u8; 4];
    if !mem::bytes(base + pe, &mut sig) || &sig != b"PE\0\0" {
        return None;
    }
    let stamp = mem::u32(base + pe + 8)?;
    let size = mem::u32(base + pe + 24 + 56)?;
    Some((stamp, size))
}

/// Find the signature pattern in the mapped title. The LARP image is built 1:1 from the original
/// EXE, so the known RVA works; the scan is a verification, not a search through arbitrary pages.
/// A unique match elsewhere with no match at the known RVA is also accepted (build variance).
fn signature_site(base: usize) -> Option<usize> {
    let mut found = None;
    let mut count = 0usize;
    let mut cursor = base + 0x1000;
    let end = base + GAME_SIZE_OF_IMAGE as usize;
    while cursor < end {
        let mut page = [0u8; 0x1000];
        if !mem::bytes(cursor, &mut page) {
            cursor += 0x1000;
            continue;
        }
        for i in 0..=page.len() - SIGNATURE_PATTERN.len() {
            if page[i..i + SIGNATURE_PATTERN.len()] == SIGNATURE_PATTERN {
                found = Some(cursor + i);
                count += 1;
                if count > 1 {
                    return None;
                }
            }
        }
        cursor += 0x1000;
    }
    // Only scan whole pages: a pattern crossing a page boundary is not a valid instruction site.
    found
}

/// Whether the three patched bytes are still in place at the known RVA.
fn signature_patched(base: usize) -> bool {
    let site = base + SIGNATURE_RVA;
    let mut b = [0u8; 3];
    mem::bytes(site + 5, &mut b) && b == SIGNATURE_REPLACEMENT
}

/// Verify the nine-byte pattern first; if it is present and unique, overwrite only the three
/// bytes of `sete dl` under VirtualProtect. Nothing is touched on a mismatch.
fn patch_signature(base: usize) {
    let Some(site) = signature_site(base) else {
        log("archive signature switch NOT found: rebuilt archives will be refused; no bytes touched");
        return;
    };
    let rva = site - base;
    let patch = site + 5;
    let mut old = 0u32;
    // SAFETY: three bytes in the mapped game image, verified against the pattern; VirtualProtect
    // makes the page writable, the protection is restored immediately afterwards.
    if unsafe { VirtualProtect(patch as *const c_void, 3, PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
        log(&format!(
            "archive signature switch at {site:#x} (game+{rva:#x}): VirtualProtect failed: {}",
            std::io::Error::last_os_error()
        ));
        return;
    }
    // SAFETY: writable for the three bytes just protected.
    unsafe { std::ptr::copy_nonoverlapping(SIGNATURE_REPLACEMENT.as_ptr(), patch as *mut u8, 3) };
    let mut restore = 0u32;
    // SAFETY: restore the protection we just changed.
    unsafe {
        VirtualProtect(patch as *const c_void, 3, old, &mut restore);
        windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache(
            GetCurrentProcess(),
            patch as *const c_void,
            3,
        );
    }
    log(&format!(
        "archive signature check off at {site:#x} (game+{rva:#x}): sete dl -> xor dl,dl; nop"
    ));
}

/// NOP one of the "Corrupted or truncated .rpf archive" int3 assertions in build 1.0.2.1, but
/// only when the bytes immediately before each one match the verified pattern. Both known
/// addresses are tried; each is logged only when actually patched, and a second pass is a no-op.
fn patch_rpf_assert(base: usize) {
    for &(what, rva, pattern) in RPF_ASSERTS {
        let patch = base + rva; // RVA is the int3 itself
        let mut before = vec![0u8; pattern.len()];
        // Verify the bytes immediately before the int3, then the int3 itself.
        if !mem::bytes(patch - pattern.len(), &mut before) || before.as_slice() != pattern {
            continue;
        }
        let mut at = [0u8; 1];
        if !mem::bytes(patch, &mut at) || at[0] != 0xCC {
            // Already NOP'd (idempotent re-apply after a loader rewrite) or build mismatch.
            continue;
        }
        let mut old = 0u32;
        // SAFETY: one byte in the mapped game image, verified against the surrounding pattern;
        // protection is restored immediately afterwards.
        if unsafe { VirtualProtect(patch as *const c_void, 1, PAGE_EXECUTE_READWRITE, &mut old) } == 0 {
            log(&format!(
                "{what} assertion at game+{rva:#x}: VirtualProtect failed: {}",
                std::io::Error::last_os_error()
            ));
            continue;
        }
        // SAFETY: writable for the one byte just protected.
        unsafe { std::ptr::copy_nonoverlapping(RPF_ASSERT_REPLACEMENT.as_ptr(), patch as *mut u8, 1) };
        let mut restore = 0u32;
        // SAFETY: restore the protection we just changed.
        unsafe {
            VirtualProtect(patch as *const c_void, 1, old, &mut restore);
            windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache(
                GetCurrentProcess(),
                patch as *const c_void,
                1,
            );
        }
        log(&format!(
            "{what} assertion off at {patch:#x} (game+{rva:#x}): int3 -> nop (vicerpf archives are smaller than the original)"
        ));
    }
}

/// Walks this process's memory for the start of a mapped image whose PE header is the game's and
/// whose AWC reader is real code (not a copy of the file). Headers are read with ReadProcessMemory,
/// so a page that goes away meanwhile is only a failed read.
unsafe fn find_game() -> Option<usize> {
    let process = unsafe { GetCurrentProcess() };
    let mut addr = 0x10000usize;
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    while addr < 0x7FFF_FFFF_0000 {
        // SAFETY: a query of our own address space.
        if unsafe { VirtualQuery(addr as *const c_void, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) } == 0 {
            break;
        }
        let base = info.BaseAddress as usize;
        let size = info.RegionSize;
        if info.State == MEM_COMMIT
            && info.Protect & (PAGE_NOACCESS | PAGE_GUARD) == 0
            && size >= 0x1000
            && unsafe { is_game_header(process, base) }
            && awc_reader_present(base)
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

fn awc_reader_present(base: usize) -> bool {
    let mut b = [0u8; 10];
    mem::bytes(base + AWC_READER, &mut b) && b == AWC_READER_PROLOGUE
}

unsafe fn is_game_header(process: *mut c_void, base: usize) -> bool {
    let mut h = [0u8; 0x400];
    let mut read = 0usize;
    // SAFETY: a read of our own process; a page that went away only fails it.
    if unsafe { ReadProcessMemory(process, base as *const c_void, h.as_mut_ptr().cast(), h.len(), &mut read) } == 0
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
        && u32_at(pe + 24 + 56) == GAME_SIZE_OF_IMAGE
}
