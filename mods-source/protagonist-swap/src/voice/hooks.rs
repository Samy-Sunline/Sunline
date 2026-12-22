//! The three import-slot hooks of LOADING-PLAN.md (no game code is patched):
//! - H1: the game's ReadFile slot (game+0x6793970), swapped by a background thread once VODKA has
//!   filled it with a pointer into vodka.exe; a watchdog re-checks it.
//! - H2: vodka.exe's own import of ntdll!NtReadFile, swapped at load.
//! - H4: the game's XApuEnqueueCommand slot (game+0x6794158): log only (raw dumps and, once the
//!   layout is known, packet classification).
//!
//! Each read hook calls the original first, then (on success) matches the read window against
//! the pack's ranges by absolute offset and, only on an overlap, checks the file's identity
//! against story000.rpf before splicing. The hooks allocate nothing and never wait: a read that
//! is still pending is logged as missed (`pending`), and a hit on a handle opened for
//! asynchronous I/O is refused (`async`, unless `splice_async=1`), because the caller may already
//! be using the buffer. Their only I/O is the identity query, the handle-mode query on a hit,
//! SetFilePointerEx for file-pointer reads (before the read, and again after it on a hit, so a
//! pointer moved by another thread is caught), and the one-time FIRST path query.

use std::cell::{Cell, UnsafeCell};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::*};
use std::time::{Duration, Instant};

use windows_sys::core::BOOL;
use windows_sys::Win32::Foundation::{GetLastError, SetLastError, ERROR_IO_PENDING, HANDLE};
use windows_sys::Win32::Storage::FileSystem::{SetFilePointerEx, FILE_CURRENT};
use windows_sys::Win32::System::IO::OVERLAPPED;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{
    VirtualProtect, VirtualQuery, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_READWRITE, PAGE_WRITECOPY,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

use crate::voice::logring::{self, Rec, CUT_FROM_POINTER, CUT_GATE_ON, K_CUTREAD, K_DECODER, K_FIRST, K_MISSED, K_OVERLAP, K_SPLICE, K_XAPU};
use crate::voice::splice::{self, CrcKind, Event, Miss};
use crate::voice::stats::{self, HookStats};
use crate::voice::win::{self, FileId};
use crate::voice::Ctx;

pub const H1_SLOT_RVA: usize = 0x0679_3970;
pub const H4_SLOT_RVA: usize = 0x0679_4158;
const STATUS_PENDING: i32 = 0x103;

static REAL_H1: AtomicUsize = AtomicUsize::new(0);
static REAL_H2: AtomicUsize = AtomicUsize::new(0);
static REAL_H4: AtomicUsize = AtomicUsize::new(0);
/// The first original seen in each slot (VODKA's own function). A re-entry on the same thread
/// (a later re-hook that saved our hook as its "original" and chains back to us) calls this
/// instead of REAL_H*, so the chain ends instead of looping h1 -> vodka -> h1 -> ...
static REAL_H1_FIRST: AtomicUsize = AtomicUsize::new(0);
static REAL_H4_FIRST: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// H1's nesting depth on this thread (const-initialised, no destructor: no allocation).
    static DEPTH: Cell<u32> = const { Cell::new(0) };
    /// H4's, likewise.
    static DEPTH4: Cell<u32> = const { Cell::new(0) };
}

#[repr(C)]
struct Iosb {
    status: isize,
    information: usize,
}

type NtReadFileFn = unsafe extern "system" fn(HANDLE, HANDLE, *mut u8, *mut u8, *mut Iosb, *mut u8, u32, *const i64, *const u32) -> i32;
type ReadFileFn = unsafe extern "system" fn(HANDLE, *mut u8, u32, *mut u32, *mut OVERLAPPED) -> BOOL;
type Xapu8 = unsafe extern "system" fn(usize, usize, usize, usize, usize, usize, usize, usize) -> usize;

// ---- FIRST lines: one per hook per archive; the path goes into a static buffer -------------

struct PathBuf16(UnsafeCell<[u16; 1024]>);
unsafe impl Sync for PathBuf16 {}
static FIRST_CLAIM: [AtomicBool; 4] = [const { AtomicBool::new(false) }; 4];
static FIRST_LEN: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];
static FIRST_PATH: [PathBuf16; 4] = [const { PathBuf16(UnsafeCell::new([0; 1024])) }; 4];

pub fn first_path(idx: usize) -> String {
    if idx >= 4 {
        return "?".into();
    }
    let n = FIRST_LEN[idx].load(Acquire);
    if n == 0 {
        return "unknown".into();
    }
    // Filled once by the hook before its FIRST record was pushed (Release/Acquire on FIRST_LEN).
    let all: &[u16; 1024] = unsafe { &*FIRST_PATH[idx].0.get() };
    let s = &all[..n.min(1024)];
    String::from_utf16_lossy(s).trim_start_matches(r"\\?\").to_string()
}

// ---- H4 dumps ------------------------------------------------------------------------------

pub const XAPU_SLOTS: usize = 64;
pub const XAPU_BYTES: usize = 256;

struct XapuDump {
    args: [u64; 4],
    ok: [bool; 2],
    raw: [[u8; XAPU_BYTES]; 2],
}
struct XapuCell(UnsafeCell<XapuDump>);
unsafe impl Sync for XapuCell {}
static XAPU_NEXT: AtomicUsize = AtomicUsize::new(0);
static XAPU: [XapuCell; XAPU_SLOTS] = [const { XapuCell(UnsafeCell::new(XapuDump { args: [0; 4], ok: [false; 2], raw: [[0; XAPU_BYTES]; 2] })) }; XAPU_SLOTS];

pub fn format_xapu(r: &Rec) -> String {
    let k = r.idx as usize;
    if k >= XAPU_SLOTS {
        return "XAPU ?".into();
    }
    let d = unsafe { &*XAPU[k].0.get() };
    let n = crate::voice::ctx().map_or(XAPU_BYTES, |c| c.cfg.xapu_dump_bytes as usize).min(XAPU_BYTES);
    let hex = |i: usize| -> String {
        if !d.ok[i] {
            return "unreadable".into();
        }
        d.raw[i][..n].iter().map(|b| format!("{b:02x}")).collect()
    };
    format!(
        "XAPU #{k} tid {} cmd 0x{:x} raw {} | arg1 0x{:x} raw {} | arg2 0x{:x} arg3 0x{:x}",
        r.tid,
        d.args[0],
        hex(0),
        d.args[1],
        hex(1),
        d.args[2],
        d.args[3]
    )
}

// ---- shared read path ----------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arch {
    Story,
    Audio,
    Other,
}

#[inline]
fn arch_of(ctx: &Ctx, id: &Result<FileId, u32>) -> Arch {
    match id {
        Ok(f) if Some(*f) == ctx.story_id => Arch::Story,
        Ok(f) if Some(*f) == ctx.audio_id => Arch::Audio,
        _ => Arch::Other,
    }
}

#[inline]
fn tid() -> u32 {
    unsafe { GetCurrentThreadId() }
}

fn miss(ctx: &Ctx, hook: u8, st: &HookStats, h: HANDLE, o: u64, n: u64, range: Option<usize>, lo: u64, hi: u64, why: Miss) {
    let k = why.index();
    st.missed.fetch_add(1, Relaxed);
    st.misses[k].fetch_add(1, Relaxed);
    stats::MISSED.fetch_add(1, Relaxed);
    if ctx.cfg.log_level >= 1 && stats::MISS_WRITTEN[k].fetch_add(1, Relaxed) < 20 {
        let (x, y) = match why {
            Miss::Crc { got, want } => (got as u64, want as u64),
            Miss::IdQuery { err } => (err as u64, 0),
            Miss::Pending { status } => (status as u64, 0),
            _ => (0, 0),
        };
        logring::push(Rec {
            kind: K_MISSED,
            hook,
            sub: k as u8,
            tid: tid(),
            h: h as u64,
            off: o,
            len: n as u32,
            idx: range.map_or(u32::MAX, |r| r as u32),
            lo,
            hi,
            x,
            y,
            ..Default::default()
        });
    }
}

