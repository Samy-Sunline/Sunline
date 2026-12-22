//! Offline cross-check of the DLL against the real pack and the real story000.rpf (read-only).
//! Uses the DLL's own code: `win::load_pack` (the mapping), `Pack::parse` + `check_blob`,
//! `open_archive` + `guard::check` + `read_full` (the startup guard), `first_overlap` + `apply`
//! (the splice the hooks run). The expected bytes come from the builder side:
//! `inject\xcheck\xcheck.exe expect` (buildpack.cs's own pack loader and AWC parser, C#).
//!
//! Ignored by default (it reads ~600 MB and takes a while). Run:
//!   cargo test --release --offline xcheck_real -- --ignored --nocapture
//! Writes only into inject\xcheck\run. Seed: env XCHECK_SEED (default below), count: XCHECK_N,
//! pack: XCHECK_PACK (default out\vicki-voice.pack).

use crate::voice::pack::Pack;
use crate::voice::splice::{apply, first_overlap, Cfg, CrcKind, Event, ARMED};
use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

/// The pack: env XCHECK_PACK, else the default build output.
fn pack_path() -> String {
    std::env::var("XCHECK_PACK").unwrap_or_else(|_| r"C:\VIctory\research\voice\inject\out\vicki-voice.pack".into())
}
const RPF: &str = r"C:\VIctory\Game files\GTA6.Xbox.v1.0.2.1\pack\story000\story000.rpf";
const CSV: &str = r"C:\VIctory\research\voice\awc-story000.csv";
const XCHECK: &str = r"C:\VIctory\research\voice\inject\xcheck\xcheck.exe";
const OUT: &str = r"C:\VIctory\research\voice\inject\xcheck\run";
/// AWCs up to this size are read whole; larger ones only around the range.
const WHOLE_MAX: u64 = 4 << 20;
const MARGIN: u64 = 256 << 10;
const DECODE_N: usize = 6;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Inclusive.
    fn range(&mut self, a: u64, b: u64) -> u64 {
        a + self.next() % (b - a + 1)
    }
}

#[derive(Default, Debug)]
struct Tally {
    reads: u64,
    bytes: u64,
    overlap_reads: u64,
    splice_full_crc_ok: u64,
    splice_partial: u64,
    splice_other: u64,
    missed: u64,
    spliced_bytes: u64,
}

/// One read the way a hook sees it: the original bytes from story000.rpf land in the buffer,
/// then the DLL's lookup and splice run on them.
fn hooked_read(p: &Pack, state: u8, f: &File, o: u64, n: usize, t: &mut Tally) -> Vec<u8> {
    let mut buf = vec![0u8; n];
    crate::voice::read_full(f, o, &mut buf).expect("read story000");
    t.reads += 1;
    t.bytes += n as u64;
    if let Some(i) = first_overlap(&p.ranges, p.last_end, o, n as u64) {
        t.overlap_reads += 1;
        apply(&p.ranges, p.blob, i, o, &mut buf, state, Cfg { verify: true, partial: true }, |e| match e {
            Event::Splice { crc, lo, hi, written, .. } => {
                assert!(written);
                t.spliced_bytes += hi - lo;
                match crc {
                    CrcKind::Ok => t.splice_full_crc_ok += 1,
                    CrcKind::Partial => t.splice_partial += 1,
                    CrcKind::Off => t.splice_other += 1,
                }
            }
            Event::Missed { .. } => t.missed += 1,
        });
    }
    buf
}

fn first_diff(a: &[u8], b: &[u8]) -> Option<usize> {
    if a.len() != b.len() {
        return Some(a.len().min(b.len()));
    }
    a.iter().zip(b).position(|(x, y)| x != y)
}

