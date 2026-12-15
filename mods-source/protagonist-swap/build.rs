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
}
