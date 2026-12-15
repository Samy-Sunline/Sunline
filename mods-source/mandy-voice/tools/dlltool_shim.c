/*
 * dlltool.exe shim for building Rust's windows-gnu target without mingw-w64 binutils.
 *
 * windows-sys 0.61 asks rustc for import libraries, and rustc calls dlltool.exe for that. The
 * rustup GNU toolchain ships rust-lld and the self-contained CRT but no dlltool. Zig ships an
 * llvm-dlltool-compatible `zig dlltool`, so this tiny launcher forwards the arguments to it.
 *
 * Build (once):  zig cc -O2 -o dlltool.exe dlltool_shim.c
 * Use:           put the resulting dlltool.exe on PATH before cargo build --release
 *                (ZIG_EXE overrides the path to zig.exe)
 *
 * This file is part of mandy-voice's local build setup and is GPL-3.0-or-later like the crate;
 * Zig itself is MIT and is not distributed here.
 */
#include <stdio.h>
#include <process.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    const char *zig = getenv("ZIG_EXE");
    if (!zig) zig = "C:/Users/Johnn/AppData/Roaming/Python/Python313/site-packages/ziglang/zig.exe";
    char **av = (char **)calloc((size_t)argc + 3, sizeof(char *));
    if (!av) return 2;
    int n = 0;
    av[n++] = (char *)zig;
    av[n++] = "dlltool";
    for (int i = 1; i < argc; i++) av[n++] = argv[i];
    av[n] = NULL;
    int rc = (int)_spawnv(_P_WAIT, zig, (const char *const *)av);
    if (rc == -1) { perror("spawn zig"); return 1; }
    return rc;
}
