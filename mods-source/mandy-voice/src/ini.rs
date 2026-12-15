//! `mandy-voice.ini`, beside the DLL, read again every second while the game runs.
//!
//! Written from scratch for mandy-voice (GPL-3.0-or-later); its shape follows Mandy Love's
//! `settings.rs` (read the file again every second, log what changed).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

static ENABLED: AtomicBool = AtomicBool::new(true);
static HOOK_FILES: AtomicBool = AtomicBool::new(false);
static KERNEL_HOOK: AtomicBool = AtomicBool::new(true);
static PROBE: AtomicBool = AtomicBool::new(false);
static CAPTURE: AtomicBool = AtomicBool::new(false);
static CAPTURE_DUMP: AtomicBool = AtomicBool::new(false);
static VERBOSE: AtomicBool = AtomicBool::new(false);
static REDIRECT: AtomicBool = AtomicBool::new(true);
static STORY_REDIRECT: AtomicBool = AtomicBool::new(true);
static SIGNATURE_PATCH: AtomicBool = AtomicBool::new(true);
static RPF_ASSERT_PATCH: AtomicBool = AtomicBool::new(true);
static LOG_READS: AtomicU64 = AtomicU64::new(200);
static CAPTURE_MAX_MB: AtomicU64 = AtomicU64::new(64);
static DUMP_MAX_MB: AtomicU64 = AtomicU64::new(64);

#[derive(Clone)]
struct Paths {
    voice_map: PathBuf,
    capture_dir: PathBuf,
}

static PATHS: Mutex<Option<Paths>> = Mutex::new(None);
static FILE: OnceLock<PathBuf> = OnceLock::new();

