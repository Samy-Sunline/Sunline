# The cheats, as Sunline uses them (the Cheats page)

| What | Source | Commit |
|---|---|---|
| `mods\cheats\Kerosene.asi` and `mods\cheats\Kerosene\` (its `data` folder) | https://github.com/ACDevkit/Kerosene (MIT), 0.15.6-alpha, with `kerosene-sunline.patch` | `6f37b29` |
| `mods\cheats\ViceHook.dll` | https://github.com/0x000NULL/vicehook (MIT), 0.38.1 (the one Kerosene's own zip ships), with `vicehook-sunline.patch`: its save backups know Sunline Engine 5.0 by its program | tag `v0.38.1` |

Both are built on Linux with clang-cl 20 (clang 18 does not finish some of ViceHook's files) and the MSVC runtime and
Windows SDK from `xwin splat`:

```
git -C Kerosene apply kerosene-sunline.patch
git -C vicehook apply vicehook-sunline.patch
make -C Kerosene CLANG_CL=clang-cl-20 XWIN=/path/to/xwin \
  EXTRA_CXXFLAGS="-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH /clang:-mcx16"
cmake -S vicehook -B vh -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_TOOLCHAIN_FILE=clangcl20.cmake && ninja -C vh ViceHook
```

(`clangcl20.cmake` is `../vimp/clangcl.cmake` with `clang-cl-20`; `/clang:-mcx16`: the 16-byte compare and swap that
Visual Studio allows by itself. ViceHook's cmake looks for the .NET pack's `libnethost.lib` under `%ProgramFiles%`: only
its optional C# host uses it, so an empty library there is enough.)

At Play, with the Cheats page on, `ViceHook.dll` and `Kerosene.asi` go into the engine's mods folder like any mod,
and the `Kerosene` data folder beside them (Kerosene keeps its settings, `Kerosene\settings.ini`, there). Sunline
sets in that file `update_check=0` (no update check: Sunline downloads only its own things) and the page's switches
as Kerosene's "Remember Options" keys (`remember.<page>.<row>=1`), which Kerosene turns back on by itself 5 s after
the player is in control; the ones with a value (speed, jump, engine power, bullets) as the menu itself writes it; the amounts for Set Cash and
Set BuckMe are chosen in the menu. Online, the cheats' ViceHook stays in place and VI:MP's client runs on it (it has every function the
client calls, with the same signatures).

## What `kerosene-sunline.patch` changes

- The language `ar-SA` (العربية) in the menu's list.
- The menu also opens with L1+R1+L3+R3 held together on a pad, besides the usual key and pad combo.
- In English, `Kerosene\locales\sunline-en.ini` is read over the built-in texts: the ones that name the menu say Sunline.
- The engine is named "Sunline Engine" in the menu (4.0 and 5.0), and 4.0 is known by its program in its native way of drawing too.
- The player's own songs are the station "Sunline Radio".

## Texts and look

- `ar-SA.ini`: all 7,088 menu texts in Arabic (Modern Standard Arabic), long descriptions included. It goes in
  `Kerosene\locales\`. Game names (clothes, vehicles, people) are still English. Sunline sets `language=ar-SA` in
  Kerosene's settings.ini when Sunline is in Arabic.
- `sunline-en.ini`: the English texts above, in the same folder.
- The locale files in the zip are without their comment lines; Kerosene's repository has them whole.
- `banner.png`: the Sunline banner in place of Kerosene's (made by `make-banner.py`; its letters are Montserrat, SIL Open Font License).
- `sunline.ini`: a Kerosene theme in Sunline's colours (`Kerosene\themes\`). Sunline chooses it once, when it first arrives.
- File and folder names, the Workshop's own names and the credits keep Kerosene's name, as its MIT licence asks.
- Kerosene's Workshop (themes and add-ons from kerosene.gg) reaches the network only after the player turns it on in the menu.
