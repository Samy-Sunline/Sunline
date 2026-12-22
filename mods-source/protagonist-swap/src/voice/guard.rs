//! The startup guard (PACK-FORMAT.md section 4): story000.rpf must have the pack's expected size
//! and every guard range must have the pack's CRC, or splicing stays OFF for the session.

use crate::voice::crc::crc32;
use crate::voice::pack::Pack;
use crate::voice::splice::{ARMED, DRYRUN};

#[derive(Debug, PartialEq, Eq)]
pub enum GuardFail {
    Size { got: u64, want: u64 },
    Crc { ok: usize, total: usize, first_bad: usize, abs: u64, len: u32, got: u32, want: u32 },
    Read { index: usize, abs: u64, err: String },
    /// The full range check: ranges whose original bytes are not the ones the pack was built on.
    RangeCrc { bad: usize, total: usize, first_bad: usize, abs: u64, len: u32, got: u32, want: u32 },
    RangeRead { index: usize, abs: u64, err: String },
}

impl GuardFail {
    pub fn log_line(&self) -> String {
        match self {
            GuardFail::Size { got, want } => format!("GUARD FAIL size {got} want {want}"),
            GuardFail::Crc { ok, total, first_bad, abs, len, got, want } => {
                format!("GUARD FAIL {ok}/{total} CRC ok; first bad #{first_bad} abs 0x{abs:x} len {len} got 0x{got:08x} want 0x{want:08x}")
            }
            GuardFail::Read { index, abs, err } => format!("GUARD FAIL read #{index} abs 0x{abs:x}: {err}"),
            GuardFail::RangeCrc { bad, total, first_bad, abs, len, got, want } => {
                format!("RANGES FAIL {bad}/{total} ranges have other original bytes; first bad #{first_bad} abs 0x{abs:x} len {len} got 0x{got:08x} want 0x{want:08x}")
            }
            GuardFail::RangeRead { index, abs, err } => format!("RANGES FAIL read #{index} abs 0x{abs:x}: {err}"),
        }
    }
    pub fn reason(&self) -> &'static str {
        match self {
            GuardFail::Size { .. } => "guard size",
            GuardFail::Crc { .. } => "guard crc",
            GuardFail::Read { .. } => "guard read",
            GuardFail::RangeCrc { .. } => "range crc",
            GuardFail::RangeRead { .. } => "range read",
        }
    }
}

/// Checks the size and all guard CRCs. `read_at(abs, buf)` fills `buf` from the archive (a
/// short read is an error). Returns the state to arm (ARMED or DRYRUN) on success.
pub fn check(pack: &Pack, actual_size: u64, dry_run: bool, mut read_at: impl FnMut(u64, &mut [u8]) -> Result<(), String>) -> Result<u8, GuardFail> {
    if actual_size != pack.header.archive_size {
        return Err(GuardFail::Size { got: actual_size, want: pack.header.archive_size });
    }
    let mut buf = vec![0u8; 65536];
    let mut ok = 0;
    let mut first: Option<GuardFail> = None;
    for (k, g) in pack.guards.iter().enumerate() {
        let b = &mut buf[..g.len as usize];
        if let Err(err) = read_at(g.abs, b) {
            return Err(GuardFail::Read { index: k, abs: g.abs, err });
        }
        let got = crc32(b);
        if got == g.crc {
            ok += 1;
        } else if first.is_none() {
            first = Some(GuardFail::Crc { ok: 0, total: pack.guards.len(), first_bad: k, abs: g.abs, len: g.len, got, want: g.crc });
        }
    }
    match first {
        None => Ok(if dry_run { DRYRUN } else { ARMED }),
        Some(GuardFail::Crc { total, first_bad, abs, len, got, want, .. }) => Err(GuardFail::Crc { ok, total, first_bad, abs, len, got, want }),
        Some(other) => Err(other),
    }
}

