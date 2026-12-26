// third-person-fov.dll: a wider (or narrower) view in third person for GTA VI 1.0.2.1 (Xbox Series
// build, PE timestamp 1794606036), loaded by the engine from its mods folder. Sunline's.
//
// The method is first_person_native's (gta6-fov-wheel by ChuangHoward902, commit 83a740dc, MIT; its
// licence is beside this file), without ScriptHook VI:
//   - the one call to the camera update (title+0x4224457) goes through a stub that records the camera
//     object, whose view mode is at +0x98 (2: first person);
//   - the store of every camera frame's FOV (title+0x53AFAC5, `vmovss [rcx+0x50], xmm0`) goes through a
//     hook that widens it as a lens does (tan(fov/2) * scale) while the view is not first person.
// First person is left alone: the engine has its own first-person FOV.
// The scale is `scale` under [fov] in third-person-fov.ini beside the DLL (0.5 to 2.0, 1.0: the
// game's), read again every few seconds. Every step is checked against this build's code first;
// anything else and the mod changes nothing (third-person-fov.log says why).

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <tlhelp32.h>

#include <atomic>
#include <cmath>
#include <cstdarg>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <cwchar>
#include <initializer_list>
#include <string>

namespace {

constexpr std::uint32_t TITLE_TIMESTAMP = 1794606036;
// The game's image size; the Arabic translation adds a section at the end (bigger, nothing moves).
constexpr std::uint32_t TITLE_SIZE = 0x0B06D000;
constexpr std::uintptr_t RVA_CALL_SITE = 0x04224457;   // call camera_update
constexpr std::uintptr_t RVA_CAM_UPDATE = 0x00AA00F0;  // camera_update(this)
constexpr std::uintptr_t RVA_FRAME_FOV_STORE = 0x053AFAC5;
constexpr std::size_t OFF_MODE = 0x98;
constexpr int MODE_FIRST_PERSON = 2;
constexpr std::size_t STUB_SIZE = 25;
constexpr std::size_t CAVE_MIN = 48;

HMODULE g_self = nullptr;
volatile std::uintptr_t g_camera = 0;     // written by the stub on the game's camera thread
std::atomic<float> g_scale{1.0f};         // what the hook applies now (eased toward the target)
constexpr int RECENT = 32;                // FOVs this hook produced lately: never widened twice
std::atomic<std::uint32_t> g_recent[RECENT];
std::atomic<std::uint32_t> g_recentAt{0};

std::wstring Beside(const wchar_t* name) {
    wchar_t path[MAX_PATH] = {};
    GetModuleFileNameW(g_self, path, MAX_PATH);
    std::wstring p(path);
    const auto slash = p.find_last_of(L"\\/");
    return (slash == std::wstring::npos ? std::wstring() : p.substr(0, slash + 1)) + name;
}

void Log(const char* fmt, ...) {
    char line[512];
    va_list args;
    va_start(args, fmt);
    std::vsnprintf(line, sizeof line, fmt, args);
    va_end(args);
    SYSTEMTIME t;
    GetLocalTime(&t);
    if (FILE* f = _wfopen(Beside(L"third-person-fov.log").c_str(), L"a")) {
        std::fprintf(f, "%04d-%02d-%02d %02d:%02d:%02d  %s\n", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, line);
        std::fclose(f);
    }
}

float ReadScale() {
    wchar_t buf[32] = {};
    GetPrivateProfileStringW(L"fov", L"scale", L"1.0", buf, 32, Beside(L"third-person-fov.ini").c_str());
    wchar_t* end = nullptr;
    const float v = std::wcstof(buf, &end);
    return (end != buf && v >= 0.5f && v <= 2.0f) ? v : 1.0f;
}

float Widen(float degrees, float scale) {
    const double half = degrees * 3.14159265358979 / 360.0;
    return static_cast<float>(std::atan(std::tan(half) * scale) * 360.0 / 3.14159265358979);
}

// From the hook, on whatever thread copies a camera frame: the FOV to store.
extern "C" float FovFilter(float fov, const void*) {
    const float s = g_scale.load(std::memory_order_relaxed);
    if (s == 1.0f || !(fov > 1.0f && fov < 170.0f)) return fov;
    const std::uintptr_t cam = g_camera;
    if (cam == 0 || *reinterpret_cast<volatile std::int32_t*>(cam + OFF_MODE) == MODE_FIRST_PERSON) return fov;
    std::uint32_t bits;
    std::memcpy(&bits, &fov, 4);
    for (const auto& r : g_recent) {
        if (r.load(std::memory_order_relaxed) == bits) return fov;  // a copy of a frame already widened
    }
    const float out = Widen(fov, s);
    std::memcpy(&bits, &out, 4);
    g_recent[g_recentAt.fetch_add(1, std::memory_order_relaxed) % RECENT].store(bits, std::memory_order_relaxed);
    return out;
}

// The game's image: the engine maps it as a DLL of its own name; its header has the game's stamp.
std::uintptr_t FindTitle() {
    HANDLE snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, GetCurrentProcessId());
    if (snap == INVALID_HANDLE_VALUE) return 0;
    MODULEENTRY32W me{};
    me.dwSize = sizeof me;
    std::uintptr_t found = 0;
    for (BOOL ok = Module32FirstW(snap, &me); ok && !found; ok = Module32NextW(snap, &me)) {
        const auto base = reinterpret_cast<std::uintptr_t>(me.modBaseAddr);
        if (me.modBaseSize < TITLE_SIZE) continue;
        const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(base);
        if (dos->e_magic != IMAGE_DOS_SIGNATURE) continue;
        const auto* nt = reinterpret_cast<const IMAGE_NT_HEADERS64*>(base + dos->e_lfanew);
        if (nt->Signature == IMAGE_NT_SIGNATURE && nt->FileHeader.TimeDateStamp == TITLE_TIMESTAMP) found = base;
    }
    CloseHandle(snap);
    return found;
}

