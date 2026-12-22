//! Phase 0 log build: names the cutscene scene, block and part (block header or channel chunk
//! area) of a CUTREAD from cutranges.tsv (research\voice\cutscene-army\integration). Loaded once
//! by the worker; used only by the log writer thread (never by a hook). No 512 KB alignment is
//! assumed: every row carries its own absolute start and length.

use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seg {
    pub abs: u64,
    pub len: u64,
    pub scene: u64,
    pub block: u32,
    /// -1: the block header (and its seek table), else the channel.
    pub ch: i32,
    /// Absolute start of this block (its header row).
    pub block_abs: u64,
}

static MAP: OnceLock<Vec<Seg>> = OnceLock::new();

/// Parses the TSV text (header line `scene nch block kind ch abs len ...`). Rows sorted by abs.
pub fn parse(text: &str) -> Result<Vec<Seg>, String> {
    let mut v = Vec::new();
    let mut block_abs = 0u64;
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}').trim_end();
        if i == 0 || line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 7 {
            return Err(format!("line {}: {} fields", i + 1, f.len()));
        }
        let hx = |s: &str| u64::from_str_radix(s, 16).map_err(|e| format!("line {}: {s}: {e}", i + 1));
        let scene = hx(f[0])?;
        let block: u32 = f[2].parse().map_err(|e| format!("line {}: block {e}", i + 1))?;
        let abs = hx(f[5])?;
        let len: u64 = f[6].parse().map_err(|e| format!("line {}: len {e}", i + 1))?;
        let ch = match f[3] {
            "hdr" => {
                block_abs = abs;
                -1
            }
            _ => f[4].parse().map_err(|e| format!("line {}: ch {e}", i + 1))?,
        };
        v.push(Seg { abs, len, scene, block, ch, block_abs });
    }
    v.sort_by_key(|s| s.abs);
    Ok(v)
}

pub fn load(path: &std::path::Path) -> Result<usize, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let v = parse(&text)?;
    let n = v.len();
    let _ = MAP.set(v);
    Ok(n)
}

fn part(s: &Seg) -> String {
    if s.ch < 0 {
        "hdr".into()
    } else {
        format!("ch{}", s.ch)
    }
}

/// "scene S block B ch1+0x200 (blk+0x10a00)" for the first byte, and "... -> scene S block B ch2"
/// for the last byte when that lies elsewhere. A byte past a row's end (padding) is named
/// "<part>+pad".
pub fn describe_in(map: &[Seg], off: u64, len: u64) -> String {
    let at = |o: u64| -> Option<(&Seg, bool)> {
        let i = map.partition_point(|s| s.abs <= o);
        if i == 0 {
            return None;
        }
        let s = &map[i - 1];
        Some((s, o < s.abs + s.len))
    };
    let name = |o: u64| -> String {
        match at(o) {
            None => "before the first scene".into(),
            Some((s, inside)) => {
                let p = if inside { format!("{}+0x{:x}", part(s), o - s.abs) } else { format!("{}+pad", part(s)) };
                format!("scene {:x} block {} {p} (blk+0x{:x})", s.scene, s.block, o - s.block_abs)
            }
        }
    };
    let first = name(off);
    let last_byte = off + len.max(1) - 1;
    match (at(off), at(last_byte)) {
        (Some((a, _)), Some((b, _))) if a == b => first,
        (None, None) => first,
        _ => format!("{first} -> {}", name(last_byte)),
    }
}

/// For the log writer: empty when no map is loaded.
pub fn describe(off: u64, len: u64) -> String {
    match MAP.get() {
        Some(m) if !m.is_empty() => format!(" -> {}", describe_in(m, off, len)),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TSV: &str = "scene\tnch\tblock\tkind\tch\tabs\tlen\tchunks\tsamples\tskip\n\
11c170000\t4\t0\thdr\t-\t11c1701b0\t1112\t-\t-\t-\n\
11c170000\t4\t0\tch\t0\t11c1709b0\t124928\t61\t933120\t0\n\
11c170000\t4\t0\tch\t1\t11c18f1b0\t114688\t56\t933120\t0\n\
11c170000\t4\t1\thdr\t-\t11c1f01b0\t1112\t-\t-\t-\n\
11c170000\t4\t1\tch\t0\t11c1f09b0\t129024\t63\t725760\t7680\n";

    #[test]
    fn names_scene_block_part() {
        let m = parse(TSV).unwrap();
        assert_eq!(m.len(), 5);
        assert_eq!(describe_in(&m, 0x11c1709b0, 0x100), "scene 11c170000 block 0 ch0+0x0 (blk+0x800)");
        // Header to channel 1, unaligned start.
        assert_eq!(describe_in(&m, 0x11c1701b4, 0x20000), "scene 11c170000 block 0 hdr+0x4 (blk+0x4) -> scene 11c170000 block 0 ch1+0x1003 (blk+0x20003)");
        // A whole 512 KB read starting at the file's 512 KB boundary (not the block's).
        assert!(describe_in(&m, 0x11c180000, 0x80000).starts_with("scene 11c170000 block 0 ch0+0xf650"));
        assert_eq!(describe_in(&m, 0x11c1701b0 + 1112, 4), "scene 11c170000 block 0 hdr+pad (blk+0x458)");
        assert_eq!(describe_in(&m, 0x100, 4), "before the first scene");
    }

    /// The real map parses (skipped when the file is not there).
    #[test]
    fn real_cutranges() {
        let Ok(t) = std::fs::read_to_string(r"C:\VIctory\research\voice\cutscene-army\integration\cutranges.tsv") else { return };
        let m = parse(&t).unwrap();
        assert_eq!(m.len(), 18219);
        assert!(m.windows(2).all(|w| w[0].abs + w[0].len <= w[1].abs), "rows do not overlap");
        assert_eq!(m[0].scene, 0x11c170000);
        let h = m.iter().find(|s| s.scene == 0x12a367000 && s.block == 1 && s.ch < 0).unwrap();
        assert!(describe_in(&m, h.abs + 0x10, 0x80000).starts_with("scene 12a367000 block 1 hdr+0x10 (blk+0x10) -> scene 12a367000 block 2"));
    }
}
