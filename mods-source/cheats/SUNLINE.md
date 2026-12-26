# The cheats, as Sunline uses them (the Cheats page)

| What | Source | Commit |
|---|---|---|
| `mods\cheats\Kerosene.asi` and `mods\cheats\Kerosene\` (its `data` folder) | https://github.com/ACDevkit/Kerosene (MIT), 0.13.0 | `04aca3f` |
| `mods\cheats\ViceHook.dll` | https://github.com/ACDevkit/vicehook (MIT), branch `larp-support`, 0.10.1 (the one Kerosene's own zip ships) | `ca9eadf` |

ViceHook is built unchanged; Kerosene with `kerosene-arabic-exe.patch` (this folder): its code-bound features (cash,
BuckMe, vehicle mods, looks...) checked that the game image is exactly 1.0.2.1's size, and Sunline's Arabic translation
adds a section at the end of the executable, so they said "needs game build 1.0.2.1"; now the image must be at least that
size (each feature still checks the game's code bytes it uses). Both are built on Linux with clang-cl and the MSVC runtime and Windows SDK from `xwin splat`:

```
make -C Kerosene XWIN=/path/to/xwin EXTRA_CXXFLAGS="-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH"
cmake -S vicehook -B vh -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_TOOLCHAIN_FILE=../vimp/clangcl.cmake && ninja -C vh ViceHook
```

(`_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH`: clang 18 with that MSVC runtime, as for VI:MP's client.)

At Play, with the Cheats page on, `ViceHook.dll` and `Kerosene.asi` go into the engine's mods folder like any mod,
and the `Kerosene` data folder beside them (Kerosene keeps its settings, `Kerosene\settings.ini`, there). Sunline
sets in that file `update_check=0` (no update check: Sunline downloads only its own things) and the page's switches
as Kerosene's "Remember Options" keys (`remember.<page>.<row>=1`), which Kerosene turns back on by itself 5 s after
the player is in control; the money amounts are its Cash Amount and BuckMe Amount lists, set in the game with Set Cash
or Set BuckMe. Online, the cheats stay out (VI:MP brings its own ViceHook).

## Arabic menu and pad shortcut

- `kerosene-arabic-menu.patch`: adds the language `ar-SA` (العربية) and opens the menu with L1+R1+L3+R3 held together on a pad, besides the usual key and pad combo.
- `ar-SA.ini`: the Arabic text (Modern Standard Arabic) for about 4,000 menu titles, buttons and short lines. It goes in `Kerosene\locales\`. All 4,681 menu texts, long descriptions included. Game names (clothes, vehicles, people) are still English.
- Sunline sets `language=ar-SA` in Kerosene's settings.ini when Sunline is in Arabic.

## Sunline's name and look in the game

- `banner.png`: the Sunline banner in place of Kerosene's (made by `make-banner.py`; its letters are Montserrat, SIL Open Font License).
- `sunline.ini`: a Kerosene theme in Sunline's colours (`Kerosene\themes\`). Sunline chooses it once, when it first arrives.
- `kerosene-sunline-names.patch`: the English texts say Sunline where the player sees the menu's name; `ar-SA.ini` does the same in Arabic. File and folder names, other versions and the credits keep Kerosene's name, as its MIT licence asks.
