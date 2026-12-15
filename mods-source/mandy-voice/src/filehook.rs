//! The file-read hook and rebuilt-file redirect: patches the game image's import table for the
//! Win32 file APIs it uses, logs (optionally captures) what the game reads from its audio
//! archives, and sends read-only opens of archived files named under `<dll folder>\rpf` to the
//! rebuilt copy there.
//!
//! Under vodka/LARP the game's imports are bound to the loader's HLE implementations, not to
//! kernel32; replacing the pointers in the game's IAT works the same either way, and our thunks
//! pass every call through to whatever was there. LARP maps a prepared image with an empty import
//! *directory* and fills the original IAT slots itself, so slots are found by their fixed RVAs in
//! build 1.0.2.1 and verified against the original executable's import names when available.
//!
//! Written from scratch for mandy-voice (GPL-3.0-or-later). The PE import walk is raw reads
//! through `mem::bytes`, so a bad address only fails that read. The redirect semantics (path
//! normalisation, share mask, fallback, read log) follow vicerpf's `tools/modloader/vicerpf_mods.cpp`
//! (MIT), as a specification; no code from it or from MinHook is used here.

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::{GENERIC_ALL, GENERIC_WRITE, GetLastError, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    FindClose, FindFirstFileW, FindNextFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, WIN32_FIND_DATAW,
};
use windows_sys::Win32::System::Diagnostics::Debug::{FlushInstructionCache, RtlCaptureStackBackTrace};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

const CREATE: usize = 0;
const READ: usize = 1;
const SEEK: usize = 2;
const SIZE: usize = 3;
const CLOSE: usize = 4;
const CREATE2: usize = 5;
const SLOT_COUNT: usize = 6;
const NAMES: [&str; SLOT_COUNT] = [
    "CreateFileW",
    "ReadFile",
    "SetFilePointerEx",
    "GetFileSizeEx",
    "CloseHandle",
    "CreateFile2",
];

/// IAT slot RVAs in build 1.0.2.1 (from the original EXE's import table). LARP clears the
/// image's import directory but keeps its IAT, so these are needed after mapping.
const SLOT_RVAS: [u32; SLOT_COUNT] = [
    0x6793_900,
    0x6793_970,
    0x6793_990,
    0x6793_958,
    0x6793_9e0,
    0, // no native CreateFile2 import; bound only if a slot is supplied by the loader
];

type CreateFileWFn = unsafe extern "system" fn(*const u16, u32, u32, *const c_void, u32, u32, *mut c_void) -> *mut c_void;
type CreateFile2Fn = unsafe extern "system" fn(*const u16, u32, u32, u32, *const c_void) -> *mut c_void;
type ReadFileFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut u32, *mut c_void) -> i32;
type SetFilePointerExFn = unsafe extern "system" fn(*mut c_void, i64, *mut i64, u32) -> i32;
type GetFileSizeExFn = unsafe extern "system" fn(*mut c_void, *mut i64) -> i32;
type CloseHandleFn = unsafe extern "system" fn(*mut c_void) -> i32;

static ORIG: [AtomicUsize; SLOT_COUNT] = [
    AtomicUsize::new(0),
    AtomicUsize::new(0),
    AtomicUsize::new(0),
    AtomicUsize::new(0),
    AtomicUsize::new(0),
    AtomicUsize::new(0),
];
static GAME_BASE: AtomicUsize = AtomicUsize::new(0);
static GAME_SIZE: AtomicUsize = AtomicUsize::new(0);

struct Open {
    path: String,
    audio: bool,
    rebuilt: bool,
    pos: u64,
    logged: u64,
}

static FILES: Mutex<Option<HashMap<usize, Open>>> = Mutex::new(None);

/// (IAT slot, our thunk, slot index) for every hook installed, so a loader re-bind can be undone
/// and we can refresh the saved original from whatever the loader binds later. Empty until
/// `install`.
static SLOTS: Mutex<Vec<(usize, usize, usize)>> = Mutex::new(Vec::new());

/// The redirect map: (lowercase path below the game folder, host path). Rebuilt at startup, and
/// re-read once a second so files added or removed while the game runs take effect.
struct ModFile {
    key: String,
    host: String,
}

static MODS: Mutex<Vec<ModFile>> = Mutex::new(Vec::new());
static REDIRECTS: AtomicU32 = AtomicU32::new(0);
static REDIRECT_FAILS: AtomicU32 = AtomicU32::new(0);
static OPEN_CALLS: AtomicU32 = AtomicU32::new(0);
static REDIRECT_DIR: OnceLock<PathBuf> = OnceLock::new();
static REBUILD_SETUP: AtomicBool = AtomicBool::new(false);

struct Capture {
    csv: Option<BufWriter<File>>,
    lines: u64,
    bytes: u64,
    dumped: u64,
}

