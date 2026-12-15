# Provenance and third-party notices

`mandy-voice` is licensed **GPL-3.0-or-later**; the full text is in `LICENSE`.

## Adapted code

### `src/hook.rs` and `src/mem.rs`

Adapted from **Mandy Love**, a Mandy-only build of **Sweet-Victory's Protagonist Swap Mod**
alpha 2.0, GPL-3.0-or-later:

- source: `E:\GAME\GTA6\_downloads\Mandy-love\extracted\Mandy-love-main\source\src\hook.rs`
- upstream: https://github.com/Sweet-Victory/protagonist-swap-mod

Mandy Love's `hook.rs` states that its callhook is itself a port of **Darner's
`darner_loader::callhook`** (GPL-3.0-or-later), by **TrustNo1 and Darner's contributors**: a
`call rel32` redirected to a thunk that saves the volatile registers, flags and xmm0-5, calls a
Rust routine, restores, runs the replaced bytes and jumps to the original code. This crate keeps
that technique and its comments, with only crate-path changes and one added use (the file-read
hooks and the no-op probe).

Per the GPL, this notice and the GPL text travel with every copy or derivative of that code.

## Facts and formats taken from public tools (no code copied)

- **vicerpf** (github.com/0x000NULL/vicerpf, MIT): RPF9 format write-up (`docs/FORMAT.md`), AWC
  container details and the relayout rules (`src/awc.rs`), the mod-folder layout (`src/mods.rs`).
  Used as documentation for `docs/audio-path.md` and `docs/design.md`; nothing from it is
  compiled into this crate.
- **forge9** (github.com/nineforge0/forge9, MIT): RPF9 repack/replace, AWC stream-table decoder,
  mod-pack hashing. Same use: documentation only.
- **windows-sys** 0.61.2 (MIT OR Apache-2.0), the only crate dependency.

## Tools used to build, not distributed in source form

- Rust 1.100.1, `x86_64-pc-windows-gnu` (MIT/Apache-2.0).
- **Zig 0.17.1** (MIT), used locally as a `dlltool` replacement on this machine because the GNU
  toolchain ships no `dlltool.exe` and `windows-sys` needs one. The wrapper source is in
  `tools/dlltool_shim.c`; the Zig binary itself is not part of this project.

## Not used

No code or tables from **Z-ROX**, the Modmee Character Editor, or any other GPL project appear
in `mandy-voice`; the Mandy Love build shipped with those notices only for its character/clothing
code, which this project does not use.
