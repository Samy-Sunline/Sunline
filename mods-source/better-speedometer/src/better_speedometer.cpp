// Better Speedometer: a Kerosene add-on. An animated speedometer drawn on the GPU in its own small window over the
// game: five looks (Gran Turismo, Cyber, Street, Minimal, Midnight), analog or digital, with your car's real gear,
// engine speed, wheel speed, G-force sway, crash-shattered gear glass, dashboard lamps, fuel/EV power, and N2O boost.
//
// Build with build.bat, then copy BetterSpeedometer.asi next to Kerosene.asi in the mods folder.
#define NOMINMAX
#include <windows.h>
#include <xinput.h>
#include "kerosene_addon.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <string>
#include <unordered_map>
#include <unordered_set>

#include "natives.h"   // ViceHook SDK
#include "gearbox.h"
#include "speedfx.h"

namespace {

const char* const kStyles[] = {"Analog", "Digital"};
const char* const kThemes[] = {"Gran Turismo", "Cyber", "Street", "Minimal", "Midnight"};
const char* const kUnits[] = {"MPH", "KM/H", "M/S", "KT"};
const float kPerMps[] = {2.2369363f, 3.6f, 1.f, 1.9438445f};
const char* const kPlaces[] = {"Bottom Right", "Bottom Centre", "Bottom Left", "Top Right", "Top Left", "Custom"};
const int kPlaceX[] = {97, 50, 3, 97, 3}, kPlaceY[] = {95, 97, 80, 5, 5};
const char* const kDials[] = {"RPM when available", "Always speed"};
const char* const kSpeedSources[] = {"Ground Speed", "Wheel Speed"};
const char* const kAccents[] = {"Pink", "Red", "Orange", "Gold", "Lime", "Cyan", "Blue", "Purple", "White"};
const unsigned kAccentRgb[] = {0xFF2D7A, 0xFF3B3B, 0xFF7A1A, 0xFFC531, 0x9BEA3A, 0x29D7FF, 0x4C7DFF, 0xB15CFF, 0xEDEDF2};

const KeroseneApiV1* g_api = nullptr;
bool g_on = true, g_assists = true, g_sweep = true, g_shiftLights = true, g_perfectShift = true;
bool g_adaptiveContrast = true, g_turnSignals = true, g_showFuel = true, g_showNos = false, g_nosBoost = false;
bool g_vehBanner = true, g_autoKnots = true, g_autoTheme = false;
bool g_launchTimer = true, g_flightTelemetry = true, g_perVehicleLooks = false;
int g_style = 0, g_theme = 0, g_units = 1, g_place = 0, g_x = 97, g_y = 95, g_size = 100;
int g_dialSize = 100, g_speedSize = 100, g_gearSize = 100, g_lampsSize = 100, g_gaugesSize = 100;
int g_gforceStrength = 100;
int g_dial = 0, g_speedSource = 0, g_accent = 0, g_opacity = 100;
KeroItem g_placeItem = 0, g_xItem = 0, g_yItem = 0;
bool g_started = false, g_failed = false;
double g_clock = 0, g_previewUntil = 0;
double g_nextLogDrain = 0, g_nextVehicleCheck = 0;
speedfx::State g_last;

// Per-vehicle live telemetry trackers (reset on car change)
Entity g_car{};
Vector3 g_prevLocalVel{};
bool g_hasPrevVel = false;
float g_latG = 0, g_lonG = 0;
float g_prevEngHealth = 1.0f;
bool g_hasPrevEng = false;
double g_crashConfirmAt = 0;
float g_pendingDamage = 0.f;
float g_gearDamage = 0.f;
float g_fuel = 1.0f;
bool g_hasFuel = false;
float g_nos = 1.0f;
float g_cachedTopMps = 70.f;
float g_cachedHealth = 1.0f;
uint64_t g_modelKey = 0;
bool g_modelIsElectric = false;
bool g_modelIsBicycle = false;
bool g_modelIsAirOrSea = false;
bool g_modelIsAircraft = false;
bool g_modelIsHelicopter = false;
int g_modelAutoTheme = -1;
std::string g_modelTitle;
double g_titleUntil = 0;
// 0-100 km/h (0-60 mph) launch timer state
int g_launchState = 0; // 0: idle, 1: armed at standstill, 2: timing
double g_launchStart = 0, g_launchResultUntil = 0;
float g_launchLastSec = 0;
bool g_launchWasMph = false;
// Aircraft attitude & altitude telemetry
float g_altMeters = 0.f, g_vsMps = 0.f;
float g_pitchDeg = 0.f, g_rollDeg = 0.f, g_headingDeg = 0.f;
float g_driftX = 0.f, g_driftY = 0.f;
double g_nextFlightCheck = 0;
bool g_offroad = false;
bool g_blinkL = false, g_blinkR = false;
float g_daylight = 0.5f;
double g_nextRoadCheck = 0, g_nextClockCheck = 0, g_nextFuelCheck = 0, g_nextHealthCheck = 0, g_nextBlinkCheck = 0;
double g_nextPadRetry = 0;

// Exact VC native from Kerosene fuel.cpp / VISE: _GET_VEHICLE_PETROL_CAPACITY_AND_LEVEL
constexpr uint64_t kReadFuelNative = 0x9D3825FF88C2ACF0ull;
// Exact VC 1.0.2.1 light-group state query native & indicator hashes (verified in VISE vehicle-paints-cosmetics-1.0.2.1.md)
constexpr uint64_t kGetLightsStateNative = 0x67AB7A0838693A63ull;
constexpr uint32_t kLightIndicatorLeft   = 0xE91D4563u;
constexpr uint32_t kLightIndicatorRight  = 0xF9C8D7FCu;

// Exact VC 1.0.2.1 model key: low 64 bits of MurmurHash3_x64_128 (seed 0) of lower-case model name (matches Kerosene util.cpp)
static inline uint64_t rotl64(uint64_t x, int r) { return (x << r) | (x >> (64 - r)); }
static inline uint64_t fmix64(uint64_t k) {
    k ^= k >> 33; k *= 0xff51afd7ed558ccdULL;
    k ^= k >> 33; k *= 0xc4ceb9fe1a85ec53ULL;
    k ^= k >> 33; return k;
}
uint64_t modelKey64(const std::string& name) {
    std::string s;
    s.reserve(name.size());
    for (unsigned char c : name) s.push_back(char(c >= 'A' && c <= 'Z' ? c + ('a' - 'A') : c));
    const uint8_t* data = reinterpret_cast<const uint8_t*>(s.data());
    const size_t len = s.size(), nblocks = len / 16;
    uint64_t h1 = 0, h2 = 0;
    const uint64_t c1 = 0x87c37b91114253d5ULL, c2 = 0x4cf5ad432745937fULL;
    for (size_t i = 0; i < nblocks; ++i) {
        uint64_t k1, k2;
        std::memcpy(&k1, data + i * 16, 8);
        std::memcpy(&k2, data + i * 16 + 8, 8);
        k1 *= c1; k1 = rotl64(k1, 31); k1 *= c2; h1 ^= k1;
        h1 = rotl64(h1, 27); h1 += h2; h1 = h1 * 5 + 0x52dce729;
        k2 *= c2; k2 = rotl64(k2, 33); k2 *= c1; h2 ^= k2;
        h2 = rotl64(h2, 31); h2 += h1; h2 = h2 * 5 + 0x38495ab5;
    }
    const uint8_t* tail = data + nblocks * 16;
    uint64_t k1 = 0, k2 = 0;
    switch (len & 15) {
    case 15: k2 ^= uint64_t(tail[14]) << 48; [[fallthrough]];
    case 14: k2 ^= uint64_t(tail[13]) << 40; [[fallthrough]];
    case 13: k2 ^= uint64_t(tail[12]) << 32; [[fallthrough]];
    case 12: k2 ^= uint64_t(tail[11]) << 24; [[fallthrough]];
    case 11: k2 ^= uint64_t(tail[10]) << 16; [[fallthrough]];
    case 10: k2 ^= uint64_t(tail[9]) << 8; [[fallthrough]];
    case 9:  k2 ^= uint64_t(tail[8]); k2 *= c2; k2 = rotl64(k2, 33); k2 *= c1; h2 ^= k2; [[fallthrough]];
    case 8:  k1 ^= uint64_t(tail[7]) << 56; [[fallthrough]];
    case 7:  k1 ^= uint64_t(tail[6]) << 48; [[fallthrough]];
    case 6:  k1 ^= uint64_t(tail[5]) << 40; [[fallthrough]];
    case 5:  k1 ^= uint64_t(tail[4]) << 32; [[fallthrough]];
    case 4:  k1 ^= uint64_t(tail[3]) << 24; [[fallthrough]];
    case 3:  k1 ^= uint64_t(tail[2]) << 16; [[fallthrough]];
    case 2:  k1 ^= uint64_t(tail[1]) << 8; [[fallthrough]];
    case 1:  k1 ^= uint64_t(tail[0]); k1 *= c1; k1 = rotl64(k1, 31); k1 *= c2; h1 ^= k1; break;
    default: break;
    }
    h1 ^= len; h2 ^= len; h1 += h2; h2 += h1;
    h1 = fmix64(h1); h2 = fmix64(h2); h1 += h2;
    return h1;
}

struct VehicleIndexEntry {
    std::string title;
    bool isElectric = false;
    bool isBicycle = false;
    bool isAirOrSea = false;
    bool isAircraft = false;
    bool isHelicopter = false;
    int autoTheme = -1; // -1: keep user theme
};
struct SavedLook { int style = 0, theme = 0, accent = 0; };
std::unordered_map<uint64_t, VehicleIndexEntry> g_vehIndex;
std::unordered_map<uint64_t, SavedLook> g_savedLooks;
std::unordered_set<uint64_t> g_evKeys, g_bikeKeys;
std::wstring g_keroseneDir;
bool g_indexLoaded = false;

void savePerVehicleLooks() {
    if (g_keroseneDir.empty()) return;
    std::ofstream out(g_keroseneDir + L"better_speedometer_cars.ini", std::ios::trunc);
    if (!out.is_open()) return;
    out << "# Better Speedometer v1.0.0 per-vehicle saved looks (modelKeyHex=style,theme,accent)\n";
    for (const auto& kv : g_savedLooks) {
        char buf[64];
        snprintf(buf, sizeof buf, "0x%016llX=%d,%d,%d\n",
                 static_cast<unsigned long long>(kv.first), kv.second.style, kv.second.theme, kv.second.accent);
        out << buf;
    }
}

void rememberCurrentVehicleLook() {
    if (!g_perVehicleLooks || !g_modelKey || g_clock < 0.5) return;
    g_savedLooks[g_modelKey] = SavedLook{g_style, g_theme, g_accent};
    savePerVehicleLooks();
}

void loadVehicleIndex() {
    if (g_indexLoaded) return;
    g_indexLoaded = true;
    static const char* const kEvNames[] = {
        "neon", "raiden", "vivanite", "caddy", "caddy2", "caddy3", "airtug", "eboost", "mobilityscooter", "lectro",
        "cyclone", "cyclone2", "voltic", "voltic2", "surge", "dilettante", "dilettante2", "khamelion", "tezeract",
        "imorgon", "virtue", "omnisegt", "iwagen", "powersurge", "buffalo5", "coureur", "pipistrello", "envisage", "rcbandito"
    };
    static const char* const kBikeNames[] = {"bmx", "cruiser", "scorcher", "tribike", "wheelchair", "fixter"};
    for (const char* n : kEvNames) g_evKeys.insert(modelKey64(n));
    for (const char* n : kBikeNames) g_bikeKeys.insert(modelKey64(n));

    // Locate <mods>\Kerosene\ next to this ASI
    HMODULE selfMod = nullptr;
    wchar_t modPath[MAX_PATH]{};
    if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                            reinterpret_cast<LPCWSTR>(&loadVehicleIndex), &selfMod) ||
        !GetModuleFileNameW(selfMod, modPath, MAX_PATH)) return;
    std::wstring dir(modPath);
    const size_t slash = dir.find_last_of(L"\\/");
    if (slash == std::wstring::npos) return;
    dir.resize(slash + 1);
    g_keroseneDir = dir + L"Kerosene\\";

    // Load per-vehicle saved looks if present
    {
        std::ifstream lf(g_keroseneDir + L"better_speedometer_cars.ini");
        std::string l;
        while (std::getline(lf, l)) {
            if (l.empty() || l[0] == '#') continue;
            const size_t eq = l.find('=');
            if (eq == std::string::npos) continue;
            try {
                const uint64_t k = std::stoull(l.substr(0, eq), nullptr, 16);
                int st = 0, th = 0, ac = 0;
                if (std::sscanf(l.c_str() + eq + 1, "%d,%d,%d", &st, &th, &ac) == 3) {
                    g_savedLooks[k] = SavedLook{std::clamp(st, 0, 1), std::clamp(th, 0, speedfx::ThemeCount - 1), std::clamp(ac, 0, 8)};
                }
            } catch (...) {}
        }
    }

    std::ifstream f(g_keroseneDir + L"vehicles.txt");
    if (!f.is_open()) return;

    std::string line;
    while (std::getline(f, line)) {
        if (!line.empty() && line.back() == '\r') line.pop_back();
        if (line.empty() || line[0] == '#') continue;
        // Format: category|model|[optional 0xHEX]|[title=...;name=...]
        const size_t p1 = line.find('|');
        if (p1 == std::string::npos) continue;
        const size_t p2 = line.find('|', p1 + 1);
        const std::string cat = line.substr(0, p1);
        const std::string model = p2 == std::string::npos ? line.substr(p1 + 1) : line.substr(p1 + 1, p2 - p1 - 1);
        if (model.empty()) continue;
        uint64_t key = modelKey64(model);
        std::string meta;
        if (p2 != std::string::npos) {
            const size_t p3 = line.find('|', p2 + 1);
            const std::string hexStr = p3 == std::string::npos ? line.substr(p2 + 1) : line.substr(p2 + 1, p3 - p2 - 1);
            if (hexStr.size() > 2 && hexStr[0] == '0' && (hexStr[1] == 'x' || hexStr[1] == 'X')) {
                try { key = std::stoull(hexStr, nullptr, 16); } catch (...) {}
            }
            if (p3 != std::string::npos) meta = line.substr(p3 + 1);
        }
        std::string title = model;
        auto pullField = [&](const char* prefix) {
            const size_t pos = meta.find(prefix);
            if (pos == std::string::npos) return false;
            const size_t start = pos + std::strlen(prefix);
            const size_t end = meta.find(';', start);
            const std::string v = meta.substr(start, end == std::string::npos ? std::string::npos : end - start);
            if (!v.empty()) { title = v; return true; }
            return false;
        };
        if (!pullField("name=")) pullField("title=");

        VehicleIndexEntry e;
        e.title = title;
        e.isElectric = g_evKeys.count(key) != 0 || g_evKeys.count(modelKey64(model)) != 0;
        e.isBicycle = g_bikeKeys.count(key) != 0 || g_bikeKeys.count(modelKey64(model)) != 0;
        e.isHelicopter = (cat == "Helicopters");
        e.isAircraft = e.isHelicopter || (cat == "Planes");
        e.isAirOrSea = e.isAircraft || (cat == "Boats");
        if (e.isElectric) e.autoTheme = speedfx::Cyber;
        else if (cat == "Super") e.autoTheme = speedfx::Minimal;
        else if (cat == "Sports") e.autoTheme = speedfx::GranTurismo;
        else if (cat == "Muscle" || cat == "Sports Classics") e.autoTheme = speedfx::Street;
        else if (cat == "Motorcycles & Bicycles" || cat == "Off-Road") e.autoTheme = speedfx::Midnight;
        g_vehIndex.emplace(key, std::move(e));
    }
}

