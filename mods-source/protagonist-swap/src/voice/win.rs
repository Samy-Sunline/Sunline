//! Small Windows helpers: file identity, module names for the log, the pack mapping, the import
//! slot lookup (from vicki-jumpsuit's iat.rs), and reads that fail instead of faulting (from its
//! mem.rs).

use std::ffi::c_void;
use std::path::{Path, PathBuf};

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, GENERIC_READ, HANDLE, HMODULE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FileIdInfo, GetFileInformationByHandleEx, GetFileSizeEx, GetFinalPathNameByHandleW, FILE_ATTRIBUTE_NORMAL, FILE_ID_INFO,
    FILE_SHARE_READ, OPEN_EXISTING,
};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, VirtualAlloc, FILE_MAP_READ, MEM_COMMIT, MEM_RESERVE, PAGE_READONLY, PAGE_READWRITE,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// A file's identity: volume serial number and 128-bit file id (FILE_ID_INFO).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FileId {
    pub vol: u64,
    pub id: [u8; 16],
}

impl std::fmt::Display for FileId {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:016x}:", self.vol)?;
        for b in self.id.iter().rev() {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

/// No allocation, no I/O beyond the query itself: safe in the hooks.
#[inline]
pub fn file_id(h: HANDLE) -> Result<FileId, u32> {
    let mut info: FILE_ID_INFO = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandleEx(h, FileIdInfo, (&mut info as *mut FILE_ID_INFO).cast(), std::mem::size_of::<FILE_ID_INFO>() as u32) };
    if ok == 0 {
        Err(unsafe { GetLastError() })
    } else {
        Ok(FileId { vol: info.VolumeSerialNumber, id: info.FileId.Identifier })
    }
}

#[link(name = "ntdll", kind = "raw-dylib")]
extern "system" {
    fn NtQueryInformationFile(h: HANDLE, iosb: *mut [usize; 2], info: *mut c_void, len: u32, class: u32) -> i32;
}

/// Whether the handle was opened for synchronous I/O (FileModeInformation has
/// FILE_SYNCHRONOUS_IO_ALERT or _NONALERT); None if the query fails. No allocation: safe in the
/// hooks. On a synchronous handle a read is complete, and nobody else has been told, when the
/// call returns; on an asynchronous one the caller (or its completion port) may already be using
/// the buffer.
#[inline]
pub fn is_synchronous(h: HANDLE) -> Option<bool> {
    const FILE_MODE_INFORMATION: u32 = 16;
    let mut iosb = [0usize; 2];
    let mut mode = 0u32;
    let st = unsafe { NtQueryInformationFile(h, &mut iosb, (&mut mode as *mut u32).cast(), 4, FILE_MODE_INFORMATION) };
    if st < 0 {
        None
    } else {
        Some(mode & 0x30 != 0)
    }
}

/// The handle's path into `buf` (no allocation); returns the length in u16s (0 on failure).
pub fn final_path(h: HANDLE, buf: &mut [u16]) -> usize {
    let n = unsafe { GetFinalPathNameByHandleW(h, buf.as_mut_ptr(), buf.len() as u32, 0) } as usize;
    if n >= buf.len() {
        0
    } else {
        n
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn module_path(module: HMODULE) -> PathBuf {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())]))
}

/// The module that holds `addr`, as (base, file stem), if any.
pub fn module_of(addr: usize) -> Option<(usize, String)> {
    let mut h: HMODULE = std::ptr::null_mut();
    let ok = unsafe {
        GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, addr as *const u16, &mut h)
    };
    if ok == 0 || h.is_null() {
        return None;
    }
    let p = module_path(h);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    Some((h as usize, stem))
}

/// `<mod>+0x<rva>` or `none`; the game image (not a loaded module) is `game`.
pub fn describe(addr: usize) -> String {
    let game = crate::voice::GAME_BASE.load(std::sync::atomic::Ordering::Relaxed);
    if game != 0 && addr >= game && addr < game + crate::voice::GAME_SIZE_OF_IMAGE as usize {
        return format!("game+0x{:x}", addr - game);
    }
    match module_of(addr) {
        Some((base, stem)) => format!("{stem}+0x{:x}", addr - base),
        None => "none".into(),
    }
}