/// Read statistics per archive, and the one-time FIRST line.
fn account(ctx: &Ctx, hook: u8, st: &HookStats, h: HANDLE, a: Arch, o: u64, n: u64) {
    match a {
        Arch::Story => st.story_read(o, n),
        Arch::Audio => {
            st.audio_reads.fetch_add(1, Relaxed);
            st.audio_bytes.fetch_add(n, Relaxed);
        }
        Arch::Other => {
            st.other_reads.fetch_add(1, Relaxed);
            return;
        }
    }
    let idx = if hook == 1 { 0 } else { 2 } + if a == Arch::Audio { 1 } else { 0 };
    if ctx.cfg.log_level >= 2 && !FIRST_CLAIM[idx].swap(true, Relaxed) {
        let buf = unsafe { &mut *FIRST_PATH[idx].0.get() };
        let len = win::final_path(h, buf);
        FIRST_LEN[idx].store(len, Release);
        logring::push(Rec { kind: K_FIRST, hook, sub: (a == Arch::Audio) as u8, tid: tid(), h: h as u64, idx: idx as u32, ..Default::default() });
    }
}

// ---- Phase 0 log build: reads inside cut_window (log only, gate on or off) -----------------
//
// Nothing here changes what a read returns or whether it is spliced. With cut_window unset (the
// default) none of it runs. Set, the hooks compare every read's offsets with the window (two
// compares); only reads inside it cost an identity query and a handle-mode query (as finish()
// already does on a pack hit), atomics, and at most cut_log ring pushes.

#[inline]
fn in_cut(ctx: &Ctx, o: u64, n: u64) -> bool {
    matches!(ctx.cfg.cut_window, Some((lo, hi)) if o < hi && o.saturating_add(n) > lo)
}

#[inline]
fn cut_push(ctx: &Ctx, r: Rec) {
    let cap = ctx.cfg.cut_log as u64;
    if stats::CUT_WRITTEN.load(Relaxed) < cap && stats::CUT_WRITTEN.fetch_add(1, Relaxed) < cap {
        logring::push(r);
    }
}

/// A completed read of `n` bytes at `o` (`req` asked for) whose offsets touch cut_window: the
/// identity (shared with finish() through `id`), the counters and the first cut_log CUTREAD
/// lines. `pointer`: the offset came from the file pointer before the read (re-checked here).
/// `check_sync`: the read could have been asynchronous, so the handle's mode is queried.
unsafe fn cut_seen(ctx: &Ctx, hook: u8, h: HANDLE, o: u64, n: u64, req: u64, id: &mut Option<Result<FileId, u32>>, check_sync: bool, pointer: bool, gate: bool) {
    let s = &stats::CUT[(hook == 2) as usize];
    if pointer && file_pos(h) != Some(o + n) {
        s.moved.fetch_add(1, Relaxed);
        return;
    }
    let r = *id.get_or_insert_with(|| win::file_id(h));
    if r.is_err() {
        s.idfail.fetch_add(1, Relaxed);
        return;
    }
    if arch_of(ctx, &r) != Arch::Story {
        s.other_file.fetch_add(1, Relaxed);
        return;
    }
    s.reads.fetch_add(1, Relaxed);
    s.bytes.fetch_add(n, Relaxed);
    s.sizes[stats::size_bucket(n)].fetch_add(1, Relaxed);
    if gate {
        s.gate_on.fetch_add(1, Relaxed);
    } else {
        s.gate_off.fetch_add(1, Relaxed);
    }
    let sub = if !check_sync {
        s.pointer.fetch_add(1, Relaxed);
        4
    } else {
        match win::is_synchronous(h) {
            Some(true) => {
                s.sync.fetch_add(1, Relaxed);
                0
            }
            Some(false) => {
                s.async_.fetch_add(1, Relaxed);
                1
            }
            None => {
                s.unknown.fetch_add(1, Relaxed);
                2
            }
        }
    };
    let x = if gate { CUT_GATE_ON } else { 0 } | if pointer { CUT_FROM_POINTER } else { 0 };
    cut_push(ctx, Rec { kind: K_CUTREAD, hook, sub, tid: tid(), h: h as u64, off: o, len: n as u32, x, y: req, ..Default::default() });
}

/// A read still pending when the original returned, its offsets touching cut_window. The handle
/// is NOT queried (see h2_after: a query resets an asynchronous handle's event), so the file is
/// unchecked: another archive read at the same offsets would be counted too.
fn cut_pending(ctx: &Ctx, hook: u8, h: HANDLE, o: u64, len: u64, status: u32, gate: bool) {
    if !in_cut(ctx, o, len) {
        return;
    }
    let s = &stats::CUT[(hook == 2) as usize];
    s.pending.fetch_add(1, Relaxed);
    s.pending_bytes.fetch_add(len, Relaxed);
    let x = if gate { CUT_GATE_ON } else { 0 };
    cut_push(ctx, Rec { kind: K_CUTREAD, hook, sub: 3, tid: tid(), h: h as u64, off: o, len: len as u32, x, y: len, lo: status as u64, ..Default::default() });
}

