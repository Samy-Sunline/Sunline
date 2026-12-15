//! An inline hook on the process's kernel32 `CreateFileW` entry point.
//!
//! Under VODKA/LARP, HLE calls a cached `GetProcAddress` result directly, so patching only the
//! game's IAT does not catch DirectStorage's own opens. This hook rewrites the function entry to
//! jump to our detour, which uses the same rebuilt-file map as the IAT thunks. The detour reaches
//! the untouched original instructions through a small executable trampoline, so it is not
//! re-entered. Installation happens on the worker thread with other threads suspended via
//! [`crate::hook::write_live`], never in DllMain.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE,
    VirtualAlloc, VirtualFree, VirtualQuery,
};

use crate::filehook::{wide_string, wide_path};
use crate::hook::{write_live, Patch};

/// Absolute `jmp [rip+0]`: `FF 25 00 00 00 00 <u64>` — the length of the stub we write.
const JUMP_SIZE: usize = 14;
/// Maximum bytes read to verify the kernel32 entry stub before patching.
const MAX_SAVE_BYTES: usize = 32;

type CreateFileWFn = unsafe extern "system" fn(
    *const u16,
    u32,
    u32,
    *const c_void,
    u32,
    u32,
    *mut c_void,
) -> *mut c_void;

static INSTALLED: AtomicBool = AtomicBool::new(false);
static TRAMPOLINE: AtomicUsize = AtomicUsize::new(0);
static REDIRECTS: AtomicU32 = AtomicU32::new(0);
static OPENS_SEEN: AtomicU32 = AtomicU32::new(0);

/// Counter snapshot for the worker thread to log safely (never call log() from the detour).
pub fn counts() -> (u32, u32) {
    (OPENS_SEEN.load(Relaxed), REDIRECTS.load(Relaxed))
}

/// Called once from the worker thread. Every failure leaves the hook off.
pub fn install() {
    if INSTALLED.swap(true, Relaxed) {
        return;
    }
    if !crate::ini::enabled() || !crate::ini::kernel_hook() {
        crate::log("kernel32 hook off (set kernel_hook = on in mandy-voice.ini and restart)");
        return;
    }
    if let Err(e) = install_inner() {
        crate::log(&format!("kernel32 hook NOT installed: {e}"));
    }
}

fn install_inner() -> Result<(), String> {
    let name: Vec<u16> = "kernel32.dll".encode_utf16().chain([0]).collect();
    let module = unsafe { GetModuleHandleW(name.as_ptr()) };
    if module.is_null() {
        return Err("GetModuleHandleW(kernel32.dll) failed".into());
    }
    // Hook exactly the address HLE's cached host! resolution gets, including a Win11 forwarder
    // that GetProcAddress may resolve onward to KernelBase!CreateFileW.
    let export = unsafe { GetProcAddress(module, b"CreateFileW\0".as_ptr()) }
        .ok_or_else(|| format!("GetProcAddress(CreateFileW) failed: {}", std::io::Error::last_os_error()))?;
    let target = export as usize;

    let mut peek = [0u8; MAX_SAVE_BYTES];
    if !crate::mem::bytes(target, &mut peek) {
        return Err(format!("cannot read CreateFileW entry at {target:#x}"));
    }
    // Win11's kernel32!CreateFileW is an RIP-relative forwarder: `FF 25 disp32` jumps to
    // KernelBase!CreateFileW. Those bytes CANNOT be replayed in a trampoline at a different
    // address ([rip+disp32] would point at unrelated memory), so resolve the forwarder to the real
    // function and build a plain absolute jump to it. Anything else fails safe: no bytes touched.
    if peek[0] != 0xFF || peek[1] != 0x25 {
        return Err(format!(
            "CreateFileW at {target:#x} has an unexpected prologue {}; refusing to patch",
            hex(&peek[..6])
        ));
    }
    let disp = i32::from_le_bytes([peek[2], peek[3], peek[4], peek[5]]) as i64;
    let pointer_at = (target as i64).wrapping_add(6).wrapping_add(disp) as usize;
    let real = crate::mem::u64(pointer_at)
        .ok_or_else(|| format!("cannot resolve CreateFileW forwarder at {pointer_at:#x}"))?;
    if real < 0x1_0000 {
        return Err(format!("CreateFileW forwarder resolved to invalid {real:#x}"));
    }
    let original = peek[..JUMP_SIZE].to_vec();
    // Trampoline: absolute jump to the RESOLVED function, never a copy of the RIP-relative stub.
    let page = target & !(0x1000 - 1);
    if target + JUMP_SIZE > page + 0x1000 {
        return Err(format!("CreateFileW entry at {target:#x} crosses a page boundary; no bytes touched"));
    }
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { VirtualQuery(target as *const c_void, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) } == 0
        || info.State != MEM_COMMIT
        || info.RegionSize < JUMP_SIZE
    {
        return Err(format!("CreateFileW entry at {target:#x} is not in a committed region"));
    }

    let mut code = vec![0xFF, 0x25, 0, 0, 0, 0];
    code.extend_from_slice(&real.to_le_bytes());
    let memory = unsafe {
        VirtualAlloc(
            std::ptr::null(),
            code.len(),
            MEM_RESERVE | MEM_COMMIT,
            PAGE_EXECUTE_READWRITE,
        )
    };
    if memory.is_null() {
        return Err(format!("VirtualAlloc(trampoline) failed: {}", std::io::Error::last_os_error()));
    }
    // SAFETY: a fresh RWX allocation of exactly code.len() bytes.
    unsafe { std::ptr::copy_nonoverlapping(code.as_ptr(), memory.cast::<u8>(), code.len()) };
    let trampoline = memory as usize;

    // Publish the trampoline BEFORE installing the jump: write_live resumes other threads, and a
    // CreateFileW call in the tiny window after the jump is written must find a valid trampoline.
    TRAMPOLINE.store(trampoline, Relaxed);
    let mut jump = vec![0xFF, 0x25, 0, 0, 0, 0];
    jump.extend_from_slice(&(detour as *const () as usize).to_le_bytes());
    let patch = Patch {
        at: target,
        expected: original.clone(),
        new: jump,
        what: "kernel32 CreateFileW entry",
    };
    if let Err(e) = write_live(&[patch]) {
        // SAFETY: releasing our own fresh allocation.
        unsafe { VirtualFree(memory, 0, MEM_RELEASE) };
        TRAMPOLINE.store(0, Relaxed);
        return Err(e);
    }
    crate::log(&format!(
        "kernel32 hook: CreateFileW at {target:#x} -> detour, trampoline {trampoline:#x} -> real {real:#x}, stub bytes: {}",
        hex(&original)
    ));
    Ok(())
}