static CAPTURE: Mutex<Capture> = Mutex::new(Capture { csv: None, lines: 0, bytes: 0, dumped: 0 });

pub(crate) fn invalid_handle() -> *mut c_void {
    !0usize as *mut c_void
}

/// A saved original is only safe to call through when it is a plausible bound VA OUTSIDE the
/// game image. An unbound IAT hint/name RVA lives inside the image and would crash if called.
fn callable_orig(orig: usize) -> bool {
    let base = GAME_BASE.load(Relaxed);
    let end = base.wrapping_add(GAME_SIZE.load(Relaxed));
    orig >= 0x1_0000 && (orig < base || orig >= end)
}

/// Installs the hooks. `game_base` and `game_size` are the mapped image's.
pub fn install(game_base: usize, game_size: usize) -> Result<(), String> {
    GAME_BASE.store(game_base, Relaxed);
    GAME_SIZE.store(game_size, Relaxed);
    setup_redirects();
    // LARP's prepared image has an empty import directory; its IAT slots are still at the same
    // RVAs as the original EXE. Pair those with any import names the image still exposes.
    let named = imports(game_base).unwrap_or_default();
    let mut slots = [0usize; SLOT_COUNT];
    for (i, name) in NAMES.iter().enumerate() {
        if let Some(found) = named.iter().find(|x| x.func == *name) {
            slots[i] = found.slot;
        } else if SLOT_RVAS[i] != 0 {
            slots[i] = game_base + SLOT_RVAS[i] as usize;
        }
    }
    let mut hooked = [false; SLOT_COUNT];
    let already: Vec<usize> = SLOTS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(slot, _, _)| *slot)
        .collect();
    for i in 0..SLOT_COUNT {
        let slot = slots[i];
        if slot == 0 {
            crate::log(&format!("file hook: {} has no known IAT slot: not hooked", NAMES[i]));
            continue;
        }
        if already.contains(&slot) {
            // A previous attempt (or a retry) already hooked this slot; do not save our own thunk
            // as ORIG (that would recurse). repatch_slots keeps it current as the loader rebinds.
            hooked[i] = true;
            continue;
        }
        // LARP maps the title image with its IAT UNBOUND. Before `bind_imports`, a slot holds the
        // RVA of an IMAGE_IMPORT_BY_NAME hint/name (e.g. 0x6796422), which points into non-executable
        // .rdata — calling it crashes. The loader binds a real VA later, which is OUTSIDE the game
        // image (vodka.exe / KERNELBASE). So accept only a plausible bound address outside the
        // image; everything else means "not bound yet", and the worker loop retries install.
        let old_raw = unsafe { std::ptr::read_volatile(slot as *const usize) };
        let image_end = game_base.wrapping_add(game_size);
        let old = if old_raw >= 0x1_0000 && (old_raw < game_base || old_raw >= image_end) {
            old_raw
        } else {
            0
        };
        if old == 0 {
            crate::log(&format!(
                "file hook: {} slot {slot:#x} holds unbound {old_raw:#x}: will retry as LARP binds",
                NAMES[i]
            ));
            continue;
        }
        ORIG[i].store(old, Relaxed);
        let ours = thunks()[i];
        // SAFETY: as above; patch_ptr makes the page writable for the store.
        unsafe { patch_ptr(slot, ours)? };
        SLOTS.lock().unwrap_or_else(|e| e.into_inner()).push((slot, ours, i));
        crate::log(&format!(
            "file hook: {} slot {slot:#x} (was {old:#x}, {} -> ours)",
            NAMES[i],
            module_of(old)
        ));
        hooked[i] = true;
    }
    if hooked[CREATE] && hooked[READ] {
        Ok(())
    } else {
        Err("CreateFileW and ReadFile are not both hooked".into())
    }
}

fn thunks() -> [usize; SLOT_COUNT] {
    [
        create_file_w as *const () as usize,
        read_file as *const () as usize,
        set_file_pointer_ex as *const () as usize,
        get_file_size_ex as *const () as usize,
        close_handle as *const () as usize,
        create_file2 as *const () as usize,
    ]
}

/// A short description of which module an address belongs to (best effort, for the log).
fn module_of(addr: usize) -> String {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW};
    const FROM_ADDRESS: u32 = 0x0000_0004;
    const UNCHANGED_REFCOUNT: u32 = 0x0000_0002;
    let mut module = std::ptr::null_mut();
    // SAFETY: GetModuleHandleExW with FROM_ADDRESS only looks the address up.
    let ok = unsafe { GetModuleHandleExW(FROM_ADDRESS | UNCHANGED_REFCOUNT, addr as *const u16, &mut module) };
    if ok == 0 || module.is_null() {
        return format!("{addr:#x}");
    }
    let mut buf = [0u16; 512];
    // SAFETY: a buffer of ours and the module handle just returned.
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let path = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
    format!("{path}")
}