/// After a successful read of `n` bytes at `o` into `buf` (`requested` bytes asked for).
/// `id`: the identity if already queried.
/// `check_sync`: the read could have been asynchronous (OVERLAPPED, or NtReadFile), so a hit is
/// spliced only on a handle opened for synchronous I/O (unless `splice_async=1`).
/// `pointer`: `o` is the file pointer read before the call (Phase 0 log only).
unsafe fn finish(ctx: &Ctx, hook: u8, st: &HookStats, h: HANDLE, buf: *mut u8, requested: u64, o: u64, n: u64, mut id: Option<Result<FileId, u32>>, check_sync: bool, pointer: bool) {
    if in_cut(ctx, o, n) {
        cut_seen(ctx, hook, h, o, n, requested, &mut id, check_sync, pointer, true);
    }
    if ctx.cfg.log_reads {
        let r = *id.get_or_insert_with(|| win::file_id(h));
        account(ctx, hook, st, h, arch_of(ctx, &r), o, n);
    }
    let Some(p) = ctx.pack.as_ref() else { return };
    let Some(i) = splice::first_overlap(&p.ranges, p.last_end, o, n) else {
        // The bytes asked for overlapped a range but fewer arrived.
        if n < requested {
            if let Some(i) = splice::first_overlap(&p.ranges, p.last_end, o, requested) {
                let r = *id.get_or_insert_with(|| win::file_id(h));
                if arch_of(ctx, &r) == Arch::Story {
                    let rg = p.ranges[i];
                    miss(ctx, hook, st, h, o, n, Some(i), rg.abs.max(o), rg.end().min(o + requested), Miss::Short);
                }
            }
        }
        return;
    };
    let r = *id.get_or_insert_with(|| win::file_id(h));
    match r {
        Err(err) => {
            let rg = p.ranges[i];
            miss(ctx, hook, st, h, o, n, Some(i), rg.abs.max(o), rg.end().min(o + n), Miss::IdQuery { err });
            return;
        }
        Ok(f) if Some(f) != ctx.story_id => return,
        Ok(_) => {}
    }
    st.overlaps.fetch_add(1, Relaxed);
    let level = ctx.cfg.log_level;
    let t = tid();
    if level >= 3 {
        logring::push(Rec { kind: K_OVERLAP, hook, tid: t, h: h as u64, off: o, len: n as u32, idx: i as u32, ..Default::default() });
    }
    if buf.is_null() {
        return;
    }
    if check_sync && !ctx.cfg.splice_async && win::is_synchronous(h) != Some(true) {
        let rg = p.ranges[i];
        miss(ctx, hook, st, h, o, n, Some(i), rg.abs.max(o), rg.end().min(o + n), Miss::Async);
        return;
    }
    // PRIVATE build: the gate again, right at the splice decision (it may have gone off while
    // this read was in the original).
    if !crate::voice::gate_on() {
        return;
    }
    let state = crate::voice::STATE.load(Acquire);
    let cfg = splice::Cfg { verify: ctx.cfg.verify, partial: ctx.cfg.partial };
    let slice = std::slice::from_raw_parts_mut(buf, n as usize);
    splice::apply(&p.ranges, p.blob, i, o, slice, state, cfg, |e| match e {
        Event::Splice { range, lo, hi, crc, written } => {
            if written {
                stats::SPLICES.fetch_add(1, Relaxed);
                stats::SPLICE_BYTES.fetch_add(hi - lo, Relaxed);
                st.spliced.fetch_add(1, Relaxed);
                if in_cut(ctx, lo, hi - lo) {
                    stats::CUT_SPLICES.fetch_add(1, Relaxed);
                }
            } else {
                stats::DRYRUNS.fetch_add(1, Relaxed);
            }
            let line = p.ranges[range].line as usize;
            let prev = ctx.line_hits.get(line).map_or(0, |c| c.fetch_add(1, Relaxed));
            if let Some(w) = ctx.line_bits.get(line / 64) {
                w.fetch_or(1 << (line % 64), Relaxed);
            }
            if level >= 3 || (level == 2 && prev < 3) {
                let c = match crc {
                    CrcKind::Ok => 0,
                    CrcKind::Partial => 1,
                    CrcKind::Off => 2,
                };
                logring::push(Rec {
                    kind: K_SPLICE,
                    hook,
                    sub: c | if written { 0 } else { 0x80 },
                    tid: t,
                    h: h as u64,
                    off: o,
                    len: n as u32,
                    idx: range as u32,
                    lo,
                    hi,
                    ..Default::default()
                });
            }
        }
        Event::Missed { range, lo, hi, why } => miss(ctx, hook, st, h, o, n, Some(range), lo, hi, why),
    });
}

// ---- H2: vodka.exe's NtReadFile ------------------------------------------------------------

/// The file pointer, or None (not a file, or the query failed). Keeps the last error.
#[inline]
unsafe fn file_pos(h: HANDLE) -> Option<u64> {
    let le = GetLastError();
    let mut p = 0i64;
    let ok = SetFilePointerEx(h, 0, &mut p, FILE_CURRENT) != 0 && p >= 0;
    SetLastError(le);
    ok.then_some(p as u64)
}

/// A file-pointer read of `n` bytes that started at `o`: on an overlap with a range, confirms the
/// pointer is now exactly at `o + n` (another thread moving the pointer on a shared handle would
/// make `o` wrong). False (and a `nooffset` miss on story000) if not.
unsafe fn pointer_read_ok(ctx: &Ctx, hook: u8, st: &HookStats, h: HANDLE, o: u64, n: u64, id: &mut Option<Result<FileId, u32>>) -> bool {
    let Some(p) = ctx.pack.as_ref() else { return true };
    if splice::first_overlap(&p.ranges, p.last_end, o, n).is_none() {
        return true;
    }
    if file_pos(h) == Some(o + n) {
        return true;
    }
    let r = *id.get_or_insert_with(|| win::file_id(h));
    if arch_of(ctx, &r) == Arch::Story {
        miss(ctx, hook, st, h, o, n, None, 0, 0, Miss::NoOffset);
        return false;
    }
    // Not story000: finish() ignores it anyway.
    true
}

unsafe extern "system" fn h2(fh: HANDLE, ev: HANDLE, apc: *mut u8, apc_ctx: *mut u8, iosb: *mut Iosb, buf: *mut u8, len: u32, byte_off: *const i64, key: *const u32) -> i32 {
    let real: NtReadFileFn = std::mem::transmute(REAL_H2.load(Acquire));
    if DEPTH.with(|d| d.get()) > 0 {
        // Inside H1 on this thread: H1 does the splice.
        stats::NESTED.fetch_add(1, Relaxed);
        return real(fh, ev, apc, apc_ctx, iosb, buf, len, byte_off, key);
    }
    // PRIVATE build: the gate off, the read passes through untouched (as with no voice mod).
    let ctx = if crate::voice::gate_on() { crate::voice::ctx().filter(|c| c.pack.is_some() || c.cfg.log_reads) } else { None };
    // Phase 0 log build: with the gate off, reads inside cut_window are still observed (log
    // only; nothing spliced, not counted in STATS).
    let cut = if ctx.is_none() { crate::voice::ctx().filter(|c| c.cfg.cut_window.is_some()) } else { None };
    // FILE_USE_FILE_POINTER_POSITION is -2 (LowPart 0xFFFFFFFE, HighPart -1); null means the same.
    let explicit = if byte_off.is_null() || *byte_off < 0 { None } else { Some(*byte_off as u64) };
    // A file-pointer read: the position before it (checked again after it, on a hit).
    let pre = if (ctx.is_some() || cut.is_some()) && explicit.is_none() { file_pos(fh) } else { None };
    let st = real(fh, ev, apc, apc_ctx, iosb, buf, len, byte_off, key);
    if let Some(ctx) = ctx {
        let le = GetLastError();
        h2_after(ctx, fh, iosb, buf, len, explicit, pre, st);
        SetLastError(le);
    } else if let Some(c) = cut {
        let le = GetLastError();
        h2_cut_only(c, fh, iosb, len, explicit, pre, st);
        SetLastError(le);
    }
    st
}

/// Phase 0, the gate off: a read in cut_window is only observed.
unsafe fn h2_cut_only(ctx: &Ctx, fh: HANDLE, iosb: *mut Iosb, len: u32, explicit: Option<u64>, pre: Option<u64>, st: i32) {
    if iosb.is_null() {
        return;
    }
    if st == STATUS_PENDING {
        if let Some(o) = explicit {
            cut_pending(ctx, 2, fh, o, len as u64, st as u32, false);
        }
        return;
    }
    if st < 0 {
        return;
    }
    let n = ((*iosb).information as u64).min(len as u64);
    let (o, pointer) = match (explicit, pre) {
        (Some(o), _) => (o, false),
        (None, Some(o)) => (o, true),
        (None, None) => return,
    };
    if n == 0 || !in_cut(ctx, o, n) {
        return;
    }
    let mut id = None;
    cut_seen(ctx, 2, fh, o, n, len as u64, &mut id, true, pointer, false);
}

