//! The splice itself (PACK-FORMAT.md section 5): given a read window `[o, o+n)` of story000.rpf
//! whose bytes have just landed in `buf`, copy in the replacement bytes for every overlapping
//! range. Pure and allocation-free; the hooks call it, and so do the offline tests.

use crate::voice::crc::crc32;
use crate::voice::pack::Range;

pub const OFF: u8 = 0;
pub const DRYRUN: u8 = 1;
pub const ARMED: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrcKind {
    Ok,
    Partial,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    Disarmed,
    Crc { got: u32, want: u32 },
    PartialOff,
    IdQuery { err: u32 },
    Pending { status: u32 },
    Short,
    NoOffset,
    /// A hit on a handle opened for asynchronous I/O: the caller may already be using the buffer.
    Async,
}

impl Miss {
    pub fn index(&self) -> usize {
        match self {
            Miss::Disarmed => 0,
            Miss::Crc { .. } => 1,
            Miss::PartialOff => 2,
            Miss::IdQuery { .. } => 3,
            Miss::Pending { .. } => 4,
            Miss::Short => 5,
            Miss::NoOffset => 6,
            Miss::Async => 7,
        }
    }
}

pub const MISS_KINDS: usize = 8;
pub const MISS_NAMES: [&str; MISS_KINDS] = ["disarmed", "crc", "partial-off", "idquery", "pending", "short", "nooffset", "async"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Written (ARMED) or only matched (DRYRUN, `written == false`).
    Splice { range: usize, lo: u64, hi: u64, crc: CrcKind, written: bool },
    Missed { range: usize, lo: u64, hi: u64, why: Miss },
}

#[derive(Clone, Copy, Debug)]
pub struct Cfg {
    pub verify: bool,
    pub partial: bool,
}

/// The first range that overlaps `[o, o+n)`, or None (almost every read ends here).
#[inline]
pub fn first_overlap(ranges: &[Range], last_end: u64, o: u64, n: u64) -> Option<usize> {
    if n == 0 || ranges.is_empty() {
        return None;
    }
    let end = o.saturating_add(n);
    if o >= last_end || end <= ranges[0].abs {
        return None;
    }
    // Ends ascend because ranges never overlap: binary search on ends.
    let i = ranges.partition_point(|r| r.end() <= o);
    if i == ranges.len() || ranges[i].abs >= end {
        return None;
    }
    Some(i)
}

