//! vicki-voice.log (PACK-FORMAT.md section 7). The hooks push fixed binary records into a
//! lock-free bounded ring (Vyukov's MPMC queue, drained by one writer thread); a record that does
//! not fit is counted as `logdrop`. Other threads queue ready-made text lines. The writer thread
//! formats both, sorted by the time they were pushed, and appends them to the log.

use std::cell::UnsafeCell;
use std::io::Write;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicPtr, AtomicU64, AtomicUsize, Ordering::*};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::Storage::FileSystem::FileTimeToLocalFileTime;
use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows_sys::Win32::System::Time::FileTimeToSystemTime;

pub const K_SPLICE: u8 = 1;
pub const K_MISSED: u8 = 2;
pub const K_FIRST: u8 = 3;
pub const K_XAPU: u8 = 4;
pub const K_DECODER: u8 = 5;
pub const K_OVERLAP: u8 = 6;
/// Phase 0: a read inside cut_window. sub: 0 sync, 1 async (completed at once), 2 handle mode
/// unknown, 3 PENDING (file not checked), 4 file-pointer ReadFile (no OVERLAPPED). x: bit 0 the
/// gate was on at hook entry, bit 1 the offset came from the file pointer. y: bytes requested.
/// lo: NTSTATUS / error code of a pending read.
pub const K_CUTREAD: u8 = 7;
pub const CUT_GATE_ON: u64 = 1;
pub const CUT_FROM_POINTER: u64 = 2;

#[derive(Clone, Copy, Default)]
pub struct Rec {
    pub ft: u64,
    pub kind: u8,
    /// 1, 2 or 4 (H1, H2, H4).
    pub hook: u8,
    /// K_SPLICE: CrcKind (0 ok, 1 partial, 2 off) | 0x80 when only a dry run. K_MISSED: the
    /// reason's index. K_FIRST: 0 story000, 1 audio. K_DECODER: 0 VICKI, 1 LUCIA, 2 AMBIGUOUS.
    pub sub: u8,
    pub tid: u32,
    pub h: u64,
    pub off: u64,
    pub len: u32,
    /// Range index (u32::MAX: none). K_DECODER: line index. K_XAPU / K_FIRST: slot index.
    pub idx: u32,
    pub lo: u64,
    pub hi: u64,
    pub x: u64,
    pub y: u64,
}

struct Slot {
    seq: AtomicUsize,
    rec: UnsafeCell<MaybeUninit<Rec>>,
}

pub struct Ring {
    slots: Box<[Slot]>,
    mask: usize,
    head: AtomicUsize,
    tail: AtomicUsize,
}

unsafe impl Sync for Ring {}
unsafe impl Send for Ring {}

impl Ring {
    pub fn new(n: usize) -> Ring {
        let n = n.next_power_of_two().max(2);
        let slots = (0..n).map(|i| Slot { seq: AtomicUsize::new(i), rec: UnsafeCell::new(MaybeUninit::uninit()) }).collect();
        Ring { slots, mask: n - 1, head: AtomicUsize::new(0), tail: AtomicUsize::new(0) }
    }

    /// Any thread; no allocation. False when full.
    pub fn push(&self, r: Rec) -> bool {
        let mut pos = self.head.load(Relaxed);
        loop {
            let slot = &self.slots[pos & self.mask];
            let seq = slot.seq.load(Acquire);
            let dif = seq as isize - pos as isize;
            if dif == 0 {
                match self.head.compare_exchange_weak(pos, pos + 1, Relaxed, Relaxed) {
                    Ok(_) => {
                        unsafe { (*slot.rec.get()).write(r) };
                        slot.seq.store(pos + 1, Release);
                        return true;
                    }
                    Err(p) => pos = p,
                }
            } else if dif < 0 {
                return false;
            } else {
                pos = self.head.load(Relaxed);
            }
        }
    }

    /// The one consumer (the writer, under WRITER's lock).
    pub fn pop(&self) -> Option<Rec> {
        let pos = self.tail.load(Relaxed);
        let slot = &self.slots[pos & self.mask];
        let seq = slot.seq.load(Acquire);
        if seq != pos + 1 {
            return None;
        }
        let r = unsafe { (*slot.rec.get()).assume_init_read() };
        slot.seq.store(pos + self.mask + 1, Release);
        self.tail.store(pos + 1, Relaxed);
        Some(r)
    }
}

