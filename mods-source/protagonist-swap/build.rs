// The DLL's exports are those of Windows' own winmm.dll (winmm.def, made by tools\gen-exports.ps1),
// so that it can sit beside a runtime's exe as winmm.dll and pass every call on.
fn main() {
    let def = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("winmm.def");
    println!("cargo:rerun-if-changed={}", def.display());
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def.display());
    } else {
        println!("cargo:rustc-cdylib-link-arg={}", def.display());
    }
    // PRIVATE build: the built-in vicki-voice's build id for its log (from vicki-voice's own
    // build.rs). With the rerun-if line above cargo re-runs this only when winmm.def changes, so
    // the stamp is that of the last build-script run, not of every build.
    println!("cargo:rustc-env=VV_BUILD_TAG=sunline");
}