/// Walks the ranges from `i` that overlap `[o, o+buf.len())` and splices each (state ARMED),
/// or only reports it (DRYRUN), or reports it as missed (OFF). `blob` is the pack's blob.
pub fn apply(ranges: &[Range], blob: &[u8], mut i: usize, o: u64, buf: &mut [u8], state: u8, cfg: Cfg, mut on: impl FnMut(Event)) {
    let end = o.saturating_add(buf.len() as u64);
    while i < ranges.len() && ranges[i].abs < end {
        let r = ranges[i];
        let s = r.abs;
        let e = r.end();
        let lo = o.max(s);
        let hi = end.min(e);
        if lo >= hi {
            i += 1;
            continue;
        }
        let full = lo == s && hi == e;
        if state == OFF {
            on(Event::Missed { range: i, lo, hi, why: Miss::Disarmed });
            i += 1;
            continue;
        }
        let crc = if full {
            if cfg.verify {
                let a = (s - o) as usize;
                let got = match buf.get(a..a + r.len as usize) {
                    Some(b) => crc32(b),
                    None => 0,
                };
                if got != r.crc_orig {
                    on(Event::Missed { range: i, lo, hi, why: Miss::Crc { got, want: r.crc_orig } });
                    i += 1;
                    continue;
                }
                CrcKind::Ok
            } else {
                CrcKind::Off
            }
        } else {
            if !cfg.partial {
                on(Event::Missed { range: i, lo, hi, why: Miss::PartialOff });
                i += 1;
                continue;
            }
            CrcKind::Partial
        };
        let written = state == ARMED;
        if written {
            let src_at = r.data_off16 as usize * 16 + (lo - s) as usize;
            let dst_at = (lo - o) as usize;
            let len = (hi - lo) as usize;
            match (blob.get(src_at..src_at + len), buf.get_mut(dst_at..dst_at + len)) {
                (Some(src), Some(dst)) => dst.copy_from_slice(src),
                // Validated packs cannot get here; never panic inside a hook.
                _ => {
                    i += 1;
                    continue;
                }
            }
        }
        on(Event::Splice { range: i, lo, hi, crc, written });
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::pack::build::{leak, pack, RangeIn};
    use crate::voice::pack::Pack;

    const CFG: Cfg = Cfg { verify: true, partial: true };

    /// A synthetic 64 KiB "archive" with two ranges, and the pack that replaces them.
    fn setup() -> (Vec<u8>, Vec<u8>, Pack) {
        let archive: Vec<u8> = (0..0x10000u32).map(|i| (i * 7 + 3) as u8).collect();
        let r1 = (0x1000u64, 300usize);
        let r2 = (0x1200u64, 500usize); // gap 0x112C..0x1200
        let repl1: Vec<u8> = (0..r1.1).map(|i| 0xA0 ^ i as u8).collect();
        let repl2: Vec<u8> = (0..r2.1).map(|i| 0x50 ^ (i as u8).wrapping_mul(3)).collect();
        let ranges = vec![
            RangeIn { abs: r1.0, orig: archive[r1.0 as usize..r1.0 as usize + r1.1].to_vec(), repl: repl1.clone(), line_id: 0x11111111 },
            RangeIn { abs: r2.0, orig: archive[r2.0 as usize..r2.0 as usize + r2.1].to_vec(), repl: repl2.clone(), line_id: 0x22222222 },
        ];
        let mut expected = archive.clone();
        expected[r1.0 as usize..r1.0 as usize + r1.1].copy_from_slice(&repl1);
        expected[r2.0 as usize..r2.0 as usize + r2.1].copy_from_slice(&repl2);
        let f = pack(archive.len() as u64, &[(0, 16, crate::voice::crc::crc32(&archive[..16]))], &ranges, &[]);
        let p = Pack::parse(leak(f)).unwrap();
        (archive, expected, p)
    }

    /// Reads `[o, o+n)` from the archive the way a hook sees it, splices, returns the buffer and
    /// the events.
    fn read(archive: &[u8], p: &Pack, o: u64, n: usize, state: u8, cfg: Cfg) -> (Vec<u8>, Vec<Event>) {
        let mut buf = archive[o as usize..o as usize + n].to_vec();
        let mut ev = Vec::new();
        if let Some(i) = first_overlap(&p.ranges, p.last_end, o, n as u64) {
            apply(&p.ranges, p.blob, i, o, &mut buf, state, cfg, |e| ev.push(e));
        }
        (buf, ev)
    }

    #[test]
    fn read_before_inside_after() {
        let (a, x, p) = setup();
        // Entirely before the first range.
        let (b, ev) = read(&a, &p, 0x0, 0x1000, ARMED, CFG);
        assert!(ev.is_empty());
        assert_eq!(b, &a[..0x1000]);
        // Entirely after the last range.
        let (b, ev) = read(&a, &p, 0x1200 + 500, 0x100, ARMED, CFG);
        assert!(ev.is_empty());
        assert_eq!(b, &a[0x1200 + 500..0x1200 + 500 + 0x100]);
        // In the gap between the ranges.
        let (b, ev) = read(&a, &p, 0x1000 + 300, 0x1200 - 0x1000 - 300, ARMED, CFG);
        assert!(ev.is_empty());
        assert_eq!(b, &a[0x112C..0x1200]);
        // Starts before range 1 and covers it fully (stops before range 2).
        let (b, ev) = read(&a, &p, 0xF00, 0x300, ARMED, CFG);
        assert_eq!(b, &x[0xF00..0x1200]);
        assert_eq!(ev, vec![Event::Splice { range: 0, lo: 0x1000, hi: 0x112C, crc: CrcKind::Ok, written: true }]);
        // Starts inside range 1 (partial): only the tail is spliced.
        let (b, ev) = read(&a, &p, 0x1010, 0x40, ARMED, CFG);
        assert_eq!(b, &x[0x1010..0x1050]);
        assert_eq!(ev, vec![Event::Splice { range: 0, lo: 0x1010, hi: 0x1050, crc: CrcKind::Partial, written: true }]);
        // Exactly the range.
        let (b, ev) = read(&a, &p, 0x1200, 500, ARMED, CFG);
        assert_eq!(b, &x[0x1200..0x1200 + 500]);
        assert!(matches!(ev[0], Event::Splice { crc: CrcKind::Ok, .. }));
    }

    #[test]
    fn read_spanning_two_ranges() {
        let (a, x, p) = setup();
        let (b, ev) = read(&a, &p, 0x800, 0x1000, ARMED, CFG);
        assert_eq!(b, &x[0x800..0x1800]);
        assert_eq!(ev.len(), 2);
        assert!(matches!(ev[0], Event::Splice { range: 0, crc: CrcKind::Ok, .. }));
        assert!(matches!(ev[1], Event::Splice { range: 1, crc: CrcKind::Ok, .. }));
        // Partial tail of range 1 and partial head of range 2.
        let (b, ev) = read(&a, &p, 0x1100, 0x150, ARMED, CFG);
        assert_eq!(b, &x[0x1100..0x1250]);
        assert_eq!(
            ev,
            vec![
                Event::Splice { range: 0, lo: 0x1100, hi: 0x112C, crc: CrcKind::Partial, written: true },
                Event::Splice { range: 1, lo: 0x1200, hi: 0x1250, crc: CrcKind::Partial, written: true },
            ]
        );
    }

    #[test]
    fn whole_file_in_any_chunking_equals_expected() {
        // Reading the whole archive in chunks of many sizes (including 1 byte and odd sizes)
        // always gives exactly the spliced archive.
        let (a, x, p) = setup();
        for chunk in [1usize, 7, 16, 100, 299, 300, 301, 512, 4096, 0x10000] {
            let mut out = Vec::new();
            let mut o = 0usize;
            while o < a.len() {
                let n = chunk.min(a.len() - o);
                out.extend(read(&a, &p, o as u64, n, ARMED, CFG).0);
                o += n;
            }
            assert_eq!(out, x, "chunk {chunk}");
        }
    }

    #[test]
    fn partial_off_verify_and_states() {
        let (a, _x, p) = setup();
        // partial=0: a partly covered range is missed and the buffer untouched.
        let (b, ev) = read(&a, &p, 0x1010, 0x40, ARMED, Cfg { verify: true, partial: false });
        assert_eq!(b, &a[0x1010..0x1050]);
        assert!(matches!(ev[0], Event::Missed { why: Miss::PartialOff, .. }));
        // DRYRUN: matched, nothing written.
        let (b, ev) = read(&a, &p, 0x800, 0x1000, DRYRUN, CFG);
        assert_eq!(b, &a[0x800..0x1800]);
        assert!(ev.iter().all(|e| matches!(e, Event::Splice { written: false, .. })));
        assert_eq!(ev.len(), 2);
        // OFF: missed as disarmed, nothing written.
        let (b, ev) = read(&a, &p, 0x800, 0x1000, OFF, CFG);
        assert_eq!(b, &a[0x800..0x1800]);
        assert!(ev.iter().all(|e| matches!(e, Event::Missed { why: Miss::Disarmed, .. })));
        // Wrong original bytes: the CRC check refuses the full range.
        let mut bad = a.clone();
        bad[0x1005] ^= 0xFF;
        let (b, ev) = read(&bad, &p, 0x1000, 300, ARMED, CFG);
        assert_eq!(b, &bad[0x1000..0x112C]);
        assert!(matches!(ev[0], Event::Missed { why: Miss::Crc { .. }, .. }));
        // verify=0: spliced anyway, crc=off.
        let (_, ev) = read(&bad, &p, 0x1000, 300, ARMED, Cfg { verify: false, partial: true });
        assert!(matches!(ev[0], Event::Splice { crc: CrcKind::Off, written: true, .. }));
    }

    #[test]
    fn first_overlap_edges() {
        let (_a, _x, p) = setup();
        assert_eq!(first_overlap(&p.ranges, p.last_end, 0x1000 - 1, 1), None); // ends at abs
        assert_eq!(first_overlap(&p.ranges, p.last_end, 0x1000 - 1, 2), Some(0));
        assert_eq!(first_overlap(&p.ranges, p.last_end, 0x112B, 1), Some(0)); // last byte
        assert_eq!(first_overlap(&p.ranges, p.last_end, 0x112C, 1), None); // first gap byte
        assert_eq!(first_overlap(&p.ranges, p.last_end, 0x112C, 0xD5), Some(1));
        assert_eq!(first_overlap(&p.ranges, p.last_end, 0x1000, 0), None);
        assert_eq!(first_overlap(&p.ranges, p.last_end, u64::MAX - 2, 100), None);
    }

    /// The real orig/spliced AWC pair from the offline proof (inject\work\a1-*.awc): splicing
    /// reads of the original with a pack built from the differing span gives the spliced file,
    /// byte for byte, for every chunk size. Skipped when the files are not there.
    #[test]
    fn real_awc_pair() {
        let dir = std::path::Path::new(r"C:\VIctory\research\voice\inject\work");
        for name in ["a1", "a2", "a3"] {
            let (Ok(orig), Ok(spl)) = (std::fs::read(dir.join(format!("{name}-orig.awc"))), std::fs::read(dir.join(format!("{name}-spliced.awc")))) else {
                eprintln!("skipped: {name} pair not found");
                continue;
            };
            assert_eq!(orig.len(), spl.len());
            let first = orig.iter().zip(&spl).position(|(a, b)| a != b).unwrap();
            let last = orig.len() - 1 - orig.iter().rev().zip(spl.iter().rev()).position(|(a, b)| a != b).unwrap();
            // Pretend the AWC sits at a large absolute offset in story000.
            let base = 0x1e6b2e000u64;
            let ranges = vec![RangeIn { abs: base + first as u64, orig: orig[first..=last].to_vec(), repl: spl[first..=last].to_vec(), line_id: 0x04a7e1c6 }];
            let f = pack(base + orig.len() as u64 + 0x10000, &[(0, 16, 0)], &ranges, &[]);
            let p = Pack::parse(leak(f)).unwrap();
            for chunk in [1usize, 512, 4096, 3000, orig.len()] {
                let mut out = Vec::new();
                let mut o = 0usize;
                while o < orig.len() {
                    let n = chunk.min(orig.len() - o);
                    let mut buf = orig[o..o + n].to_vec();
                    if let Some(i) = first_overlap(&p.ranges, p.last_end, base + o as u64, n as u64) {
                        apply(&p.ranges, p.blob, i, base + o as u64, &mut buf, ARMED, CFG, |_| {});
                    }
                    out.extend(buf);
                    o += n;
                }
                assert!(out == spl, "{name} chunk {chunk}");
            }
            eprintln!("{name}: differing span [{first}, {last}] of {} bytes reproduced", orig.len());
        }
    }
}
