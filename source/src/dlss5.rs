//! DLSS 5 (the engine's "Neural Rendering"): its model file, downloaded once when it is turned on.
//! The same package and checks as the engine's own Get Runtimes: dlss-unlocked NR-v0.10.11
//! (ShyVortex), its NVIDIA-signed nvngx_dlssnr.dll for RTX 50 into dlss\ (the NGX model folder
//! Sunline gives the engine), and the openNR build for RTX 20/30/40 into dlss-nr-compat\ beside
//! vodka.exe, where the engine looks for it. Every file is checked against the engine's pinned SHA-256.

use std::path::Path;
use std::process::Command;

use crate::arabic::{curl_file_until, hidden, sha256};

const URL: &str = "https://github.com/ShyVortex/dlss-unlocked/releases/download/NR-v0.10.11/dlss-unlocked-standalone-NR-v0.10.11.zip";
const ZIP_SHA: &str = "ccdaeed76f8a1cf4247909b11635b79aa23a727012a7baf867c8b4796f7488e4";
pub const ZIP_SIZE: u64 = 745_405_590;
/// (name in the package, folder beside vodka.exe, size, SHA-256).
const FILES: [(&str, &str, u64, &str); 2] = [
    ("OptiScaler/streamline/nvngx_dlssnr.dll", "dlss", 266_424_944, "2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f"),
    ("nvngx_dlssnr.dll", "dlss-nr-compat", 276_162_560, "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed"),
];
const DLL: &str = "nvngx_dlssnr.dll";

/// Both files are in place (by size; their hashes were checked when they were put there).
pub fn ready(exe_dir: &Path) -> bool {
    FILES.iter().all(|(_, dir, size, _)| exe_dir.join(dir).join(DLL).metadata().is_ok_and(|m| m.len() == *size))
}

/// Downloads the package (resumed if stopped), checks it, and puts both files in place.
/// `tick` gets the bytes downloaded so far; `stop` ends it (what came stays, for the next time).
pub fn install(exe_dir: &Path, tick: &dyn Fn(u64), stop: &dyn Fn() -> bool) -> Result<(), String> {
    let work = exe_dir.join("dlss5-download");
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let zip = work.join("dlss5.zip");
    curl_file_until(URL, &zip, tick, stop)?;
    if sha256(&zip)? != ZIP_SHA {
        let _ = std::fs::remove_file(&zip);
        return Err("the downloaded DLSS 5 package is not the expected one (its check failed): try again".into());
    }
    let names: Vec<&str> = FILES.iter().map(|f| f.0).collect();
    let out = hidden(&mut Command::new("tar")).arg("-xf").arg("dlss5.zip").args(&names).current_dir(&work).output().map_err(|e| format!("tar: {e}"))?;
    if !out.status.success() {
        return Err(format!("tar: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    for (name, dir, _, sha) in FILES {
        let got = work.join(name);
        if sha256(&got)? != sha {
            return Err(format!("{name}: its check failed"));
        }
        let to = exe_dir.join(dir);
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
        std::fs::rename(&got, to.join(DLL)).or_else(|_| std::fs::copy(&got, to.join(DLL)).map(|_| ())).map_err(|e| format!("{dir}\\{DLL}: {e}"))?;
    }
    // Only our own download is removed (745 MB): the two files are now in place.
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}
