//! vicki-voice.ini (PACK-FORMAT.md section 6): read once at load.

#[derive(Clone, Debug)]
pub struct Cfg {
    pub enabled: bool,
    pub dry_run: bool,
    pub hook_h1: bool,
    pub hook_h2: bool,
    pub hook_h4: bool,
    pub log_level: u32,
    pub log_reads: bool,
    pub verify: bool,
    pub partial: bool,
    /// Splice hits on handles opened for asynchronous I/O too (off: logged as missed, `async`).
    pub splice_async: bool,
    /// At start, check every range's original CRC against story000.rpf (any mismatch: OFF).
    pub verify_ranges: bool,
    pub pack: String,
    pub pack_ram: bool,
    pub verify_pack_blob: bool,
    pub archive: String,
    pub audio_archive: String,
    pub h1_wait_ms: u64,
    pub h1_settle_ms: u64,
    pub watchdog_ms: u64,
    pub watchdog_max_reswaps: u32,
    pub summary_secs: u64,
    pub total_secs: u64,
    pub xapu_dump: u32,
    pub xapu_dump_bytes: u32,
    /// (ptr_off, len_off) in the command struct (the hook's first argument).
    pub xapu_layout: Option<(u32, u32)>,
    pub log_ring: u32,
    /// Phase 0 log build: the story000 abs window [lo, hi) of the cutscene AWCs. Reads inside it
    /// are counted (CUTSTATS) and the first `cut_log` written (CUTREAD), gate on or off. Log
    /// only, nothing is spliced because of it. None (the default): off, the hooks as before.
    pub cut_window: Option<(u64, u64)>,
    /// CUTREAD lines written at most (then only counted).
    pub cut_log: u32,
    /// Optional cutranges.tsv (scene, block, hdr/ch rows) for naming the scene and block of a
    /// CUTREAD; read once at start, used only by the log writer thread.
    pub cut_map: String,
}

/// The 582 cinematic cutscene AWCs in story000.rpf of 1.0.2.1 (cutranges.py, 2026-12-17).
pub const CUT_WINDOW_DEFAULT: (u64, u64) = (0x1_1c17_0000, 0x1_7ec0_b8c0);

impl Default for Cfg {
    fn default() -> Self {
        Cfg {
            enabled: true,
            dry_run: false,
            hook_h1: true,
            hook_h2: true,
            // H4 forwards a guessed signature (review 1 finding 2): off until a register-preserving
            // stub replaces it.
            hook_h4: false,
            log_level: 2,
            log_reads: true,
            verify: true,
            partial: true,
            splice_async: false,
            verify_ranges: true,
            pack: "vicki-voice.pack".into(),
            pack_ram: false,
            verify_pack_blob: true,
            archive: String::new(),
            audio_archive: String::new(),
            h1_wait_ms: 180_000,
            h1_settle_ms: 3000,
            watchdog_ms: 5000,
            watchdog_max_reswaps: 10,
            summary_secs: 30,
            total_secs: 300,
            xapu_dump: 20,
            xapu_dump_bytes: 256,
            xapu_layout: None,
            log_ring: 4096,
            cut_window: None,
            cut_log: 200,
            cut_map: String::new(),
        }
    }
}

fn num(v: &str) -> Option<u64> {
    let v = v.trim();
    if let Some(h) = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).ok()
    } else {
        v.parse().ok()
    }
}

fn hex(v: &str) -> Option<u32> {
    let v = v.trim();
    let v = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")).unwrap_or(v);
    u32::from_str_radix(v, 16).ok()
}

