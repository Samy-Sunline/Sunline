//! Reads of the game's or loader's memory that fail instead of faulting.
//!
//! Adapted from Mandy Love's `source/src/mem.rs` (GPL-3.0-or-later), itself descended from the
//! Vicky mod's `playermodel.rs`. See `LICENSES.md`.

use std::ffi::c_void;

use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Threading::GetCurrentProcess;

pub fn bytes(address: usize, out: &mut [u8]) -> bool {
    if address < 0x1_0000 {
        return false;
    }
    let mut read = 0;
    // SAFETY: our own process and a buffer of ours of that size; an unreadable address makes the
    // call fail.
    let ok = unsafe {
        ReadProcessMemory(GetCurrentProcess(), address as *const c_void, out.as_mut_ptr().cast(), out.len(), &mut read)
    };
    ok != 0 && read == out.len()
}

pub fn u16(address: usize) -> Option<u16> {
    let mut b = [0; 2];
    bytes(address, &mut b).then(|| u16::from_le_bytes(b))
}

pub fn u32(address: usize) -> Option<u32> {
    let mut b = [0; 4];
    bytes(address, &mut b).then(|| u32::from_le_bytes(b))
}

pub fn u64(address: usize) -> Option<u64> {
    let mut b = [0; 8];
    bytes(address, &mut b).then(|| u64::from_le_bytes(b))
}
