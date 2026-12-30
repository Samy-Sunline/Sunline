# VI:MP in Sunline (the Online page)

VI:MP, the GTA VI multiplayer (https://github.com/VI-MP/VI-MP, GPL-3.0-or-later), built from its source.
Its source is not copied here: it is the commit below of its repository, with one change,
`sunline-brand.patch` (this folder): the game shows the name Sunline where VI:MP's own build shows VI:MP
(the wordmark at the bottom left and on its panels, its console, its interface size setting, its network
error, what it says to a player with an older version), its interface has Sunline's colours (the palette in `client/ui_kit.h`), and the server program is `sunline-server.exe`, "Sunline online server" in its file details.
VI:MP's copyright line in those details is kept.
And `sunline-lobby.patch`: the server's `/vimp/sunline-lobby` (behind its password, like the rest of
`/vimp/`): a Sunline says its player is there every few seconds, before and while they play, and it
answers who is in the lobby, who is in the game, and the host's choices (`sets sunline_*`).

| What | Source | Commit |
|---|---|---|
| `online\sunline-server.exe` | VI:MP, `server` (Rust), with `sunline-brand.patch` and `sunline-lobby.patch` | `20f8e410826e1e9a85990f3d9f6d190247a7b68b` (0.3.9) |
| `online\client\vimp.asi` | VI:MP, `client` (C++), with `sunline-brand.patch` | the same |
| `online\client\ViceHook.dll` | https://github.com/ACDevkit/vicehook (MIT), with VI:MP's `third_party/vicehook-patches` | `ca2620d665cec897908921f0de695bd77e7951a2` (the one VI:MP's `release.yml` pins) |
| `online\server\resources\` | VI:MP's `server-data` submodule (https://github.com/VI-MP/server-data, GPL-3.0), its `resources`: sessionmanager, spawnmanager, basic-gamemode, hardcap, chat, playerlist, playernames, playerblips, pvp | `2415c50efaa0ccbc2fc7e25dc63b0079b113090d` |
| `online\client\vimp.ini` | VI:MP's `client/vimp.ini.example` with `log_upload=0` and `log_upload_previous=0` (no log is sent to a server), `passenger_key=Z` (G is the game's quick throw) and `scoreboard_key=none` (a test panel; F4 opens the cheats) | the same |
| `online\client.sha256` | The hashes of `vimp.asi` and of both ViceHook builds (this one and the cheats'): the server checks its players' files against them, in its log only, and without the file it would ask GitHub for them | |

Sunline writes `online\server\server.cfg` at each start of hosting (`source/src/online.rs`): port 7788 on UDP and
TCP, 8 players, the optional password, the host's choices (`vimp_pvp` on or opt-in, `vimp_npc_dense` and `vimp_traffic_dense` 0 to 100, `vimp_worldsync` on or off, `vimp_map_reveal` on or not set), `vimp_jacking off` (getting into a seat a player sits in gives a free seat), the resources above, and not on VI:MP's public list
(`sv_master` stays off). At Play it gives the client `VIMP_SERVER`, `VIMP_NAME`, `VIMP_FREEROAM=1`,
`VIMP_PASSWORD` and `VIMP_CACHE_DIR`, and the engine a copy of the saves (`LARP_DATA_DIR`).

## How it is built (on Linux)

The server, with the Rust toolchain and MinGW (the C++ runtime linked in, so it needs no DLL):

```
mkdir stdcxx && cp /usr/lib/gcc/x86_64-w64-mingw32/13-posix/libstdc++.a stdcxx/
CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-posix CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix \
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix \
RUSTFLAGS="-L native=$PWD/stdcxx -C link-arg=-static -C target-feature=+crt-static" \
cargo +1.98.1 build --release --locked --target x86_64-pc-windows-gnu -p vimp-server
```

ViceHook and `vimp.asi` use Microsoft's C runtime and `__try`, so they are built with clang-cl, the MSVC runtime
and the Windows SDK (`xwin splat`, from Microsoft), with `clangcl.cmake` and `shim.c` from this folder:

```
cargo install --locked xwin && xwin --accept-license --arch x86_64 splat --output /tmp/xwin
clang --target=x86_64-pc-windows-msvc -O2 -c shim.c -o shim.obj

git -C vicehook checkout ca2620d665cec897908921f0de695bd77e7951a2
git -C vicehook apply ../VI-MP/third_party/vicehook-patches/*.patch
cmake -S vicehook -B vicehook/build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_TOOLCHAIN_FILE=$PWD/clangcl.cmake
ninja -C vicehook/build ViceHook

# libopus 1.5.2 into VI-MP/third_party/opus (VI-MP/tools/fetch-opus.ps1 has its URL and SHA-256)
cmake -S VI-MP/client -B VI-MP/build/client -G Ninja -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_TOOLCHAIN_FILE=$PWD/clangcl.cmake -DVICEHOOK_DIR=$PWD/vicehook \
  -DOPUS_X86_MAY_HAVE_SSE4_1=OFF -DOPUS_X86_MAY_HAVE_AVX2=OFF   # and /clang:-mssse3 in CMAKE_CXX_FLAGS (page_texture.cpp)
llvm-lib /out:VI-MP/build/client/m.lib empty.obj   # opus asks for libm, which Windows has not: an empty one
ninja -C VI-MP/build/client vimp
```

Differences from VI:MP's own release (built with Visual Studio): optimised at `/O1` (clang 18 at `/O2` does not
finish some of ViceHook's files), libopus without its SSE4.1 and AVX2 paths (clang-cl would need flags MSVC does
not), and `__movsb` from `shim.c`. The code is the same.

The engine leaves the `.asi` files beside ViceHook to ViceHook (its `ASI_HOSTS`), so `vimp.asi` is loaded once.

The server comes out as `vimp-server.exe` and is renamed `sunline-server.exe`. The client is built without its
optional JavaScript (V8) and C# (.NET) script support (VI:MP's own defaults, `VIMP_JS` and `VIMP_CSHARP` off):
resources in Lua work; a public server whose resources need those runtimes does not load them.

## Public servers

The Online page's "Public servers" tab reads VI:MP's public list, `https://masterlist.vimp.app/servers` (names,
addresses, player counts, versions), with Windows' own curl, only when that tab is opened or refreshed. Joining
one gives the client the same `VIMP_*` values as joining a friend, with no lobby (that is only on Sunline's own
server). Sunline's own server stays off that list.
