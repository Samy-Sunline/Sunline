//! Counters the hooks bump (atomics only) and the periodic STATS/SIZES/ALIGN/MISSES/TOTAL lines.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub struct HookStats {
    pub story_reads: AtomicU64,
    pub story_bytes: AtomicU64,
    pub overlaps: AtomicU64,
    pub spliced: AtomicU64,
    pub missed: AtomicU64,
    pub audio_reads: AtomicU64,
    pub audio_bytes: AtomicU64,
    pub other_reads: AtomicU64,
    pub sizes: [AtomicU64; 6],
    pub align: [AtomicU64; 3],
    pub misses: [AtomicU64; crate::voice::splice::MISS_KINDS],
    pub calls: AtomicU64,
}

#[allow(clippy::declare_interior_mutable_const)]
const Z: AtomicU64 = AtomicU64::new(0);

impl HookStats {
    pub const fn new() -> Self {
        HookStats {
            story_reads: Z,
            story_bytes: Z,
            overlaps: Z,
            spliced: Z,
            missed: Z,
            audio_reads: Z,
            audio_bytes: Z,
            other_reads: Z,
            sizes: [Z, Z, Z, Z, Z, Z],
            align: [Z, Z, Z],
            misses: [Z; crate::voice::splice::MISS_KINDS],
            calls: Z,
        }
    }

    #[inline]
    pub fn story_read(&self, off: u64, n: u64) {
        self.story_reads.fetch_add(1, Relaxed);
        self.story_bytes.fetch_add(n, Relaxed);
        let b = match n {
            0..=4096 => 0,
            4097..=16384 => 1,
            16385..=65536 => 2,
            65537..=262144 => 3,
            262145..=1048576 => 4,
            _ => 5,
        };
        self.sizes[b].fetch_add(1, Relaxed);
        let a = if off % 4096 == 0 {
            0
        } else if off % 512 == 0 {
            1
        } else {
            2
        };
        self.align[a].fetch_add(1, Relaxed);
    }
}

pub static H1: HookStats = HookStats::new();
pub static H2: HookStats = HookStats::new();
pub static NESTED: AtomicU64 = AtomicU64::new(0);
pub static SPLICES: AtomicU64 = AtomicU64::new(0);
pub static SPLICE_BYTES: AtomicU64 = AtomicU64::new(0);
pub static DRYRUNS: AtomicU64 = AtomicU64::new(0);
pub static MISSED: AtomicU64 = AtomicU64::new(0);
pub static DEC_VICKI: AtomicU64 = AtomicU64::new(0);
pub static DEC_LUCIA: AtomicU64 = AtomicU64::new(0);
pub static DEC_AMBIG: AtomicU64 = AtomicU64::new(0);
pub static XAPU_CALLS: AtomicU64 = AtomicU64::new(0);
/// How many MISSED lines were written per reason (the first 20 each).
pub static MISS_WRITTEN: [AtomicU64; crate::voice::splice::MISS_KINDS] = [Z; crate::voice::splice::MISS_KINDS];
/// H1/H4 entered again on a thread already inside them (a re-hook that chains back to us): the
/// first original was called instead.
pub static REENTERED: AtomicU64 = AtomicU64::new(0);

// ---- Phase 0 log build: reads inside cut_window (the cutscene AWCs), per hook ---------------

pub struct CutStats {
    /// Completed reads on story000 (identity checked) inside the window.
    pub reads: AtomicU64,
    pub bytes: AtomicU64,
    pub sizes: [AtomicU64; 6],
    /// ...of which with the gate on / off when the hook was entered.
    pub gate_on: AtomicU64,
    pub gate_off: AtomicU64,
    /// ...by handle mode: synchronous (queried), asynchronous (queried, completed at once),
    /// unknown (query failed), no OVERLAPPED (file-pointer ReadFile, not queried).
    pub sync: AtomicU64,
    pub async_: AtomicU64,
    pub unknown: AtomicU64,
    pub pointer: AtomicU64,
    /// Reads still pending when the original returned (offsets in the window; the file is NOT
    /// checked, see hooks.rs). Never spliced.
    pub pending: AtomicU64,
    pub pending_bytes: AtomicU64,
    /// Offsets in the window but another file (e.g. audio.rpf), or the identity query failed.
    pub other_file: AtomicU64,
    pub idfail: AtomicU64,
    /// File-pointer reads whose pointer moved during the read (offset not trusted).
    pub moved: AtomicU64,
}

impl CutStats {
    pub const fn new() -> Self {
        CutStats {
            reads: Z,
            bytes: Z,
            sizes: [Z, Z, Z, Z, Z, Z],
            gate_on: Z,
            gate_off: Z,
            sync: Z,
            async_: Z,
            unknown: Z,
            pointer: Z,
            pending: Z,
            pending_bytes: Z,
            other_file: Z,
            idfail: Z,
            moved: Z,
        }
    }
}