bool readVehicleFuelRaw(Entity car, float* cap, float* lvl) {
    __try {
        vh::invoke<void>(kReadFuelNative, car, cap, lvl);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}
bool readVehicleFuel(Entity car, float& outFill) {
    alignas(16) float cap[4] = {}, lvl[4] = {};
    if (!readVehicleFuelRaw(car, cap, lvl)) return false;
    if (!std::isfinite(cap[0]) || !std::isfinite(lvl[0]) || cap[0] <= 0.f || lvl[0] < 0.f || lvl[0] > cap[0] * 1.01f) {
        return false;
    }
    outFill = std::clamp(lvl[0] / cap[0], 0.f, 1.f);
    return true;
}
bool readAircraftAttitude(Entity car, float& outPitch, float& outRoll, float& outHeading) {
    __try {
        const Vector3 rot = ENTITY::GET_ENTITY_ROTATION(car, 2);
        const float hdg = ENTITY::GET_ENTITY_HEADING(car);
        if (std::isfinite(rot.x)) outPitch = std::clamp(rot.x, -89.f, 89.f);
        if (std::isfinite(rot.y)) outRoll = std::clamp(rot.y, -180.f, 180.f);
        if (std::isfinite(hdg)) {
            // Convert GTA CCW-from-North heading to standard aviation CW-from-North (0=N, 90=E, 180=S, 270=W)
            float cw = std::fmod(360.f - hdg, 360.f);
            if (cw < 0.f) cw += 360.f;
            outHeading = cw;
        }
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

bool readVehicleIndicators(Entity car, bool& outLeft, bool& outRight) {
    __try {
        const BOOL lState = vh::invoke<BOOL>(kGetLightsStateNative, car, kLightIndicatorLeft);
        const BOOL rState = vh::invoke<BOOL>(kGetLightsStateNative, car, kLightIndicatorRight);
        outLeft = lState != 0;
        outRight = rState != 0;
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

void maybePreview(double seconds) {
    if (g_clock > 0.5) g_previewUntil = g_clock + seconds;
}

bool gameHasFocus() {
    HWND fg = GetForegroundWindow();
    if (!fg) return false;
    DWORD pid = 0;
    GetWindowThreadProcessId(fg, &pid);
    return pid == GetCurrentProcessId();
}

bool readPad(XINPUT_GAMEPAD& out) {
    if (g_clock < g_nextPadRetry) return false;
    using Fn = DWORD(WINAPI*)(DWORD, XINPUT_STATE*);
    static Fn fn = []() -> Fn {
        HMODULE m = LoadLibraryW(L"xinput1_4.dll");
        if (!m) m = LoadLibraryW(L"xinput9_1_0.dll");
        return m ? reinterpret_cast<Fn>(GetProcAddress(m, "XInputGetState")) : nullptr;
    }();
    if (!fn) { g_nextPadRetry = g_clock + 60.0; return false; }
    XINPUT_STATE st{};
    if (fn(0, &st) != ERROR_SUCCESS) {
        // Back off for 2s when no controller is connected so XInput doesn't stall the game tick!
        g_nextPadRetry = g_clock + 2.0;
        return false;
    }
    out = st.Gamepad;
    return true;
}

void logInfo(const std::string& t) {
    if (!g_api || !g_api->log || t.empty()) return;
    size_t from = 0;
    while (from <= t.size()) {
        const size_t nl = t.find('\n', from);
        const std::string line = t.substr(from, nl == std::string::npos ? std::string::npos : nl - from);
        if (!line.empty()) g_api->log(g_api->context, KEROSENE_LOG_INFO, line.c_str());
        if (nl == std::string::npos) break;
        from = nl + 1;
    }
}

bool cleanMode() {
    return g_api && KEROSENE_API_HAS(g_api, get_state) && (g_api->get_state(g_api->context) & KEROSENE_STATE_CLEAN_MODE);
}

void resetVehicleState(Entity car) {
    g_car = car;
    g_hasPrevVel = false;
    g_latG = g_lonG = 0.f;
    g_prevEngHealth = 1.0f;
    g_hasPrevEng = false;
    g_crashConfirmAt = 0;
    g_pendingDamage = 0.f;
    g_gearDamage = 0.f;
    g_fuel = 1.0f;
    g_hasFuel = false;
    g_nos = 1.0f;
    g_cachedTopMps = 70.f;
    g_cachedHealth = 1.0f;
    g_modelKey = 0;
    g_modelIsElectric = false;
    g_modelIsBicycle = false;
    g_modelIsAirOrSea = false;
    g_modelIsAircraft = false;
    g_modelIsHelicopter = false;
    g_modelAutoTheme = -1;
    g_modelTitle.clear();
    g_titleUntil = 0;
    g_launchState = 0;
    g_launchStart = 0;
    g_launchResultUntil = 0;
    g_launchLastSec = 0;
    g_altMeters = 0.f; g_vsMps = 0.f;
    g_pitchDeg = 0.f; g_rollDeg = 0.f; g_headingDeg = 0.f;
    g_driftX = g_driftY = 0.f;
    g_nextFlightCheck = 0;
    g_offroad = false;
    g_blinkL = g_blinkR = false;
    g_nextRoadCheck = 0;
    g_nextFuelCheck = 0;
    g_nextHealthCheck = 0;
    g_nextBlinkCheck = 0;
    if (car.valid()) {
        const float top = VEHICLE::GET_VEHICLE_ESTIMATED_MAX_SPEED(car);
        if (std::isfinite(top) && top > 5.f) g_cachedTopMps = top * 1.1f;
        g_modelKey = static_cast<uint64_t>(ENTITY::GET_ENTITY_MODEL(car));
        auto it = g_vehIndex.find(g_modelKey);
        if (it != g_vehIndex.end()) {
            g_modelTitle = it->second.title;
            g_modelIsElectric = it->second.isElectric;
            g_modelIsBicycle = it->second.isBicycle;
            g_modelIsAirOrSea = it->second.isAirOrSea;
            g_modelIsAircraft = it->second.isAircraft;
            g_modelIsHelicopter = it->second.isHelicopter;
            g_modelAutoTheme = it->second.autoTheme;
        } else {
            g_modelIsElectric = g_evKeys.count(g_modelKey) != 0;
            g_modelIsBicycle = g_bikeKeys.count(g_modelKey) != 0;
        }
        if (g_vehBanner && !g_modelTitle.empty()) g_titleUntil = g_clock + 3.2;
    }
}

// A made-up drive for Preview: launch through four gears with shifts, N2O burst, and G-force sway.
void previewValues(speedfx::State& s, double t) {
    const double shiftAt[] = {0, 1.4, 2.7, 4.0, 99};
    int gear = 1;
    while (t >= shiftAt[gear]) ++gear;
    const double inGear = (t - shiftAt[gear - 1]) / (shiftAt[gear] - shiftAt[gear - 1]);
    s.hasGear = true;
    s.gear = std::min(gear, 4);
    s.hasRpm = g_dial == 0;
    s.idleRpm = 800; s.limitRpm = 7600; s.redlineRpm = 6800;
    s.rpm = t < 4 ? float(2600 + 5000 * std::min(1.0, inGear)) : float(7400 - 2500 * std::min(1.0, (t - 4) / 1.5));
    s.speed = float(std::min(t, 4.6) * 38) * kPerMps[g_units] / 3.6f;
    s.topSpeed = 240 * kPerMps[g_units] / 3.6f;
    s.nosActive = t > 1.8 && t < 3.6;
    s.nos = float(std::clamp(1.0 - std::max(0.0, t - 1.8) * 0.25, 0.25, 1.0));
    s.fuel = 0.78f;
    s.tcs = t < 1.1;
    s.abs = t > 4.4;
    s.latG = float(std::sin(t * 2.0) * 0.65);
    s.lonG = t < 4.0 ? 0.65f : -0.7f;
}

void KEROSENE_CALL onTick(void*, double dt) {
    g_clock += dt;
    if (g_clock >= g_nextLogDrain) {
        g_nextLogDrain = g_clock + .25;
        for (auto& line : speedfx::takeLog()) logInfo(line);
        logInfo(gearbox::takeLog());
    }
    if (!g_on || g_failed) {
        if (g_last.show) {
            g_last.show = false;
            speedfx::update(g_last);
            gearbox::update(nullptr, 0);
            g_hasPrevVel = false;
        }
        return;
    }
    if (g_started && !speedfx::running()) { g_failed = true; return; }
    const bool preview = g_clock < g_previewUntil;
    // Keep in-vehicle telemetry on the game tick. Search for entry at 10 Hz while hidden.
    if (!preview && !g_last.show && g_clock < g_nextVehicleCheck) return;

    speedfx::State s;
    s.theme = g_theme; s.style = g_style; s.units = g_units;
    s.x = float(g_x); s.y = float(g_y); s.size = float(g_size);
    s.dialScale = g_dialSize / 100.f; s.speedScale = g_speedSize / 100.f;
    s.gearScale = g_gearSize / 100.f; s.lampsScale = g_lampsSize / 100.f;
    s.gaugesScale = g_gaugesSize / 100.f;
    s.assists = g_assists; s.sweep = g_sweep; s.shiftLights = g_shiftLights; s.perfectShift = g_perfectShift;
    s.gforceScale = g_gforceStrength / 100.f; s.daylight = g_adaptiveContrast ? g_daylight : 0.5f;
    s.showFuel = g_showFuel; s.showNos = g_showNos;
    s.accent = kAccentRgb[g_accent]; s.opacity = g_opacity / 100.f;

    const Entity ped = preview ? Entity{} : PLAYER::PLAYER_PED_ID();
    const bool seated = !preview && PED::IS_PED_SITTING_IN_ANY_VEHICLE(ped);

    if (preview) {
        s.show = true;
        previewValues(s, std::max(0.0, 6.0 - (g_previewUntil - g_clock)));
    } else if (seated && !cleanMode() && !CAM::IS_SCREEN_FADED_OUT() && !STREAMING::IS_PLAYER_SWITCH_IN_PROGRESS()) {
        const Entity car = PED::GET_VEHICLE_PED_IS_USING(ped, FALSE);
        if (car.valid() && ENTITY::DOES_ENTITY_EXIST(car)) {
            if (std::memcmp(&car, &g_car, sizeof(Entity)) != 0) resetVehicleState(car);
            const float groundMps = ENTITY::GET_ENTITY_SPEED(car);
            const float safeGround = std::isfinite(groundMps) && groundMps > 0 && groundMps < 500 ? groundMps : 0.f;
            s.show = true;
            const int effUnits = (g_autoKnots && g_modelIsAirOrSea) ? 3 : g_units;
            s.units = effUnits;
            if (g_perVehicleLooks && g_modelKey) {
                auto lit = g_savedLooks.find(g_modelKey);
                if (lit != g_savedLooks.end()) {
                    s.style = lit->second.style;
                    s.theme = lit->second.theme;
                    s.accent = kAccentRgb[lit->second.accent];
                } else if (g_autoTheme && g_modelAutoTheme >= 0) {
                    s.theme = g_modelAutoTheme;
                }
            } else if (g_autoTheme && g_modelAutoTheme >= 0) {
                s.theme = g_modelAutoTheme;
            }
            s.topSpeed = g_cachedTopMps * kPerMps[effUnits];

            // Vehicle entry title banner (fades in 0.25s, holds 2.2s, fades out 0.75s)
            if (g_vehBanner && !g_modelTitle.empty() && g_clock < g_titleUntil) {
                const double rem = g_titleUntil - g_clock;
                const double elapsed = 3.2 - rem;
                const float fadeIn = float(std::clamp(elapsed / 0.25, 0.0, 1.0));
                const float fadeOut = float(std::clamp(rem / 0.75, 0.0, 1.0));
                s.vehicleNameAlpha = std::min(fadeIn, fadeOut);
                snprintf(s.vehicleName, sizeof s.vehicleName, "%s", g_modelTitle.c_str());
            }

            // Dedicated Aviation Glass-Cockpit PFD for Planes & Helicopters OR 0-100 / 0-60 Launch Timer for cars
            if (g_flightTelemetry && g_modelIsAircraft) {
                s.flightHud = true;
                s.isHelicopter = g_modelIsHelicopter;
                const bool useFeet = (g_units == 0);
                s.altFeet = useFeet;
                if (g_clock >= g_nextFlightCheck) {
                    g_nextFlightCheck = g_clock + 0.033; // ~30 Hz smooth attitude & altitude
                    const Vector3 pos = ENTITY::GET_ENTITY_COORDS(car, TRUE);
                    const Vector3 wv = vh::invoke<Vector3>(0x95BE623A0D24F67Eull, car, FALSE);
                    if (std::isfinite(pos.z)) g_altMeters = std::max(0.f, pos.z);
                    if (std::isfinite(wv.z)) g_vsMps = wv.z;
                    readAircraftAttitude(car, g_pitchDeg, g_rollDeg, g_headingDeg);
                    if (g_modelIsHelicopter) {
                        const Vector3 lv = vh::invoke<Vector3>(0x95BE623A0D24F67Eull, car, TRUE);
                        if (std::isfinite(lv.x) && std::isfinite(lv.y)) {
                            g_driftX = std::clamp(lv.x / 12.f, -1.f, 1.f);
                            g_driftY = std::clamp(lv.y / 12.f, -1.f, 1.f);
                        }
                    }
                }
                s.altVal = useFeet ? g_altMeters * 3.28084f : g_altMeters;
                s.vsVal = useFeet ? g_vsMps * 3.28084f : g_vsMps;
                s.pitchDeg = g_pitchDeg;
                s.rollDeg = g_rollDeg;
                s.headingDeg = g_headingDeg;
                s.driftX = g_driftX;
                s.driftY = g_driftY;
            } else if (g_launchTimer && !g_modelIsAirOrSea && !g_modelIsBicycle) {
                const bool mphMode = (effUnits == 0);
                const float targetMps = mphMode ? 26.8224f : 27.7778f; // 60 mph or 100 km/h
                if (safeGround < 0.35f) {
                    g_launchState = 1; // armed
                } else if (g_launchState == 1 && safeGround >= 0.6f) {
                    g_launchState = 2; // timing!
                    g_launchStart = g_clock;
                    g_launchWasMph = mphMode;
                } else if (g_launchState == 2) {
                    const double elapsed = g_clock - g_launchStart;
                    if (elapsed > 20.0) {
                        g_launchState = 0;
                    } else if (safeGround >= targetMps) {
                        g_launchLastSec = float(elapsed);
                        g_launchResultUntil = g_clock + 4.5;
                        g_launchState = 0;
                    }
                }
                if (g_clock < g_launchResultUntil && g_launchLastSec > 0.f) {
                    const double rem = g_launchResultUntil - g_clock;
                    const double shownFor = 4.5 - rem;
                    s.subBannerAlpha = float(std::min(std::clamp(shownFor / 0.20, 0.0, 1.0), std::clamp(rem / 0.75, 0.0, 1.0)));
                    s.subBannerAccent = true;
                    snprintf(s.subBanner, sizeof s.subBanner, "%s  %.2fs", g_launchWasMph ? "0-60" : "0-100", g_launchLastSec);
                }
            }

            const auto r = gearbox::update(&car, safeGround, g_modelKey);
            s.hasGear = r.found && !g_modelIsBicycle && !g_modelIsAirOrSea;
            s.gear = r.gear;
            s.isElectric = r.isElectric || g_modelIsElectric;
            s.hasRpm = r.hasRpm && g_dial == 0 && !g_modelIsBicycle;
            if (s.hasRpm) {
                s.rpm = r.rpm;
                s.idleRpm = r.idleRpm;
                s.limitRpm = r.limitRpm;
                s.redlineRpm = std::round(r.limitRpm * .9f / 250) * 250;
            }
            // Smart category filtering: hide car-only assist lamps on boats/planes/helicopters/bicycles
            if (g_modelIsAirOrSea || g_modelIsBicycle) s.assists = false;

            // Ground Speed vs Wheel Speed (shows real wheelspin on launch/burnouts)
            const bool useWheel = g_speedSource == 1 && !g_modelIsAirOrSea && !g_modelIsBicycle && r.wheelSpeedMps >= 0.f && std::isfinite(r.wheelSpeedMps);
            const float dispMps = useWheel ? std::min(r.wheelSpeedMps, 500.f) : safeGround;
            s.speed = dispMps * kPerMps[effUnits];

            // Only sample inputs and velocity for features that use them on this vehicle.
            const bool showAssists = s.assists && !s.flightHud;
            const bool boostFallback = g_nosBoost && !r.hasNativeNos && !g_modelIsBicycle;
            const bool needVelocity = showAssists || boostFallback || (!s.flightHud && s.gforceScale > .01f);
            const Vector3 lv = needVelocity ? vh::invoke<Vector3>(0x95BE623A0D24F67Eull, car, TRUE) : Vector3{};
            const bool validVelocity = needVelocity && std::isfinite(lv.x) && std::isfinite(lv.y);
            const float fdt = float(std::clamp(dt, 0.001, 0.1));
            if (g_hasPrevVel && validVelocity) {
                const float rawLatG = (lv.x - g_prevLocalVel.x) / (fdt * 9.81f);
                const float rawLonG = (lv.y - g_prevLocalVel.y) / (fdt * 9.81f);
                // Ignore teleport spikes
                if (std::abs(rawLatG) < 12.f && std::abs(rawLonG) < 12.f) {
                    const float smooth = std::min(1.f, fdt * 10.f);
                    g_latG += (std::clamp(rawLatG, -3.f, 3.f) - g_latG) * smooth;
                    g_lonG += (std::clamp(rawLonG, -3.f, 3.f) - g_lonG) * smooth;
                }
            }
            if (validVelocity) g_prevLocalVel = lv;
            else if (!needVelocity) g_latG = g_lonG = 0.f;
            g_hasPrevVel = validVelocity;
            s.latG = g_latG;
            s.lonG = g_lonG;

            // Inputs for Handbrake (P), Brake (ABS), and N2O Boost (Left Shift / LB)
            const bool focused = (showAssists || boostFallback) && gameHasFocus();
            XINPUT_GAMEPAD pad{};
            const bool hasPad = focused && readPad(pad);
            const bool handbrakeKey = showAssists && focused && ((GetAsyncKeyState(VK_SPACE) & 0x8000) != 0 || (hasPad && (pad.wButtons & XINPUT_GAMEPAD_RIGHT_SHOULDER) != 0));
            const bool brakeKey = focused && ((GetAsyncKeyState('S') & 0x8000) != 0 || (hasPad && pad.bLeftTrigger > 35));
            const bool nosKey = focused && boostFallback && ((GetAsyncKeyState(VK_LSHIFT) & 0x8000) != 0 || (hasPad && (pad.wButtons & XINPUT_GAMEPAD_LEFT_SHOULDER) != 0));

            s.handbrake = handbrakeKey;
            s.abs = (brakeKey && lv.y > 1.5f) || g_lonG < -0.50f;
            const bool wheelSpin = r.wheelSpeedMps > safeGround * 1.18f && r.wheelSpeedMps > 4.5f;
            const bool sideSlip = std::abs(lv.x) > 2.2f && safeGround > 5.0f;
            s.tcs = wheelSpin || sideSlip;

            // Adaptive day/night contrast from VC's in-game clock (~1 Hz)
            if (g_adaptiveContrast && g_clock >= g_nextClockCheck) {
                g_nextClockCheck = g_clock + 1.0;
                const int hr = CLOCK::GET_CLOCK_HOURS();
                const int mn = CLOCK::GET_CLOCK_MINUTES();
                const float h = float(std::clamp(hr, 0, 23)) + float(std::clamp(mn, 0, 59)) / 60.f;
                // Smooth daylight curve: 0.0 at night (21:00..05:00), ramps 05:00..09:30 and 16:30..21:00, 1.0 midday
                if (h < 5.f || h >= 21.f) g_daylight = 0.f;
                else if (h < 9.5f) g_daylight = (h - 5.f) / 4.5f;
                else if (h <= 16.5f) g_daylight = 1.f;
                else g_daylight = (21.f - h) / 4.5f;
            }
            s.daylight = g_adaptiveContrast ? g_daylight : 0.5f;

            // Turn Signals — read-only sync with the car's REAL native indicator bulbs (D-pad / game / external mods)
            // Reads live indicator bulb state (C1C + 0x20: 0xE91D4563 left, 0xF9C8D7FC right) at 50 Hz.
            if (g_turnSignals && g_clock >= g_nextBlinkCheck) {
                g_nextBlinkCheck = g_clock + 0.02;
                bool realBlinkL = false, realBlinkR = false;
                if (readVehicleIndicators(car, realBlinkL, realBlinkR)) {
                    g_blinkL = realBlinkL;
                    g_blinkR = realBlinkR;
                } else {
                    g_blinkL = g_blinkR = false;
                }
            }
            s.blinkLeft = g_turnSignals && g_blinkL;
            s.blinkRight = g_turnSignals && g_blinkR;

            // Off-road surface detection (~2.5 Hz, same native as VehicleAdditionals)
            if (showAssists && g_clock >= g_nextRoadCheck) {
                g_nextRoadCheck = g_clock + 0.40;
                const Vector3 pos = ENTITY::GET_ENTITY_COORDS(car, TRUE);
                g_offroad = !PATHFIND::IS_POINT_ON_ROAD(pos, car);
            }
            s.offroad = g_offroad;

            // Vehicle Health & Shattered Glass Cracks (10 Hz to avoid per-frame native overhead):
            // CRITICAL VC 1.0.2.1 fix: GET_VEHICLE_ENGINE_HEALTH & GET_VEHICLE_BODY_HEALTH return normalized [0.0..1.0],
            // NOT GTA V's 0..1000! (Verified in VISE vehicle-physics-controls-1.0.2.1.md).
            if (g_clock >= g_nextHealthCheck) {
                g_nextHealthCheck = g_clock + 0.10;
                const float rawEng = VEHICLE::GET_VEHICLE_ENGINE_HEALTH(car);
                const float rawBody = VEHICLE::GET_VEHICLE_BODY_HEALTH(car);
                auto normHealth = [](float v) -> float {
                    if (!std::isfinite(v)) return 1.f;
                    if (v <= 0.f) return 0.f;
                    return v > 1.5f ? std::clamp(v / 1000.f, 0.f, 1.f) : std::clamp(v, 0.f, 1.f);
                };
                // Vehicles without an engine part-group (e.g. bicycles) return 0.0f engine health while still driveable
                const bool noEnginePart = !r.hasRpm && rawEng <= 0.f && VEHICLE::IS_VEHICLE_DRIVEABLE(car, FALSE, FALSE);
                float health = noEnginePart ? 1.f : normHealth(rawEng);
                if (std::isfinite(rawBody)) health = std::min(health, normHealth(rawBody));
                g_cachedHealth = health;
            }
            const float health = g_cachedHealth;

            if (!g_hasPrevEng) {
                g_prevEngHealth = health;
                g_hasPrevEng = true;
            }
            if (health >= 0.95f || health > g_prevEngHealth + 0.08f) {
                g_gearDamage = 0.f;
                g_pendingDamage = 0.f;
                g_crashConfirmAt = 0;
            } else {
                // Progressive damage scaling: light cracks start below 94% health and build up to full spiderweb shatter by ~20%
                const float dmgFromHealth = health < 0.94f ? std::clamp((0.94f - health) / 0.74f, 0.f, 1.f) : 0.f;
                if (g_prevEngHealth - health > 0.05f && health < 0.94f) {
                    g_pendingDamage = std::max(dmgFromHealth, std::min(1.f, g_gearDamage + 0.30f));
                    g_crashConfirmAt = g_clock + 0.25;
                }
                if (g_crashConfirmAt > 0 && g_clock >= g_crashConfirmAt) {
                    if (health < 0.94f) g_gearDamage = std::max(g_gearDamage, g_pendingDamage);
                    g_crashConfirmAt = 0;
                }
                // Continuously reflect sustained vehicle damage (safe against invincible mods which snap health back to 1.0)
                if (g_crashConfirmAt == 0 && dmgFromHealth > 0.08f) {
                    g_gearDamage = std::max(g_gearDamage, dmgFromHealth);
                }
            }
            g_prevEngHealth = health;
            s.engineHealth = health;
            s.gearDamage = g_gearDamage;

            // Real fuel level via Kerosene's exact VC native (_GET_VEHICLE_PETROL_CAPACITY_AND_LEVEL, 4 Hz)
            if (g_showFuel && !g_modelIsBicycle && g_clock >= g_nextFuelCheck) {
                g_nextFuelCheck = g_clock + 0.25;
                float fill = 0.f;
                g_hasFuel = readVehicleFuel(car, fill);
                if (g_hasFuel) g_fuel = fill;
            }
            s.showFuel = g_showFuel && !g_modelIsBicycle && (g_hasFuel || s.isElectric);
            s.fuel = g_fuel;

            // Boost: uses REAL VC native nitrous tank (CVehicleECS_C12 +0xA4/+0xA8/+0xAC) when present,
            // otherwise falls back to built-in N2O / EV ERS boost when enabled.
            if (g_modelIsBicycle) {
                s.showNos = false;
            } else if (r.hasNativeNos) {
                s.nos = r.nativeNos;
                s.nosActive = r.nativeNosActive;
                s.showNos = g_showNos;
            } else if (boostFallback) {
                if (nosKey && g_nos > 0.02f && lv.y > 0.5f && VEHICLE::IS_VEHICLE_ON_ALL_WHEELS(car)) {
                    s.nosActive = true;
                    g_nos = std::max(0.f, g_nos - fdt * 0.26f);
                    const Vector3 fwd = ENTITY::GET_ENTITY_FORWARD_VECTOR(car);
                    const Vector3 curV = vh::invoke<Vector3>(0x95BE623A0D24F67Eull, car, FALSE);
                    if (std::isfinite(fwd.x) && std::isfinite(curV.x) && safeGround < 115.f) {
                        const float add = 11.5f * fdt;
                        ENTITY::SET_ENTITY_VELOCITY(car, Vector3{curV.x + fwd.x * add, curV.y + fwd.y * add, curV.z + fwd.z * add});
                    }
                } else {
                    const float regen = r.isElectric && s.abs ? 0.22f : (sideSlip ? 0.14f : (safeGround > 12.f ? 0.065f : 0.03f));
                    g_nos = std::min(1.f, g_nos + regen * fdt);
                }
                s.nos = g_nos;
                s.showNos = g_showNos;
            } else {
                s.showNos = false;
            }
        }
    }
    if (!s.show) {
        g_nextVehicleCheck = g_clock + .1;
        if (g_last.show) {
            g_last.show = false;
            speedfx::update(g_last);
            gearbox::update(nullptr, 0);
            g_hasPrevVel = false;
        }
        return;
    }
    if (!g_started) {
        g_started = speedfx::start();
        if (!g_started) { g_failed = true; logInfo("better speedometer: the dial couldn't start"); return; }
    }
    g_last = s;
    speedfx::update(s);
}

void KEROSENE_CALL onOn(void*, int32_t v) { g_on = v != 0; }
void KEROSENE_CALL onStyle(void*, int32_t v) { g_style = std::clamp(v, 0, 1); rememberCurrentVehicleLook(); maybePreview(4); }
void KEROSENE_CALL onTheme(void*, int32_t v) { g_theme = std::clamp(v, 0, speedfx::ThemeCount - 1); rememberCurrentVehicleLook(); maybePreview(5); }
void KEROSENE_CALL onUnits(void*, int32_t v) { g_units = std::clamp(v, 0, 3); }
void KEROSENE_CALL onVehBanner(void*, int32_t v) { g_vehBanner = v != 0; }
void KEROSENE_CALL onAutoKnots(void*, int32_t v) { g_autoKnots = v != 0; }
void KEROSENE_CALL onAutoTheme(void*, int32_t v) { g_autoTheme = v != 0; }
void KEROSENE_CALL onLaunchTimer(void*, int32_t v) { g_launchTimer = v != 0; }
void KEROSENE_CALL onFlightTelemetry(void*, int32_t v) { g_flightTelemetry = v != 0; }
void KEROSENE_CALL onPerVehicleLooks(void*, int32_t v) { g_perVehicleLooks = v != 0; }
void KEROSENE_CALL onDial(void*, int32_t v) { g_dial = std::clamp(v, 0, 1); }
void KEROSENE_CALL onSpeedSource(void*, int32_t v) { g_speedSource = std::clamp(v, 0, 1); }
void KEROSENE_CALL onAssists(void*, int32_t v) { g_assists = v != 0; }
void KEROSENE_CALL onSweep(void*, int32_t v) { g_sweep = v != 0; }
void KEROSENE_CALL onShiftLights(void*, int32_t v) { g_shiftLights = v != 0; maybePreview(4); }
void KEROSENE_CALL onPerfectShift(void*, int32_t v) { g_perfectShift = v != 0; maybePreview(4); }
void KEROSENE_CALL onAdaptiveContrast(void*, int32_t v) { g_adaptiveContrast = v != 0; }
void KEROSENE_CALL onTurnSignals(void*, int32_t v) { g_turnSignals = v != 0; }
void KEROSENE_CALL onGForceStrength(void*, int32_t v) { g_gforceStrength = std::clamp(v, 0, 250); maybePreview(4); }
void KEROSENE_CALL onShowFuel(void*, int32_t v) { g_showFuel = v != 0; maybePreview(4); }
void KEROSENE_CALL onShowNos(void*, int32_t v) { g_showNos = v != 0; maybePreview(4); }
void KEROSENE_CALL onNosBoost(void*, int32_t v) { g_nosBoost = v != 0; }
void KEROSENE_CALL onAccent(void*, int32_t v) { g_accent = std::clamp(v, 0, 8); rememberCurrentVehicleLook(); maybePreview(4); }
void KEROSENE_CALL onOpacity(void*, int32_t v) { g_opacity = std::clamp(v, 20, 100); maybePreview(3); }
void KEROSENE_CALL onPlace(void*, int32_t v) {
    g_place = std::clamp(v, 0, 5);
    if (g_place < 5) {
        g_x = kPlaceX[g_place];
        g_y = kPlaceY[g_place];
        if (g_xItem) g_api->item_set_int(g_api->context, g_xItem, g_x);
        if (g_yItem) g_api->item_set_int(g_api->context, g_yItem, g_y);
        maybePreview(5);
    }
}
void KEROSENE_CALL onX(void*, int32_t v) {
    g_x = std::clamp(v, 0, 100);
    if (g_clock > 0.5 && g_place != 5) {
        g_place = 5;
        if (g_placeItem) g_api->item_set_list(g_api->context, g_placeItem, g_place);
    }
    maybePreview(3);
}
void KEROSENE_CALL onY(void*, int32_t v) {
    g_y = std::clamp(v, 0, 100);
    if (g_clock > 0.5 && g_place != 5) {
        g_place = 5;
        if (g_placeItem) g_api->item_set_list(g_api->context, g_placeItem, g_place);
    }
    maybePreview(3);
}
void KEROSENE_CALL onSize(void*, int32_t v) { g_size = std::clamp(v, 50, 200); maybePreview(3); }
void KEROSENE_CALL onDialSize(void*, int32_t v) { g_dialSize = std::clamp(v, 70, 120); maybePreview(4); }
void KEROSENE_CALL onSpeedSize(void*, int32_t v) { g_speedSize = std::clamp(v, 70, 140); maybePreview(4); }
void KEROSENE_CALL onGearSize(void*, int32_t v) { g_gearSize = std::clamp(v, 70, 140); maybePreview(4); }
void KEROSENE_CALL onLampsSize(void*, int32_t v) { g_lampsSize = std::clamp(v, 70, 140); maybePreview(4); }
void KEROSENE_CALL onGaugesSize(void*, int32_t v) { g_gaugesSize = std::clamp(v, 70, 140); maybePreview(4); }
void KEROSENE_CALL onPreview(void*) { g_previewUntil = g_clock + 6; }
void KEROSENE_CALL txtState(void*, char* out, uint32_t cap) {
    snprintf(out, cap, "%s", g_failed ? "the dial couldn't start (see ViceHook.log)" : gearbox::describe().c_str());
}
void KEROSENE_CALL onEffectsOff(void*, const KeroEventV1*) { g_previewUntil = 0; }

}  // namespace

extern "C" {
KEROSENE_EXPORT int32_t KEROSENE_CALL kerosene_addon_info(KeroseneAddonInfoV1* out) {
    out->abi_major = KEROSENE_ADDON_ABI_MAJOR;
    out->abi_minor = 1;
    snprintf(out->id, sizeof out->id, "local.pranav.better-speedometer");
    snprintf(out->name, sizeof out->name, "Better Speedometer");
    snprintf(out->version, sizeof out->version, "1.0.0");
    return KEROSENE_OK;
}

KEROSENE_EXPORT int32_t KEROSENE_CALL kerosene_addon_init(const KeroseneApiV1* api) {
    if (api->size < sizeof(KeroseneApiV1) || !KEROSENE_API_HAS(api, item_set_saved)) return KEROSENE_UNSUPPORTED_ABI;
    g_api = api;
    void* c = api->context;
    g_started = g_failed = false;
    g_clock = 0; g_previewUntil = 0;
    g_nextLogDrain = g_nextVehicleCheck = 0;
    g_last = {};
    g_nextClockCheck = 0; g_nextPadRetry = 0;
    loadVehicleIndex();
    resetVehicleState(Entity{});
    api->register_tick(c, onTick, nullptr);
    if (KEROSENE_API_HAS(api, subscribe)) api->subscribe(c, KEROSENE_EVENT_EFFECTS_OFF, onEffectsOff, nullptr);

    const KeroMenu page = api->menu_create(c, "Better Speedometer");
    api->add_header(c, page, "Speedometer");
    api->item_set_saved(c, api->add_toggle(c, page, "Enabled", "Shows the speedometer whenever you're in a vehicle. Windowed or borderless mode: it's drawn in its own window over the game.", 1, onOn, nullptr), 1);
    api->item_set_saved(c, api->add_list(c, page, "Style", "Analog: a dial with a needle and the speed beside it. Digital: big numbers and an RPM bar.", kStyles, 2, 0, onStyle, nullptr), 1);
    api->item_set_saved(c, api->add_list(c, page, "Theme", "Gran Turismo (sweep ribbon & shift LEDs), Cyber (hex HUD), Street (wedge ticks & ramp), Minimal (hypercar), Midnight (backlit neon glow).", kThemes, speedfx::ThemeCount, 0, onTheme, nullptr), 1);
    DWORD measure = 0;
    GetLocaleInfoEx(LOCALE_NAME_USER_DEFAULT, LOCALE_IMEASURE | LOCALE_RETURN_NUMBER, reinterpret_cast<LPWSTR>(&measure), 2);
    g_units = measure == 1 ? 0 : 1;
    api->item_set_saved(c, api->add_list(c, page, "Units", "Miles, kilometres per hour, metres per second, or knots.", kUnits, 4, g_units, onUnits, nullptr), 1);
    api->item_set_saved(c, api->add_list(c, page, "Dial Shows", "RPM when available: the needle and bar follow the engine (game build 1.0.2.1); speed otherwise. Always speed: the needle follows your speed.", kDials, 2, 0, onDial, nullptr), 1);
    api->item_set_saved(c, api->add_list(c, page, "Speed Source", "Ground Speed: true GPS speed. Wheel Speed: driven wheel speed from gearbox & RPM (shows wheelspin on launches/burnouts).", kSpeedSources, 2, 0, onSpeedSource, nullptr), 1);

    api->item_set_saved(c, api->add_list(c, page, "Accent", "The red zone, gear ring and shift arc colour.", kAccents, 9, 0, onAccent, nullptr), 1);
    api->item_set_saved(c, api->add_int(c, page, "Opacity", "How solid the speedometer is over the game.", 100, 20, 100, 5, "%d%%", onOpacity, nullptr), 1);

    api->add_header(c, page, "Placement");
    g_placeItem = api->add_list(c, page, "Position", "Where it sits. Custom keeps your own X and Y below.", kPlaces, 6, 0, onPlace, nullptr);
    api->item_set_saved(c, g_placeItem, 1);
    g_xItem = api->add_int(c, page, "X", "0% is the left edge, 100% the right. Previews while you adjust.", 97, 0, 100, 1, "%d%%", onX, nullptr);
    api->item_set_saved(c, g_xItem, 1);
    g_yItem = api->add_int(c, page, "Y", "0% is the top, 100% the bottom. Previews while you adjust.", 95, 0, 100, 1, "%d%%", onY, nullptr);
    api->item_set_saved(c, g_yItem, 1);
    api->item_set_saved(c, api->add_int(c, page, "Size", "Master scale for the entire speedometer.", 100, 50, 200, 5, "%d%%", onSize, nullptr), 1);
    api->add_action(c, page, "Preview", "Shows it for a few seconds with a pretend launch through the gears, also on foot.", onPreview, nullptr);

    api->add_header(c, page, "Element Sizes");
    api->item_set_saved(c, api->add_int(c, page, "Dial / Bar Size", "Scales the main tachometer dial or digital RPM bar.", 100, 70, 120, 10, "%d%%", onDialSize, nullptr), 1);
    api->item_set_saved(c, api->add_int(c, page, "Speed Size", "Scales the speed numbers and unit label.", 100, 70, 140, 10, "%d%%", onSpeedSize, nullptr), 1);
    api->item_set_saved(c, api->add_int(c, page, "Gear Size", "Scales the gear badge.", 100, 70, 140, 10, "%d%%", onGearSize, nullptr), 1);
    api->item_set_saved(c, api->add_int(c, page, "Icons Size", "Scales the dashboard warning icons (P, ABS, Skid, Off-road, Engine).", 100, 70, 140, 10, "%d%%", onLampsSize, nullptr), 1);
    api->item_set_saved(c, api->add_int(c, page, "Gauges Size", "Scales the Fuel / EV Power and N2O / ERS bars.", 100, 70, 140, 10, "%d%%", onGaugesSize, nullptr), 1);

    api->add_header(c, page, "Details & Gauges");
    api->item_set_saved(c, api->add_toggle(c, page, "Ignition Sweep", "The needle sweeps to the top and back when you get in.", 1, onSweep, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Shift Lights", "Sequential shift-light LEDs and redline shift flash cues.", 1, onShiftLights, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Perfect Shift Flash", "Flashes the gear ring emerald green when upshifting inside the optimal 87-97% RPM window.", 1, onPerfectShift, nullptr), 1);
    api->item_set_saved(c, api->add_int(c, page, "G-Force Strength", "How much the HUD sways under acceleration, braking, and cornering (0% = off).", 100, 0, 250, 10, "%d%%", onGForceStrength, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Adaptive Contrast", "Automatically adjusts the subtle vignette strength based on in-game time of day.", 1, onAdaptiveContrast, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Turn Signals", "Displays blinking HUD indicator arrows synced directly to the vehicle's native turn signals and hazards.", 1, onTurnSignals, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Vehicle Name Banner", "Briefly displays the vehicle's title from Kerosene's vehicle index when you get in.", 1, onVehBanner, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Auto Knots (Air/Sea)", "Automatically displays speed in Knots (KT) and hides car-only lamps in boats, planes, and helicopters.", 1, onAutoKnots, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Auto Theme by Class", "Automatically picks a fitting theme based on vehicle class (Super, Sports, Muscle, EV, etc.).", 0, onAutoTheme, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Per-Vehicle Look", "Remembers your chosen Style, Theme, and Accent separately for each vehicle model.", 0, onPerVehicleLooks, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Launch Timer (0-100 / 0-60)", "Auto-arms at standstill and displays your 0-100 km/h (or 0-60 mph) sprint time.", 1, onLaunchTimer, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Aviation HUD (Planes/Helis)", "Switches to a glass-cockpit flight HUD with Artificial Horizon, Compass, ALT/VS, and Heli Hover Drift.", 1, onFlightTelemetry, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Assist Labels", "Circular dashboard warning lamps: (P) handbrake, (ABS) brake, Skid/TCS, Off-road, and Check Engine.", 1, onAssists, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "Fuel / EV Gauge", "Shows fuel bar (or green EV power bar for electric cars).", 1, onShowFuel, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "N2O / ERS Gauge", "Shows the glowing N2O (or EV ERS) boost bar beside fuel.", 0, onShowNos, nullptr), 1);
    api->item_set_saved(c, api->add_toggle(c, page, "N2O Boost (L-Shift / LB)", "Hold Left Shift or LB while driving to fire N2O boost; recharges while driving/drifting.", 0, onNosBoost, nullptr), 1);
    api->add_info(c, page, "Reading", "What the speedometer gets from your vehicle right now.", txtState, nullptr);
    return KEROSENE_OK;
}

KEROSENE_EXPORT void KEROSENE_CALL kerosene_addon_shutdown(void) {
    gearbox::detach();
    speedfx::stop();
    g_api = nullptr;
}
}