unsafe fn h2_after(ctx: &Ctx, fh: HANDLE, iosb: *mut Iosb, buf: *mut u8, len: u32, explicit: Option<u64>, pre: Option<u64>, st: i32) {
    let s = &stats::H2;
    s.calls.fetch_add(1, Relaxed);
    if iosb.is_null() {
        return;
    }
    let mut id: Option<Result<FileId, u32>> = None;
    if st == STATUS_PENDING {
        // Never waited for (the caller's event, APC or completion port owns the completion, and
        // the buffer may be in use before we could splice). The handle is not touched either: a
        // query on an asynchronous handle resets its file-object event, and a caller that waits
        // on the handle itself (no event, as Rust std does for such handles) would then wait
        // forever (seen in the offline test). So a read whose offsets overlap a range is logged
        // as `pending` WITHOUT checking that the file is story000. Async reads always carry an
        // explicit offset.
        if let Some(o) = explicit {
            cut_pending(ctx, 2, fh, o, len as u64, st as u32, true);
        }
        let (Some(p), Some(o)) = (ctx.pack.as_ref(), explicit) else { return };
        let Some(i) = splice::first_overlap(&p.ranges, p.last_end, o, len as u64) else { return };
        let rg = p.ranges[i];
        miss(ctx, 2, s, fh, o, len as u64, Some(i), rg.abs.max(o), rg.end().min(o + len as u64), Miss::Pending { status: st as u32 });
        return;
    }
    if st < 0 {
        return;
    }
    let n = ((*iosb).information as u64).min(len as u64);
    if n == 0 {
        return;
    }
    let o = match (explicit, pre) {
        (Some(o), _) => o,
        (None, Some(o)) => {
            if !pointer_read_ok(ctx, 2, s, fh, o, n, &mut id) {
                return;
            }
            o
        }
        (None, None) => {
            let r = *id.get_or_insert_with(|| win::file_id(fh));
            if arch_of(ctx, &r) == Arch::Story {
                miss(ctx, 2, s, fh, 0, n, None, 0, 0, Miss::NoOffset);
            } else if ctx.cfg.log_reads {
                account(ctx, 2, s, fh, arch_of(ctx, &r), 0, n);
            }
            return;
        }
    };
    finish(ctx, 2, s, fh, buf, len as u64, o, n, id, true, explicit.is_none());
}

// ---- H1: the game's ReadFile ---------------------------------------------------------------

unsafe extern "system" fn h1(h: HANDLE, buf: *mut u8, len: u32, nread: *mut u32, ov: *mut OVERLAPPED) -> BOOL {
    let d = DEPTH.with(|c| c.get());
    if d > 0 {
        // Re-entered on this thread: a re-hook that chains back to us. Call the first original
        // only (never REAL_H1, which may be that re-hook: an endless loop).
        stats::REENTERED.fetch_add(1, Relaxed);
        let first = REAL_H1_FIRST.load(Acquire);
        let real: ReadFileFn = std::mem::transmute(if first != 0 { first } else { REAL_H1.load(Acquire) });
        return real(h, buf, len, nread, ov);
    }
    let real: ReadFileFn = std::mem::transmute(REAL_H1.load(Acquire));
    // PRIVATE build: the gate off, the read passes through untouched (as with no voice mod).
    let ctx = if crate::voice::gate_on() { crate::voice::ctx().filter(|c| c.pack.is_some() || c.cfg.log_reads) } else { None };
    // Phase 0 log build: the gate off, cut_window reads are still observed (log only).
    let cut = if ctx.is_none() { crate::voice::ctx().filter(|c| c.cfg.cut_window.is_some()) } else { None };
    let pre = if (ctx.is_some() || cut.is_some()) && ov.is_null() { file_pos(h) } else { None };
    DEPTH.with(|c| c.set(d + 1));
    let r = real(h, buf, len, nread, ov);
    let le = GetLastError();
    DEPTH.with(|c| c.set(d));
    if let Some(ctx) = ctx {
        h1_after(ctx, h, buf, len, nread, ov, r, le, pre);
        SetLastError(le);
    } else if let Some(c) = cut {
        h1_cut_only(c, h, len, nread, ov, r, le, pre);
        SetLastError(le);
    }
    r
}

/// Phase 0, the gate off: a read in cut_window is only observed.
unsafe fn h1_cut_only(ctx: &Ctx, h: HANDLE, len: u32, nread: *mut u32, ov: *mut OVERLAPPED, r: BOOL, le: u32, pre: Option<u64>) {
    let mut id = None;
    if ov.is_null() {
        if r == 0 || nread.is_null() {
            return;
        }
        let n = (*nread as u64).min(len as u64);
        let Some(o) = pre else { return };
        if n > 0 && in_cut(ctx, o, n) {
            cut_seen(ctx, 1, h, o, n, len as u64, &mut id, false, true, false);
        }
        return;
    }
    let off = (*ov).Anonymous.Anonymous;
    let o = (off.OffsetHigh as u64) << 32 | off.Offset as u64;
    if r == 0 {
        if le == ERROR_IO_PENDING {
            cut_pending(ctx, 1, h, o, len as u64, le, false);
        }
        return;
    }
    let n = (if nread.is_null() { (*ov).InternalHigh as u64 } else { *nread as u64 }).min(len as u64);
    if n > 0 && in_cut(ctx, o, n) {
        cut_seen(ctx, 1, h, o, n, len as u64, &mut id, true, false, false);
    }
}

unsafe fn h1_after(ctx: &Ctx, h: HANDLE, buf: *mut u8, len: u32, nread: *mut u32, ov: *mut OVERLAPPED, r: BOOL, le: u32, pre: Option<u64>) {
    let s = &stats::H1;
    s.calls.fetch_add(1, Relaxed);
    let mut id: Option<Result<FileId, u32>> = None;
    let (o, n);
    if ov.is_null() {
        if r == 0 || nread.is_null() {
            return;
        }
        n = *nread as u64;
        if n == 0 {
            return;
        }
        o = match pre {
            Some(p) => p,
            None => {
                let rr = *id.get_or_insert_with(|| win::file_id(h));
                if arch_of(ctx, &rr) == Arch::Story {
                    miss(ctx, 1, s, h, 0, n, None, 0, 0, Miss::NoOffset);
                } else if ctx.cfg.log_reads {
                    account(ctx, 1, s, h, arch_of(ctx, &rr), 0, n);
                }
                return;
            }
        };
        if !pointer_read_ok(ctx, 1, s, h, o, n.min(len as u64), &mut id) {
            return;
        }
        finish(ctx, 1, s, h, buf, len as u64, o, n.min(len as u64), id, false, true);
        return;
    }
    let off = (*ov).Anonymous.Anonymous;
    o = (off.OffsetHigh as u64) << 32 | off.Offset as u64;
    if r == 0 {
        if le != ERROR_IO_PENDING {
            return;
        }
        // Never waited for: our wait could eat an auto-reset event's signal (the game would hang)
        // or race a completion port thread that already owns the buffer. And the handle is not
        // queried (see h2_after: a query resets an asynchronous handle's event). A read whose
        // offsets overlap a range is logged as `pending`, file not checked.
        cut_pending(ctx, 1, h, o, len as u64, le, true);
        let Some(p) = ctx.pack.as_ref() else { return };
        let Some(i) = splice::first_overlap(&p.ranges, p.last_end, o, len as u64) else { return };
        let rg = p.ranges[i];
        miss(ctx, 1, s, h, o, len as u64, Some(i), rg.abs.max(o), rg.end().min(o + len as u64), Miss::Pending { status: le });
        return;
    }
    n = if nread.is_null() { (*ov).InternalHigh as u64 } else { *nread as u64 };
    if n == 0 {
        return;
    }
    // Completed at once, but the handle may be asynchronous (its event or completion port has
    // already been signalled): finish() checks the handle's mode on a hit.
    finish(ctx, 1, s, h, buf, len as u64, o, n.min(len as u64), id, true, false);
}
// ---- H4: the game's XApuEnqueueCommand (log only) ------------------------------------------