/// The trampoline executes the saved original bytes before returning to `target + N`, so the
/// hooked entry is never re-entered for one open.
unsafe extern "system" fn detour(
    name: *const u16,
    access: u32,
    share: u32,
    sa: *const c_void,
    disp: u32,
    flags: u32,
    tmpl: *mut c_void,
) -> *mut c_void {
    let trampoline = TRAMPOLINE.load(Relaxed);
    if trampoline == 0 {
        return !0usize as *mut c_void;
    }
    let original: CreateFileWFn = unsafe { std::mem::transmute(trampoline) };
    if !crate::ini::enabled() || !crate::ini::redirect() {
        return unsafe { original(name, access, share, sa, disp, flags, tmpl) };
    }
    let Some(host_path) = wide_string(name) else {
        return unsafe { original(name, access, share, sa, disp, flags, tmpl) };
    };
    // Redirect only opens that do NOT request write access. GENERIC_READ (0x8000_0000) is set on
    // normal reads and must be ALLOWED — checking it here would suppress every redirect.
    let mod_path = if access & (0x4000_0000 | 0x1000_0000) == 0 {
        rebuilt_path_for_host(&host_path)
    } else {
        None
    };
    // Diagnostics are counters only: crate::log() opens the log file via CreateFileW, which would
    // recurse into this detour and deadlock. The worker thread prints these counts instead.
    OPENS_SEEN.fetch_add(1, Relaxed);
    // Capture bookkeeping: handles opened through this detour never pass the game's IAT
    // thunks, so they never enter the FILES table and every read on them is dropped by
    // note_read. Register them (log-free) so reads are observable at all. Only while a
    // capture switch is on: with both off this detour behaves exactly as before.
    let track = crate::ini::capture() || crate::ini::capture_dump();
    let Some(mod_path) = mod_path else {
        let h = unsafe { original(name, access, share, sa, disp, flags, tmpl) };
        if track && !h.is_null() && h != !0usize as *mut c_void {
            crate::filehook::note_open_detour(h, &host_path, false);
        }
        return h;
    };
    let wide = wide_path(&mod_path);
    let redirected_share = share | FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    REDIRECTS.fetch_add(1, Relaxed);
    let h = unsafe { original(wide.as_ptr(), access, redirected_share, sa, disp, flags, tmpl) };
    if track && !h.is_null() && h != !0usize as *mut c_void {
        crate::filehook::note_open_detour(h, &host_path, true);
    }
    h
}

/// The key in MODS is title-relative (`\pack\story000\story000.rpf`); HLE passes a translated
/// host path (`E:\...\pack\story000\story000.rpf` or `\\?\E:\...`). Match the suffix exactly,
/// case-insensitively, with both separator styles. An already-rebuilt path lives under the mods
/// `rpf` folder and never ends with the title-relative key, so it is passed through unchanged.
fn rebuilt_path_for_host(host_path: &str) -> Option<String> {
    let normalized = normalize(host_path);
    let match_key = |key: &str| {
        let key = normalize(key);
        normalized == key
            || normalized.ends_with(&key)
            || normalized.ends_with(&key.replace('\\', "/"))
    };
    crate::filehook::rebuilt_host_path_if(match_key)
}

fn normalize(path: &str) -> String {
    let mut s: String = path
        .chars()
        .map(|c| if c == '/' { '\\' } else { c.to_ascii_lowercase() })
        .collect();
    while s.contains("\\\\") {
        s = s.replace("\\\\", "\\");
    }
    if let Some(rest) = s.strip_prefix("\\\\?\\") {
        s = rest.to_string();
    }
    s
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 3);
    for (i, b) in bytes.iter().enumerate() {
        if i != 0 {
            s.push(' ');
        }
        s.push_str(&format!("{b:02x}"));
    }
    s
}

const _: () = {
    // Ensure the detour type is the exact seven-argument CreateFileW signature used by callers.
    let _: CreateFileWFn = detour;
};
