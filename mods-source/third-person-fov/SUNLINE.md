# Third-person FOV, as Sunline ships it

Sunline's own small mod: `mods\third-person-fov\third-person-fov.dll`, loaded by the engine from its mods
folder (no ScriptHook). It widens or narrows the view in third person as a lens does (the FOV's
`tan(fov/2)` times the scale), on foot and in vehicles; first person is left to the engine's own FOV.

The method and the game addresses are those of `first_person_native` in gta6-fov-wheel by
ChuangHoward902 (https://github.com/ChuangHoward902/gta6-fov-wheel, commit
`83a740dc494e18d5239c8b00f86bbb634b4fffed`, MIT: `gta6-fov-wheel-LICENSE.txt`): the stub that records the
camera object at the camera update's call (title+0x4224457, view mode at +0x98) and the hook on the camera
frames' FOV store (title+0x53AFAC5). The ScriptHook VI parts (first person on F6, keys, its menu) are
left out, and the game's image is taken when its size is the game's or bigger (the Arabic translation
adds a section at the end).

Settings: `third-person-fov.ini` beside the DLL, `[fov] scale=` 0.5 to 2.0 (1.0: the game's own), read
again every few seconds; Sunline's Mods page writes it. The log: `third-person-fov.log` beside it.

Built with:

    x86_64-w64-mingw32-g++-posix -std=c++17 -O2 -mcx16 -shared -static -s -o third-person-fov.dll third-person-fov.cpp