unsafe extern "system" fn h4(a0: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize, a6: usize, a7: usize) -> usize {
    // The arguments are probed before the call (the command as it is enqueued). The signature is
    // unknown: eight integer arguments are passed on unchanged (extra ones are lost, and float
    // arguments in XMM0-3 may be clobbered by the probe). That is why H4 is OFF by default
    // (hook_h4=0); it only logs, and a register-preserving stub is the fix before turning it on.
    let d = DEPTH4.with(|c| c.get());
    if d > 0 {
        stats::REENTERED.fetch_add(1, Relaxed);
        let first = REAL_H4_FIRST.load(Acquire);
        let real: Xapu8 = std::mem::transmute(if first != 0 { first } else { REAL_H4.load(Acquire) });
        return real(a0, a1, a2, a3, a4, a5, a6, a7);
    }
    if let Some(ctx) = crate::voice::ctx() {
        h4_probe(ctx, a0, a1, a2, a3);
    }
    let real: Xapu8 = std::mem::transmute(REAL_H4.load(Acquire));
    DEPTH4.with(|c| c.set(d + 1));
    let r = real(a0, a1, a2, a3, a4, a5, a6, a7);
    DEPTH4.with(|c| c.set(d));
    r
}

unsafe fn h4_probe(ctx: &Ctx, a0: usize, a1: usize, a2: usize, a3: usize) {
    stats::XAPU_CALLS.fetch_add(1, Relaxed);
    let want = ctx.cfg.xapu_dump as usize;
    if XAPU_NEXT.load(Relaxed) < want {
        let k = XAPU_NEXT.fetch_add(1, Relaxed);
        if k < want && k < XAPU_SLOTS {
            let d = &mut *XAPU[k].0.get();
            d.args = [a0 as u64, a1 as u64, a2 as u64, a3 as u64];
            let nb = (ctx.cfg.xapu_dump_bytes as usize).min(XAPU_BYTES);
            d.ok[0] = win::bytes(a0, &mut d.raw[0][..nb]);
            d.ok[1] = win::bytes(a1, &mut d.raw[1][..nb]);
            logring::push(Rec { kind: K_XAPU, hook: 4, tid: tid(), idx: k as u32, ..Default::default() });
        }
    }
    let Some((po, lo)) = ctx.cfg.xapu_layout else { return };
    let Some(p) = ctx.pack.as_ref() else { return };
    if p.probes.is_empty() {
        return;
    }
    let (Some(ptr), Some(len)) = (win::u64_at(a0 + po as usize), win::u32_at(a0 + lo as usize)) else { return };
    let len = len as usize;
    if !p.probe_len_known(len) {
        return;
    }
    let mut pkt = [0u8; 1275];
    if !win::bytes(ptr as usize, &mut pkt[..len]) {
        return;
    }
    let hash = crate::voice::crc::fnv1a64(&pkt[..len]);
    let hits = p.probes_for(hash);
    let hits: &[crate::voice::pack::Probe] = hits.iter().position(|q| q.pkt_len as usize == len).map_or(&[], |a| &hits[a..]);
    if hits.is_empty() {
        return;
    }
    let vicki = hits.iter().any(|q| q.kind == 1);
    let lucia = hits.iter().any(|q| q.kind == 0);
    let class: u8 = match (vicki, lucia) {
        (true, false) => 0,
        (false, true) => 1,
        _ => 2,
    };
    [&stats::DEC_VICKI, &stats::DEC_LUCIA, &stats::DEC_AMBIG][class as usize].fetch_add(1, Relaxed);
    let line = hits[0].line as usize;
    if let Some(c) = ctx.dec_written.get(line * 3 + class as usize) {
        if c.fetch_add(1, Relaxed) < 3 {
            logring::push(Rec { kind: K_DECODER, hook: 4, sub: class, tid: tid(), idx: line as u32, len: len as u32, x: hash, ..Default::default() });
        }
    }
}

// ---- installing ----------------------------------------------------------------------------

/// Swaps the pointer in an import slot from `expected` to `new`; false if it held something else.
/// The page is made writable only if it is not already, and its old protection is NOT put back:
/// putting it back could race VODKA writing the same slot (its write would fault). The slots are
/// in the game's .rdata (not executable), so read-write takes no execute right away.
unsafe fn swap_slot(slot: usize, expected: usize, new: usize) -> bool {
    let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
    let writable = VirtualQuery(slot as _, &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) != 0
        && mbi.Protect & (PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY) != 0;
    if !writable {
        let mut prot = 0;
        if VirtualProtect(slot as _, 8, PAGE_READWRITE, &mut prot) == 0 {
            return false;
        }
    }
    AtomicUsize::from_ptr(slot as *mut usize).compare_exchange(expected, new, SeqCst, SeqCst).is_ok()
}

fn read_slot(slot: usize) -> Option<usize> {
    win::u64_at(slot).map(|v| v as usize)
}

fn self_ref(addr: usize) -> String {
    win::describe(addr)
}

/// H2: vodka.exe's import of ntdll!NtReadFile (at load).
pub fn install_h2() {
    let host = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    let Some(slot) = win::import_slot(host, "ntdll.dll", "NtReadFile") else {
        logring::text("HOOK H2 FAIL import slot not found");
        return;
    };
    let Some(before) = read_slot(slot) else {
        logring::text(format!("HOOK H2 FAIL slot 0x{slot:x} unreadable"));
        return;
    };
    let ours = h2 as *const () as usize;
    REAL_H2.store(before, SeqCst);
    let ok = unsafe { swap_slot(slot, before, ours) };
    logring::text(format!(
        "HOOK H2 NtReadFile slot 0x{slot:x} (host+0x{:x}) before 0x{before:x} ({}) after 0x{ours:x} ({}) {}",
        slot - host,
        self_ref(before),
        self_ref(ours),
        if ok { "ok" } else { "FAILED (slot changed or not writable)" }
    ));
}

struct Watched {
    name: &'static str,
    hook: usize,
    slot: usize,
    ours: usize,
    real: &'static AtomicUsize,
    first: &'static AtomicUsize,
    reswaps: u32,
    active: bool,
    last_bad: usize,
}

pub static WD_CHECKS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
pub static WD_LOST: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
pub static WD_RESWAPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
pub static WD_ON: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];

pub fn watchdog_lines() -> Vec<String> {
    (0..2)
        .filter(|&k| WD_ON[k].load(Relaxed))
        .map(|k| {
            format!(
                "WATCHDOG {} slot intact checks={} lost={} reswaps={}",
                ["H1", "H4"][k],
                WD_CHECKS[k].load(Relaxed),
                WD_LOST[k].load(Relaxed),
                WD_RESWAPS[k].load(Relaxed)
            )
        })
        .collect()
}