/// Parses the ini text. Returns the settings and the warning lines for the log.
pub fn parse(text: &str) -> (Cfg, Vec<String>) {
    let mut c = Cfg::default();
    let mut warn = Vec::new();
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            warn.push(format!("INI bad line: {line}"));
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        let mut bad = false;
        {
            let mut flag = |dst: &mut bool| match num(val) {
                Some(0) => *dst = false,
                Some(1) => *dst = true,
                _ => bad = true,
            };
            match key.as_str() {
                "enabled" => flag(&mut c.enabled),
                "dry_run" => flag(&mut c.dry_run),
                "splice" => {
                    let mut s = true;
                    flag(&mut s);
                    if !s {
                        c.dry_run = true;
                    }
                }
                "hook_h1" => flag(&mut c.hook_h1),
                "hook_h2" => flag(&mut c.hook_h2),
                "hook_h4" | "xapu_probe" => flag(&mut c.hook_h4),
                "log_reads" => flag(&mut c.log_reads),
                "verify" => flag(&mut c.verify),
                "partial" => flag(&mut c.partial),
                "verify_pack_blob" => flag(&mut c.verify_pack_blob),
                "splice_async" => flag(&mut c.splice_async),
                "verify_ranges" => flag(&mut c.verify_ranges),
                _ => {}
            }
        }
        let mut n = |dst: &mut u64, lo: u64, hi: u64| match num(val) {
            Some(x) if (lo..=hi).contains(&x) => *dst = x,
            _ => bad = true,
        };
        match key.as_str() {
            "enabled" | "dry_run" | "splice" | "hook_h1" | "hook_h2" | "hook_h4" | "xapu_probe" | "log_reads" | "verify" | "partial" | "verify_pack_blob" | "splice_async" | "verify_ranges" => {}
            "log_level" => {
                let mut x = c.log_level as u64;
                n(&mut x, 0, 3);
                c.log_level = x as u32;
            }
            "pack" => {
                if val.is_empty() {
                    bad = true
                } else {
                    c.pack = val.to_string()
                }
            }
            "pack_load" => match val.to_ascii_lowercase().as_str() {
                "map" => c.pack_ram = false,
                "ram" => c.pack_ram = true,
                _ => bad = true,
            },
            "archive" => c.archive = val.to_string(),
            "audio_archive" => c.audio_archive = val.to_string(),
            "h1_wait_ms" => n(&mut c.h1_wait_ms, 0, 3_600_000),
            "h1_settle_ms" => n(&mut c.h1_settle_ms, 0, 600_000),
            "watchdog_ms" => n(&mut c.watchdog_ms, 100, 3_600_000),
            "watchdog_max_reswaps" => {
                let mut x = c.watchdog_max_reswaps as u64;
                n(&mut x, 0, 1_000_000);
                c.watchdog_max_reswaps = x as u32;
            }
            "summary_secs" => n(&mut c.summary_secs, 1, 86_400),
            "total_secs" => n(&mut c.total_secs, 1, 86_400),
            "xapu_dump" => {
                let mut x = c.xapu_dump as u64;
                n(&mut x, 0, crate::voice::hooks::XAPU_SLOTS as u64);
                c.xapu_dump = x as u32;
            }
            "xapu_dump_bytes" => {
                let mut x = c.xapu_dump_bytes as u64;
                n(&mut x, 0, crate::voice::hooks::XAPU_BYTES as u64);
                c.xapu_dump_bytes = x as u32;
            }
            "xapu_layout" => {
                if val.is_empty() {
                    c.xapu_layout = None;
                } else {
                    match val.split_once(',').and_then(|(a, b)| Some((hex(a)?, hex(b)?))) {
                        Some(l) if l.0 < 0x1000 && l.1 < 0x1000 => c.xapu_layout = Some(l),
                        _ => bad = true,
                    }
                }
            }
            "log_ring" => {
                let mut x = c.log_ring as u64;
                n(&mut x, 64, 1 << 20);
                c.log_ring = x as u32;
            }
            "cut_window" => match val.to_ascii_lowercase().as_str() {
                "" | "0" | "off" => c.cut_window = None,
                "1" | "on" => c.cut_window = Some(CUT_WINDOW_DEFAULT),
                _ => match val.split_once(',').and_then(|(a, b)| Some((num(a)?, num(b)?))) {
                    Some((a, b)) if a < b => c.cut_window = Some((a, b)),
                    _ => bad = true,
                },
            },
            "cut_log" => {
                let mut x = c.cut_log as u64;
                n(&mut x, 0, 1_000_000);
                c.cut_log = x as u32;
            }
            "cut_map" => c.cut_map = val.to_string(),
            _ => {
                warn.push(format!("INI unknown key {key}"));
                continue;
            }
        }
        if bad {
            warn.push(format!("INI bad value {key}={val}; default kept"));
        }
    }
    (c, warn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_ini() {
        let text = "enabled=1\r\ndry_run=0\r\nhook_h1=1\r\nhook_h2=1\r\nhook_h4=1\r\nlog_level=2\r\nlog_reads=1\r\nverify=1\r\npartial=1\r\npack=vicki-voice.pack\r\narchive=C:\\VIctory\\Game files\\GTA6.Xbox.v1.0.2.1\\pack\\story000\\story000.rpf\r\naudio_archive=C:\\VIctory\\Game files\\GTA6.Xbox.v1.0.2.1\\audio.rpf\r\n";
        let (c, w) = parse(text);
        assert!(w.is_empty(), "{w:?}");
        assert!(c.enabled && !c.dry_run && c.hook_h1 && c.hook_h2 && c.hook_h4);
        assert_eq!(c.archive, r"C:\VIctory\Game files\GTA6.Xbox.v1.0.2.1\pack\story000\story000.rpf");
        assert_eq!(c.audio_archive, r"C:\VIctory\Game files\GTA6.Xbox.v1.0.2.1\audio.rpf");
    }

    /// The ini staged for the test parses without a warning and says what it should.
    #[test]
    fn dist_ini() {
        let Ok(text) = std::fs::read_to_string(r"C:\VIctory\vicki-voice\dist\vicki-voice.ini") else { return };
        let (c, w) = parse(&text);
        assert!(w.is_empty(), "{w:?}");
        assert!(c.enabled && !c.dry_run && c.hook_h1 && c.hook_h2 && !c.hook_h4 && c.log_level == 3 && c.log_reads);
        assert!(c.verify && c.partial && c.verify_ranges && !c.splice_async && c.log_ring == 65536);
    }

    #[test]
    fn defaults_are_the_safe_ones() {
        let (c, w) = parse("");
        assert!(w.is_empty());
        assert!(c.enabled && !c.dry_run && c.hook_h1 && c.hook_h2 && !c.hook_h4);
        assert!(c.verify && c.partial && c.verify_ranges && !c.splice_async);
        let (c, w) = parse("splice_async=1\nverify_ranges=0\n");
        assert!(w.is_empty(), "{w:?}");
        assert!(c.splice_async && !c.verify_ranges);
    }

    #[test]
    fn cut_keys() {
        let (c, w) = parse("");
        assert!(w.is_empty() && c.cut_window.is_none() && c.cut_map.is_empty(), "off by default");
        let (c, w) = parse("cut_window=on\ncut_log=5000\ncut_map=C:\\x\\cutranges.tsv\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(c.cut_window, Some(CUT_WINDOW_DEFAULT));
        assert_eq!(c.cut_log, 5000);
        assert_eq!(c.cut_map, r"C:\x\cutranges.tsv");
        let (c, w) = parse("cut_window = 0x11c170000, 0x17ec0b8c0\n");
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(c.cut_window, Some((0x11c170000, 0x17ec0b8c0)));
        let (c, w) = parse("cut_window=5,1\n");
        assert!(c.cut_window.is_none() && w.len() == 1, "{w:?}");
        let (c, _) = parse("cut_window=on\ncut_window=off\n");
        assert!(c.cut_window.is_none());
    }

    #[test]
    fn aliases_errors_comments() {
        let (c, w) = parse("; c\n# c\n[s]\nSPLICE = 0\nxapu_probe=0\nlog_level=9\nfoo=1\nwatchdog_ms=0x1388\nxapu_layout=10,1c\npack_load=RAM\n");
        assert!(c.dry_run);
        assert!(!c.hook_h4);
        assert_eq!(c.log_level, 2);
        assert_eq!(c.watchdog_ms, 5000);
        assert_eq!(c.xapu_layout, Some((0x10, 0x1c)));
        assert!(c.pack_ram);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w.iter().any(|l| l.starts_with("INI unknown key foo")));
        assert!(w.iter().any(|l| l.starts_with("INI bad value log_level")));
    }
}
