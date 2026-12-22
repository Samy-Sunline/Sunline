# Protagonist Swap, as Sunline ships it

Source: https://github.com/Sweet-Victory/protagonist-swap-mod at commit
`b832c22403b9aa1d0a0cbc0b98eae213a940fa5c` (the `source` folder), GPL-3.0-or-later, by Sweet-Victory.

Three changes:
- `src/ui.rs`: its F5 menu in Sunline's colours.
- `build.rs` passes `winmm.def` to the GNU linker as well as to Microsoft's, so that it builds with
  either toolchain.
- `src/lib.rs` (`is_game_header`) takes the game's image when its size is the game's or bigger: the
  Arabic translation adds a section at the end (`.arabic`, the image 0xB3E1000 instead of 0xB06D000),
  and the mod did not find the game then and stayed off. The translation changes none of the places
  the mod hooks; they are checked as before (`wears::code_ready`). Sunline's copy is built with:

    cargo build --release --target x86_64-pc-windows-gnu

and goes into Sunline's `mods\protagonist-swap\protagonist-swap.dll`. Sunline's Mods page turns it on
or off and sets who Lucia and Jason play as in its `protagonist-swap.ini`.