bool CodeReady(std::uintptr_t base) {
    const auto* site = reinterpret_cast<const std::uint8_t*>(base + RVA_CALL_SITE);
    std::int32_t rel;
    std::memcpy(&rel, site + 1, 4);
    static const std::uint8_t prologue[] = {0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE};
    static const std::uint8_t store[] = {0xC5, 0xFA, 0x11, 0x41, 0x50};
    return site[0] == 0xE8 && reinterpret_cast<std::uintptr_t>(site) + 5 + rel == base + RVA_CAM_UPDATE &&
           std::memcmp(reinterpret_cast<const void*>(base + RVA_CAM_UPDATE), prologue, sizeof prologue) == 0 &&
           std::memcmp(reinterpret_cast<const void*>(base + RVA_FRAME_FOV_STORE), store, sizeof store) == 0;
}

// A run of int3 padding in .text, at or after `from`, with room for `need` bytes.
std::uint8_t* FindCave(std::uintptr_t base, std::uintptr_t from, std::size_t need) {
    const std::size_t minRun = need ? need + 8 + 15 : CAVE_MIN;
    const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(base);
    const auto* nt = reinterpret_cast<const IMAGE_NT_HEADERS64*>(base + dos->e_lfanew);
    const IMAGE_SECTION_HEADER* sec = IMAGE_FIRST_SECTION(nt);
    for (unsigned i = 0; i < nt->FileHeader.NumberOfSections; ++i, ++sec) {
        if (std::memcmp(sec->Name, ".text", 5) != 0) continue;
        const std::uintptr_t lo = base + sec->VirtualAddress, hi = lo + sec->Misc.VirtualSize;
        for (std::uintptr_t p = (from > lo && from < hi) ? from : lo; p + minRun < hi; ++p) {
            const auto* b = reinterpret_cast<const std::uint8_t*>(p);
            if (b[0] != 0xCC) continue;
            std::size_t n = 0;
            while (p + n < hi && b[n] == 0xCC) ++n;
            if (n >= minRun) return reinterpret_cast<std::uint8_t*>(p + 8 + ((16 - ((p + 8) & 15)) & 15));
            p += n;
        }
    }
    return nullptr;
}

bool Free(const std::uint8_t* c, std::size_t n) {
    for (std::size_t i = 0; i < n; ++i)
        if (c[i] != 0xCC) return false;
    return true;
}

bool WriteCode(void* at, const void* bytes, std::size_t n) {
    DWORD old;
    if (!VirtualProtect(at, n, PAGE_EXECUTE_READWRITE, &old)) return false;
    std::memcpy(at, bytes, n);
    VirtualProtect(at, n, old, &old);
    FlushInstructionCache(GetCurrentProcess(), at, n);
    return true;
}