/// H1 and H4: waits for VODKA to fill each slot with a pointer into vodka.exe, waits a little
/// more for its title hooks, swaps, then watches the slots for good.
pub fn slot_thread(cfg: &'static crate::voice::ini::Cfg, game: usize, found_at: Instant) {
    let host = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    let Some((vlo, vhi)) = win::image_range(host) else {
        logring::text("HOOK H1/H4 FAIL: the host exe's image size unreadable");
        return;
    };
    let in_vodka = |v: usize| v >= vlo && v < vhi;
    let mut list: Vec<Watched> = Vec::new();
    for (enabled, name, hook, rva, ours, real, first) in [
        (cfg.hook_h1, "H1 ReadFile", 0usize, H1_SLOT_RVA, h1 as *const () as usize, &REAL_H1, &REAL_H1_FIRST),
        (cfg.hook_h4, "H4 XApuEnqueueCommand", 1usize, H4_SLOT_RVA, h4 as *const () as usize, &REAL_H4, &REAL_H4_FIRST),
    ] {
        let short = name.split(' ').next().unwrap_or(name);
        if !enabled {
            logring::text(format!("HOOK {short} off by ini"));
            continue;
        }
        list.push(Watched { name, hook, slot: game + rva, ours, real, first, reswaps: 0, active: false, last_bad: 0 });
    }
    let deadline = Duration::from_millis(cfg.h1_wait_ms);
    for w in list.iter_mut() {
        let short = w.name.split(' ').next().unwrap_or(w.name);
        // 1. Until the slot points into vodka.exe.
        let mut last;
        let mut filled = false;
        loop {
            last = read_slot(w.slot).unwrap_or(0);
            if in_vodka(last) {
                filled = true;
                break;
            }
            if found_at.elapsed() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if !filled {
            logring::text(format!("HOOK {short} TIMEOUT after {} ms: slot 0x{:x} value 0x{last:x} ({})", found_at.elapsed().as_millis(), w.slot, self_ref(last)));
            continue;
        }
        let filled_ms = found_at.elapsed().as_millis();
        // 2. VODKA's title hooks go in after the slot is filled.
        std::thread::sleep(Duration::from_millis(cfg.h1_settle_ms));
        let v = read_slot(w.slot).unwrap_or(0);
        if !in_vodka(v) {
            logring::text(format!("HOOK {short} REFUSED slot 0x{:x} value 0x{v:x} points into {}, not the host exe", w.slot, self_ref(v)));
            continue;
        }
        w.real.store(v, SeqCst);
        w.first.store(v, SeqCst);
        if unsafe { swap_slot(w.slot, v, w.ours) } {
            w.active = true;
            WD_ON[w.hook].store(true, Relaxed);
            logring::text(format!(
                "HOOK {} slot 0x{:x} before 0x{v:x} ({}) after 0x{:x} ({}) waited {} ms (filled after {filled_ms} ms) ok",
                w.name,
                w.slot,
                self_ref(v),
                w.ours,
                self_ref(w.ours),
                found_at.elapsed().as_millis()
            ));
        } else {
            logring::text(format!("HOOK {short} FAILED: slot 0x{:x} changed or not writable", w.slot));
        }
    }
    // 3. The watchdog (silent while every slot is intact).
    let max = cfg.watchdog_max_reswaps;
    loop {
        std::thread::sleep(Duration::from_millis(cfg.watchdog_ms));
        if !list.iter().any(|w| w.active) {
            return;
        }
        for w in list.iter_mut().filter(|w| w.active) {
            let short = w.name.split(' ').next().unwrap_or(w.name);
            WD_CHECKS[w.hook].fetch_add(1, Relaxed);
            let v = read_slot(w.slot).unwrap_or(0);
            if v == w.ours {
                continue;
            }
            WD_LOST[w.hook].fetch_add(1, Relaxed);
            if w.reswaps >= max {
                logring::text(format!("WATCHDOG {short} giving up after {max} reswaps"));
                w.active = false;
                continue;
            }
            if !in_vodka(v) {
                // Written once per new value, not every check.
                if v != w.last_bad {
                    w.last_bad = v;
                    logring::text(format!("WATCHDOG {short} slot LOST 0x{:x} now 0x{v:x} ({}) not in the host exe -> not reswapped", w.slot, self_ref(v)));
                }
                continue;
            }
            // The slot's new value becomes the original our hook calls. If it saved our hook as
            // its own original and calls back into it, the re-entry goes to the first original
            // (REAL_H*_FIRST, DEPTH/DEPTH4): no loop.
            w.real.store(v, SeqCst);
            if unsafe { swap_slot(w.slot, v, w.ours) } {
                w.reswaps += 1;
                WD_RESWAPS[w.hook].fetch_add(1, Relaxed);
                logring::text(format!("WATCHDOG {short} slot LOST 0x{:x} now 0x{v:x} ({}) -> reswapped ({}/{max})", w.slot, self_ref(v), w.reswaps));
            }
        }
    }
}

/// The real hook functions on real files (no game): H1 and H2 on top of kernel32's ReadFile and
/// ntdll's NtReadFile, with a published context whose story000 is a temporary file.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::pack::build::{leak, pack, RangeIn};
    use std::io::{Seek, SeekFrom, Write};
    use std::os::windows::io::AsRawHandle;
    use std::sync::atomic::{AtomicU32, AtomicU64};
    use windows_sys::Win32::System::LibraryLoader::GetProcAddress;

    unsafe fn proc(dll: &str, name: &[u8]) -> usize {
        let w = win::wide(dll);
        GetProcAddress(GetModuleHandleW(w.as_ptr()), name.as_ptr()).map_or(0, |f| f as usize)
    }

    /// Stands in for VODKA's ReadFile: it reads through H2 (a nested call on the same thread).
    unsafe extern "system" fn nested_readfile(h: HANDLE, buf: *mut u8, len: u32, nread: *mut u32, _ov: *mut OVERLAPPED) -> BOOL {
        let mut iosb = Iosb { status: 0, information: 0 };
        let st = h2(h, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf, len, std::ptr::null(), std::ptr::null());
        if st < 0 {
            return 0;
        }
        *nread = iosb.information as u32;
        1
    }

    #[test]
    fn hooks_on_real_files() {
        let dir = std::env::temp_dir().join(format!("vv-hooktest-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let archive: Vec<u8> = (0..0x20000u32).map(|i| (i.wrapping_mul(31) ^ (i >> 5)) as u8).collect();
        let (pa, pb) = (dir.join("story000.rpf"), dir.join("audio.rpf"));
        std::fs::File::create(&pa).unwrap().write_all(&archive).unwrap();
        std::fs::File::create(&pb).unwrap().write_all(&archive).unwrap();
        let repl = vec![0xC3u8; 0x100];
        let ranges = vec![RangeIn { abs: 0x3000, orig: archive[0x3000..0x3100].to_vec(), repl: repl.clone(), line_id: 0x0c33f538 }];
        let p = crate::voice::pack::Pack::parse(leak(pack(archive.len() as u64, &[(0, 16, crate::voice::crc::crc32(&archive[..16]))], &ranges, &[]))).unwrap();
        let mut expected = archive.clone();
        expected[0x3000..0x3100].copy_from_slice(&repl);

        let mut fa = std::fs::File::open(&pa).unwrap();
        let mut fb = std::fs::File::open(&pb).unwrap();
        let ha = fa.as_raw_handle() as HANDLE;
        let hb = fb.as_raw_handle() as HANDLE;
        let story_id = win::file_id(ha).unwrap();
        let audio_id = win::file_id(hb).unwrap();
        assert_ne!(story_id, audio_id);
        let mut cfg = crate::voice::ini::Cfg::default();
        cfg.log_level = 0;
        let ctx = Box::new(Ctx {
            cfg,
            pack: Some(p),
            story_id: Some(story_id),
            audio_id: Some(audio_id),
            line_hits: vec![AtomicU32::new(0)].into_boxed_slice(),
            line_bits: vec![AtomicU64::new(0)].into_boxed_slice(),
            dec_written: (0..3).map(|_| AtomicU32::new(0)).collect(),
        });
        crate::voice::CTX.store(Box::into_raw(ctx), SeqCst);
        crate::voice::STATE.store(crate::voice::splice::ARMED, SeqCst);
        // PRIVATE build: the user's gate on (the gate-off case is at the end).
        crate::voice::GATE.store(true, SeqCst);
        unsafe {
            REAL_H1.store(proc("kernel32.dll", b"ReadFile\0"), SeqCst);
            REAL_H2.store(proc("ntdll.dll", b"NtReadFile\0"), SeqCst);
        }
        assert_ne!(REAL_H1.load(SeqCst), 0);
        assert_ne!(REAL_H2.load(SeqCst), 0);

        // H1, file-pointer read spanning the whole range.
        let mut buf = vec![0u8; 0x300];
        let mut n = 0u32;
        fa.seek(SeekFrom::Start(0x2F00)).unwrap();
        let ok = unsafe { h1(ha, buf.as_mut_ptr(), 0x300, &mut n, std::ptr::null_mut()) };
        assert!(ok != 0 && n == 0x300);
        assert_eq!(buf, &expected[0x2F00..0x3200], "H1 file pointer");

        // H1, OVERLAPPED offset, partial overlap (the range's tail).
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.Anonymous.Anonymous.Offset = 0x3080;
        let mut buf = vec![0u8; 0x200];
        let ok = unsafe { h1(ha, buf.as_mut_ptr(), 0x200, &mut n, &mut ov) };
        assert!(ok != 0 && n == 0x200);
        assert_eq!(buf, &expected[0x3080..0x3280], "H1 OVERLAPPED partial");

        // H1 on the other archive at the same offsets: untouched.
        fb.seek(SeekFrom::Start(0x2F00)).unwrap();
        let mut buf = vec![0u8; 0x300];
        let ok = unsafe { h1(hb, buf.as_mut_ptr(), 0x300, &mut n, std::ptr::null_mut()) };
        assert!(ok != 0);
        assert_eq!(buf, &archive[0x2F00..0x3200], "H1 other file untouched");

        // H2 with an explicit ByteOffset.
        let mut iosb = Iosb { status: 0, information: 0 };
        let off: i64 = 0x2F80;
        let mut buf = vec![0u8; 0x200];
        let st = unsafe { h2(ha, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x200, &off, std::ptr::null()) };
        assert_eq!(st, 0);
        assert_eq!(iosb.information, 0x200);
        assert_eq!(buf, &expected[0x2F80..0x3180], "H2 ByteOffset");

        // H2 with no ByteOffset (the file pointer).
        fa.seek(SeekFrom::Start(0x3010)).unwrap();
        let mut buf = vec![0u8; 0x40];
        let st = unsafe { h2(ha, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x40, std::ptr::null(), std::ptr::null()) };
        assert_eq!(st, 0);
        assert_eq!(buf, &expected[0x3010..0x3050], "H2 file pointer");

        // H2 at end of file: fails, nothing touched, no panic.
        let off: i64 = archive.len() as i64;
        let st = unsafe { h2(ha, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x40, &off, std::ptr::null()) };
        assert!(st < 0);

        // Nested: H1 whose original reads through H2 on the same thread splices once.
        let nested0 = stats::NESTED.load(SeqCst);
        REAL_H1.store(nested_readfile as *const () as usize, SeqCst);
        fa.seek(SeekFrom::Start(0x2F00)).unwrap();
        let mut buf = vec![0u8; 0x300];
        let ok = unsafe { h1(ha, buf.as_mut_ptr(), 0x300, &mut n, std::ptr::null_mut()) };
        assert!(ok != 0 && n == 0x300);
        assert_eq!(buf, &expected[0x2F00..0x3200], "nested");
        assert_eq!(stats::NESTED.load(SeqCst), nested0 + 1);
        assert_eq!(DEPTH.with(|d| d.get()), 0);

        // DRYRUN: matched but not written.
        crate::voice::STATE.store(crate::voice::splice::DRYRUN, SeqCst);
        let off: i64 = 0x2F00;
        let mut buf = vec![0u8; 0x300];
        let d0 = stats::DRYRUNS.load(SeqCst);
        unsafe { h2(ha, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x300, &off, std::ptr::null()) };
        assert_eq!(buf, &archive[0x2F00..0x3200], "dry run untouched");
        assert_eq!(stats::DRYRUNS.load(SeqCst), d0 + 1);

        assert!(stats::H1.story_reads.load(SeqCst) >= 2);
        assert!(stats::H1.audio_reads.load(SeqCst) >= 1);

        // ---- the review fixes ----
        crate::voice::STATE.store(crate::voice::splice::ARMED, SeqCst);
        let k32_readfile = unsafe { proc("kernel32.dll", b"ReadFile\0") };

        // Re-entry (review 1 finding 3): a "re-hook" that saved h1 as its original calls it
        // again. The inner h1 goes to the first original: one splice, no loop.
        unsafe extern "system" fn rehook(h: HANDLE, buf: *mut u8, len: u32, nread: *mut u32, ov: *mut OVERLAPPED) -> BOOL {
            h1(h, buf, len, nread, ov)
        }
        REAL_H1_FIRST.store(k32_readfile, SeqCst);
        REAL_H1.store(rehook as *const () as usize, SeqCst);
        let re0 = stats::REENTERED.load(SeqCst);
        fa.seek(SeekFrom::Start(0x2F00)).unwrap();
        let mut buf = vec![0u8; 0x300];
        let ok = unsafe { h1(ha, buf.as_mut_ptr(), 0x300, &mut n, std::ptr::null_mut()) };
        assert!(ok != 0 && n == 0x300);
        assert_eq!(buf, &expected[0x2F00..0x3200], "re-entry: spliced once");
        assert_eq!(stats::REENTERED.load(SeqCst), re0 + 1);
        assert_eq!(DEPTH.with(|d| d.get()), 0);

        // The file pointer moved by "another thread" during the read (review 1 finding 4): the
        // offset cannot be trusted, nothing is spliced, `nooffset` is counted.
        unsafe extern "system" fn read_then_seek(h: HANDLE, buf: *mut u8, len: u32, nread: *mut u32, ov: *mut OVERLAPPED) -> BOOL {
            let real: ReadFileFn = std::mem::transmute(proc("kernel32.dll", b"ReadFile\0"));
            let r = real(h, buf, len, nread, ov);
            let mut p = 0i64;
            SetFilePointerEx(h, 0x10, &mut p, 0);
            r
        }
        REAL_H1.store(read_then_seek as *const () as usize, SeqCst);
        let no0 = stats::H1.misses[Miss::NoOffset.index()].load(SeqCst);
        fa.seek(SeekFrom::Start(0x2F00)).unwrap();
        let mut buf = vec![0u8; 0x300];
        let ok = unsafe { h1(ha, buf.as_mut_ptr(), 0x300, &mut n, std::ptr::null_mut()) };
        assert!(ok != 0 && n == 0x300);
        assert_eq!(buf, &archive[0x2F00..0x3200], "moved pointer: not spliced");
        assert_eq!(stats::H1.misses[Miss::NoOffset.index()].load(SeqCst), no0 + 1);
        REAL_H1.store(k32_readfile, SeqCst);

        // A handle opened for asynchronous I/O (review 1 findings 1 and 8): the hooks never
        // wait and never splice; the read is counted as `pending` or `async`.
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::System::IO::GetOverlappedResult;
        use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};
        let fo = std::fs::OpenOptions::new().read(true).custom_flags(0x4000_0000).open(&pa).unwrap();
        let ho = fo.as_raw_handle() as HANDLE;
        assert_eq!(win::is_synchronous(ho), Some(false));
        assert_eq!(win::is_synchronous(ha), Some(true));
        let refused = |s: &HookStats| s.misses[Miss::Pending { status: 0 }.index()].load(SeqCst) + s.misses[Miss::Async.index()].load(SeqCst);
        let r0 = refused(&stats::H1);
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.Anonymous.Anonymous.Offset = 0x2F00;
        let mut buf = vec![0u8; 0x300];
        unsafe { h1(ho, buf.as_mut_ptr(), 0x300, std::ptr::null_mut(), &mut ov) };
        let mut got = 0u32;
        assert!(unsafe { GetOverlappedResult(ho, &ov, &mut got, 1) } != 0);
        assert_eq!(got, 0x300);
        assert_eq!(buf, &archive[0x2F00..0x3200], "H1 async handle: never spliced");
        assert_eq!(refused(&stats::H1), r0 + 1);
        let r0 = refused(&stats::H2);
        let off: i64 = 0x2F00;
        let mut iosb = Iosb { status: 0, information: 0 };
        let mut buf = vec![0u8; 0x300];
        let st = unsafe { h2(ho, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x300, &off, std::ptr::null()) };
        if st == STATUS_PENDING {
            unsafe { WaitForSingleObject(ho, INFINITE) };
        }
        assert_eq!(iosb.information, 0x300);
        assert_eq!(buf, &archive[0x2F00..0x3200], "H2 async handle: never spliced");
        assert_eq!(refused(&stats::H2), r0 + 1);
        drop(fo);

        // PRIVATE build: the gate off with splicing ARMED: H1 and H2 pass every read through
        // untouched and do not even count it (as with no voice mod).
        crate::voice::GATE.store(false, SeqCst);
        let (c1, c2) = (stats::H1.calls.load(SeqCst), stats::H2.calls.load(SeqCst));
        let s0 = stats::SPLICES.load(SeqCst);
        fa.seek(SeekFrom::Start(0x2F00)).unwrap();
        let mut buf = vec![0u8; 0x300];
        let ok = unsafe { h1(ha, buf.as_mut_ptr(), 0x300, &mut n, std::ptr::null_mut()) };
        assert!(ok != 0 && n == 0x300);
        assert_eq!(buf, &archive[0x2F00..0x3200], "gate off: H1 untouched");
        let off: i64 = 0x2F80;
        let mut iosb = Iosb { status: 0, information: 0 };
        let mut buf = vec![0u8; 0x200];
        let st = unsafe { h2(ha, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x200, &off, std::ptr::null()) };
        assert_eq!(st, 0);
        assert_eq!(buf, &archive[0x2F80..0x3180], "gate off: H2 untouched");
        assert_eq!((stats::H1.calls.load(SeqCst), stats::H2.calls.load(SeqCst)), (c1, c2), "gate off: not even counted");
        assert_eq!(stats::SPLICES.load(SeqCst), s0);
        // On again: spliced again.
        crate::voice::GATE.store(true, SeqCst);
        let mut buf = vec![0u8; 0x200];
        unsafe { h2(ha, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x200, &off, std::ptr::null()) };
        assert_eq!(buf, &expected[0x2F80..0x3180], "gate on again: spliced");
        crate::voice::GATE.store(false, SeqCst);

        // ---- Phase 0 log build: cut_window reads observed, gate on or off; nothing changes ----
        let p2 = crate::voice::pack::Pack::parse(leak(pack(archive.len() as u64, &[(0, 16, crate::voice::crc::crc32(&archive[..16]))], &ranges, &[]))).unwrap();
        let mut cfg = crate::voice::ini::Cfg::default();
        cfg.log_level = 0;
        cfg.cut_window = Some((0x2000, 0x4000));
        cfg.cut_log = 0;
        let ctx2 = Box::new(Ctx {
            cfg,
            pack: Some(p2),
            story_id: Some(story_id),
            audio_id: Some(audio_id),
            line_hits: vec![AtomicU32::new(0)].into_boxed_slice(),
            line_bits: vec![AtomicU64::new(0)].into_boxed_slice(),
            dec_written: (0..3).map(|_| AtomicU32::new(0)).collect(),
        });
        crate::voice::CTX.store(Box::into_raw(ctx2), SeqCst);
        let c = |k: usize, f: fn(&stats::CutStats) -> &AtomicU64| f(&stats::CUT[k]).load(SeqCst);
        // Gate off, H2 explicit offset inside the window: untouched, counted as gate_off, STATS not.
        let (c2, r0, g0, s0) = (stats::H2.calls.load(SeqCst), c(1, |s| &s.reads), c(1, |s| &s.gate_off), c(1, |s| &s.sync));
        let off: i64 = 0x2F80;
        let mut iosb = Iosb { status: 0, information: 0 };
        let mut buf = vec![0u8; 0x200];
        let st = unsafe { h2(ha, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x200, &off, std::ptr::null()) };
        assert_eq!(st, 0);
        assert_eq!(buf, &archive[0x2F80..0x3180], "cut, gate off: H2 untouched");
        assert_eq!((c(1, |s| &s.reads), c(1, |s| &s.gate_off), c(1, |s| &s.sync)), (r0 + 1, g0 + 1, s0 + 1));
        assert_eq!(stats::H2.calls.load(SeqCst), c2, "cut, gate off: STATS not counted");
        // Outside the window: not counted.
        let off: i64 = 0x5000;
        unsafe { h2(ha, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x200, &off, std::ptr::null()) };
        assert_eq!(c(1, |s| &s.reads), r0 + 1, "outside the window");
        // Another file at the same offsets: other_file.
        let o0 = c(1, |s| &s.other_file);
        let off: i64 = 0x2F80;
        unsafe { h2(hb, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x200, &off, std::ptr::null()) };
        assert_eq!((c(1, |s| &s.reads), c(1, |s| &s.other_file)), (r0 + 1, o0 + 1));
        // Gate off, H1 file-pointer read: untouched, counted as pointer.
        let (r1, p1) = (c(0, |s| &s.reads), c(0, |s| &s.pointer));
        fa.seek(SeekFrom::Start(0x2F00)).unwrap();
        let mut buf = vec![0u8; 0x300];
        let ok = unsafe { h1(ha, buf.as_mut_ptr(), 0x300, &mut n, std::ptr::null_mut()) };
        assert!(ok != 0 && n == 0x300);
        assert_eq!(buf, &archive[0x2F00..0x3200], "cut, gate off: H1 untouched");
        assert_eq!((c(0, |s| &s.reads), c(0, |s| &s.pointer)), (r1 + 1, p1 + 1));
        // Gate off, asynchronous handle through H1: pending, or completed at once on an async handle.
        let fo = std::fs::OpenOptions::new().read(true).custom_flags(0x4000_0000).open(&pa).unwrap();
        let ho = fo.as_raw_handle() as HANDLE;
        let a0 = c(0, |s| &s.pending) + c(0, |s| &s.async_);
        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.Anonymous.Anonymous.Offset = 0x2F00;
        let mut buf = vec![0u8; 0x300];
        unsafe { h1(ho, buf.as_mut_ptr(), 0x300, std::ptr::null_mut(), &mut ov) };
        let mut got = 0u32;
        assert!(unsafe { GetOverlappedResult(ho, &ov, &mut got, 1) } != 0);
        assert_eq!(buf, &archive[0x2F00..0x3200], "cut, gate off: async untouched");
        assert_eq!(c(0, |s| &s.pending) + c(0, |s| &s.async_), a0 + 1);
        drop(fo);
        // Gate on: spliced exactly as before, counted as gate_on and as a cutscene splice.
        crate::voice::GATE.store(true, SeqCst);
        let (gon, cs0) = (c(1, |s| &s.gate_on), stats::CUT_SPLICES.load(SeqCst));
        let off: i64 = 0x2F80;
        let mut buf = vec![0u8; 0x200];
        unsafe { h2(ha, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), &mut iosb, buf.as_mut_ptr(), 0x200, &off, std::ptr::null()) };
        assert_eq!(buf, &expected[0x2F80..0x3180], "cut, gate on: spliced as before");
        assert_eq!((c(1, |s| &s.gate_on), stats::CUT_SPLICES.load(SeqCst)), (gon + 1, cs0 + 1));
        crate::voice::GATE.store(false, SeqCst);
        assert!(stats::cut_lines(1)[1].starts_with("CUTSTATS t=1s H2 reads="));

        crate::voice::STATE.store(crate::voice::splice::OFF, SeqCst);
        drop((fa, fb));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
