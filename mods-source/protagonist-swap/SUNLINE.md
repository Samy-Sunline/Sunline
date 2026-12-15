# Protagonist Swap, as Sunline ships it

Source: https://github.com/Sweet-Victory/protagonist-swap-mod at commit
`b832c22403b9aa1d0a0cbc0b98eae213a940fa5c` (the `source` folder), GPL-3.0-or-later, by Sweet-Victory.

One change: `build.rs` passes `winmm.def` to the GNU linker as well as to Microsoft's, so that it
builds with either toolchain. Sunline's copy is built with:

    cargo build --release --target x86_64-pc-windows-gnu

and goes into Sunline's `mods\protagonist-swap\protagonist-swap.dll`. Sunline's Mods page turns it on
or off and sets who Lucia and Jason play as in its `protagonist-swap.ini`.