// The camera update's caller goes through a stub that records the camera object.
bool InstallCapture(std::uintptr_t base) {
    auto* site = reinterpret_cast<std::uint8_t*>(base + RVA_CALL_SITE);
    const std::uintptr_t target = base + RVA_CAM_UPDATE;
    std::uint8_t* c = FindCave(base, reinterpret_cast<std::uintptr_t>(site), 0);
    if (!c || !Free(c, STUB_SIZE)) { Log("no free padding for the camera stub: nothing changed"); return false; }
    std::uint8_t code[STUB_SIZE];
    const std::uintptr_t slot = reinterpret_cast<std::uintptr_t>(&g_camera);
    code[0] = 0x48; code[1] = 0xB8; std::memcpy(code + 2, &slot, 8);      // mov rax, &g_camera
    code[10] = 0x48; code[11] = 0x89; code[12] = 0x08;                    // mov [rax], rcx
    code[13] = 0x48; code[14] = 0xB8; std::memcpy(code + 15, &target, 8); // mov rax, camera_update
    code[23] = 0xFF; code[24] = 0xE0;                                     // jmp rax
    if (!WriteCode(c, code, STUB_SIZE)) return false;
    const std::int64_t rel64 = static_cast<std::int64_t>(reinterpret_cast<std::uintptr_t>(c)) -
                               static_cast<std::int64_t>(reinterpret_cast<std::uintptr_t>(site) + 5);
    if (rel64 < INT32_MIN || rel64 > INT32_MAX) { Log("camera stub out of reach: nothing changed"); return false; }
    const std::int32_t rel = static_cast<std::int32_t>(rel64);
    auto* q = reinterpret_cast<volatile LONG64*>(site + 1);
    if ((reinterpret_cast<std::uintptr_t>(q) & 7) != 0) { Log("camera call not aligned: nothing changed"); return false; }
    DWORD old;
    if (!VirtualProtect(site, 16, PAGE_EXECUTE_READWRITE, &old)) return false;
    for (;;) {  // one 8-byte swap: the game thread never sees half of it
        const LONG64 cur = *q;
        const LONG64 next = (cur & ~static_cast<LONG64>(0xFFFFFFFF)) | static_cast<std::uint32_t>(rel);
        if (InterlockedCompareExchange64(q, next, cur) == cur) break;
    }
    VirtualProtect(site, 16, old, &old);
    FlushInstructionCache(GetCurrentProcess(), site, 16);
    return true;
}

