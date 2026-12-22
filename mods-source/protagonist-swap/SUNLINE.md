# Protagonist Swap, as Sunline ships it

Source: https://github.com/Sweet-Victory/protagonist-swap-mod at the tag `alpha-2.5.1` (commit `92f82f3`, the
`source` folder without its voice tools), GPL-3.0-or-later, by Sweet-Victory. It uses miniz_oxide 0.8.9 (MIT).

Four changes:
- `src/ui.rs`: its F5 menu in Sunline's colours.
- `build.rs` passes `winmm.def` to the GNU linker as well as to Microsoft's, so that it builds with
  either toolchain, and writes no build time.
- `src/lib.rs` (`is_game_header`) takes the game's image when its size is the game's or bigger: the
  Arabic translation adds a section at the end (`.arabic`), and the mod did not find the game then and
  stayed off. The code at the places the mod hooks is checked as before (`wears::code_ready`).
- Vicki's voice is off (`VOICE_IN` in `src/lib.rs`): Sunline ships no voice for it, none of its hooks are
  placed, and its row is not in the menu.

`wardrobe_profiles` keeps the author's default, `capture`: `on` empties the lead's saved outfits at a switch.
Sunline's copy is built with:

    cargo build --release --target x86_64-pc-windows-gnu

and goes into Sunline's `mods\protagonist-swap\protagonist-swap.dll`. Sunline's Mods page turns it on
or off and sets who Lucia and Jason play as, and what they wear, in its `protagonist-swap.ini`.