/// A module's [base, base+SizeOfImage).
pub fn image_range(base: usize) -> Option<(usize, usize)> {
    let pe = base + u32_at(base + 0x3c)? as usize;
    let size = u32_at(pe + 24 + 56)? as usize;
    Some((base, base + size))
}

pub fn bytes(address: usize, out: &mut [u8]) -> bool {
    if address < 0x1_0000 {
        return false;
    }
    let mut read = 0;
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), address as *const c_void, out.as_mut_ptr().cast(), out.len(), &mut read) };
    ok != 0 && read == out.len()
}

pub fn u32_at(address: usize) -> Option<u32> {
    let mut b = [0; 4];
    bytes(address, &mut b).then(|| u32::from_le_bytes(b))
}

pub fn u64_at(address: usize) -> Option<u64> {
    let mut b = [0; 8];
    bytes(address, &mut b).then(|| u64::from_le_bytes(b))
}

/// The address of the import-table entry of `dll!name` in the module at `base` (as in
/// vicki-jumpsuit's iat.rs).
pub fn import_slot(base: usize, dll: &str, name: &str) -> Option<usize> {
    let rd32 = |a: usize| unsafe { std::ptr::read_unaligned(a as *const u32) } as usize;
    let rd64 = |a: usize| unsafe { std::ptr::read_unaligned(a as *const u64) };
    let cstr = |a: usize| unsafe { std::ffi::CStr::from_ptr(a as *const std::ffi::c_char) }.to_string_lossy().into_owned();
    let pe = base + rd32(base + 0x3c);
    let imports = rd32(pe + 24 + 112 + 8);
    if imports == 0 {
        return None;
    }
    let mut d = base + imports;
    loop {
        let (names, dll_name, iat) = (rd32(d), rd32(d + 12), rd32(d + 16));
        if dll_name == 0 {
            return None;
        }
        if cstr(base + dll_name).eq_ignore_ascii_case(dll) {
            let lookup = if names != 0 { names } else { iat };
            let mut i = 0;
            loop {
                let entry = rd64(base + lookup + i * 8);
                if entry == 0 {
                    break;
                }
                if entry >> 63 == 0 && cstr(base + entry as usize + 2) == name {
                    return Some(base + iat + i * 8);
                }
                i += 1;
            }
        }
        d += 20;
    }
}

/// Opens the pack read-only and returns its bytes for the whole session: a read-only mapping
/// (`ram == false`) or memory from VirtualAlloc with the file read in. Never freed.
pub fn load_pack(path: &Path, ram: bool) -> Result<&'static [u8], String> {
    let w = wide(&path.to_string_lossy());
    let h = unsafe { CreateFileW(w.as_ptr(), GENERIC_READ, FILE_SHARE_READ, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut()) };
    if h == INVALID_HANDLE_VALUE {
        return Err(format!("open error {}", unsafe { GetLastError() }));
    }
    let mut size = 0i64;
    if unsafe { GetFileSizeEx(h, &mut size) } == 0 || size <= 0 {
        unsafe { CloseHandle(h) };
        return Err("size".into());
    }
    let size = size as usize;
    let result = if ram {
        let mem = unsafe { VirtualAlloc(std::ptr::null(), size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) } as *mut u8;
        if mem.is_null() {
            Err(format!("VirtualAlloc error {}", unsafe { GetLastError() }))
        } else {
            let slice = unsafe { std::slice::from_raw_parts_mut(mem, size) };
            let mut done = 0usize;
            let mut err = None;
            while done < size {
                let chunk = (size - done).min(1 << 24) as u32;
                let mut got = 0u32;
                let ok = unsafe {
                    windows_sys::Win32::Storage::FileSystem::ReadFile(h, slice[done..].as_mut_ptr(), chunk, &mut got, std::ptr::null_mut())
                };
                if ok == 0 || got == 0 {
                    err = Some(format!("read error {}", unsafe { GetLastError() }));
                    break;
                }
                done += got as usize;
            }
            match err {
                Some(e) => Err(e),
                None => Ok(&*slice),
            }
        }
    } else {
        let m = unsafe { CreateFileMappingW(h, std::ptr::null(), PAGE_READONLY, 0, 0, std::ptr::null()) };
        if m.is_null() {
            Err(format!("CreateFileMapping error {}", unsafe { GetLastError() }))
        } else {
            let v = unsafe { MapViewOfFile(m, FILE_MAP_READ, 0, 0, 0) };
            // The view keeps the mapping alive.
            unsafe { CloseHandle(m) };
            if v.Value.is_null() {
                Err(format!("MapViewOfFile error {}", unsafe { GetLastError() }))
            } else {
                Ok(unsafe { std::slice::from_raw_parts(v.Value as *const u8, size) })
            }
        }
    };
    unsafe { CloseHandle(h) };
    result
}