unsafe fn patch_ptr(slot: usize, new: usize) -> Result<(), String> {
    let mut old = 0u32;
    // SAFETY: a pointer-sized slot of the game's IAT; the caller checked it is mapped.
    if unsafe { VirtualProtect(slot as *const c_void, std::mem::size_of::<usize>(), PAGE_READWRITE, &mut old) } == 0 {
        return Err(format!("VirtualProtect({slot:#x}) failed"));
    }
    // SAFETY: writable now.
    unsafe { *(slot as *mut usize) = new };
    let mut restore = 0u32;
    // SAFETY: restore the old protection.
    unsafe {
        VirtualProtect(slot as *const c_void, std::mem::size_of::<usize>(), old, &mut restore);
        FlushInstructionCache(GetCurrentProcess(), slot as *const c_void, std::mem::size_of::<usize>());
    }
    Ok(())
}

/// The `rpf` folder beside the DLL. Also where read logs and capture files go.
fn redirect_dir() -> PathBuf {
    REDIRECT_DIR.get_or_init(|| crate::dll_dir().join("rpf")).clone()
}

/// Lowercase, `/` -> `\`, drop everything through the first `:`, drop `.` parts, prefix `\` for
/// each remaining part. Ported from vicerpf's `belowGame`: `G:\audio.rpf`, `G:\.\data\...` and
/// relative paths all become the key under the game folder.
fn below_game(path: &str) -> String {
    let lowered: String = path
        .chars()
        .map(|c| if c == '/' { '\\' } else { c.to_ascii_lowercase() })
        .collect();
    let start = lowered.find(':').map_or(0, |i| i + 1);
    let mut out = String::new();
    for part in lowered[start..].split('\\') {
        if part.is_empty() || part == "." {
            continue;
        }
        out.push('\\');
        out.push_str(part);
    }
    out
}

pub(crate) fn wide_string(ptr: *const u16) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut units = Vec::new();
    for i in 0..32768 {
        let mut c = [0u8; 2];
        if !crate::mem::bytes(ptr as usize + i * 2, &mut c) {
            return None;
        }
        let u = u16::from_le_bytes(c);
        if u == 0 {
            break;
        }
        units.push(u);
    }
    Some(String::from_utf16_lossy(&units))
}

pub(crate) fn wide_path(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = std::ffi::OsStr::new(s).encode_wide().collect();
    v.push(0);
    v
}

/// Every file under `rpf`, recursively, as (lowercase key below game, host path). The `rpf` folder
/// is usually small (one file per rebuilt archive), so a linear exact-match search is fine.
fn find_mods(dir: &Path, rel: &str, out: &mut Vec<ModFile>) {
    let pattern = wide_path(&dir.join("*").to_string_lossy());
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    // SAFETY: a zeroed WIN32_FIND_DATAW and a NUL-terminated pattern of ours.
    let h = unsafe { FindFirstFileW(pattern.as_ptr(), &mut data) };
    if h == INVALID_HANDLE_VALUE {
        return;
    }
    loop {
        let name = String::from_utf16_lossy(&data.cFileName[..data.cFileName.iter().position(|&c| c == 0).unwrap_or(data.cFileName.len())]);
        if name != "." && name != ".." {
            let next_rel = if rel.is_empty() { format!("\\{name}") } else { format!("{rel}\\{name}") };
            let full = dir.join(&name);
            if data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
                find_mods(&full, &next_rel, out);
            } else {
                let key = below_game(&next_rel);
                // Diagnostic switch: allow shipping/ testing VOFX-only without removing story000.
                if !crate::ini::story_redirect() && key.contains("story000.rpf") {
                    // skip
                } else {
                    out.push(ModFile { key, host: full.to_string_lossy().into_owned() });
                }
            }
        }
        // SAFETY: the handle returned by FindFirstFileW and the same find data.
        if unsafe { FindNextFileW(h, &mut data) } == 0 {
            break;
        }
    }
    // SAFETY: the search handle obtained above.
    unsafe { FindClose(h) };
}

pub fn setup_redirects() {
    if REBUILD_SETUP.swap(true, Relaxed) {
        return;
    }
    let dir = redirect_dir();
    let mut mods = Vec::new();
    find_mods(&dir, "", &mut mods);
    let count = mods.len();
    *MODS.lock().unwrap_or_else(|e| e.into_inner()) = mods;
    crate::log(&format!("redirect: {count} rebuilt files under {}", dir.display()));
    for m in MODS.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        crate::log(&format!("redirect:   {} -> {}", m.key, m.host));
    }
}

pub fn reload_redirects() -> Option<String> {
    if !REBUILD_SETUP.load(Relaxed) {
        return None;
    }
    let dir = redirect_dir();
    let mut mods = Vec::new();
    find_mods(&dir, "", &mut mods);
    let mut guard = MODS.lock().unwrap_or_else(|e| e.into_inner());
    if guard.iter().map(|m| (&m.key, &m.host)).eq(mods.iter().map(|m| (&m.key, &m.host))) {
        return None;
    }
    let count = mods.len();
    *guard = mods;
    Some(format!("redirect: rebuilt file list changed ({count} under {})", dir.display()))
}