/// The full range check (review 2 finding 1): reads every range's original bytes from the
/// archive and checks `crc_orig`. A partial splice (a read that covers only part of a range) has
/// no CRC of its own, so this is what proves, once per session, that every byte we may splice
/// over is the byte the pack was built against. Any mismatch fails the whole check (splicing
/// stays OFF). Runs on the worker thread before CTX is published. Returns the bytes checked.
pub fn check_ranges(pack: &Pack, mut read_at: impl FnMut(u64, &mut [u8]) -> Result<(), String>) -> Result<u64, GuardFail> {
    let max = pack.ranges.iter().map(|r| r.len as usize).max().unwrap_or(0);
    let mut buf = vec![0u8; max];
    let mut bad = 0usize;
    let mut first: Option<GuardFail> = None;
    let mut bytes = 0u64;
    for (k, r) in pack.ranges.iter().enumerate() {
        let b = &mut buf[..r.len as usize];
        if let Err(err) = read_at(r.abs, b) {
            return Err(GuardFail::RangeRead { index: k, abs: r.abs, err });
        }
        bytes += r.len as u64;
        let got = crc32(b);
        if got != r.crc_orig {
            bad += 1;
            if first.is_none() {
                first = Some(GuardFail::RangeCrc { bad: 0, total: pack.ranges.len(), first_bad: k, abs: r.abs, len: r.len, got, want: r.crc_orig });
            }
        }
    }
    match first {
        None => Ok(bytes),
        Some(GuardFail::RangeCrc { total, first_bad, abs, len, got, want, .. }) => Err(GuardFail::RangeCrc { bad, total, first_bad, abs, len, got, want }),
        Some(other) => Err(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::pack::build::{leak, pack, RangeIn};
    use crate::voice::splice::{apply, first_overlap, Cfg, Event, Miss, OFF};

    fn archive() -> Vec<u8> {
        (0..0x20000u32).map(|i| (i ^ (i >> 7)) as u8).collect()
    }

    fn guards_for(a: &[u8]) -> Vec<(u64, u32, u32)> {
        [0u64, 0x1000, 0x5000, 0x1F000].iter().map(|&o| (o, 4096u32, crate::voice::crc::crc32(&a[o as usize..o as usize + 4096]))).collect()
    }

    fn reader(a: &[u8]) -> impl FnMut(u64, &mut [u8]) -> Result<(), String> + '_ {
        move |o, b| {
            let s = a.get(o as usize..o as usize + b.len()).ok_or("short")?;
            b.copy_from_slice(s);
            Ok(())
        }
    }

    fn ranges(a: &[u8]) -> Vec<RangeIn> {
        vec![RangeIn { abs: 0x3000, orig: a[0x3000..0x3100].to_vec(), repl: vec![0xEE; 0x100], line_id: 7 }]
    }

    #[test]
    fn good_guard_arms() {
        let a = archive();
        let p = crate::voice::pack::Pack::parse(leak(pack(a.len() as u64, &guards_for(&a), &ranges(&a), &[]))).unwrap();
        assert_eq!(check(&p, a.len() as u64, false, reader(&a)), Ok(ARMED));
        assert_eq!(check(&p, a.len() as u64, true, reader(&a)), Ok(DRYRUN));
    }

    /// A pack whose guard does not match the archive leaves the state OFF, and with state OFF a
    /// read over a range is reported as missed and left untouched.
    #[test]
    fn wrong_guard_disables_splicing() {
        let a = archive();
        let mut g = guards_for(&a);
        g[2].2 ^= 1; // one wrong CRC
        let p = crate::voice::pack::Pack::parse(leak(pack(a.len() as u64, &g, &ranges(&a), &[]))).unwrap();
        let r = check(&p, a.len() as u64, false, reader(&a));
        match &r {
            Err(GuardFail::Crc { ok: 3, total: 4, first_bad: 2, abs: 0x5000, .. }) => {}
            other => panic!("{other:?}"),
        }
        assert!(r.as_ref().unwrap_err().log_line().starts_with("GUARD FAIL 3/4 CRC ok; first bad #2 abs 0x5000 len 4096"));
        let state = r.unwrap_or(OFF);
        assert_eq!(state, OFF);
        let mut buf = a[0x2F00..0x3200].to_vec();
        let mut ev = Vec::new();
        let i = first_overlap(&p.ranges, p.last_end, 0x2F00, buf.len() as u64).unwrap();
        apply(&p.ranges, p.blob, i, 0x2F00, &mut buf, state, Cfg { verify: true, partial: true }, |e| ev.push(e));
        assert_eq!(buf, &a[0x2F00..0x3200]);
        assert!(matches!(ev[..], [Event::Missed { why: Miss::Disarmed, .. }]));

        // The archive changed (a different game version): same result.
        let mut a2 = a.clone();
        a2[0x1F010] ^= 0x55;
        let p = crate::voice::pack::Pack::parse(leak(pack(a.len() as u64, &guards_for(&a), &ranges(&a), &[]))).unwrap();
        assert!(matches!(check(&p, a2.len() as u64, false, reader(&a2)), Err(GuardFail::Crc { ok: 3, first_bad: 3, .. })));
    }

    #[test]
    fn range_check_catches_changed_bytes() {
        let a = archive();
        let rs = vec![
            RangeIn { abs: 0x3000, orig: a[0x3000..0x3100].to_vec(), repl: vec![0xEE; 0x100], line_id: 7 },
            RangeIn { abs: 0x8000, orig: a[0x8000..0x9234].to_vec(), repl: vec![0xDD; 0x1234], line_id: 8 },
        ];
        let p = crate::voice::pack::Pack::parse(leak(pack(a.len() as u64, &guards_for(&a), &rs, &[]))).unwrap();
        assert_eq!(check_ranges(&p, reader(&a)), Ok(0x100 + 0x1234));
        // One byte inside the second range changed (same size, guards still fine): caught.
        let mut a2 = a.clone();
        a2[0x9000] ^= 1;
        assert_eq!(check(&p, a2.len() as u64, false, reader(&a2)), Ok(ARMED), "the 4 guards do not see it");
        match check_ranges(&p, reader(&a2)) {
            Err(GuardFail::RangeCrc { bad: 1, total: 2, first_bad: 1, abs: 0x8000, .. }) => {}
            other => panic!("{other:?}"),
        }
        // A short archive: a read error.
        assert!(matches!(check_ranges(&p, reader(&a[..0x8100])), Err(GuardFail::RangeRead { index: 1, .. })));
    }

    #[test]
    fn wrong_size_disables_splicing() {
        let a = archive();
        let p = crate::voice::pack::Pack::parse(leak(pack(a.len() as u64 + 1, &guards_for(&a), &ranges(&a), &[]))).unwrap();
        let r = check(&p, a.len() as u64, false, reader(&a));
        assert_eq!(r, Err(GuardFail::Size { got: a.len() as u64, want: a.len() as u64 + 1 }));
        assert_eq!(r.unwrap_err().log_line(), format!("GUARD FAIL size {} want {}", a.len(), a.len() + 1));
    }
}