/// The voice pack carried at the end of the DLL file itself (the one-file private build, 2026-12-20).
/// Layout of the tail: [pack bytes][u64 LE offset of the pack in the file]["VVPKTAIL"]. The PE loader
/// ignores data after the last section, so the DLL loads as usual; this maps the whole file
/// read-only and returns the pack's bytes.
pub const TAIL_MAGIC: &[u8; 8] = b"VVPKTAIL";
pub fn embedded_pack(dll: &Path) -> Result<&'static [u8], String> {
    let all = load_pack(dll, false)?;
    let n = all.len();
    if n < 16 || &all[n - 8..] != TAIL_MAGIC {
        return Err("no voice pack inside the DLL".into());
    }
    let off = u64::from_le_bytes(all[n - 16..n - 8].try_into().unwrap()) as usize;
    if off >= n - 16 || &all[off..off + 4] != b"VVPK" {
        return Err(format!("embedded pack offset 0x{off:x} is not a pack"));
    }
    Ok(&all[off..n - 16])
}

/// Touches one byte per page, so the hooks rarely fault on the mapping.
pub fn prefault(data: &[u8]) -> u8 {
    let mut x = 0u8;
    let mut i = 0;
    while i < data.len() {
        x ^= unsafe { std::ptr::read_volatile(data.as_ptr().add(i)) };
        i += 4096;
    }
    x
}

#[cfg(test)]
mod embedded_tests {
    use super::*;
    use crate::voice::pack::build::*;
    use crate::voice::pack::Pack;

    /// The one-file build: a pack appended to a "DLL" (any bytes) with the tail is found, parses
    /// and is byte-identical; a file without the tail is refused, not misread.
    #[test]
    fn pack_carried_at_the_end_of_the_dll() {
        let ranges = vec![RangeIn { abs: 0x1000, orig: vec![1; 40], repl: vec![9; 40], line_id: 7 }];
        let p = pack(0x10000, &[(0, 16, 0x1234)], &ranges, &[]);
        let mut f = vec![0x4Du8, 0x5A];
        f.resize(70_000, 0xCC);
        while f.len() % 65536 != 0 {
            f.push(0);
        }
        let off = f.len() as u64;
        f.extend_from_slice(&p);
        f.extend_from_slice(&off.to_le_bytes());
        f.extend_from_slice(TAIL_MAGIC);
        let dir = std::env::temp_dir().join(format!("vv-embedded-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dll = dir.join("one.dll");
        std::fs::write(&dll, &f).unwrap();
        let got = embedded_pack(&dll).expect("embedded pack");
        assert_eq!(got, &p[..]);
        assert!(Pack::parse(got).is_ok());
        let plain = dir.join("plain.dll");
        std::fs::write(&plain, &f[..70_000]).unwrap();
        assert!(embedded_pack(&plain).is_err());
    }
}