#[test]
#[ignore]
fn xcheck_real() {
    let t0 = Instant::now();
    std::fs::create_dir_all(OUT).unwrap();

    // 1. The pack, exactly as the DLL loads it (pack_load=map, verify_pack_blob=1).
    let pack_s = pack_path();
    let pack = pack_s.as_str();
    eprintln!("XCHECK pack {pack}");
    let data = crate::voice::win::load_pack(Path::new(pack), false).expect("load_pack");
    let p = Pack::parse(data).unwrap_or_else(|e| panic!("PACK FAIL {e}"));
    p.check_blob().unwrap_or_else(|e| panic!("PACK FAIL {e}"));
    eprintln!(
        "PACK ok (DLL parser): id {:08x} lines {} ranges {} guards {} probes {} blob {} file {} ({} ms)",
        p.header.header_crc32,
        p.lines.len(),
        p.ranges.len(),
        p.guards.len(),
        p.probes.len(),
        p.header.blob_size,
        p.header.file_size,
        t0.elapsed().as_millis()
    );

    // 2. The guard, exactly as the DLL runs it.
    let (file, size, id) = crate::voice::open_archive(Path::new(RPF)).expect("open story000");
    let tg = Instant::now();
    let state = crate::voice::guard::check(&p, size, false, |o, b| crate::voice::read_full(&file, o, b)).unwrap_or_else(|e| panic!("{}", e.log_line()));
    assert_eq!(state, ARMED);
    eprintln!("GUARD {n}/{n} CRC ok, size {size}, fileid {id}, {} ms -> STATE ARMED", tg.elapsed().as_millis(), n = p.guards.len());

    // 3. AWC sizes (awc-story000.csv: nested,i,abs,size,... with abs as hex).
    let mut sizes: HashMap<u64, u64> = HashMap::new();
    for ln in std::fs::read_to_string(CSV).unwrap().lines().skip(1) {
        let f: Vec<&str> = ln.split(',').map(|s| s.trim_matches('"')).collect();
        if f.len() >= 4 {
            if let (Ok(a), Ok(s)) = (u64::from_str_radix(f[2], 16), f[3].parse::<u64>()) {
                sizes.insert(a, s);
            }
        }
    }

    // 4. Random ranges and their regions.
    let seed = std::env::var("XCHECK_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0x5EED_2026_1213u64);
    let count: usize = std::env::var("XCHECK_N").ok().and_then(|s| s.parse().ok()).unwrap_or(200);
    let mut rng = Rng(seed | 1);
    let mut picks: Vec<usize> = Vec::new();
    while picks.len() < count {
        let k = rng.range(0, p.ranges.len() as u64 - 1) as usize;
        if !picks.contains(&k) {
            picks.push(k);
        }
    }
    let mut regions = Vec::new();
    let mut list = String::new();
    let mut whole = 0;
    for &k in &picks {
        let r = p.ranges[k];
        let l = p.lines[r.line as usize];
        let asz = *sizes.get(&l.awc_abs).unwrap_or_else(|| panic!("awc {:x} not in csv", l.awc_abs));
        assert!(r.abs >= l.awc_abs && r.end() <= l.awc_abs + asz, "range {k} outside its AWC");
        let (ra, rl) = if asz <= WHOLE_MAX {
            whole += 1;
            (l.awc_abs, asz)
        } else {
            let a = l.awc_abs.max(r.abs.saturating_sub(MARGIN));
            let b = (l.awc_abs + asz).min(r.end() + MARGIN);
            (a, b - a)
        };
        regions.push((ra, rl, asz <= WHOLE_MAX));
        list.push_str(&format!("{k}\t{ra}\t{rl}\n"));
    }
    let list_path = Path::new(OUT).join("list.tsv");
    std::fs::write(&list_path, list).unwrap();
    eprintln!("PICKS {} ranges (seed 0x{seed:x}); {whole} whole AWCs, {} windows around the range in AWCs > 4 MiB", picks.len(), picks.len() - whole);

    // 5. The builder side writes the expected spliced bytes for each region.
    let te = Instant::now();
    let out = Command::new(XCHECK).args(["expect", "--pack", pack, "--list"]).arg(&list_path).args(["--out", OUT]).output().expect("run xcheck expect");
    let so = String::from_utf8_lossy(&out.stdout);
    eprint!("{so}");
    assert!(out.status.success(), "xcheck expect failed: {}", String::from_utf8_lossy(&out.stderr));
    let tsv = std::fs::read_to_string(Path::new(OUT).join("expect.tsv")).unwrap();
    let rows: Vec<Vec<&str>> = tsv.lines().skip(1).map(|l| l.split('\t').collect()).collect();
    assert_eq!(rows.len(), picks.len());
    let mut c_changed: HashMap<usize, u64> = HashMap::new();
    let mut c_applied = 0u64;
    for (row, &k) in rows.iter().zip(&picks) {
        assert_eq!(row[0].parse::<usize>().unwrap(), k);
        assert_eq!(row[9], "1", "range {k}: C# AWC parser does not agree it is the data chunk: {}", row[9]);
        assert_eq!(row[10], "1", "range {k}: rindex");
        // The line the DLL attributes the range to is the C# line.
        let l = p.lines[p.ranges[k].line as usize];
        assert_eq!(row[2], format!("{:08x}", l.line_id));
        assert_eq!(row[3], format!("{:x}", l.awc_abs));
        c_applied += row[11].parse::<u64>().unwrap();
        c_changed.insert(k, row[12].parse().unwrap());
    }
    eprintln!("EXPECT {} regions from the C# side, {} ranges applied in them ({} ms)", rows.len(), c_applied, te.elapsed().as_millis());

    // 6. Hooked reads in many window shapes, compared with the expected bytes.
    let mut t = Tally::default();
    let mut compares = 0u64;
    let mut mismatches: Vec<String> = Vec::new();
    let mut changed_total = 0u64;
    let mut decode_jobs: Vec<(usize, std::path::PathBuf)> = Vec::new();
    for (&k, &(ra, rl, is_whole)) in picks.iter().zip(&regions) {
        let r = p.ranges[k];
        let rln = rl as usize;
        let exp = std::fs::read(Path::new(OUT).join(format!("r{k}.bin"))).unwrap();
        assert_eq!(exp.len(), rln);
        let mut orig = vec![0u8; rln];
        crate::voice::read_full(&file, ra, &mut orig).unwrap();
        let changed = orig.iter().zip(&exp).filter(|(a, b)| a != b).count() as u64;
        assert_eq!(changed, c_changed[&k]);
        assert!(changed > 0, "range {k}: replacement equals original");
        changed_total += changed;
        let mut check = |name: &str, got: &[u8], at: usize, mismatches: &mut Vec<String>| {
            compares += 1;
            if let Some(d) = first_diff(got, &exp[at..at + got.len()]) {
                mismatches.push(format!("range {k} {name}: window at +{at} len {} differs at +{d}", got.len()));
            }
        };

        // a) 4 KiB fragments on absolute 4 KiB boundaries.
        let mut v = Vec::with_capacity(rln);
        let mut o = ra;
        while o < ra + rl {
            let e = ((o / 4096 + 1) * 4096).min(ra + rl);
            v.extend(hooked_read(&p, state, &file, o, (e - o) as usize, &mut t));
            o = e;
        }
        check("4k-fragments", &v, 0, &mut mismatches);

        // b) The whole region in one read.
        let v = hooked_read(&p, state, &file, ra, rln, &mut t);
        check("whole", &v, 0, &mut mismatches);
        if is_whole && decode_jobs.len() < DECODE_N {
            let path = Path::new(OUT).join(format!("dll_r{k}.awc"));
            std::fs::write(&path, &v).unwrap();
            decode_jobs.push((k, path));
        }

        // c) Random chunk sizes from a random phase.
        let mut v = Vec::with_capacity(rln);
        let mut o = ra;
        let phase = rng.range(0, 4095).min(rl - 1);
        if phase > 0 {
            v.extend(hooked_read(&p, state, &file, o, phase as usize, &mut t));
            o += phase;
        }
        while o < ra + rl {
            let n = if rng.next() % 8 == 0 { rng.range(1, 600) } else { rng.range(512, 131072) };
            let n = n.min(ra + rl - o);
            v.extend(hooked_read(&p, state, &file, o, n as usize, &mut t));
            o += n;
        }
        check("random-chunks", &v, 0, &mut mismatches);

        // d) Windows across the range's edges, and exact/inner windows.
        let mut wins: Vec<(u64, u64)> = Vec::new();
        for edge in [r.abs, r.end()] {
            for _ in 0..6 {
                let before = rng.range(1, (edge - ra).clamp(1, 65536));
                let after = rng.range(1, (ra + rl - edge).clamp(1, 65536));
                let o = edge.saturating_sub(before).max(ra);
                let e = (edge + after).min(ra + rl);
                wins.push((o, e - o));
            }
        }
        let half = r.len as u64 / 2;
        wins.extend([(r.abs, r.len as u64), (r.abs, 1), (r.end() - 1, 1), (r.abs, half.max(1)), (r.abs + half, r.len as u64 - half)]);
        for (o, n) in wins {
            let v = hooked_read(&p, state, &file, o, n as usize, &mut t);
            check("edge", &v, (o - ra) as usize, &mut mismatches);
        }
    }
    eprintln!(
        "READS {} ({} bytes) over {} regions; {} reads overlapped ranges; splices: {} full cover with crc ok, {} partial, {} other; missed {}; {} bytes spliced",
        t.reads, t.bytes, picks.len(), t.overlap_reads, t.splice_full_crc_ok, t.splice_partial, t.splice_other, t.missed, t.spliced_bytes
    );
    eprintln!("COMPARES {compares}, mismatches {}; bytes that differ from the original in the expected regions: {changed_total}", mismatches.len());
    for m in mismatches.iter().take(20) {
        eprintln!("MISMATCH {m}");
    }

    // 7. Decode a few DLL-spliced whole AWCs with our decoder path (C# AWC parser + Ogg wrapper + ffmpeg).
    let mut decoded = Vec::new();
    for (k, path) in &decode_jobs {
        let out = Command::new(XCHECK).args(["decode", "--pack", pack, "--range", &k.to_string(), "--awc"]).arg(path).args(["--out", OUT]).output().expect("run xcheck decode");
        let s = String::from_utf8_lossy(&out.stdout).to_string();
        assert!(out.status.success(), "decode {k}: {}", String::from_utf8_lossy(&out.stderr));
        let row = s.lines().find(|l| l.starts_with("DECODE")).expect("DECODE row").to_string();
        eprintln!("{row}");
        decoded.push(row);
    }
    // DECODE idx tag blob_equal differs_from_orig pkt_eq smp decoded dur peak level corr_conv corr_lucia wav
    for row in &decoded {
        let f: Vec<&str> = row.split('\t').collect();
        assert_eq!(&f[3..6], &["1", "1", "1"], "{row}");
        assert_eq!(f[6], f[7], "decoded samples {row}");
        let cc: f64 = f[11].parse().unwrap();
        let cl: f64 = f[12].parse().unwrap();
        assert!(cc >= 0.5 && cc > cl.abs() + 0.2, "{row}");
    }

    assert_eq!(t.missed, 0);
    assert!(mismatches.is_empty());
    eprintln!("XCHECK done in {:.1} s", t0.elapsed().as_secs_f64());
}
