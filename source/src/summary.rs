//! A short summary of the last session of each engine, read from its run log
//! (logs\nvidia-run.log for Darner, logs\cnf-run.log for CNF).

use std::path::Path;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Summary {
    /// Seconds between the first and last time stamp in the log.
    pub seconds: u64,
    /// Median and the slowest tenth of the fps lines (one line every few seconds).
    pub fps_median: f32,
    pub fps_low: f32,
    /// fps lines under half the median: stutters while shaders are made or data streams in.
    pub hitches: usize,
    /// Pause drains taken, and the least free RAM the drain lines saw.
    pub drains: usize,
    pub least_free_mb: Option<u32>,
    pub errors: usize,
    pub crashed: bool,
}

/// Reads a log (UTF-16 from older Tee-Object runs, UTF-8 otherwise).
pub fn read(path: &Path) -> Option<Summary> {
    let b = std::fs::read(path).ok()?;
    let text = if b.starts_with(&[0xff, 0xfe]) {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8_lossy(&b).into_owned()
    };
    let s = parse(&text);
    (s.seconds > 0 || s.fps_median > 0.0).then_some(s)
}

fn clock(line: &str) -> Option<u64> {
    // 2026-12-08T04:05:24.074507Z, after any colour codes the engines put first (ESC[2m).
    let mut line = line;
    while let Some(rest) = line.strip_prefix('\u{1b}') {
        line = &rest[rest.find('m')? + 1..];
    }
    let t = line.get(11..19)?;
    let mut p = t.split(':').map(|n| n.parse::<u64>().ok());
    let (h, m, s) = (p.next()??, p.next()??, p.next()??);
    let day: u64 = line.get(8..10)?.parse().ok()?;
    Some(((day * 24 + h) * 60 + m) * 60 + s)
}

pub fn parse(text: &str) -> Summary {
    let mut s = Summary::default();
    let mut fps = Vec::new();
    let (mut first, mut last) = (None, None);
    for raw in text.lines() {
        let line = raw.trim_start_matches('\u{feff}');
        if let Some(c) = clock(line) {
            first.get_or_insert(c);
            last = Some(c);
        }
        if line.contains(" ERROR ") {
            s.errors += 1;
        }
        if line.contains("around the fault") || line.contains("panicked at") || line.contains("  rax 0x") {
            s.crashed = true;
        }
        if let Some(i) = line.find(" fps, ") {
            if line[i..].contains("ms/frame") {
                if let Some(v) = line[..i].rsplit(' ').next().and_then(|n| n.parse::<f32>().ok()) {
                    fps.push(v);
                }
            }
        }
        if line.contains("RAM trim:") {
            if line.contains("draining for up to") {
                s.drains += 1;
            }
            if let Some(i) = line.find(" MB free") {
                if let Some(v) = line[..i].rsplit(' ').next().and_then(|n| n.parse::<u32>().ok()) {
                    s.least_free_mb = Some(s.least_free_mb.map_or(v, |m| m.min(v)));
                }
            }
        }
    }
    if let (Some(a), Some(b)) = (first, last) {
        s.seconds = b.saturating_sub(a);
    }
    if !fps.is_empty() {
        fps.sort_by(|a, b| a.total_cmp(b));
        s.fps_median = fps[fps.len() / 2];
        s.fps_low = fps[fps.len() / 10];
        s.hitches = fps.iter().filter(|&&v| v < s.fps_median / 2.0).count();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_engines() {
        let log = "\
2026-12-08T04:05:24.074507Z  INFO larp_gpu::host: 39.6 fps, 25.3 ms/frame (0.4 ms preparing)
2026-12-08T04:05:29.348333Z  INFO larp_gpu::host: 16.1 fps, 62.0 ms/frame (0.2 ms preparing)
2026-12-08T04:05:34.382195Z  INFO darner_gpu::host: 60.8 fps, 16.4 ms/frame (0.1 ms)
2026-12-08T04:05:39.448706Z  WARN darner_gpu::memory: RAM trim: 3584 MB free, under 4096 MB - the player is told
2026-12-08T04:06:44.481345Z  INFO darner_gpu::memory: RAM trim: pause or map - draining for up to 20 s, 2761 MB free
2026-12-08T04:06:45.000000Z ERROR darner_gpu::x: something
";
        let s = parse(log);
        assert_eq!(s.seconds, 81);
        assert_eq!(s.fps_median, 39.6);
        assert_eq!(s.fps_low, 16.1);
        assert_eq!(s.hitches, 1);
        assert_eq!(s.drains, 1);
        assert_eq!(s.least_free_mb, Some(2761));
        assert_eq!(s.errors, 1);
        assert!(!s.crashed);
        assert!(parse("Darner: access violation\n  rax 0x1 rbx 0x2").crashed);
    }
}