/// The rebuilt file for a read-only open, or None. Logs every `.rpf`/`.ttpf` open (first 400)
/// even when it is not redirected, as the reference loader does.
fn mod_for(path: &str, access: u32) -> Option<String> {
    rebuilt_path_for(path).filter(|_| access & (GENERIC_WRITE | GENERIC_ALL) == 0)
}
/// Pure rebuilt-map lookup shared by the IAT thunks and the kernel32 inline detour. The access
/// check stays with the IAT callers so this helper has exactly the required path-only signature;
/// logging also stays in the callers, preventing double-logging.
pub(crate) fn rebuilt_path_for(path: &str) -> Option<String> {
    let key = below_game(path);
    let guard = MODS.lock().unwrap_or_else(|e| e.into_inner());
    guard.iter().find(|m| m.key == key).map(|m| m.host.clone())
}

/// Host-path suffix lookup for the kernel32 detour. The predicate is evaluated under the same
/// MODS mutex that builds and reloads the map, so the match cannot race with a refresh.
pub(crate) fn rebuilt_host_path_if(match_key: impl Fn(&str) -> bool) -> Option<String> {
    let guard = MODS.lock().unwrap_or_else(|e| e.into_inner());
    guard.iter().find(|m| match_key(&m.key)).map(|m| m.host.clone())
}

fn mod_share(share: u32, redirected: bool) -> u32 {
    if redirected {
        share | FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
    } else {
        share
    }
}

fn fallback(h: *mut c_void, mod_path: Option<&str>, title_path: &str) -> bool {
    if mod_path.is_some() && h == INVALID_HANDLE_VALUE {
        crate::log(&format!(
            "redirect: {} did not open (error {}): the game's own {title_path} is opened",
            mod_path.unwrap(),
            unsafe { GetLastError() }
        ));
        REDIRECT_FAILS.fetch_add(1, Relaxed);
        return true;
    }
    false
}

fn note_redirect(title_path: &str, host: &str) {
    crate::log(&format!("redirect {title_path} -> {host}"));
    REDIRECTS.fetch_add(1, Relaxed);
}

struct Import {
    dll: String,
    func: String,
    slot: usize,
}

/// Every imported function of the mapped image at `base`: (dll, function, IAT slot address).
fn imports(base: usize) -> Result<Vec<Import>, String> {
    let mut dos = [0u8; 0x40];
    if !crate::mem::bytes(base, &mut dos) || &dos[..2] != b"MZ" {
        return Err("no MZ header at the game base".into());
    }
    let pe = u32::from_le_bytes([dos[0x3c], dos[0x3d], dos[0x3e], dos[0x3f]]) as usize;
    let mut nt = [0u8; 0x18];
    if !crate::mem::bytes(base + pe, &mut nt) || &nt[..4] != b"PE\0\0" {
        return Err("no PE header at the game base".into());
    }
    let opt_size = u16::from_le_bytes([nt[20], nt[21]]) as usize;
    let opt = base + pe + 24;
    let magic = crate::mem::u16(opt).ok_or("PE optional header unreadable")?;
    // Data directory 0 is exports, 1 is imports; each entry is RVA + size.
    let dirs = if magic == 0x20b { opt + 112 } else { opt + 96 };
    let import_rva = crate::mem::u32(dirs + 8).unwrap_or(0) as usize;
    if import_rva == 0 {
        return Err("the image has no import directory".into());
    }
    let _ = opt_size;
    let mut out = Vec::new();
    let mut at = base + import_rva;
    for _ in 0..2048 {
        let mut d = [0u8; 20];
        if !crate::mem::bytes(at, &mut d) {
            break;
        }
        if d.iter().all(|&b| b == 0) {
            break;
        }
        let name_rva = u32::from_le_bytes([d[12], d[13], d[14], d[15]]) as usize;
        // OriginalFirstThunk holds the names, FirstThunk the (possibly already bound) slots.
        // A loader that bound the imports must leave OriginalFirstThunk intact, or the names
        // are gone; fall back to FirstThunk only when OriginalFirstThunk is zero.
        let original = u32::from_le_bytes([d[0], d[1], d[2], d[3]]) as usize;
        let first = u32::from_le_bytes([d[16], d[17], d[18], d[19]]) as usize;
        if first == 0 || original == 0 {
            // A descriptor with no OriginalFirstThunk has been bound in a way that leaves no
            // names in the image (the IAT holds addresses); nothing to match by name.
            if original == 0 && first != 0 {
                crate::log("file hook: an import descriptor has no name table (already bound): skipped");
            }
            at += 20;
            continue;
        }
        let names = base + original;
        let dll = read_asciiz(base + name_rva, 260).unwrap_or_default();
        for i in 0..65_536usize {
            let Some(ent) = crate::mem::u64(names + i * 8) else { break };
            if ent == 0 {
                break;
            }
            let slot = base + first + i * 8;
            if ent & (1 << 63) == 0 {
                let irva = (ent & 0x7fff_ffff) as usize;
                if let Some(func) = read_asciiz(base + irva + 2, 128) {
                    out.push(Import { dll: dll.clone(), func, slot });
                }
            } else {
                out.push(Import { dll: dll.clone(), func: format!("#{}", ent as u16), slot });
            }
        }
        at += 20;
    }
    Ok(out)
}

