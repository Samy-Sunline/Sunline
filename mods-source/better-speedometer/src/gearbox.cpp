// The player's gearbox and engine, read from the game's own vehicle components (build 1.0.2.1 only).
//
// Where they are (from Kerosene 0.14's Drivetrain & Sound, MIT, by Daniel210191 with VIper's research; this file is
// our own code): the game turns a script handle into its vehicle object (RVA 0xD35050); the vehicle's component id is
// the u32 at +0x9C. The game's accessors take that id and return a component: transmission 0x5056860 (the gearbox is
// at +0x10 in it) and engine 0x50572a0 (the engine itself behind the pointer at +0xF0). A component from 0x575280
// marks vehicles Kerosene leaves alone (it doesn't drive them), so do we.
// Gearbox: +0x28 ratios, +0xC4 engaged index, +0xCC wanted, +0xD4 count, +0xE4 reverse index (-1: none), +0xE8 first
// forward, +0xF5 CVT flag. Engine (rad/s): +0x34 speed now, +0x70 redline, +0x74 idle.
// Everything is read, nothing written; every call into the game and every read runs under SEH.
#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <cmath>
#include <cstdarg>
#include <cstdio>
#include <cstring>
#include <mutex>
#include <string>
#include <tuple>
#include <unordered_map>
#include "main.h"      // ViceHook: getGameBase, getGameVersion
#include "gearbox.h"

