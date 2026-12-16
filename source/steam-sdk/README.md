Steam's API for Sunline's online through Steam. steam_api64.dll is Valve's (Steamworks SDK, as the
steamworks crate ships it); Sunline carries it as sunline_steam.dll. steam_api64.lib is an import
library naming sunline_steam.dll, made with:

    llvm-lib /def:sunline_steam.def /machine:x64 /name:sunline_steam.dll /out:steam_api64.lib