/// A NUL-terminated ANSI string in the image (import DLL and function names are char[]).
fn read_asciiz(addr: usize, max: usize) -> Option<String> {
    let mut bytes = Vec::with_capacity(32);
    for i in 0..max {
        let mut c = [0u8; 1];
        if !crate::mem::bytes(addr + i, &mut c) {
            return None;
        }
        if c[0] == 0 {
            break;
        }
        bytes.push(c[0]);
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn is_audio_path(lower: &str) -> bool {
    lower.ends_with("audio.rpf")
        || lower.contains("\\audio.rpf")
        || lower.contains("/audio.rpf")
        || lower.ends_with(".awc")
        || lower.contains("speechevents")
        || lower.contains("audioconfig")
        || lower.contains("waveslots")
}

fn note_open(handle: *mut c_void, path: &str, rebuilt: bool) {
    let lower = path.to_ascii_lowercase();
    let audio = is_audio_path(&lower);
    {
        let mut guard = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let map = guard.get_or_insert_with(HashMap::new);
        map.insert(handle as usize, Open { path: path.to_string(), audio, rebuilt, pos: 0, logged: 0 });
    }
    if crate::ini::enabled() && (audio || crate::ini::verbose()) {
        crate::log(&format!("file hook: open {}{path}", if audio { "[audio] " } else { "" }));
    }
}

/// Registers a handle opened through the kernel32 detour (LARP HLE / DirectStorage resolve
/// kernel32!CreateFileW by address, bypassing the game's IAT, so note_open never sees those
/// opens and note_read silently drops every read on them).
///
/// Deliberately log-free: crate::log opens the log file through CreateFileW, which would
/// re-enter the detour from inside itself. The worker thread surfaces the counters instead.
/// `rebuilt` is true only when the detour itself sent the open to the rebuilt copy.
///
/// Safe to call when the same handle was already registered through the IAT thunks: insert
/// just overwrites with the same path/flags the detour saw.
pub(crate) fn note_open_detour(handle: *mut c_void, title_path: &str, rebuilt: bool) {
    let lower = title_path.to_ascii_lowercase();
    let audio = is_audio_path(&lower);
    let mut guard = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    map.insert(handle as usize, Open { path: title_path.to_string(), audio, rebuilt, pos: 0, logged: 0 });
}

/// Reads the current tracked position of a handle (0 when the handle is unknown).
fn position_of(handle: *mut c_void) -> u64 {
    let guard = FILES.lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref().and_then(|m| m.get(&(handle as usize))).map_or(0, |o| o.pos)
}

fn note_seek(handle: *mut c_void, pos: u64) {
    if let Some(map) = FILES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        if let Some(o) = map.get_mut(&(handle as usize)) {
            o.pos = pos;
        }
    }
}

fn note_read(handle: *mut c_void, pos: u64, got: u32, buf: *mut c_void) {
    let (audio, rebuilt, path, should_log) = {
        let mut guard = FILES.lock().unwrap_or_else(|e| e.into_inner());
        let Some(map) = guard.as_mut() else { return };
        let Some(o) = map.get_mut(&(handle as usize)) else { return };
        o.pos = pos + u64::from(got);
        let want = crate::ini::log_reads();
        let should = o.logged < want;
        if should {
            o.logged += 1;
        }
        (o.audio, o.rebuilt, o.path.clone(), should)
    };
    if !crate::ini::enabled() || (!audio && !rebuilt) {
        return;
    }
    // The rebuilt-handle log is the proof the game actually read the redirected archive. Cap it
    // at 200,000 reads like vicerpf's loader, then stop without losing the normal read log.
    if rebuilt && REDIRECTS.load(Relaxed) > 0 {
        static REBUILT_READS: AtomicU32 = AtomicU32::new(0);
        if REBUILT_READS.fetch_add(1, Relaxed) < 200_000 {
            crate::log(&format!("read {path} {pos:#X} +{got:#X}"));
        }
    }
    let caller = caller_rva();
    if crate::ini::capture() {
        capture_line(&path, pos, got, caller);
    }
    if should_log && !rebuilt {
        crate::log(&format!(
            "file hook: read {path} at {pos:#x} +{got:#x} (caller game+{caller:#x})"
        ));
    }
    if crate::ini::capture_dump() && path_is_story000(&path) && in_speech(pos) {
        capture_dump(pos, got, buf);
    }
}

fn path_is_story000(path: &str) -> bool {
    // ASCII case-insensitive, separators may be \ or /. Cheap byte scan: this runs on every
    // read, but the names are short and reads of rebuilt archives are already the hot path.
    let b = path.as_bytes();
    let pat = b"story000.rpf";
    if b.len() < pat.len() {
        return false;
    }
    let eq = |x: u8, y: u8| x.eq_ignore_ascii_case(&y);
    b.windows(pat.len()).any(|w| w.iter().zip(pat.iter()).all(|(&a, &c)| eq(a, c)))
}

/// Absolute (offset, stored size) ranges of the speech containers inside the rebuilt
/// story000.rpf, from work_replay/story000_entries.jsonl (the physical file offsets in the
/// rebuilt archive match the game's). Verified 2026-12-14 against that index; update here
/// if the archive layout ever changes.
const SPEECH_RANGES: &[(u64, u64)] = &[
    (0x0002F0967000, 0x08B3D6970), // story000.speech.scripted.ac
    (0x00037BD3E000, 0x0A05DACD0), // story000.speech.player
    (0x00041F7C0000, 0x0522F22F0), // story000.speech.scripted.gi
    (0x000471AB4000, 0x00CB4A4C0), // story000.speech.scripted.su
    (0x00047E5FF000, 0x012CB0790), // story000.speech.scripted.df
    (0x0004912B0000, 0x00D4B4250), // story000.speech.scripted.mo
    (0x000276B20000, 0x00DD7F1F0), // story000.speech.scripted.pr
    (0x0002848A0000, 0x00904E7B0), // story000.speech.scripted.vx
    (0x00011C1E8000, 0x0002EC880), // story000.speech.vofx
    (0x00041C320000, 0x003491310), // story000.script (the banks' copy source side)
];

fn in_speech(pos: u64) -> bool {
    SPEECH_RANGES.iter().any(|&(o, n)| pos >= o && pos < o.wrapping_add(n))
}

fn caller_rva() -> u64 {
    let mut frames = [std::ptr::null_mut::<c_void>(); 12];
    // SAFETY: a buffer of ours; the API only fills it with return addresses.
    let n = unsafe { RtlCaptureStackBackTrace(2, frames.len() as u32, frames.as_mut_ptr(), std::ptr::null_mut()) };
    let base = GAME_BASE.load(Relaxed);
    let size = GAME_SIZE.load(Relaxed);
    for f in frames.iter().take(n as usize) {
        let a = *f as usize;
        if a >= base && a < base + size {
            return (a - base) as u64;
        }
    }
    0
}

fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
}

