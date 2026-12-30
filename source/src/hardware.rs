//! What this PC has: the card's memory, the installed RAM and the screen's size, for the
//! settings Sunline recommends.

use std::process::{Command, Stdio};
use std::sync::OnceLock;

#[derive(Clone, Debug, Default)]
pub struct Hardware {
    /// The largest card memory Windows lists, in GB.
    pub vram_gb: Option<u32>,
    /// Installed RAM in GB, rounded up.
    pub ram_gb: Option<u32>,
    /// The main screen's mode in pixels.
    pub screen: Option<(u32, u32)>,
}

static FOUND: OnceLock<Hardware> = OnceLock::new();

/// What was found, if the background check is done (never waits).
pub fn peek() -> Option<&'static Hardware> {
    FOUND.get()
}

pub fn get() -> &'static Hardware {
    FOUND.get_or_init(|| Hardware { vram_gb: vram_gb(), ram_gb: ram_gb(), screen: screen() })
}

/// The display adapters' `HardwareInformation.qwMemorySize` (the full size; WMI's AdapterRAM
/// stops at 4 GB). Never longer than 4 s.
fn vram_gb() -> Option<u32> {
    let script = "(Get-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\0*' -ErrorAction SilentlyContinue | ForEach-Object { $_.'HardwareInformation.qwMemorySize' }) -join ' '";
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", script]).stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut out, &mut text);
        text
    });
    let began = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if began.elapsed() < std::time::Duration::from_secs(4) => std::thread::sleep(std::time::Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                return None;
            }
        }
    }
    let text = reader.join().ok()?;
    let bytes = text.split_whitespace().filter_map(|n| n.parse::<u64>().ok()).max()?;
    (bytes > 0).then(|| ((bytes + (1 << 29)) >> 30) as u32)
}

fn ram_gb() -> Option<u32> {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            length: u32,
            load: u32,
            total_phys: u64,
            avail_phys: u64,
            total_page: u64,
            avail_page: u64,
            total_virtual: u64,
            avail_virtual: u64,
            avail_ext: u64,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
        }
        let mut s = MemoryStatusEx { length: std::mem::size_of::<MemoryStatusEx>() as u32, load: 0, total_phys: 0, avail_phys: 0, total_page: 0, avail_page: 0, total_virtual: 0, avail_virtual: 0, avail_ext: 0 };
        // The firmware keeps some: 32 GB shows as about 31.2 GiB, so round up.
        (unsafe { GlobalMemoryStatusEx(&mut s) } != 0).then(|| (s.total_phys as f64 / (1u64 << 30) as f64).ceil() as u32)
    }
    #[cfg(not(windows))]
    None
}

/// Whether the engine's other renderer, Native, runs here: what its makers ask for. It traces rays, and stops
/// Radeon cards before the RX 9000.
pub fn native_runs(card: &str, windows: u32) -> bool {
    (card.contains("RTX ") || card.contains("RX 9")) && windows >= 19045
}

/// Windows' build number: 19045 is Windows 10 22H2.
pub fn windows_build() -> u32 {
    #[cfg(windows)]
    {
        #[link(name = "ntdll")]
        extern "system" {
            fn RtlGetVersion(info: *mut u32) -> i32;
        }
        // RTL_OSVERSIONINFOW: its size, major, minor, build, platform and 128 characters.
        let mut info = [0u32; 69];
        info[0] = 276;
        if unsafe { RtlGetVersion(info.as_mut_ptr()) } == 0 {
            return info[3];
        }
    }
    0
}

/// The main screen's current mode (real pixels, whatever the display scale).
fn screen() -> Option<(u32, u32)> {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn EnumDisplaySettingsW(device: *const u16, mode: u32, devmode: *mut u8) -> i32;
        }
        // DEVMODEW: 220 bytes, dmSize at 68, dmPelsWidth at 172, dmPelsHeight at 176.
        let mut dm = [0u8; 220];
        dm[68..70].copy_from_slice(&220u16.to_le_bytes());
        const ENUM_CURRENT_SETTINGS: u32 = 0xFFFF_FFFF;
        if unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, dm.as_mut_ptr()) } == 0 {
            return None;
        }
        let w = u32::from_le_bytes(dm[172..176].try_into().ok()?);
        let h = u32::from_le_bytes(dm[176..180].try_into().ok()?);
        (w > 0 && h > 0).then_some((w, h))
    }
    #[cfg(not(windows))]
    None
}

/// CNF's output size for this screen: its own size when CNF lists it, else the largest that fits.
pub fn cnf_resolution(screen: Option<(u32, u32)>) -> &'static str {
    const SIZES: [(&str, u32, u32); 7] = [
        ("3840x2160", 3840, 2160),
        ("5120x1440", 5120, 1440),
        ("3440x1440", 3440, 1440),
        ("2560x1440", 2560, 1440),
        ("1920x1080", 1920, 1080),
        ("1664x936", 1664, 936),
        ("1280x720", 1280, 720),
    ];
    let Some((w, h)) = screen else { return "2560x1440" };
    if let Some(s) = SIZES.iter().find(|s| s.1 == w && s.2 == h) {
        return s.0;
    }
    SIZES.iter().filter(|s| s.1 <= w && s.2 <= h).max_by_key(|s| s.1 * s.2).map_or("1280x720", |s| s.0)
}

/// The engine's output size for this screen: its list has 16:10 sizes too.
pub fn engine_resolution(screen: Option<(u32, u32)>) -> &'static str {
    const SIZES: [(&str, u32, u32); 10] = [
        ("3840x2400", 3840, 2400),
        ("3840x2160", 3840, 2160),
        ("2560x1600", 2560, 1600),
        ("2560x1440", 2560, 1440),
        ("1920x1200", 1920, 1200),
        ("1920x1080", 1920, 1080),
        ("1680x1050", 1680, 1050),
        ("1664x936", 1664, 936),
        ("1280x800", 1280, 800),
        ("1280x720", 1280, 720),
    ];
    let Some((w, h)) = screen else { return "2560x1440" };
    if let Some(s) = SIZES.iter().find(|s| s.1 == w && s.2 == h) {
        return s.0;
    }
    SIZES.iter().filter(|s| s.1 <= w && s.2 <= h).max_by_key(|s| s.1 * s.2).map_or("1280x720", |s| s.0)
}