static RING: AtomicPtr<Ring> = AtomicPtr::new(std::ptr::null_mut());
pub static LOGDROP: AtomicU64 = AtomicU64::new(0);
static TEXT: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
static WRITER: Mutex<Option<std::fs::File>> = Mutex::new(None);

pub fn now_ft() -> u64 {
    let mut ft = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    unsafe { GetSystemTimeAsFileTime(&mut ft) };
    (ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64
}

/// Hooks: queue a record (time stamped here). No allocation.
#[inline]
pub fn push(mut r: Rec) {
    let ring = RING.load(Acquire);
    if ring.is_null() {
        LOGDROP.fetch_add(1, Relaxed);
        return;
    }
    r.ft = now_ft();
    if !unsafe { &*ring }.push(r) {
        LOGDROP.fetch_add(1, Relaxed);
    }
}

/// Non-hook threads: queue a text line.
pub fn text(line: impl Into<String>) {
    let t = now_ft();
    if let Ok(mut q) = TEXT.lock() {
        q.push((t, line.into()));
    }
}

/// Opens the log (beside the DLL; started anew past 16 MB) and creates the ring.
pub fn init(path: &std::path::Path, ring_slots: usize) {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > 16 * 1024 * 1024) {
        let _ = std::fs::remove_file(path);
    }
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        if let Ok(mut w) = WRITER.lock() {
            *w = Some(f);
        }
    }
    let ring = Box::into_raw(Box::new(Ring::new(ring_slots)));
    RING.store(ring, Release);
}