fn capture_line(path: &str, pos: u64, got: u32, caller: u64) {
    let mut cap = CAPTURE.lock().unwrap_or_else(|e| e.into_inner());
    if cap.bytes >= crate::ini::capture_max_bytes() {
        return;
    }
    if cap.csv.is_none() {
        let dir = crate::ini::capture_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let file = File::create(dir.join("manifest.csv"));
        let Ok(file) = file else { return };
        let mut w = BufWriter::new(file);
        let _ = writeln!(w, "time_ms,path,offset,length,caller_game_rva");
        cap.csv = Some(w);
    }
    if let Some(w) = cap.csv.as_mut() {
        let line = format!("{},{},{:#x},{},{:#x}
", now_ms(), path, pos, got, caller);
        let _ = w.write_all(line.as_bytes());
        let _ = w.flush();
        cap.lines += 1;
        cap.bytes += line.len() as u64;
    }
}

fn capture_dump(pos: u64, got: u32, buf: *mut c_void) {
    let max = crate::ini::dump_max_bytes();
    let mut cap = CAPTURE.lock().unwrap_or_else(|e| e.into_inner());
    if cap.dumped >= max || buf.is_null() || got == 0 {
        return;
    }
    let dir = crate::ini::capture_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let take = (u64::from(got)).min(max - cap.dumped) as usize;
    // SAFETY: the buffer belongs to the game's read and holds `got` bytes; take <= got.
    let bytes = unsafe { std::slice::from_raw_parts(buf as *const u8, take) };
    if std::fs::write(dir.join(format!("read_{pos:012x}_{take}.bin")), bytes).is_ok() {
        cap.dumped += take as u64;
    }
}

unsafe extern "system" fn create_file_w(
    name: *const u16,
    access: u32,
    share: u32,
    sa: *const c_void,
    disp: u32,
    flags: u32,
    tmpl: *mut c_void,
) -> *mut c_void {
    let orig = ORIG[CREATE].load(Relaxed);
    if !callable_orig(orig) {
        return invalid_handle();
    }
    let title_path = wide_string(name).unwrap_or_default();
    let mod_path = if crate::ini::redirect() && crate::ini::enabled() {
        OPEN_CALLS.fetch_add(1, Relaxed);
        let key = below_game(&title_path);
        if (key.ends_with(".rpf") || key.ends_with(".ttpf")) && OPEN_CALLS.load(Relaxed) <= 400 {
            crate::log(&format!("redirect: open {title_path}"));
        }
        mod_for(&title_path, access)
    } else {
        None
    };
    let f: CreateFileWFn = unsafe { std::mem::transmute(orig) };
    if let Some(mod_path) = mod_path.as_deref() {
        note_redirect(&title_path, mod_path);
        let wide = wide_path(mod_path);
        let h = unsafe { f(wide.as_ptr(), access, mod_share(share, true), sa, disp, flags, tmpl) };
        if fallback(h, Some(mod_path), &title_path) {
            let h = unsafe { f(name, access, share, sa, disp, flags, tmpl) };
            if !h.is_null() && h != invalid_handle() {
                note_open(h, &title_path, false);
            }
            return h;
        }
        if !h.is_null() && h != invalid_handle() {
            note_open(h, mod_path, true);
        }
        return h;
    }
    let h = unsafe { f(name, access, share, sa, disp, flags, tmpl) };
    if !h.is_null() && h != invalid_handle() {
        note_open(h, &title_path, false);
    }
    h
}

unsafe extern "system" fn create_file2(
    name: *const u16,
    access: u32,
    share: u32,
    disp: u32,
    params: *const c_void,
) -> *mut c_void {
    let orig = ORIG[CREATE2].load(Relaxed);
    if !callable_orig(orig) {
        return invalid_handle();
    }
    let title_path = wide_string(name).unwrap_or_default();
    let mod_path = if crate::ini::redirect() && crate::ini::enabled() {
        OPEN_CALLS.fetch_add(1, Relaxed);
        let key = below_game(&title_path);
        if (key.ends_with(".rpf") || key.ends_with(".ttpf")) && OPEN_CALLS.load(Relaxed) <= 400 {
            crate::log(&format!("redirect: open {title_path}"));
        }
        mod_for(&title_path, access)
    } else {
        None
    };
    let f: CreateFile2Fn = unsafe { std::mem::transmute(orig) };
    if let Some(mod_path) = mod_path.as_deref() {
        note_redirect(&title_path, mod_path);
        let wide = wide_path(mod_path);
        let h = unsafe { f(wide.as_ptr(), access, mod_share(share, true), disp, params) };
        if fallback(h, Some(mod_path), &title_path) {
            let h = unsafe { f(name, access, share, disp, params) };
            if !h.is_null() && h != invalid_handle() {
                note_open(h, &title_path, false);
            }
            return h;
        }
        if !h.is_null() && h != invalid_handle() {
            note_open(h, mod_path, true);
        }
        return h;
    }
    let h = unsafe { f(name, access, share, disp, params) };
    if !h.is_null() && h != invalid_handle() {
        note_open(h, &title_path, false);
    }
    h
}

unsafe extern "system" fn read_file(
    handle: *mut c_void,
    buf: *mut c_void,
    len: u32,
    read: *mut u32,
    overlapped: *mut c_void,
) -> i32 {
    let orig = ORIG[READ].load(Relaxed);
    if !callable_orig(orig) {
        return 0;
    }
    let f: ReadFileFn = unsafe { std::mem::transmute(orig) };
    // For an overlapped read the file pointer does NOT say where the bytes came from: the
    // caller put the offset in OVERLAPPED.Offset/OffsetHigh (the first two fields) and the
    // read may be issued from any file position. Note that offset, and leave the tracked
    // pointer alone. OVERLAPPED sits two u32s before OffsetHigh; read both raw because the
    // full struct type is not available on the GNU target this crate builds for.
    let overlapped_pos = if overlapped.is_null() {
        None
    } else {
        // SAFETY: a caller-supplied OVERLAPPED we are about to hand to the original read.
        let lo = unsafe { std::ptr::read_unaligned(overlapped as *const u32) };
        let hi = unsafe { std::ptr::read_unaligned((overlapped as *const u8).add(4) as *const u32) };
        Some((u64::from(hi) << 32) | u64::from(lo))
    };
    // The tracked file pointer before the call: note_read will set o.pos to pos+got, which
    // for a synchronous read IS the new pointer, but for an overlapped read must not be.
    let tracked_before = position_of(handle);
    let pos = overlapped_pos.unwrap_or(tracked_before);
    let ok = unsafe { f(handle, buf, len, read, overlapped) };
    if ok != 0 && !read.is_null() {
        let got = unsafe { *read };
        note_read(handle, pos, got, buf);
        if overlapped_pos.is_some() {
            // Return the tracked pointer to what it was: an overlapped read does not move it.
            note_seek(handle, tracked_before);
        }
    }
    ok
}

unsafe extern "system" fn set_file_pointer_ex(handle: *mut c_void, distance: i64, new: *mut i64, method: u32) -> i32 {
    let orig = ORIG[SEEK].load(Relaxed);
    if !callable_orig(orig) {
        return 0;
    }
    let f: SetFilePointerExFn = unsafe { std::mem::transmute(orig) };
    let ok = unsafe { f(handle, distance, new, method) };
    if ok != 0 {
        if !new.is_null() {
            let at = unsafe { *new };
            if at >= 0 {
                note_seek(handle, at as u64);
            }
        } else {
            let now = position_of(handle);
            let moved = match method {
                0 => distance,
                1 => (now as i64).saturating_add(distance),
                2 => {
                    let size_orig = ORIG[SIZE].load(Relaxed);
                    if size_orig == 0 {
                        return ok;
                    }
                    let g: GetFileSizeExFn = unsafe { std::mem::transmute(size_orig) };
                    let mut size = 0i64;
                    if unsafe { g(handle, &mut size) } == 0 {
                        return ok;
                    }
                    size.saturating_add(distance)
                }
                _ => return ok,
            };
            if moved >= 0 {
                note_seek(handle, moved as u64);
            }
        }
    }
    ok
}

unsafe extern "system" fn get_file_size_ex(handle: *mut c_void, size: *mut i64) -> i32 {
    let orig = ORIG[SIZE].load(Relaxed);
    if !callable_orig(orig) {
        return 0;
    }
    let f: GetFileSizeExFn = unsafe { std::mem::transmute(orig) };
    unsafe { f(handle, size) }
}

unsafe extern "system" fn close_handle(handle: *mut c_void) -> i32 {
    let orig = ORIG[CLOSE].load(Relaxed);
    let ok = if callable_orig(orig) {
        let f: CloseHandleFn = unsafe { std::mem::transmute(orig) };
        unsafe { f(handle) }
    } else {
        0
    };
    if ok != 0 {
        if let Some(map) = FILES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            map.remove(&(handle as usize));
        }
    }
    ok
}