const DEFAULT_TEXT: &str = "\
; mandy-voice.ini -- Mandy Voice, a work in progress. Mandy's voice in place of Lucia's lines.
; Read again every second while the game runs; hook_files and probe only take effect on the next
; start (they place code hooks or patch the game's import table once).
;
; enabled      = 1  the mod runs at all (0: it only writes this file and the log)
; hook_files   = 0  1: patch the game's CreateFileW/ReadFile/... imports and observe audio reads
; kernel_hook  = on 1/on: also hook kernel32!CreateFileW so LARP HLE / DirectStorage opens redirect
; probe        = 0  1: place the no-op callhook demo on the game's every-frame call (logs once)
; capture      = 0  1: write capture/manifest.csv for every read of audio.rpf (path, offset, length)
; capture_dump = 0  1: also write the first capture_max_mb of those read buffers to capture/*.bin
; log_reads    = 200  per opened file, how many reads to put in the log
; redirect     = on   1/on: send read-only opens matching files under the rpf folder to the rebuilt copy
; story_redirect = on  1/on: also redirect the story000 archive (off = VOFX-only test)
; signature_patch = on  1/on: patch the archive signature check in the mapped title image
; rpf_assert_patch = on 1/on: NOP the RPF archive int3 assertion (vicerpf archives are smaller)
; voice_map    = voice-map.txt  hash -> replacement file table (see the README)

[mandy-voice]
enabled = 1
hook_files = 0
kernel_hook = on
probe = 0
capture = 0
capture_dump = 0
capture_max_mb = 64
dump_max_mb = 64
log_reads = 200
verbose = 0
redirect = on
story_redirect = on
signature_patch = on
rpf_assert_patch = on
voice_map = voice-map.txt
capture_dir = capture
";

pub fn file() -> Option<PathBuf> {
    crate::SELF_PATH.get().map(|p| p.with_file_name("mandy-voice.ini"))
}

pub fn enabled() -> bool {
    ENABLED.load(Relaxed)
}
pub fn hook_files() -> bool {
    HOOK_FILES.load(Relaxed)
}

pub fn kernel_hook() -> bool {
    KERNEL_HOOK.load(Relaxed)
}

pub fn probe() -> bool {
    PROBE.load(Relaxed)
}
pub fn capture() -> bool {
    CAPTURE.load(Relaxed)
}
pub fn capture_dump() -> bool {
    CAPTURE_DUMP.load(Relaxed)
}
pub fn verbose() -> bool {
    VERBOSE.load(Relaxed)
}
pub fn redirect() -> bool {
    REDIRECT.load(Relaxed)
}
pub fn story_redirect() -> bool {
    STORY_REDIRECT.load(Relaxed)
}
pub fn signature_patch() -> bool {
    SIGNATURE_PATCH.load(Relaxed)
}
pub fn rpf_assert_patch() -> bool {
    RPF_ASSERT_PATCH.load(Relaxed)
}
pub fn log_reads() -> u64 {
    LOG_READS.load(Relaxed)
}
pub fn capture_max_bytes() -> u64 {
    CAPTURE_MAX_MB.load(Relaxed) << 20
}
pub fn dump_max_bytes() -> u64 {
    DUMP_MAX_MB.load(Relaxed) << 20
}

pub fn voice_map_path() -> PathBuf {
    if let Some(p) = PATHS.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return p.voice_map.clone();
    }
    crate::dll_dir().join("voice-map.txt")
}

pub fn capture_dir() -> PathBuf {
    if let Some(p) = PATHS.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return p.capture_dir.clone();
    }
    crate::dll_dir().join("capture")
}

pub fn summary() -> String {
    format!(
        "settings: enabled {}, hook_files {}, kernel_hook {}, probe {}, capture {} (dump {}), log_reads {}, redirect {}, story_redirect {}, signature_patch {}, rpf_assert_patch {}, voice_map {}",
        yes(ENABLED.load(Relaxed)),
        yes(HOOK_FILES.load(Relaxed)),
        yes(KERNEL_HOOK.load(Relaxed)),
        yes(PROBE.load(Relaxed)),
        yes(CAPTURE.load(Relaxed)),
        yes(CAPTURE_DUMP.load(Relaxed)),
        LOG_READS.load(Relaxed),
        yes(REDIRECT.load(Relaxed)),
        yes(STORY_REDIRECT.load(Relaxed)),
        yes(SIGNATURE_PATCH.load(Relaxed)),
        yes(RPF_ASSERT_PATCH.load(Relaxed)),
        voice_map_path().display()
    )
}

fn yes(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

fn number(v: &str) -> Option<u64> {
    let v = v.trim();
    if let Some(hex) = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        v.parse().ok()
    }
}

fn yes_no(v: &str) -> bool {
    matches!(v, "1" | "on" | "yes" | "true")
}

/// Reads the file (writing one if it is absent). Returns a line for the log when something
/// changed.
pub fn reload() -> Option<String> {
    let path = file()?;
    let _ = FILE.set(path.clone());
    if !path.exists() {
        let _ = std::fs::write(&path, DEFAULT_TEXT);
    }
    let text = std::fs::read_to_string(&path).ok()?;
    let before = summary();
    let mut voice_map = PathBuf::from("voice-map.txt");
    let mut capture_dir = PathBuf::from("capture");
    for line in text.lines() {
        let line = line.split([';', '#']).next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('[') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
        match k.as_str() {
            "enabled" | "mod" => ENABLED.store(yes_no(&v.to_ascii_lowercase()), Relaxed),
            "hook_files" | "file_hook" => HOOK_FILES.store(yes_no(&v.to_ascii_lowercase()), Relaxed),
            "kernel_hook" => KERNEL_HOOK.store(yes_no(&v.to_ascii_lowercase()), Relaxed),
            "probe" => PROBE.store(yes_no(&v.to_ascii_lowercase()), Relaxed),
            "capture" => CAPTURE.store(yes_no(&v.to_ascii_lowercase()), Relaxed),
            "capture_dump" => CAPTURE_DUMP.store(yes_no(&v.to_ascii_lowercase()), Relaxed),
            "verbose" => VERBOSE.store(yes_no(&v.to_ascii_lowercase()), Relaxed),
            "redirect" => REDIRECT.store(yes_no(&v.to_ascii_lowercase()), Relaxed),
            "story_redirect" => STORY_REDIRECT.store(yes_no(&v.to_ascii_lowercase()), Relaxed),
            "signature_patch" | "sig_patch" => {
                SIGNATURE_PATCH.store(yes_no(&v.to_ascii_lowercase()), Relaxed)
            }
            "rpf_assert_patch" | "rpf_assert" => {
                RPF_ASSERT_PATCH.store(yes_no(&v.to_ascii_lowercase()), Relaxed)
            }
            "log_reads" => {
                if let Some(n) = number(v) {
                    LOG_READS.store(n.min(1_000_000), Relaxed);
                }
            }
            "capture_max_mb" => {
                if let Some(n) = number(v) {
                    CAPTURE_MAX_MB.store(n.min(1_048_576), Relaxed);
                }
            }
            "dump_max_mb" => {
                if let Some(n) = number(v) {
                    DUMP_MAX_MB.store(n.min(1_048_576), Relaxed);
                }
            }
            "voice_map" if !v.is_empty() => voice_map = PathBuf::from(v),
            "capture_dir" if !v.is_empty() => capture_dir = PathBuf::from(v),
            _ => {}
        }
    }
    let dir = crate::dll_dir();
    let resolve = |p: PathBuf| if p.is_absolute() { p } else { dir.join(p) };
    let paths = Paths { voice_map: resolve(voice_map), capture_dir: resolve(capture_dir) };
    *PATHS.lock().unwrap_or_else(|e| e.into_inner()) = Some(paths);
    let after = summary();
    (after != before).then_some(after)
}
