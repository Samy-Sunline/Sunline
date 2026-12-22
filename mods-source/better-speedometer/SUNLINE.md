# Better Speedometer, as Sunline ships it

Source: https://github.com/Yannam-Builds/better-speedometer at commit `8f195a3` (1.0.0), GPL-3.0-or-later,
by Pranav Yannam and its contributors (its README has the full credits). An add-on for Kerosene (`../cheats`).

One change, in `src/better_speedometer.cpp`: N2O Boost, which pushes the car, and its gauge are off at first.
Its menu's Arabic texts are in `../cheats/ar-SA.ini`.

Built like Kerosene, with clang-cl and the MSVC runtime and Windows SDK from `xwin splat` (with the SDK's
`winrt` folder for `wrl/client.h`), Kerosene's `include` and its ViceHook SDK. It goes into Sunline's
`mods\better-speedometer\BetterSpeedometer.asi`.