// The frame FOV store goes through FovFilter (xmm0: the FOV, rdx: the frame).
bool InstallFovHook(std::uintptr_t base) {
    auto* site = reinterpret_cast<std::uint8_t*>(base + RVA_FRAME_FOV_STORE);
    const std::uintptr_t block = reinterpret_cast<std::uintptr_t>(site) & ~static_cast<std::uintptr_t>(15);
    if (reinterpret_cast<std::uintptr_t>(site) + 5 > block + 16) { Log("FOV store crosses a 16-byte block: nothing changed"); return false; }
    std::uint8_t code[160];
    std::size_t n = 0;
    auto put = [&](std::initializer_list<std::uint8_t> bytes) { for (auto b : bytes) code[n++] = b; };
    put({0x9C, 0x50, 0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x41, 0x52, 0x41, 0x53});  // pushfq; rax rcx rdx r8-r11
    put({0x55, 0x48, 0x89, 0xE5, 0x48, 0x83, 0xE4, 0xF0, 0x48, 0x83, 0xEC, 0x70});  // align, room
    put({0xC5, 0xF8, 0x11, 0x4C, 0x24, 0x20, 0xC5, 0xF8, 0x11, 0x54, 0x24, 0x30, 0xC5, 0xF8, 0x11, 0x5C, 0x24, 0x40,
         0xC5, 0xF8, 0x11, 0x64, 0x24, 0x50, 0xC5, 0xF8, 0x11, 0x6C, 0x24, 0x60});  // xmm1-5
    put({0x48, 0x89, 0xCA, 0x48, 0xB8});                                             // mov rdx, rcx; mov rax, fn
    const std::uintptr_t fn = reinterpret_cast<std::uintptr_t>(&FovFilter);
    std::memcpy(code + n, &fn, 8);
    n += 8;
    put({0xFF, 0xD0});                                                               // call rax
    put({0xC5, 0xF8, 0x10, 0x4C, 0x24, 0x20, 0xC5, 0xF8, 0x10, 0x54, 0x24, 0x30, 0xC5, 0xF8, 0x10, 0x5C, 0x24, 0x40,
         0xC5, 0xF8, 0x10, 0x64, 0x24, 0x50, 0xC5, 0xF8, 0x10, 0x6C, 0x24, 0x60});
    put({0x48, 0x89, 0xEC, 0x5D, 0x41, 0x5B, 0x41, 0x5A, 0x41, 0x59, 0x41, 0x58, 0x5A, 0x59, 0x58, 0x9D});
    put({0xC5, 0xFA, 0x11, 0x41, 0x50});                                             // the original store
    put({0xFF, 0x25, 0, 0, 0, 0});                                                   // jmp [rip+0] back
    const std::uintptr_t back = reinterpret_cast<std::uintptr_t>(site) + 5;
    std::memcpy(code + n, &back, 8);
    n += 8;
    auto* body = static_cast<std::uint8_t*>(VirtualAlloc(nullptr, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE));
    if (!body) return false;
    std::memcpy(body, code, n);
    DWORD old;
    VirtualProtect(body, 4096, PAGE_EXECUTE_READ, &old);
    FlushInstructionCache(GetCurrentProcess(), body, n);

    std::uint8_t tramp[14] = {0xFF, 0x25, 0, 0, 0, 0};
    const std::uintptr_t bodyAddr = reinterpret_cast<std::uintptr_t>(body);
    std::memcpy(tramp + 6, &bodyAddr, 8);
    std::uint8_t* cave = FindCave(base, reinterpret_cast<std::uintptr_t>(site), sizeof tramp);
    if (!cave || !Free(cave, sizeof tramp)) { Log("no free padding for the FOV hook: nothing changed"); return false; }
    const std::int64_t into = static_cast<std::int64_t>(reinterpret_cast<std::uintptr_t>(cave)) -
                              static_cast<std::int64_t>(reinterpret_cast<std::uintptr_t>(site) + 5);
    if (into < INT32_MIN || into > INT32_MAX) { Log("FOV hook out of reach: nothing changed"); return false; }
    const std::int32_t into32 = static_cast<std::int32_t>(into);
    if (!WriteCode(cave, tramp, sizeof tramp)) return false;
    if (!VirtualProtect(reinterpret_cast<void*>(block), 16, PAGE_EXECUTE_READWRITE, &old)) return false;
    auto* q = reinterpret_cast<LONG64*>(block);
    const std::size_t at = reinterpret_cast<std::uintptr_t>(site) - block;
    for (;;) {  // `vmovss` becomes `jmp cave` in one 16-byte swap
        alignas(16) LONG64 cur[2] = {q[0], q[1]};
        alignas(16) std::uint8_t next[16];
        std::memcpy(next, cur, 16);
        next[at] = 0xE9;
        std::memcpy(next + at + 1, &into32, 4);
        unsigned __int128 was, now;
        std::memcpy(&was, cur, 16);
        std::memcpy(&now, next, 16);
        if (__sync_bool_compare_and_swap(reinterpret_cast<unsigned __int128*>(q), was, now)) break;
    }
    VirtualProtect(reinterpret_cast<void*>(block), 16, old, &old);
    FlushInstructionCache(GetCurrentProcess(), site, 16);
    return true;
}

DWORD WINAPI Worker(void*) {
    Log("Third-person FOV (Sunline) loaded; host pid %lu", GetCurrentProcessId());
    // The game's image, for up to five minutes (the engine maps it some time after the start).
    std::uintptr_t base = 0;
    for (int i = 0; i < 1200 && !base; ++i) {
        base = FindTitle();
        if (!base) Sleep(250);
    }
    if (!base) { Log("game 1.0.2.1 NOT found within five minutes: nothing changed"); return 0; }
    // Its code as this build has it for 3 s in a row (the engine may still be setting it up).
    int steady = 0;
    for (int i = 0; i < 1200 && steady < 12; ++i) {
        steady = CodeReady(base) ? steady + 1 : 0;
        Sleep(250);
    }
    if (steady < 12) { Log("the game's code is not as 1.0.2.1 has it: nothing changed"); return 0; }
    if (!InstallCapture(base) || !InstallFovHook(base)) { Log("not installed"); return 0; }
    float target = ReadScale();
    Log("installed at %p; third person x%.2f (1.0: the game's own)", reinterpret_cast<void*>(base), target);
    for (unsigned frame = 1;; ++frame) {
        if (frame % 180 == 0) {
            const float next = ReadScale();
            if (next != target) Log("third person x%.2f", next);
            target = next;
        }
        // Eased, so a change never jumps.
        const float now = g_scale.load();
        g_scale = now < target ? std::fmin(target, now + 0.02f) : std::fmax(target, now - 0.02f);
        Sleep(16);
    }
}

}  // namespace

extern "C" BOOL WINAPI DllMain(HINSTANCE module, DWORD reason, LPVOID) {
    if (reason == DLL_PROCESS_ATTACH) {
        g_self = module;
        DisableThreadLibraryCalls(module);
        if (HANDLE t = CreateThread(nullptr, 0, &Worker, nullptr, 0, nullptr)) CloseHandle(t);
    }
    return TRUE;
}