pub static CUT: [CutStats; 2] = [CutStats::new(), CutStats::new()];
/// Splices whose replaced bytes lie inside cut_window.
pub static CUT_SPLICES: AtomicU64 = AtomicU64::new(0);
/// CUTREAD lines pushed so far (capped by cut_log).
pub static CUT_WRITTEN: AtomicU64 = AtomicU64::new(0);

#[inline]
pub fn size_bucket(n: u64) -> usize {
    match n {
        0..=4096 => 0,
        4097..=16384 => 1,
        16385..=65536 => 2,
        65537..=262144 => 3,
        262145..=1048576 => 4,
        _ => 5,
    }
}

/// One CUTSTATS line per hook (only written when cut_window is set).
pub fn cut_lines(t: u64) -> Vec<String> {
    let mut out = Vec::new();
    for (name, s) in [("H1", &CUT[0]), ("H2", &CUT[1])] {
        out.push(format!(
            "CUTSTATS t={t}s {name} reads={} bytes={} gate_on={} gate_off={} sync={} async={} unknown={} pointer={} pending={} pending_bytes={} other_file={} idfail={} moved={} | <=4K:{} <=16K:{} <=64K:{} <=256K:{} <=1M:{} >1M:{} | cut_splices={} cutread_lines={}",
            l(&s.reads),
            l(&s.bytes),
            l(&s.gate_on),
            l(&s.gate_off),
            l(&s.sync),
            l(&s.async_),
            l(&s.unknown),
            l(&s.pointer),
            l(&s.pending),
            l(&s.pending_bytes),
            l(&s.other_file),
            l(&s.idfail),
            l(&s.moved),
            l(&s.sizes[0]),
            l(&s.sizes[1]),
            l(&s.sizes[2]),
            l(&s.sizes[3]),
            l(&s.sizes[4]),
            l(&s.sizes[5]),
            l(&CUT_SPLICES),
            l(&CUT_WRITTEN)
        ));
    }
    out
}

fn l(a: &AtomicU64) -> u64 {
    a.load(Relaxed)
}

pub fn summary_lines(t: u64) -> Vec<String> {
    let mut out = Vec::new();
    for (name, s) in [("H1", &H1), ("H2", &H2)] {
        out.push(format!(
            "STATS t={t}s {name} story000 reads={} bytes={} overlaps={} spliced={} missed={} | audio reads={} bytes={} | other reads={} | nested={} reentered={} logdrop={}",
            l(&s.story_reads),
            l(&s.story_bytes),
            l(&s.overlaps),
            l(&s.spliced),
            l(&s.missed),
            l(&s.audio_reads),
            l(&s.audio_bytes),
            l(&s.other_reads),
            l(&NESTED),
            l(&REENTERED),
            l(&crate::voice::logring::LOGDROP)
        ));
        out.push(format!(
            "SIZES t={t}s {name} story000 <=4K:{} <=16K:{} <=64K:{} <=256K:{} <=1M:{} >1M:{}",
            l(&s.sizes[0]),
            l(&s.sizes[1]),
            l(&s.sizes[2]),
            l(&s.sizes[3]),
            l(&s.sizes[4]),
            l(&s.sizes[5])
        ));
        out.push(format!("ALIGN t={t}s {name} story000 4K:{} 512:{} odd:{}", l(&s.align[0]), l(&s.align[1]), l(&s.align[2])));
        out.push(format!(
            "MISSES t={t}s {name} disarmed={} crc={} partial-off={} idquery={} pending={} short={} nooffset={} async={}",
            l(&s.misses[0]),
            l(&s.misses[1]),
            l(&s.misses[2]),
            l(&s.misses[3]),
            l(&s.misses[4]),
            l(&s.misses[5]),
            l(&s.misses[6]),
            l(&s.misses[7])
        ));
    }
    out
}

pub fn total_line(t: u64, distinct_lines: u64) -> String {
    format!(
        "TOTAL t={t}s splices={} cut_splices={} lines={distinct_lines} bytes={} missed={} dryrun={} decoder vicki={} lucia={} ambiguous={} logdrop={} (calls H1={} H2={} H4={})",
        l(&SPLICES),
        l(&CUT_SPLICES),
        l(&SPLICE_BYTES),
        l(&MISSED),
        l(&DRYRUNS),
        l(&DEC_VICKI),
        l(&DEC_LUCIA),
        l(&DEC_AMBIG),
        l(&crate::voice::logring::LOGDROP),
        l(&H1.calls),
        l(&H2.calls),
        l(&XAPU_CALLS)
    )
}