pub fn writer_thread() {
    loop {
        drain(false);
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Formats and writes everything queued. `at_exit`: from DllMain at process exit (other
/// threads are gone), so locks are only tried, never waited on.
pub fn drain(at_exit: bool) {
    let guard = if at_exit { WRITER.try_lock().ok() } else { WRITER.lock().ok() };
    let Some(mut w) = guard else { return };
    let mut lines: Vec<(u64, String)> = Vec::new();
    {
        let q = if at_exit { TEXT.try_lock().ok() } else { TEXT.lock().ok() };
        if let Some(mut q) = q {
            lines.append(&mut q);
        }
    }
    let ring = RING.load(Acquire);
    if !ring.is_null() {
        let ring = unsafe { &*ring };
        while let Some(r) = ring.pop() {
            if let Some(s) = format_rec(&r) {
                lines.push((r.ft, s));
            }
        }
    }
    if lines.is_empty() {
        return;
    }
    lines.sort_by_key(|l| l.0);
    let Some(f) = w.as_mut() else { return };
    let mut out = String::new();
    for (ft, s) in lines {
        out.push_str(&stamp(ft));
        out.push_str("  ");
        out.push_str(&s);
        out.push_str("\r\n");
    }
    let _ = f.write_all(out.as_bytes());
    let _ = f.flush();
}

fn stamp(ft: u64) -> String {
    let utc = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let mut local = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut t: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe {
        FileTimeToLocalFileTime(&utc, &mut local);
        FileTimeToSystemTime(&local, &mut t);
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds)
}

fn hook_name(h: u8) -> &'static str {
    match h {
        1 => "H1",
        2 => "H2",
        4 => "H4",
        _ => "H?",
    }
}

fn line_of(range: u32) -> String {
    let Some(c) = crate::voice::ctx() else { return "none".into() };
    match c.pack.as_ref() {
        Some(p) if (range as usize) < p.ranges.len() => {
            let l = &p.lines[p.ranges[range as usize].line as usize];
            // Phase 0: a line whose AWC lies in cut_window is a cutscene (scene x channel).
            if matches!(c.cfg.cut_window, Some((lo, hi)) if l.awc_abs >= lo && l.awc_abs < hi) {
                format!("{:08x} CUTSCENE {:x} ch{} range #{range}", l.line_id, l.awc_abs, l.stream)
            } else {
                format!("{:08x}", l.line_id)
            }
        }
        _ => "none".into(),
    }
}

fn format_rec(r: &Rec) -> Option<String> {
    let hk = hook_name(r.hook);
    Some(match r.kind {
        K_SPLICE => {
            let crc = ["ok", "partial", "off"].get((r.sub & 0x7F) as usize).copied().unwrap_or("?");
            let what = if r.sub & 0x80 != 0 { "DRYRUN" } else { "SPLICE" };
            format!(
                "{what} {hk} tid {} h 0x{:x} off 0x{:x} len {} -> line {} [0x{:x},0x{:x}) bytes={} crc={crc}",
                r.tid, r.h, r.off, r.len, line_of(r.idx), r.lo, r.hi, r.hi - r.lo
            )
        }
        K_OVERLAP => format!("OVERLAP {hk} tid {} h 0x{:x} off 0x{:x} len {} -> line {}", r.tid, r.h, r.off, r.len, line_of(r.idx)),
        K_MISSED => {
            let reason = match r.sub {
                1 => format!("crc got=0x{:08x} want=0x{:08x}", r.x, r.y),
                3 => format!("idquery err={}", r.x),
                4 => format!("pending status=0x{:x} (not waited for; file not checked)", r.x),
                k => crate::voice::splice::MISS_NAMES.get(k as usize).copied().unwrap_or("?").to_string(),
            };
            let span = if r.idx == u32::MAX { String::new() } else { format!(" [0x{:x},0x{:x})", r.lo, r.hi) };
            format!("MISSED {hk} tid {} h 0x{:x} off 0x{:x} len {} -> line {}{span} reason={reason}", r.tid, r.h, r.off, r.len, line_of(r.idx))
        }
        K_FIRST => {
            let which = if r.sub == 0 { "story000" } else { "audio" };
            let path = crate::voice::hooks::first_path(r.idx as usize);
            let id = crate::voice::ctx().and_then(|c| if r.sub == 0 { c.story_id } else { c.audio_id }).map_or("none".to_string(), |i| i.to_string());
            format!("FIRST {hk} {which} tid {} h 0x{:x} path {path} fileid {id}", r.tid, r.h)
        }
        K_CUTREAD => {
            let mode = ["sync", "async", "unknown", "PENDING", "pointer"].get(r.sub as usize).copied().unwrap_or("?");
            let gate = if r.x & CUT_GATE_ON != 0 { "on" } else { "off" };
            let from = if r.x & CUT_FROM_POINTER != 0 { "pointer" } else { "explicit" };
            let (what, file) = if r.sub == 3 { (format!(" status=0x{:x}", r.lo), "unchecked") } else { (String::new(), "story000") };
            format!(
                "CUTREAD {hk} tid {} h 0x{:x} off 0x{:x} len {} req {} handle={mode}{what} gate={gate} offset={from} file={file}{}",
                r.tid,
                r.h,
                r.off,
                r.len,
                r.y,
                crate::voice::cutmap::describe(r.off, r.len as u64)
            )
        }
        K_XAPU => crate::voice::hooks::format_xapu(r),
        K_DECODER => {
            let class = ["VICKI", "LUCIA", "AMBIGUOUS"].get(r.sub as usize).copied().unwrap_or("?");
            let id = match crate::voice::ctx().and_then(|c| c.pack.as_ref()) {
                Some(p) if (r.idx as usize) < p.lines.len() => format!("{:08x}", p.lines[r.idx as usize].line_id),
                _ => "none".into(),
            };
            format!("DECODER line {id}: {class} packet (len {} hash 0x{:016x} tid {})", r.len, r.x, r.tid)
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_fifo_and_full() {
        let r = Ring::new(4);
        for i in 0..4 {
            assert!(r.push(Rec { len: i, ..Default::default() }));
        }
        assert!(!r.push(Rec::default()), "full");
        for i in 0..4 {
            assert_eq!(r.pop().unwrap().len, i);
        }
        assert!(r.pop().is_none());
        // Wraps around.
        for round in 0..10u32 {
            assert!(r.push(Rec { len: round, ..Default::default() }));
            assert_eq!(r.pop().unwrap().len, round);
        }
    }

    #[test]
    fn ring_many_producers() {
        let r = std::sync::Arc::new(Ring::new(1 << 16));
        let hs: Vec<_> = (0..4)
            .map(|t| {
                let r = r.clone();
                std::thread::spawn(move || {
                    for i in 0..10_000u32 {
                        assert!(r.push(Rec { tid: t, len: i, ..Default::default() }));
                    }
                })
            })
            .collect();
        for h in hs {
            h.join().unwrap();
        }
        let mut last = [None::<u32>; 4];
        let mut n = 0;
        while let Some(x) = r.pop() {
            let t = x.tid as usize;
            assert!(last[t].map_or(true, |l| l < x.len), "per-producer order kept");
            last[t] = Some(x.len);
            n += 1;
        }
        assert_eq!(n, 40_000);
    }

    #[test]
    fn stamp_format() {
        let s = stamp(now_ft());
        assert_eq!(s.len(), 23);
        assert_eq!(&s[4..5], "-");
        assert_eq!(&s[19..20], ".");
    }
}
