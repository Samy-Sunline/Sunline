//! vicki-voice.pack (VVPK v1.0, PACK-FORMAT.md): parsing and validation. The pack bytes live
//! for the whole session (a read-only mapping, or memory read in at load), so the parsed pack
//! borrows them as `'static`. Everything here runs on the worker thread; the hooks only use the
//! finished tables (no allocation, no I/O).

use crate::voice::crc::crc32;

pub const HEADER_SIZE: usize = 128;
pub const GUARD_SIZE: usize = 16;
pub const RANGE_SIZE: usize = 24;
pub const LINE_SIZE: usize = 24;
pub const RINDEX_SIZE: usize = 4;
pub const PROBE_SIZE: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guard {
    pub abs: u64,
    pub len: u32,
    pub crc: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub abs: u64,
    pub len: u32,
    pub crc_orig: u32,
    pub line: u32,
    pub data_off16: u32,
}

impl Range {
    #[inline]
    pub fn end(&self) -> u64 {
        self.abs + self.len as u64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub line_id: u32,
    pub stream: u32,
    pub awc_abs: u64,
    pub rindex_first: u32,
    pub rindex_count: u16,
    pub flags: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Probe {
    pub hash: u64,
    pub line: u32,
    pub pkt_len: u16,
    pub kind: u8,
}

#[derive(Debug)]
pub struct Header {
    pub ver_minor: u16,
    pub flags: u32,
    pub archive_size: u64,
    pub blob_off: u64,
    pub blob_size: u64,
    pub file_size: u64,
    pub build_time: u32,
    pub blob_crc32: u32,
    pub header_crc32: u32,
}

pub struct Pack {
    pub header: Header,
    pub guards: Vec<Guard>,
    pub ranges: Vec<Range>,
    pub lines: Vec<Line>,
    pub rindex: Vec<u32>,
    pub probes: Vec<Probe>,
    /// The replacement bytes (`blob_size` bytes).
    pub blob: &'static [u8],
    /// The whole file.
    pub data: &'static [u8],
    /// End of the last range (0 when there are none).
    pub last_end: u64,
    /// Bit k set: some probe has pkt_len k (k <= 1275).
    pub probe_lens: [u64; 20],
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

impl Pack {
    /// Section 3 step 2 of PACK-FORMAT.md, in order, stopping at the first failure. The blob CRC
    /// is separate (`check_blob`), because it is optional (`verify_pack_blob`).
    pub fn parse(data: &'static [u8]) -> Result<Pack, String> {
        let n = data.len() as u64;
        if data.len() < HEADER_SIZE {
            return Err(format!("size {n} < 128"));
        }
        if &data[0..4] != b"VVPK" {
            return Err("magic".into());
        }
        let ver_major = u16_at(data, 4);
        if ver_major != 1 {
            return Err(format!("ver_major {ver_major}"));
        }
        let ver_minor = u16_at(data, 6);
        let header_size = u32_at(data, 8);
        if header_size != 128 {
            return Err(format!("header_size {header_size}"));
        }
        let header_crc32 = u32_at(data, 0x7C);
        let got = crc32(&data[0..0x7C]);
        if got != header_crc32 {
            return Err(format!("header_crc32 got 0x{got:08x} want 0x{header_crc32:08x}"));
        }
        let flags = u32_at(data, 0x0C);
        let archive_size = u64_at(data, 0x10);
        let guard_count = u32_at(data, 0x18) as u64;
        let range_count = u32_at(data, 0x1C) as u64;
        let line_count = u32_at(data, 0x20) as u64;
        let rindex_count = u32_at(data, 0x24) as u64;
        let guard_off = u64_at(data, 0x28);
        let range_off = u64_at(data, 0x30);
        let line_off = u64_at(data, 0x38);
        let rindex_off = u64_at(data, 0x40);
        let probe_off = u64_at(data, 0x48);
        let probe_count = u32_at(data, 0x50) as u64;
        let blob_off = u64_at(data, 0x58);
        let blob_size = u64_at(data, 0x60);
        let file_size = u64_at(data, 0x68);
        let build_time = u32_at(data, 0x70);
        let tables_crc32 = u32_at(data, 0x74);
        let blob_crc32 = u32_at(data, 0x78);

        if file_size != n {
            return Err(format!("file_size {file_size} but the file has {n}"));
        }
        if blob_off % 4096 != 0 {
            return Err(format!("blob_off 0x{blob_off:x} not a multiple of 4096"));
        }
        if blob_size % 16 != 0 {
            return Err(format!("blob_size {blob_size} not a multiple of 16"));
        }
        if blob_off.checked_add(blob_size) != Some(file_size) {
            return Err("blob_off+blob_size != file_size".into());
        }
        // Tables: 16-aligned, inside [0x80, blob_off), in section order, not overlapping.
        let tables = [
            ("guard", guard_off, guard_count, GUARD_SIZE as u64),
            ("range", range_off, range_count, RANGE_SIZE as u64),
            ("line", line_off, line_count, LINE_SIZE as u64),
            ("rindex", rindex_off, rindex_count, RINDEX_SIZE as u64),
            ("probe", probe_off, probe_count, PROBE_SIZE as u64),
        ];
        let mut prev_end = HEADER_SIZE as u64;
        for (name, off, count, size) in tables {
            if off % 16 != 0 {
                return Err(format!("{name} table offset 0x{off:x} not 16-aligned"));
            }
            if off < prev_end {
                return Err(format!("{name} table at 0x{off:x} overlaps the section before it"));
            }
            let end = count.checked_mul(size).and_then(|s| s.checked_add(off));
            match end {
                Some(e) if e <= blob_off => prev_end = e,
                _ => return Err(format!("{name} table runs past blob_off")),
            }
        }
        let got = crc32(&data[0x80..blob_off as usize]);
        if got != tables_crc32 {
            return Err(format!("tables_crc32 got 0x{got:08x} want 0x{tables_crc32:08x}"));
        }        // Parity with the builder's loader (buildpack.cs PackIO.Load): the guard table comes
        // right after the header, reserved0 is 0, and the gaps between sections are zero bytes.
        if guard_off != HEADER_SIZE as u64 {
            return Err(format!("guard_off 0x{guard_off:x} != 0x80"));
        }
        if u32_at(data, 0x54) != 0 {
            return Err("reserved0 not 0".into());
        }
        {
            let ends = [(guard_off + guard_count * 16, range_off), (range_off + range_count * 24, line_off), (line_off + line_count * 24, rindex_off), (rindex_off + rindex_count * 4, probe_off), (probe_off + probe_count * 16, blob_off)];
            for (end, next) in ends {
                if let Some(q) = (end..next).find(|&q| data[q as usize] != 0) {
                    return Err(format!("nonzero gap at 0x{q:x}"));
                }
            }
        }

        let mut guards = Vec::with_capacity(guard_count as usize);
        for k in 0..guard_count as usize {
            let o = guard_off as usize + k * GUARD_SIZE;
            guards.push(Guard { abs: u64_at(data, o), len: u32_at(data, o + 8), crc: u32_at(data, o + 12) });
        }
        if guards.is_empty() {
            return Err("guard table empty".into());
        }
        for (k, g) in guards.iter().enumerate() {
            if g.len == 0 || g.len > 65536 {
                return Err(format!("guard #{k} len {}", g.len));
            }
            if g.abs + g.len as u64 > archive_size {
                return Err(format!("guard #{k} past archive_size"));
            }
            if k > 0 && guards[k - 1].abs > g.abs {
                return Err(format!("guard #{k} not sorted"));
            }
        }

        let mut ranges = Vec::with_capacity(range_count as usize);
        for k in 0..range_count as usize {
            let o = range_off as usize + k * RANGE_SIZE;
            ranges.push(Range {
                abs: u64_at(data, o),
                len: u32_at(data, o + 8),
                crc_orig: u32_at(data, o + 12),
                line: u32_at(data, o + 16),
                data_off16: u32_at(data, o + 20),
            });
        }
        for (k, r) in ranges.iter().enumerate() {
            if r.len == 0 {
                return Err(format!("range #{k} len 0"));
            }
            if r.end() > archive_size {
                return Err(format!("range #{k} past archive_size"));
            }
            if r.data_off16 as u64 * 16 + r.len as u64 > blob_size {
                return Err(format!("range #{k} data past blob_size"));
            }
            if r.line as u64 >= line_count {
                return Err(format!("range #{k} line_index {} >= line_count", r.line));
            }
            if k > 0 && ranges[k - 1].end() > r.abs {
                return Err(format!("range #{k} overlaps or is out of order"));
            }
        }
        // Ranges may share data only with an equal len.
        {
            let mut shared: Vec<(u32, u32)> = ranges.iter().map(|r| (r.data_off16, r.len)).collect();
            shared.sort_unstable();
            if shared.windows(2).any(|w| w[0].0 == w[1].0 && w[0].1 != w[1].1) {
                return Err("ranges share data_off16 with different len".into());
            }
        }

        let mut lines = Vec::with_capacity(line_count as usize);
        for k in 0..line_count as usize {
            let o = line_off as usize + k * LINE_SIZE;
            lines.push(Line {
                line_id: u32_at(data, o),
                stream: u32_at(data, o + 4),
                awc_abs: u64_at(data, o + 8),
                rindex_first: u32_at(data, o + 16),
                rindex_count: u16_at(data, o + 20),
                flags: u16_at(data, o + 22),
            });
        }
        for (k, l) in lines.iter().enumerate() {
            if l.rindex_first as u64 + l.rindex_count as u64 > rindex_count {
                return Err(format!("line #{k} range-index past the table"));
            }
            if k > 0 && (lines[k - 1].awc_abs, lines[k - 1].stream) > (l.awc_abs, l.stream) {
                return Err(format!("line #{k} not sorted by (awc_abs, stream)"));
            }
        }

        let mut rindex = Vec::with_capacity(rindex_count as usize);
        for k in 0..rindex_count as usize {
            let v = u32_at(data, rindex_off as usize + k * RINDEX_SIZE);
            if v as u64 >= range_count {
                return Err(format!("range-index #{k} value {v} >= range_count"));
            }
            rindex.push(v);
        }

        let mut probes = Vec::with_capacity(probe_count as usize);
        let mut probe_lens = [0u64; 20];
        for k in 0..probe_count as usize {
            let o = probe_off as usize + k * PROBE_SIZE;
            let p = Probe {
                hash: u64_at(data, o),
                line: u32_at(data, o + 8),
                pkt_len: u16_at(data, o + 12),
                kind: data[o + 14],
            };
            if p.line as u64 >= line_count {
                return Err(format!("probe #{k} line_index {} >= line_count", p.line));
            }
            // Sorted by hash, then kind, then line_index (the builder's tie order).
            if k > 0 && probes.last().is_some_and(|q: &Probe| (q.hash, q.kind, q.line) > (p.hash, p.kind, p.line)) {
                return Err(format!("probe #{k} not sorted by (hash, kind, line)"));
            }
            if p.pkt_len as usize <= 1275 {
                probe_lens[p.pkt_len as usize / 64] |= 1 << (p.pkt_len % 64);
            }
            probes.push(p);
        }

        let last_end = ranges.last().map_or(0, |r| r.end());
        Ok(Pack {
            header: Header {
                ver_minor,
                flags,
                archive_size,
                blob_off,
                blob_size,
                file_size,
                build_time,
                blob_crc32,
                header_crc32,
            },
            guards,
            ranges,
            lines,
            rindex,
            probes,
            blob: &data[blob_off as usize..],
            data,
            last_end,
            probe_lens,
        })
    }

    pub fn check_blob(&self) -> Result<(), String> {
        let got = crc32(self.blob);
        if got == self.header.blob_crc32 {
            Ok(())
        } else {
            Err(format!("blob_crc32 got 0x{got:08x} want 0x{:08x}", self.header.blob_crc32))
        }
    }

    #[inline]
    pub fn probe_len_known(&self, len: usize) -> bool {
        len <= 1275 && self.probe_lens[len / 64] & (1 << (len % 64)) != 0
    }

    /// Probe entries with this hash (sorted by hash): a sub-slice, no allocation.
    pub fn probes_for(&self, hash: u64) -> &[Probe] {
        let a = self.probes.partition_point(|p| p.hash < hash);
        let b = a + self.probes[a..].partition_point(|p| p.hash == hash);
        &self.probes[a..b]
    }
}

/// A pack writer for the offline tests (the real builder is inject\buildpack.cs, C#). It writes
/// exactly the layout of PACK-FORMAT.md section 2.
#[cfg(test)]
pub mod build {
    use crate::voice::crc::crc32;

    pub struct RangeIn {
        pub abs: u64,
        pub orig: Vec<u8>,
        pub repl: Vec<u8>,
        pub line_id: u32,
    }

    fn align(v: usize, a: usize) -> usize {
        v.div_ceil(a) * a
    }

    /// `ranges` must be sorted and non-overlapping; one line per range. `guards`: (abs, len,
    /// crc).
    pub fn pack(archive_size: u64, guards: &[(u64, u32, u32)], ranges: &[RangeIn], probes: &[(u64, u32, u16, u8)]) -> Vec<u8> {
        let gc = guards.len();
        let rc = ranges.len();
        let lc = ranges.len();
        let ic = ranges.len();
        let pc = probes.len();
        let guard_off = 0x80usize;
        let range_off = align(guard_off + gc * 16, 16);
        let line_off = align(range_off + rc * 24, 16);
        let rindex_off = align(line_off + lc * 24, 16);
        let probe_off = align(rindex_off + ic * 4, 16);
        let blob_off = align((probe_off + pc * 16).max(1), 4096);
        let mut blob = Vec::new();
        let mut offs = Vec::new();
        for r in ranges {
            assert_eq!(r.orig.len(), r.repl.len());
            offs.push(blob.len() / 16);
            blob.extend_from_slice(&r.repl);
            while blob.len() % 16 != 0 {
                blob.push(0);
            }
        }
        let mut f = vec![0u8; blob_off];
        f.extend_from_slice(&blob);
        let w32 = |f: &mut Vec<u8>, o: usize, v: u32| f[o..o + 4].copy_from_slice(&v.to_le_bytes());
        let w64 = |f: &mut Vec<u8>, o: usize, v: u64| f[o..o + 8].copy_from_slice(&v.to_le_bytes());
        let w16 = |f: &mut Vec<u8>, o: usize, v: u16| f[o..o + 2].copy_from_slice(&v.to_le_bytes());
        for (k, g) in guards.iter().enumerate() {
            let o = guard_off + k * 16;
            w64(&mut f, o, g.0);
            w32(&mut f, o + 8, g.1);
            w32(&mut f, o + 12, g.2);
        }
        for (k, r) in ranges.iter().enumerate() {
            let o = range_off + k * 24;
            w64(&mut f, o, r.abs);
            w32(&mut f, o + 8, r.orig.len() as u32);
            w32(&mut f, o + 12, crc32(&r.orig));
            w32(&mut f, o + 16, k as u32);
            w32(&mut f, o + 20, offs[k] as u32);
            let o = line_off + k * 24;
            w32(&mut f, o, r.line_id);
            w32(&mut f, o + 4, k as u32);
            w64(&mut f, o + 8, r.abs);
            w32(&mut f, o + 16, k as u32);
            w16(&mut f, o + 20, 1);
            w32(&mut f, rindex_off + k * 4, k as u32);
        }
        for (k, p) in probes.iter().enumerate() {
            let o = probe_off + k * 16;
            w64(&mut f, o, p.0);
            w32(&mut f, o + 8, p.1);
            w16(&mut f, o + 12, p.2);
            f[o + 14] = p.3;
        }
        f[0..4].copy_from_slice(b"VVPK");
        w16(&mut f, 4, 1);
        w16(&mut f, 6, 0);
        w32(&mut f, 8, 128);
        w64(&mut f, 0x10, archive_size);
        w32(&mut f, 0x18, gc as u32);
        w32(&mut f, 0x1C, rc as u32);
        w32(&mut f, 0x20, lc as u32);
        w32(&mut f, 0x24, ic as u32);
        w64(&mut f, 0x28, guard_off as u64);
        w64(&mut f, 0x30, range_off as u64);
        w64(&mut f, 0x38, line_off as u64);
        w64(&mut f, 0x40, rindex_off as u64);
        w64(&mut f, 0x48, probe_off as u64);
        w32(&mut f, 0x50, pc as u32);
        w64(&mut f, 0x58, blob_off as u64);
        w64(&mut f, 0x60, blob.len() as u64);
        let total = f.len() as u64;
        w64(&mut f, 0x68, total);
        w32(&mut f, 0x70, 1_765_584_000);
        let t = crc32(&f[0x80..blob_off]);
        w32(&mut f, 0x74, t);
        let b = crc32(&f[blob_off..]);
        w32(&mut f, 0x78, b);
        let h = crc32(&f[0..0x7C]);
        w32(&mut f, 0x7C, h);
        f
    }

    /// Re-computes the three CRCs after a test changed bytes.
    pub fn refresh_crcs(f: &mut [u8]) {
        let blob_off = u64::from_le_bytes(f[0x58..0x60].try_into().unwrap()) as usize;
        let t = crc32(&f[0x80..blob_off]);
        f[0x74..0x78].copy_from_slice(&t.to_le_bytes());
        let b = crc32(&f[blob_off..]);
        f[0x78..0x7C].copy_from_slice(&b.to_le_bytes());
        let h = crc32(&f[0..0x7C]);
        f[0x7C..0x80].copy_from_slice(&h.to_le_bytes());
    }

    pub fn leak(v: Vec<u8>) -> &'static [u8] {
        Box::leak(v.into_boxed_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::build::*;
    use super::*;

    fn sample() -> Vec<u8> {
        let ranges = vec![
            RangeIn { abs: 0x1000, orig: vec![1; 40], repl: vec![9; 40], line_id: 0xAABB0001 },
            RangeIn { abs: 0x2000, orig: vec![2; 33], repl: vec![8; 33], line_id: 0xAABB0002 },
        ];
        pack(0x10000, &[(0, 16, 0x1234)], &ranges, &[(5, 0, 20, 1), (7, 1, 30, 0)])
    }

    #[test]
    fn parses_valid_pack() {
        let p = Pack::parse(leak(sample())).expect("valid");
        assert_eq!(p.ranges.len(), 2);
        assert_eq!(p.lines[1].line_id, 0xAABB0002);
        assert_eq!(p.last_end, 0x2000 + 33);
        assert_eq!(p.header.blob_off % 4096, 0);
        assert!(p.check_blob().is_ok());
        assert!(p.probe_len_known(20) && p.probe_len_known(30) && !p.probe_len_known(21));
        assert_eq!(p.probes_for(7).len(), 1);
        assert_eq!(p.probes_for(6).len(), 0);
    }

    #[test]
    fn rejects_bad_packs() {
        let mut f = sample();
        f[0] = b'X';
        assert_eq!(Pack::parse(leak(f)).err().unwrap(), "magic");

        let mut f = sample();
        f[4] = 2;
        refresh_crcs(&mut f);
        assert!(Pack::parse(leak(f)).err().unwrap().starts_with("ver_major"));

        let mut f = sample();
        f[0x10] ^= 1; // archive_size changed, header CRC stale
        assert!(Pack::parse(leak(f)).err().unwrap().starts_with("header_crc32"));

        let mut f = sample();
        let blob_off = u64::from_le_bytes(f[0x58..0x60].try_into().unwrap()) as usize;
        f[blob_off - 1] = 1; // padding inside the tables CRC
        refresh_crcs(&mut f);
        f[blob_off - 2] = 1; // now stale
        assert!(Pack::parse(leak(f)).err().unwrap().starts_with("tables_crc32"));

        // reserved0, a nonzero gap byte, guard_off: refused like the builder's loader does.
        let mut f = sample();
        f[0x54] = 1;
        refresh_crcs(&mut f);
        assert_eq!(Pack::parse(leak(f)).err().unwrap(), "reserved0 not 0");
        let mut f = sample();
        let blob_off = u64::from_le_bytes(f[0x58..0x60].try_into().unwrap()) as usize;
        f[blob_off - 1] = 1;
        refresh_crcs(&mut f);
        assert!(Pack::parse(leak(f)).err().unwrap().starts_with("nonzero gap"));
        let mut f = sample();
        f[0x28] = 0x90;
        refresh_crcs(&mut f);
        assert!(Pack::parse(leak(f)).err().is_some());

        let mut f = sample();
        f.push(0);
        assert!(Pack::parse(leak(f)).err().unwrap().starts_with("file_size"));

        // Overlapping ranges.
        let ranges = vec![
            RangeIn { abs: 0x1000, orig: vec![1; 40], repl: vec![9; 40], line_id: 1 },
            RangeIn { abs: 0x1010, orig: vec![2; 33], repl: vec![8; 33], line_id: 2 },
        ];
        let f = pack(0x10000, &[(0, 16, 0)], &ranges, &[]);
        assert!(Pack::parse(leak(f)).err().unwrap().contains("overlaps"));

        // Blob CRC caught only by check_blob.
        let mut f = sample();
        let n = f.len();
        f[n - 1] ^= 0xFF;
        let p = Pack::parse(leak(f)).expect("tables still fine");
        assert!(p.check_blob().is_err());
    }
}