/// Self-test used by the probe: walk `base`'s imports and report which of the five target
/// functions are present. Does not patch anything. Returns the number of imports parsed.
pub fn describe_imports(base: usize) -> Result<usize, String> {
    let imports = imports(base)?;
    let n = imports.len();
    for name in NAMES {
        match imports.iter().find(|x| x.func == name) {
            Some(i) => crate::log(&format!(
                "selftest: {}!{name} at slot {:#x} (current value {:#x})",
                i.dll,
                i.slot,
                unsafe { *(i.slot as *const usize) }
            )),
            None => crate::log(&format!("selftest: {name} NOT imported by the image at {base:#x}")),
        }
    }
    Ok(n)
}

/// How many of our IAT slots still hold our thunk. A loader that binds imports after this DLL
/// runs (or re-binds later) can overwrite them; the worker checks this after install.
pub fn verify_slots() -> usize {
    let slots = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
    slots
        .iter()
        .filter(|(slot, ours, _)| unsafe { *(*slot as *const usize) == *ours })
        .count()
}

/// Number of IAT slots currently installed. `verify_slots()` compares against this.
pub fn slot_count() -> usize {
    SLOTS.lock().unwrap_or_else(|e| e.into_inner()).len()
}

/// Writes our thunks back into every slot that a loader re-bind changed, and refreshes ORIG from
/// the loader's new (now properly bound) function address before doing so. Returns how many slots
/// had to be put back.
pub fn repatch_slots() -> usize {
    let slots = SLOTS.lock().unwrap_or_else(|e| e.into_inner());
    let base = GAME_BASE.load(Relaxed);
    let size = GAME_SIZE.load(Relaxed);
    let mut fixed = 0;
    for (slot, ours, idx) in slots.iter() {
        let now = unsafe { *(*slot as *const usize) };
        if now == *ours {
            continue;
        }
        // The loader re-binds the real function here: a plausible VA OUTSIDE the game image
        // (vodka.exe / KERNELBASE). Refresh ORIG from it. An unbound hint/name RVA (inside the
        // image) is not callable; keep the last known-good ORIG in that case.
        let image_end = base.wrapping_add(size);
        let bound = now >= 0x1_0000 && (now < base || now >= image_end);
        if bound {
            ORIG[*idx].store(now, Relaxed);
        } else {
            crate::log(&format!(
                "file hook: {} re-bind to {now:#x} is not a callable address; keeping previous ORIG",
                NAMES[*idx]
            ));
        }
        // SAFETY: the slot was patched once already; patch_ptr makes the page writable.
        if unsafe { patch_ptr(*slot, *ours) }.is_ok() {
            fixed += 1;
        }
    }
    fixed
}