namespace gearbox {
namespace {

constexpr uint32_t kBuild = 1794606036;          // 1.0.2.1
constexpr uintptr_t kVehicleResolve = 0xD35050;  // CVehicle* (const 16-byte script handle*)
constexpr uintptr_t kExcluded = 0x575280, kTransmission = 0x5056860, kEngine = 0x50572a0;
constexpr float kRadToRpm = 9.549296586f;

uintptr_t g_image = 0;
int g_checked = 0;   // 0 not yet, 1 usable, -1 not
std::mutex g_logLock;
std::string g_log;
const char* g_status = "not in a vehicle";
Reading g_reading;
std::tuple<int, int, int, int, bool, bool> g_lastCar;

void note(const char* fmt, ...) {
    char line[300];
    va_list a;
    va_start(a, fmt);
    vsnprintf(line, sizeof line, fmt, a);
    va_end(a);
    std::lock_guard<std::mutex> guard(g_logLock);
    if (!g_log.empty()) g_log += "\n";
    g_log += std::string("better speedometer: ") + line;
}

bool valid(uintptr_t p) { return p >= 0x10000 && p < 0x800000000000ull && !(p & 7); }

// ---- calls into the game, each one guarded (no C++ objects in these functions, so SEH is allowed) ----
uintptr_t resolveVehicle(const void* handle) {
    __try { return reinterpret_cast<uintptr_t (*)(const void*)>(g_image + kVehicleResolve)(handle); }
    __except (EXCEPTION_EXECUTE_HANDLER) { return 0; }
}
uintptr_t component(uintptr_t rva, uint32_t ecs) {
    __try { return reinterpret_cast<uintptr_t (*)(uint32_t)>(g_image + rva)(ecs); }
    __except (EXCEPTION_EXECUTE_HANDLER) { return 0; }
}
bool copy(uintptr_t from, void* to, size_t n) {
    if (!from) return false;
    __try { std::memcpy(to, reinterpret_cast<const void*>(from), n); return true; }
    __except (EXCEPTION_EXECUTE_HANDLER) { return false; }
}
template <class T> bool rd(uintptr_t a, T& out) { return copy(a, &out, sizeof out); }

bool sameBytes(uintptr_t rva, const unsigned char* sig, size_t n) {
    unsigned char b[32];
    return n <= sizeof b && copy(g_image + rva, b, n) && std::memcmp(b, sig, n) == 0;
}

struct Raw {   // one frame's read
    int count, first, reverse, engaged;
    bool cvt, isElectric, hasNos, nosActive;
    float ratio, finalDrive;    // engaged gear's ratio & final drive
    float rpm, redline, idle;   // rad/s
    float nosLevel, nosCap;
};
float g_calRadius = 0.34f;      // auto-calibrated effective tire radius (m)
std::unordered_map<uint64_t, float> g_radiusByModel;
uint64_t g_lastModelKey = 0;
bool readCar(const void* handle, Raw& r, const char*& why) {
    const uintptr_t car = resolveVehicle(handle);
    if (!valid(car)) { why = "vehicle not readable"; return false; }
    uint32_t ecs = 0;
    if (!rd(car + 0x9C, ecs) || !ecs) { why = "vehicle has no components"; return false; }
    if (component(kExcluded, ecs)) { why = "speed only (this kind of vehicle has no engine data)"; return false; }
    const uintptr_t trans = component(kTransmission, ecs), eng = component(kEngine, ecs);
    if (!valid(trans) || !valid(eng)) { why = "speed only (no gearbox in this vehicle)"; return false; }
    uintptr_t engine = 0;
    if (!rd(eng + 0xF0, engine) || !valid(engine)) { why = "speed only (no engine in this vehicle)"; return false; }
    const uintptr_t box = trans + 0x10;
    unsigned char cvt = 0;
    uintptr_t ratios = 0;
    if (!rd(box + 0xD4, r.count) || !rd(box + 0xE8, r.first) || !rd(box + 0xE4, r.reverse) || !rd(box + 0xC4, r.engaged) ||
        !rd(box + 0xF5, cvt) || !rd(box + 0x28, ratios)) { why = "gearbox not readable"; return false; }
    r.cvt = cvt != 0;
    if (r.count < 1 || r.count > 16 || r.first < 0 || r.first >= r.count || r.reverse < -1 || r.reverse >= r.first ||
        r.engaged < 0 || r.engaged >= r.count) { why = "gearbox values out of range"; return false; }
    r.ratio = 0;
    if (valid(ratios)) rd(ratios + 4u * unsigned(r.engaged), r.ratio);
    r.finalDrive = 0;
    rd(box + 0x78, r.finalDrive);
    if (!rd(engine + 0x34, r.rpm) || !rd(engine + 0x70, r.redline) || !rd(engine + 0x74, r.idle)) { why = "engine not readable"; return false; }
    // A combustion engine unit rules out an all-electric powertrain.
    int engCount = 1;
    if (!rd(eng + 0xEC, engCount) || engCount < 1 || engCount > 16) engCount = 1;
    r.isElectric = true;
    for (int i = 0; i < engCount; ++i) {
        const uintptr_t unit = engine + 0x120u * unsigned(i);
        unsigned char elecFlag = 0;
        if (!rd(unit + 0xED, elecFlag) || elecFlag == 0) {
            r.isElectric = false;
            break;
        }
    }
    r.nosLevel = 0.f; r.nosCap = 0.f; r.hasNos = false; r.nosActive = false;
    unsigned char nosAct = 0;
    if (rd(eng + 0xA8, r.nosCap) && std::isfinite(r.nosCap) && r.nosCap > 0.01f && r.nosCap < 100000.f) {
        if (rd(eng + 0xA4, r.nosLevel) && std::isfinite(r.nosLevel) && r.nosLevel >= 0.f) {
            r.hasNos = true;
            if (rd(eng + 0xAC, nosAct)) r.nosActive = nosAct != 0;
        }
    }
    return true;
}

}  // namespace

bool supported() {
    if (g_checked) return g_checked > 0;
    g_checked = -1;
    g_image = reinterpret_cast<uintptr_t>(getGameBase());
    // The component accessors all start the same way; checking them (and the build) keeps us off other builds.
    const unsigned char accessor[] = {0x89, 0xc8, 0x25, 0, 0, 0x3e, 0, 0x3d, 0, 0, 4, 0, 0x75, 0x3a, 0x81, 0xe1};
    if (!g_image || getGameVersion() != kBuild || !sameBytes(kExcluded, accessor, 13) ||
        !sameBytes(kTransmission, accessor, sizeof accessor) || !sameBytes(kEngine, accessor, sizeof accessor)) {
        g_status = "speed only (game build not 1.0.2.1, or its code differs)";
        note("gear and RPM off: this isn't game build 1.0.2.1 (or its code differs)");
        return false;
    }
    g_checked = 1;
    note("reading gear and RPM from the game's vehicle components");
    return true;
}

bool attach() { return supported(); }
void detach() {}

Reading update(const void* handle, float speedMps, uint64_t modelKey) {
    Reading out;
    if (!handle) {
        if (g_checked >= 0) g_status = "not in a vehicle";
        g_lastCar = {};
        g_lastModelKey = 0;
        g_calRadius = 0.34f;
        return out;
    }
    if (!supported()) return out;
    Raw r{};
    const char* why = "";
    if (!readCar(handle, r, why)) { g_status = why; return out; }

    if (modelKey && modelKey != g_lastModelKey) {
        g_lastModelKey = modelKey;
        auto it = g_radiusByModel.find(modelKey);
        g_calRadius = (it != g_radiusByModel.end()) ? it->second : 0.34f;
    }

    const float rpm = r.rpm * kRadToRpm, redline = r.redline * kRadToRpm, idle = r.idle * kRadToRpm;
    out.gears = r.count - r.first;
    out.found = !r.cvt && r.count > 1;   // a CVT or single-speed: engine data, no gear to show
    out.isElectric = r.isElectric;
    out.hasNativeNos = r.hasNos;
    out.nativeNosActive = r.nosActive;
    out.nativeNos = r.hasNos ? std::clamp(r.nosLevel / r.nosCap, 0.f, 1.f) : 0.f;
    out.gear = r.engaged == r.reverse ? -1 : r.engaged - r.first + 1;
    if (std::isfinite(rpm) && rpm >= 0 && rpm < 40000 && std::isfinite(redline) && redline >= 1000 && redline <= 25000) {
        out.hasRpm = true;
        out.rpm = rpm;
        out.limitRpm = redline;
        out.idleRpm = std::isfinite(idle) && idle >= 300 && idle < redline * .6f ? idle : std::min(850.f, redline * .4f);
    }
    // Driven wheel speed from engine rad/s, engaged gear ratio, and final drive (auto-calibrates tire radius on steady cruise)
    const float totalRatio = std::abs(r.ratio * r.finalDrive);
    if (out.hasRpm && !r.cvt && std::isfinite(totalRatio) && totalRatio > 0.3f && totalRatio < 60.f && r.rpm > 0.f) {
        const float wheelOmega = r.rpm / totalRatio;
        if (speedMps > 8.f && wheelOmega > 10.f) {
            const float measuredR = speedMps / wheelOmega;
            if (measuredR >= 0.22f && measuredR <= 0.65f) {
                // Slow EMA calibration so wheelspin spikes don't drag the tire radius down
                const float alpha = (measuredR < g_calRadius * 0.85f) ? 0.002f : 0.03f;
                g_calRadius += (measuredR - g_calRadius) * alpha;
                if (modelKey) g_radiusByModel[modelKey] = g_calRadius;
            }
        }
        const float rawWheelMps = wheelOmega * g_calRadius;
        // Clutch disengagement guard: when idling at a standstill (or slow creep) in 1st/R, engine idle RPM
        // shouldn't report 8-11 km/h. If revving above idle (burnout / wheelspin launch), show full wheel speed!
        const float idleCeiling = std::max(out.idleRpm * 1.38f, 1150.f);
        if (speedMps < 0.45f && out.rpm <= idleCeiling) {
            out.wheelSpeedMps = 0.f;
        } else if (speedMps < 3.0f && out.rpm <= idleCeiling) {
            out.wheelSpeedMps = speedMps;
        } else if (speedMps < 3.0f && out.rpm < idleCeiling + 450.f) {
            const float blend = std::clamp((out.rpm - idleCeiling) / 450.f, 0.f, 1.f);
            out.wheelSpeedMps = speedMps + (rawWheelMps - speedMps) * blend;
        } else {
            out.wheelSpeedMps = rawWheelMps;
        }
    }
    g_status = nullptr;
    g_reading = out;
    const auto car = std::make_tuple(r.count, r.first, r.reverse, int(std::lround(out.limitRpm)), r.isElectric, r.hasNos);
    if (g_lastCar != car) {
        g_lastCar = car;
        if (!modelKey) g_calRadius = 0.34f;
        note("vehicle: %d forward gears%s%s%s%s, idle %.0f rpm, redline %.0f rpm", out.gears, r.reverse >= 0 ? " and reverse" : "",
             r.cvt ? " (CVT)" : "", r.isElectric ? " (EV)" : "", r.hasNos ? " (native N2O)" : "", out.idleRpm, out.limitRpm);
    }
    return out;
}

std::string describe() {
    if (g_status) return g_status;
    std::string text = g_reading.found
        ? "gear " + (g_reading.gear < 0 ? std::string("R") : std::to_string(g_reading.gear))
        : "no gears (CVT / single speed)";
    if (g_reading.hasRpm) text += ", " + std::to_string(int(g_reading.rpm)) + " rpm";
    if (g_reading.isElectric) text += " [EV]";
    return text;
}
std::string takeLog() { std::lock_guard<std::mutex> guard(g_logLock); std::string s; s.swap(g_log); return s; }

}  // namespace gearbox
