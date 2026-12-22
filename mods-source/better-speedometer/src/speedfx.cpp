// SpeedFX: the Better Speedometer's dial, drawn on the GPU in its own small window over the game.
// Five looks (Gran Turismo, Cyber, Street, Minimal, Midnight), each analog or digital.
// One thread owns the dial's window and every graphics object; the add-on only hands it a State.
// All hot-path geometries and text layouts are pre-cached so live frames do zero heap/COM allocations.
#define NOMINMAX
#include <windows.h>
#include <d3d11.h>
#include <dxgi1_3.h>
#include <d2d1_1.h>
#include <d2d1_1helper.h>
#include <dwrite_1.h>
#include <dcomp.h>
#include <wincodec.h>
#include <wrl/client.h>
#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <cstdarg>
#include <cstdio>
#include <limits>
#include <map>
#include <mutex>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>
#include "speedfx.h"
#pragma comment(lib, "d3d11.lib")
#pragma comment(lib, "dxgi.lib")
#pragma comment(lib, "dxguid.lib")
#pragma comment(lib, "d2d1.lib")
#pragma comment(lib, "dwrite.lib")
#pragma comment(lib, "dcomp.lib")
#pragma comment(lib, "windowscodecs.lib")
#pragma comment(lib, "ole32.lib")
#pragma comment(lib, "user32.lib")

using Microsoft::WRL::ComPtr;
using namespace D2D1;

namespace speedfx {
namespace {

constexpr float pi = 3.14159265359f;
constexpr double never = std::numeric_limits<double>::infinity();
constexpr float A0 = 215, A1 = -35;               // dial: zero at lower left, top at lower right (degrees, maths)
constexpr float analogW = 500, analogH = 380;     // window sizes in dial units (extra room for G-force sway, scaled gauges & speed)
constexpr float digitalW = 580, digitalH = 250;
constexpr int kSegs = 30;

// ---- shared with the add-on's thread ---------------------------------------------------------------------------------
std::mutex g_lock;
State g_pending;
bool g_hasState = false;
bool g_everSent = false;
std::atomic<double> g_lastUpdateTime{0};
HANDLE g_wake = nullptr;
std::thread g_thread;
std::atomic<bool> g_quit{false}, g_alive{false};
std::mutex g_logLock;
std::vector<std::string> g_log;

void say(const char* fmt, ...) {
    char line[300];
    va_list args;
    va_start(args, fmt);
    vsnprintf(line, sizeof line, fmt, args);
    va_end(args);
    std::lock_guard<std::mutex> guard(g_logLock);
    if (g_log.size() < 64) g_log.emplace_back(std::string("better speedometer: ") + line);
}

struct GraphicsError : std::runtime_error {
    HRESULT code;
    GraphicsError(HRESULT result, const std::string& message) : std::runtime_error(message), code(result) {}
};
bool lostDevice(HRESULT hr) { return hr == DXGI_ERROR_DEVICE_REMOVED || hr == DXGI_ERROR_DEVICE_RESET || hr == D2DERR_RECREATE_TARGET; }
void check(HRESULT hr, const char* stage) {
    if (SUCCEEDED(hr)) return;
    char code[20]{};
    snprintf(code, sizeof(code), " (0x%08lx)", static_cast<unsigned long>(hr));
    throw GraphicsError(hr, std::string(stage) + code);
}
double clockNow() {
    static const double frequency = [] { LARGE_INTEGER n; QueryPerformanceFrequency(&n); return double(n.QuadPart); }();
    LARGE_INTEGER n;
    QueryPerformanceCounter(&n);
    return n.QuadPart / frequency;
}
float unit(float x) { return std::clamp(x, 0.f, 1.f); }
float mix(float a, float b, float t) { return a + (b - a) * t; }
float easeOut(float t) { t = unit(t); return 1 - (1 - t) * (1 - t) * (1 - t); }
float easeInOut(float t) { t = unit(t); return t < .5f ? 4 * t * t * t : 1 - std::pow(-2 * t + 2, 3.f) / 2; }
float finiteClamp(float v, float lo, float hi, float fallback) { return std::isfinite(v) ? std::clamp(v, lo, hi) : fallback; }
D2D1_COLOR_F rgba(unsigned rgb, float a) { return ColorF(rgb, unit(a)); }
unsigned darken(unsigned rgb, float t) {
    auto ch = [&](int sh) { return unsigned(std::lround(((rgb >> sh) & 255) * (1 - t) + 18 * t)) << sh; };
    return ch(16) | ch(8) | ch(0);
}
D2D1_COLOR_F blend(unsigned a, unsigned b, float t, float alpha) {
    auto ca = ColorF(a), cb = ColorF(b);
    return ColorF(mix(ca.r, cb.r, t), mix(ca.g, cb.g, t), mix(ca.b, cb.b, t), unit(alpha));
}

State sanitize(State s) {
    s.theme = std::clamp(s.theme, 0, ThemeCount - 1);
    s.style = s.style == Digital ? Digital : Analog;
    s.units = std::clamp(s.units, 0, 3);
    s.vehicleName[sizeof(s.vehicleName) - 1] = '\0';
    s.vehicleNameAlpha = finiteClamp(s.vehicleNameAlpha, 0.f, 1.f, 0.f);
    s.subBanner[sizeof(s.subBanner) - 1] = '\0';
    s.subBannerAlpha = finiteClamp(s.subBannerAlpha, 0.f, 1.f, 0.f);
    s.pitchDeg = finiteClamp(s.pitchDeg, -89.f, 89.f, 0.f);
    s.rollDeg = finiteClamp(s.rollDeg, -180.f, 180.f, 0.f);
    s.headingDeg = std::isfinite(s.headingDeg) ? std::fmod(std::fmod(s.headingDeg, 360.f) + 360.f, 360.f) : 0.f;
    s.altVal = finiteClamp(s.altVal, 0.f, 99999.f, 0.f);
    s.vsVal = finiteClamp(s.vsVal, -999.f, 999.f, 0.f);
    s.driftX = finiteClamp(s.driftX, -1.f, 1.f, 0.f);
    s.driftY = finiteClamp(s.driftY, -1.f, 1.f, 0.f);
    s.speed = finiteClamp(s.speed, 0.f, 999.f, 0.f);
    s.limitRpm = finiteClamp(s.limitRpm, 1000.f, 25000.f, 7000.f);
    s.idleRpm = finiteClamp(s.idleRpm, 0.f, s.limitRpm * .8f, 800.f);
    s.redlineRpm = finiteClamp(s.redlineRpm, 0.f, s.limitRpm, s.limitRpm * .9f);
    s.rpm = finiteClamp(s.rpm, 0.f, s.limitRpm * 1.15f, 0.f);
    s.topSpeed = finiteClamp(s.topSpeed, 30.f, 999.f, 240.f);
    s.gear = std::clamp(s.gear, -1, 12);
    s.latG = finiteClamp(s.latG, -4.f, 4.f, 0.f);
    s.lonG = finiteClamp(s.lonG, -4.f, 4.f, 0.f);
    s.gforceScale = finiteClamp(s.gforceScale, 0.f, 2.5f, 1.f);
    s.daylight = finiteClamp(s.daylight, 0.f, 1.f, .5f);
    s.fuel = finiteClamp(s.fuel, 0.f, 1.f, 1.f);
    s.nos = finiteClamp(s.nos, 0.f, 1.f, 1.f);
    s.engineHealth = finiteClamp(s.engineHealth, 0.f, 1.f, 1.f);
    s.gearDamage = finiteClamp(s.gearDamage, 0.f, 1.f, 0.f);
    s.accent &= 0xFFFFFFu;
    s.opacity = finiteClamp(s.opacity, .1f, 1.f, 1.f);
    s.x = finiteClamp(s.x, 0.f, 100.f, 97.f);
    s.y = finiteClamp(s.y, 0.f, 100.f, 95.f);
    s.size = finiteClamp(s.size, 30.f, 200.f, 100.f);
    s.dialScale = finiteClamp(s.dialScale, .7f, 1.2f, 1.f);
    s.speedScale = finiteClamp(s.speedScale, .7f, 1.4f, 1.f);
    s.gearScale = finiteClamp(s.gearScale, .7f, 1.4f, 1.f);
    s.lampsScale = finiteClamp(s.lampsScale, .7f, 1.4f, 1.f);
    s.gaugesScale = finiteClamp(s.gaugesScale, .7f, 1.4f, 1.f);
    return s;
}

bool stateChanged(const State& a, const State& b) {
    return a.show != b.show || a.theme != b.theme || a.style != b.style ||
        std::abs(a.speed - b.speed) > .02f || std::abs(a.rpm - b.rpm) > 2.f ||
        a.gear != b.gear || a.hasGear != b.hasGear || a.hasRpm != b.hasRpm ||
        a.abs != b.abs || a.tcs != b.tcs || a.stm != b.stm ||
        a.handbrake != b.handbrake || a.offroad != b.offroad ||
        a.blinkLeft != b.blinkLeft || a.blinkRight != b.blinkRight ||
        a.perfectShift != b.perfectShift || std::abs(a.daylight - b.daylight) > .02f ||
        a.units != b.units || a.x != b.x || a.y != b.y || a.size != b.size ||
        std::abs(a.dialScale - b.dialScale) > .005f || std::abs(a.speedScale - b.speedScale) > .005f ||
        std::abs(a.gearScale - b.gearScale) > .005f || std::abs(a.lampsScale - b.lampsScale) > .005f ||
        std::abs(a.gaugesScale - b.gaugesScale) > .005f ||
        a.sweep != b.sweep || a.shiftLights != b.shiftLights || std::abs(a.gforceScale - b.gforceScale) > .01f ||
        std::abs(a.latG - b.latG) > .03f || std::abs(a.lonG - b.lonG) > .03f ||
        a.isElectric != b.isElectric || std::abs(a.fuel - b.fuel) > .005f || a.showFuel != b.showFuel ||
        std::abs(a.nos - b.nos) > .005f || a.nosActive != b.nosActive || a.showNos != b.showNos ||
        std::abs(a.engineHealth - b.engineHealth) > .01f || std::abs(a.gearDamage - b.gearDamage) > .02f ||
        a.redlineRpm != b.redlineRpm || a.limitRpm != b.limitRpm || a.assists != b.assists ||
        a.topSpeed != b.topSpeed || a.accent != b.accent || a.opacity != b.opacity ||
        std::abs(a.vehicleNameAlpha - b.vehicleNameAlpha) > .01f ||
        std::strncmp(a.vehicleName, b.vehicleName, sizeof a.vehicleName) != 0 ||
        std::abs(a.subBannerAlpha - b.subBannerAlpha) > .01f ||
        a.subBannerAccent != b.subBannerAccent ||
        std::strncmp(a.subBanner, b.subBanner, sizeof a.subBanner) != 0 ||
        a.flightHud != b.flightHud || a.isHelicopter != b.isHelicopter || a.altFeet != b.altFeet ||
        std::abs(a.pitchDeg - b.pitchDeg) > .15f || std::abs(a.rollDeg - b.rollDeg) > .15f ||
        std::abs(a.headingDeg - b.headingDeg) > .25f || std::abs(a.altVal - b.altVal) > .5f ||
        std::abs(a.vsVal - b.vsVal) > .2f || std::abs(a.driftX - b.driftX) > .02f || std::abs(a.driftY - b.driftY) > .02f;
}

struct Spring {
    float x = 0, v = 0, target = 0;
    bool active() const { return x != target || v != 0; }
    void reset(float n) { x = target = n; v = 0; }
    void step(double dt, float stiffness, float damping) {
        if (!active()) return;
        int n = (std::max)(1, int(std::ceil(dt * 240)));
        float h = float(dt / n);
        while (n--) { v += (stiffness * (target - x) - damping * v) * h; x += v * h; }
        if (std::abs(target - x) < .0004f && std::abs(v) < .004f) reset(target);
    }
};

// ---- the five looks ----------------------------------------------------------------------------------------------------
enum BarStyle { BarPowerBand = 0, BarChevron = 1, BarRamp = 2, BarContinuous = 3, BarBacklit = 4 };
enum BadgeStyle { BadgeMotorsport = 0, BadgeHex = 1, BadgeStreet = 2, BadgeHollow = 3, BadgeMidnight = 4 };
enum ShiftStyle { ShiftHalo = 0, ShiftLeds7 = 1, ShiftCyber5 = 2, ShiftBarFlash = 3 };

struct Look {
    const wchar_t* family;
    DWRITE_FONT_WEIGHT weight;
    DWRITE_FONT_STRETCH stretch;
    float skew;                      // degrees the speed digits lean
    float analogSize, digitalSize;   // speed digits
    float majorLen, majorW, majorA, minorLen, minorW, minorA;
    float outerOff, outerW, outerA;  // a ring along the ticks (width 0: none)
    float innerOff, innerW, innerA;  // a hairline inside the numbers
    float redOff, redW;              // the red zone's arc
    bool litArc;                     // the ring brightens up to the needle
    bool sweepRibbon;                // translucent power-band ribbon behind the needle
    bool cyberBrackets;              // chamfered corner brackets & segmented tech arc
    bool wedgeTicks;                 // progressive ticks that grow thicker toward redline
    bool minimalTicks;               // clean hypercar dial: major markers only
    bool backlitGlow;                // Midnight (NFS Underground) glowing floating dial + blue LCD
    bool speedUnderline;             // glowing accent underline under speed digits
    int segGroup;                    // RPM bar segments per group (0: one run)
    BarStyle barStyle;
    BadgeStyle badgeStyle;
    ShiftStyle shiftStyle;
    float digitalGhost;              // leading-zero opacity in digital mode (0: hidden)
};

const Look kLooks[ThemeCount] = {
    // 0: Gran Turismo — GT7 broadcast precision: luminous sweep ribbon, 7-LED shift strip, power-band bar.
    {L"Bahnschrift", DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STRETCH_SEMI_CONDENSED, 6, 98, 122,
     13, 2.2f, .95f, 6, 1.1f, .44f, 4, 1.8f, .34f, -20, 1.0f, .16f, 4, 3.2f,
     true, true, false, false, false, false, false, 0, BarPowerBand, BadgeMotorsport, ShiftLeds7, .22f},

    // 1: Cyber — Kiroshi / futuristic HUD: chamfered brackets, hex gear housing, chevron RPM bar, cyan-accent glow.
    {L"Bahnschrift", DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STRETCH_CONDENSED, 12, 100, 124,
     13, 2.4f, .95f, 5, 1.1f, .40f, 6, 1.8f, .32f, -18, 1.0f, .18f, 6, 2.8f,
     true, false, true, false, false, false, false, 5, BarChevron, BadgeHex, ShiftCyber5, .24f},

    // 2: Street — NFS underground street: progressive wedge ticks, heavy italic speed, escalating RPM ramp.
    {L"Bahnschrift", DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STRETCH_SEMI_CONDENSED, 14, 102, 128,
     16, 3.6f, .98f, 7, 1.3f, .42f, 6, 1.4f, .24f, 0, 0, 0, 7, 3.4f,
     true, false, false, true, false, false, true, 0, BarRamp, BadgeStreet, ShiftBarFlash, .18f},

    // 3: Minimal — McLaren/Porsche hypercar HUD: ultra-clean open arc, major-only ticks, hollow gear ring, sleek bar.
    {L"Segoe UI", DWRITE_FONT_WEIGHT_EXTRA_LIGHT, DWRITE_FONT_STRETCH_NORMAL, 7, 106, 130,
     9, 1.6f, .88f, 0, 0, 0, 0, 2.0f, .26f, 0, 0, 0, 0, 2.8f,
     true, false, false, false, true, false, false, 0, BarContinuous, BadgeHollow, ShiftHalo, 0.f},

    // 4: Midnight — NFS Underground backlit glow: pure floating ice-blue & crimson dial, neon red needle, glowing backlit digits.
    {L"Bahnschrift", DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_FONT_STRETCH_SEMI_CONDENSED, 0, 56, 122,
     15, 3.0f, .98f, 7, 1.4f, .55f, 0, 0, 0, 0, 0, 0, 0, 0,
     false, false, false, false, false, true, false, 0, BarBacklit, BadgeMidnight, ShiftHalo, .18f},
};

constexpr unsigned kWhite = 0xF2F2F5, kPink = 0xFF2D7A, kTeal = 0x1D2B33, kMaroon = 0x3D1B2B, kSilver = 0xC9CBD3;
constexpr unsigned kCyan = 0x36E2FF, kIceBlue = 0x5CC8FF, kAmber = 0xFFB830, kEmerald = 0x2EE88A, kCrimson = 0xFF2842;

// ---- what the dial shows, derived from a State -------------------------------------------------------------------------
struct Scale {
    bool rpm;
    float max;       // the dial's top value (rpm or speed)
    int labels;      // numbered marks after zero
    float redFrom;   // fraction where the red zone starts (1: none)
    float value;     // fraction the needle wants
};
Scale scaleOf(const State& s) {
    Scale k{};
    k.rpm = s.hasRpm;
    if (k.rpm) {
        const float limit = (std::max)(s.limitRpm, 3000.f);
        k.max = std::ceil((limit + 200) / 1000) * 1000;
        k.labels = std::clamp(int(k.max / 1000), 3, 20);
        k.redFrom = unit(std::min(s.redlineRpm, limit) / k.max);
        k.value = unit(s.rpm / k.max);
    } else {
        const float top = (std::max)(s.topSpeed, 60.f);
        const float step = top > 300 ? 50.f : top > 150 ? 30.f : 20.f;
        k.labels = std::clamp(int(std::ceil(top / step)), 3, 20);
        k.max = k.labels * step;
        k.redFrom = 1;
        k.value = unit(s.speed / k.max);
    }
    return k;
}

// ---- the animated values -----------------------------------------------------------------------------------------------
struct Motion {
    Spring needle, speed, entry, red, limiter, badge;
    Spring gx, gy, nosBar, fuelBar, blinkVisL, blinkVisR;
    Spring fPitch, fRoll, fAlt, fVs, fDriftX, fDriftY;
    std::array<Spring, 3> roll{}, sig{};
    std::array<float, kSegs> seg{};
    float peak = 0, peakAge = 9;
    int gear = 0, oldGear = 0, shiftDir = 1;
    bool hadGear = false, wasPerfectShift = false, wasBlink = false;
    float shiftAge = 9, ignAge = 9, prevRpmFrac = 0;
    bool wasShown = false;
    double t = 0, blinkStart = 0;

    void settle(const State& s) {
        const auto k = scaleOf(s);
        needle.reset(k.value);
        speed.reset(s.speed);
        const int v = std::clamp(int(std::lround(std::max(0.f, s.speed))), 0, 999);
        for (int p = 0, d = 1; p < 3; ++p, d *= 10) {
            roll[p].reset(float((v / d) % 10));
            sig[p].reset(p == 0 || v >= d ? 1.f : 0.f);
        }
        red.reset(k.rpm && s.rpm >= s.redlineRpm ? 1.f : 0.f);
        badge.reset(s.hasGear ? 1.f : 0.f);
        limiter.reset(k.rpm && s.rpm >= s.limitRpm * .985f ? 1.f : 0.f);
        entry.reset(s.show ? 1.f : 0.f);
        gx.reset(s.gforceScale > .01f ? std::clamp(-s.latG * 7.5f * s.gforceScale, -22.f, 22.f) : 0.f);
        gy.reset(s.gforceScale > .01f ? std::clamp(s.lonG * 6.5f * s.gforceScale, -18.f, 18.f) : 0.f);
        nosBar.reset(unit(s.nos));
        fuelBar.reset(unit(s.fuel));
        blinkVisL.reset(s.blinkLeft ? 1.f : 0.f);
        blinkVisR.reset(s.blinkRight ? 1.f : 0.f);
        fPitch.reset(s.pitchDeg); fRoll.reset(s.rollDeg);
        fAlt.reset(s.altVal); fVs.reset(s.vsVal);
        fDriftX.reset(s.driftX); fDriftY.reset(s.driftY);
        wasBlink = s.blinkLeft || s.blinkRight;
        blinkStart = t;
        for (int i = 0; i < kSegs; ++i) seg[i] = unit(k.value * kSegs - i);
        peak = k.value * kSegs; peakAge = 9;
        gear = oldGear = s.gear; hadGear = s.hasGear; shiftAge = 9; ignAge = 9; wasShown = s.show;
        wasPerfectShift = false;
        prevRpmFrac = k.rpm ? unit(s.rpm / std::max(s.limitRpm, 1000.f)) : 0.f;
    }

    void step(const State& s, double dt) {
        t += dt;
        const float fdt = float(dt);
        const auto k = scaleOf(s);
        if (s.show && !wasShown && entry.x < .05f && s.sweep) { ignAge = 0; needle.reset(0); }
        wasShown = s.show;
        ignAge += fdt;
        entry.target = s.show ? 1.f : 0.f;
        entry.step(dt, 230, 27);

        float want = k.value;
        if (ignAge < 1.25f) {
            if (ignAge < .5f) want = easeInOut(ignAge / .5f);
            else if (ignAge < .62f) want = 1;
            else want = mix(1, k.value, easeInOut((ignAge - .62f) / .63f));
            needle.reset(want);
        } else {
            needle.target = want;
            needle.step(dt, 210, 19);
        }
        limiter.target = k.rpm && s.rpm >= s.limitRpm * .985f ? 1.f : 0.f;
        limiter.step(dt, 300, 30);
        red.target = k.rpm ? (s.rpm >= s.redlineRpm ? 1.f : 0.f) : (k.value > .92f ? 1.f : 0.f);
        red.step(dt, 170, 22);
        badge.target = s.hasGear ? 1.f : 0.f;
        badge.step(dt, 200, 26);

        // G-force physical inertia sway (scaled by user's G-Force Strength slider)
        gx.target = s.gforceScale > .01f ? std::clamp(-s.latG * 7.5f * s.gforceScale, -22.f, 22.f) : 0.f;
        gy.target = s.gforceScale > .01f ? std::clamp(s.lonG * 6.5f * s.gforceScale, -18.f, 18.f) : 0.f;
        gx.step(dt, 120, 16);
        gy.step(dt, 120, 16);

        nosBar.target = unit(s.nos);
        nosBar.step(dt, 180, 24);
        fuelBar.target = unit(s.fuel);
        fuelBar.step(dt, 90, 18);

        const bool anyBlink = s.blinkLeft || s.blinkRight;
        if (anyBlink && !wasBlink) blinkStart = t;
        wasBlink = anyBlink;
        blinkVisL.target = s.blinkLeft ? 1.f : 0.f;
        blinkVisR.target = s.blinkRight ? 1.f : 0.f;
        blinkVisL.step(dt, 360, 36);
        blinkVisR.step(dt, 360, 36);

        if (s.flightHud) {
            fPitch.target = s.pitchDeg; fPitch.step(dt, 180, 24);
            fRoll.target = s.rollDeg; fRoll.step(dt, 180, 24);
            fAlt.target = s.altVal; fAlt.step(dt, 120, 20);
            fVs.target = s.vsVal; fVs.step(dt, 120, 20);
            fDriftX.target = s.driftX; fDriftX.step(dt, 140, 22);
            fDriftY.target = s.driftY; fDriftY.step(dt, 140, 22);
        }

        speed.target = std::max(0.f, s.speed);
        speed.step(dt, 95, 19);
        const int v = std::clamp(int(std::lround(speed.x)), 0, 999);
        for (int p = 0, d = 1; p < 3; ++p, d *= 10) {
            const int digit = (v / d) % 10;
            const int now = ((int(std::lround(roll[p].target)) % 10) + 10) % 10;
            int delta = ((digit - now) % 10 + 10) % 10;
            if (delta > 5) delta -= 10;
            roll[p].target += float(delta);
            if (p == 0) roll[p].reset(roll[p].target);
            else roll[p].step(dt, 900, 58);
            if (!roll[p].active() && (roll[p].x < 0.f || roll[p].x >= 10.f)) {
                const float wrapped = float(((int(std::lround(roll[p].x)) % 10) + 10) % 10);
                roll[p].reset(wrapped);
            }
            sig[p].target = p == 0 || v >= d ? 1.f : 0.f;
            sig[p].step(dt, 190, 26);
        }

        if (s.hasGear && (!hadGear || s.gear != gear)) {
            if (hadGear) {
                oldGear = gear;
                shiftDir = s.gear > gear ? 1 : -1;
                // Optimal upshift window: 87%..97% of rev limiter -> emerald green perfect-shift flash!
                wasPerfectShift = s.perfectShift && k.rpm && shiftDir > 0 && gear >= 1 && prevRpmFrac >= .87f && prevRpmFrac <= .975f;
                shiftAge = 0;
            }
            gear = s.gear;
        }
        prevRpmFrac = k.rpm ? unit(s.rpm / std::max(s.limitRpm, 1000.f)) : 0.f;
        hadGear = s.hasGear;
        shiftAge += fdt;

        const float fill = needle.x * kSegs;
        for (int i = 0; i < kSegs; ++i) seg[i] = std::max(unit(fill - i), seg[i] - fdt * 5.5f);
        if (fill >= peak) { peak = fill; peakAge = 0; }
        else if ((peakAge += fdt) > .55f) peak = std::max(fill, peak - fdt * 26);
    }

    bool busy(const State& s) const {
        if (entry.active() || needle.active() || speed.active() || red.active() || limiter.active() || badge.active() ||
            gx.active() || gy.active() || nosBar.active() || fuelBar.active() || blinkVisL.active() || blinkVisR.active() ||
            (s.flightHud && (fPitch.active() || fRoll.active() || fAlt.active() || fVs.active() || fDriftX.active() || fDriftY.active()))) return true;
        for (int p = 0; p < 3; ++p) if (roll[p].active() || sig[p].active()) return true;
        if (shiftAge < 1.2f || ignAge < 1.4f || limiter.x > 0) return true;
        if (s.show && (s.nosActive || s.blinkLeft || s.blinkRight || s.engineHealth < .40f || (s.showFuel && s.fuel < .15f))) return true;
        const float fill = needle.x * kSegs;
        for (int i = 0; i < kSegs; ++i) if (seg[i] > unit(fill - i) + .001f) return true;
        if (peak > fill + .01f) return true;
        return s.show && entry.x < 1;
    }
    float shown() const { return unit(entry.x); }
    float needleNow() const { return needle.x + limiter.x * .0065f * float(std::sin(t * 61) + .5 * std::sin(t * 97)); }
};

// ---- drawing -----------------------------------------------------------------------------------------------------------
struct Text { ComPtr<IDWriteTextLayout> layout; float w = 0, h = 0, top = 0; };

struct ArcKey {
    float cx, cy, r, a0, a1;
    bool matches(float x, float y, float rad, float s0, float s1) const {
        return std::abs(cx - x) < .05f && std::abs(cy - y) < .05f && std::abs(r - rad) < .05f &&
               std::abs(a0 - s0) < .05f && std::abs(a1 - s1) < .05f;
    }
};

class Painter {
    ID2D1DeviceContext* dc = nullptr;
    ID2D1Factory1* factory = nullptr;
    IDWriteFactory* write = nullptr;
    ComPtr<ID2D1SolidColorBrush> ink;
    ComPtr<ID2D1RadialGradientBrush> shade, badgeGloss;
    ComPtr<ID2D1StrokeStyle> round, flat;

    ComPtr<ID2D1PathGeometry> unitSeg, chevronSeg, needleBlade, hexBadge;
    ComPtr<ID2D1PathGeometry> exactSegGeo;
    float exactSegW = -1, exactSegH = -1;
    int exactSegStyle = -1;

    struct CachedArc { ArcKey key{}; ComPtr<ID2D1PathGeometry> geo; };
    std::array<CachedArc, 16> arcCache{};
    size_t arcCacheNext = 0;

    std::array<ComPtr<IDWriteTextFormat>, ThemeCount> analogDigits, digitalDigits, gearFont;
    ComPtr<IDWriteTextFormat> dialNumbers, dialNumbersBold, label, tiny, micro;
    std::array<std::array<Text, 10>, ThemeCount> analogDigitText, digitalDigitText;
    std::array<std::array<Text, 15>, ThemeCount> gearText;
    std::array<Text, 4> unitText;
    std::array<Text, 21> rpmNumText, rpmNumBoldText;
    Text rpmLabelText, n2oText, ersText, fuelText, evText, pLampText, absLampText, vehBannerText, subBannerText;
    std::string vehBannerCached, subBannerCached;
    Text fHdgText, fSpdText, fAltText, fVsText;
    int fHdgVal = -1, fSpdVal = -1, fAltVal = -1, fVsVal = -99999;
    std::vector<Text> speedNumCache;
    int speedCacheLabels = -1;
    float speedCacheMax = -1;
    std::map<std::pair<IDWriteTextFormat*, std::wstring>, Text> captionTexts;

    D2D1_MATRIX_3X2_F base = Matrix3x2F::Identity();
    D2D1_MATRIX_3X2_F unswayedBase = Matrix3x2F::Identity();
    float alpha = 1;
    unsigned pink = kPink, maroon = kMaroon, pinkDim = 0x7A2045;

    ComPtr<IDWriteTextFormat> format(const wchar_t* family, DWRITE_FONT_WEIGHT w, DWRITE_FONT_STRETCH s, float size) {
        ComPtr<IDWriteTextFormat> f;
        check(write->CreateTextFormat(family, nullptr, w, DWRITE_FONT_STYLE_NORMAL, s, size, L"en-us", &f), "Create text format");
        f->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        return f;
    }
    Text makeText(IDWriteTextFormat* f, const std::wstring& s, float tracking = 0) {
        Text t;
        check(write->CreateTextLayout(s.c_str(), UINT32(s.size()), f, 4096, 512, &t.layout), "Create text layout");
        if (tracking) {
            ComPtr<IDWriteTextLayout1> l1;
            if (SUCCEEDED(t.layout.As(&l1))) l1->SetCharacterSpacing(0, tracking, 0, DWRITE_TEXT_RANGE{0, UINT32(s.size())});
        }
        DWRITE_TEXT_METRICS m{};
        t.layout->GetMetrics(&m);
        t.w = m.width; t.h = m.height;
        DWRITE_LINE_METRICS line{};
        UINT32 lines = 0;
        t.layout->GetLineMetrics(&line, 1, &lines);
        t.top = line.baseline;
        return t;
    }
    const Text& captionText(IDWriteTextFormat* f, const std::wstring& s, float tracking = 0) {
        auto key = std::make_pair(f, s + (tracking ? L"\x1" : L""));
        auto it = captionTexts.find(key);
        if (it != captionTexts.end()) return it->second;
        return captionTexts.emplace(key, makeText(f, s, tracking)).first->second;
    }
    const Text& gearGlyph(int theme, int g) const {
        const int idx = g < 0 ? 0 : g == 0 ? 1 : (g <= 12 ? g + 1 : 14);
        return gearText[theme][idx];
    }
    void ensureSpeedNumbers(int labels, float maxVal) {
        if (speedCacheLabels == labels && std::abs(speedCacheMax - maxVal) < .1f) return;
        speedNumCache.clear();
        speedNumCache.reserve(labels + 1);
        for (int n = 0; n <= labels; ++n) {
            const int v = int(std::lround(maxVal / labels * n));
            speedNumCache.push_back(makeText(dialNumbers.Get(), std::to_wstring(v)));
        }
        speedCacheLabels = labels;
        speedCacheMax = maxVal;
    }

    void setT(const D2D1_MATRIX_3X2_F& m) { dc->SetTransform(m * base); }
    void put(const Text& t, float x, float baseline, D2D1_COLOR_F c) {
        c.a *= alpha;
        if (c.a <= .003f) return;
        ink->SetColor(c);
        dc->DrawTextLayout(Point2F(x, baseline - t.top), t.layout.Get(), ink.Get(), D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
    }
    void putShadowed(const Text& t, float x, float baseline, D2D1_COLOR_F c, float dx = 0.f, float dy = 1.4f, float shadowA = .42f) {
        if (c.a * alpha <= .003f) return;
        put(t, x + dx, baseline + dy, ColorF(0x050608, c.a * shadowA));
        put(t, x, baseline, c);
    }
    void putCentred(const Text& t, float cx, float baseline, D2D1_COLOR_F c) { put(t, cx - t.w / 2, baseline, c); }
    void putCentredShadowed(const Text& t, float cx, float baseline, D2D1_COLOR_F c) {
        putShadowed(t, cx - t.w / 2, baseline, c, 0.f, 1.2f, .45f);
    }
    void line(D2D1_POINT_2F a, D2D1_POINT_2F b, float w, D2D1_COLOR_F c, bool rounded = false) {
        c.a *= alpha;
        if (c.a <= .003f) return;
        ink->SetColor(c);
        dc->DrawLine(a, b, ink.Get(), w, rounded ? round.Get() : flat.Get());
    }
    void disc(D2D1_POINT_2F p, float r, D2D1_COLOR_F c) {
        c.a *= alpha;
        if (c.a <= .003f) return;
        ink->SetColor(c);
        dc->FillEllipse(Ellipse(p, r, r), ink.Get());
    }
    void ring(D2D1_POINT_2F p, float r, float w, D2D1_COLOR_F c) {
        c.a *= alpha;
        if (c.a <= .003f) return;
        ink->SetColor(c);
        dc->DrawEllipse(Ellipse(p, r, r), ink.Get(), w);
    }
    static D2D1_POINT_2F at(D2D1_POINT_2F c, float r, float deg) {
        const float a = deg * pi / 180;
        return Point2F(c.x + r * std::cos(a), c.y - r * std::sin(a));
    }
    static float angleOf(float f) { return mix(A0, A1, f); }

    void cachedArc(D2D1_POINT_2F c, float r, float a0, float a1, float w, D2D1_COLOR_F col, bool rounded = true) {
        col.a *= alpha;
        if (col.a <= .003f || std::abs(a0 - a1) < .05f || r <= 0) return;
        ID2D1PathGeometry* geo = nullptr;
        for (auto& slot : arcCache) {
            if (slot.geo && slot.key.matches(c.x, c.y, r, a0, a1)) { geo = slot.geo.Get(); break; }
        }
        if (!geo) {
            ComPtr<ID2D1PathGeometry> g;
            ComPtr<ID2D1GeometrySink> sink;
            if (FAILED(factory->CreatePathGeometry(&g)) || FAILED(g->Open(&sink))) return;
            sink->BeginFigure(at(c, r, a0), D2D1_FIGURE_BEGIN_HOLLOW);
            float from = a0;
            const float dir = a1 < a0 ? -1.f : 1.f;
            while (std::abs(a1 - from) > .05f) {
                const float to = std::abs(a1 - from) > 170 ? from + dir * 170 : a1;
                sink->AddArc(ArcSegment(at(c, r, to), SizeF(r, r), 0,
                    dir < 0 ? D2D1_SWEEP_DIRECTION_CLOCKWISE : D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
                from = to;
            }
            sink->EndFigure(D2D1_FIGURE_END_OPEN);
            if (FAILED(sink->Close())) return;
            auto& slot = arcCache[arcCacheNext];
            arcCacheNext = (arcCacheNext + 1) % arcCache.size();
            slot.key = ArcKey{c.x, c.y, r, a0, a1};
            slot.geo = g;
            geo = g.Get();
        }
        ink->SetColor(col);
        dc->DrawGeometry(geo, ink.Get(), w, rounded ? round.Get() : flat.Get());
    }

    void ensureExactSeg(float segW, float segH, int style) {
        if (exactSegGeo && exactSegStyle == style && std::abs(exactSegW - segW) < .01f && std::abs(exactSegH - segH) < .01f) return;
        exactSegGeo.Reset();
        if (FAILED(factory->CreatePathGeometry(&exactSegGeo))) return;
        ComPtr<ID2D1GeometrySink> sink;
        if (FAILED(exactSegGeo->Open(&sink))) { exactSegGeo.Reset(); return; }
        if (style == BarChevron) {
            sink->BeginFigure(Point2F(.25f * segW, 0.f), D2D1_FIGURE_BEGIN_FILLED);
            sink->AddLine(Point2F(1.15f * segW, 0.f));
            sink->AddLine(Point2F(1.38f * segW, .5f * segH));
            sink->AddLine(Point2F(1.f * segW, segH));
            sink->AddLine(Point2F(.05f * segW, segH));
            sink->AddLine(Point2F(.35f * segW, .5f * segH));
        } else {
            const float sl = .35f * segW;
            sink->BeginFigure(Point2F(sl, 0.f), D2D1_FIGURE_BEGIN_FILLED);
            sink->AddLine(Point2F(segW + sl, 0.f));
            sink->AddLine(Point2F(segW, segH));
            sink->AddLine(Point2F(0.f, segH));
        }
        sink->EndFigure(D2D1_FIGURE_END_CLOSED);
        if (FAILED(sink->Close())) { exactSegGeo.Reset(); return; }
        exactSegW = segW; exactSegH = segH; exactSegStyle = style;
    }

    void fastArc(D2D1_POINT_2F c, float r, float a0, float a1, float w, D2D1_COLOR_F col, bool rounded = false) {
        col.a *= alpha;
        const float span = std::abs(a1 - a0);
        if (col.a <= .003f || span < .05f || r <= 0) return;
        const int steps = (std::max)(2, int(std::ceil(span / 6.f)));
        ink->SetColor(col);
        ID2D1StrokeStyle* st = rounded ? round.Get() : flat.Get();
        D2D1_POINT_2F prev = at(c, r, a0);
        for (int i = 1; i <= steps; ++i) {
            const D2D1_POINT_2F next = at(c, r, mix(a0, a1, float(i) / steps));
            dc->DrawLine(prev, next, ink.Get(), w, st);
            prev = next;
        }
    }

    void vignette(D2D1_POINT_2F c, float rx, float ry, float strength) {
        if (!shade) return;
        // Anchor vignette to un-swayed overlay center so extreme G-Force Strength (250%) never clips it at the window edge
        dc->SetTransform(unswayedBase);
        shade->SetCenter(c);
        shade->SetRadiusX(rx);
        shade->SetRadiusY(ry);
        shade->SetOpacity(strength * alpha);
        dc->FillEllipse(Ellipse(c, rx, ry), shade.Get());
        dc->SetTransform(base);
    }
    void drawBadgeGloss(D2D1_POINT_2F c, float r, float strength = .30f) {
        if (!badgeGloss) return;
        badgeGloss->SetCenter(Point2F(c.x - r * .28f, c.y - r * .34f));
        badgeGloss->SetGradientOriginOffset(Point2F(0, 0));
        badgeGloss->SetRadiusX(r * 1.15f);
        badgeGloss->SetRadiusY(r * 1.15f);
        badgeGloss->SetOpacity(strength * alpha);
        dc->FillEllipse(Ellipse(c, r * .94f, r * .94f), badgeGloss.Get());
    }
    void softGlow(D2D1_POINT_2F c, float r, unsigned rgb, float strength) {
        if (strength * alpha <= .003f) return;
        // Two concentric soft feathered discs for smooth volumetric light bleed (zero allocations)
        disc(c, r, rgba(rgb, strength * .38f));
        disc(c, r * .58f, rgba(rgb, strength * .62f));
    }

    // ---- progressive procedural shattered glass cracks overlay inside the gear badge (scales with vehicle damage) ----
    void drawGlassCracks(D2D1_POINT_2F c, float r, float severity) {
        if (severity <= .05f) return;
        const float a = unit(severity);
        const float lim = r * .95f;
        auto clampIn = [&](D2D1_POINT_2F p) {
            const float dx = p.x - c.x, dy = p.y - c.y;
            const float d = std::hypot(dx, dy);
            if (d > lim && d > .001f) return Point2F(c.x + dx / d * lim, c.y + dy / d * lim);
            return p;
        };
        auto crackSeg = [&](D2D1_POINT_2F p0, D2D1_POINT_2F p1, float w, float bright) {
            line(p0, p1, w * 1.45f, rgba(0x06080C, .68f * bright));
            line(Point2F(p0.x + .55f, p0.y - .45f), Point2F(p1.x + .55f, p1.y - .45f), w, rgba(0xF0F8FF, .92f * bright));
        };

        // Primary impact point (lower-right of the glass)
        const D2D1_POINT_2F hit = Point2F(c.x + r * .34f, c.y + r * .30f);
        const float angles[] = {138.f, 178.f, 218.f, 96.f, 48.f, 268.f, 322.f, 158.f, 118.f};
        const int rays = a < .35f ? 4 : (a < .68f ? 7 : 9);
        D2D1_POINT_2F innerRing[9]{};
        D2D1_POINT_2F outerRing[9]{};
        for (int i = 0; i < rays; ++i) {
            const float ang = angles[i] * pi / 180.f;
            const float span = (i % 2 == 0 ? 1.55f : 1.18f) * mix(.62f, 1.15f, a);
            const float len = r * span;
            const float kink = (i % 2 == 0 ? .13f : -.11f);
            const D2D1_POINT_2F p1 = clampIn(Point2F(hit.x + std::cos(ang + kink) * len * .34f, hit.y - std::sin(ang + kink) * len * .34f));
            const D2D1_POINT_2F p2 = clampIn(Point2F(hit.x + std::cos(ang - kink * .6f) * len * .68f, hit.y - std::sin(ang - kink * .6f) * len * .68f));
            const D2D1_POINT_2F p3 = clampIn(Point2F(hit.x + std::cos(ang) * len, hit.y - std::sin(ang) * len));
            innerRing[i] = p1;
            outerRing[i] = p2;
            const float vis = mix(.55f, 1.f, a);
            crackSeg(hit, p1, 1.05f, vis);
            crackSeg(p1, p2, .88f, vis * .92f);
            crackSeg(p2, p3, .70f, vis * .80f);
            // Forked splinter off major rays at moderate/heavy damage
            if (a > .38f && i < 6) {
                const float fAng = ang + (i % 2 == 0 ? .36f : -.34f);
                const D2D1_POINT_2F forkEnd = clampIn(Point2F(p1.x + std::cos(fAng) * r * .52f, p1.y - std::sin(fAng) * r * .52f));
                crackSeg(p1, forkEnd, .62f, vis * .75f);
            }
        }
        // Concentric spiderweb fracture rings at moderate (1 ring) and heavy (2 rings) damage
        if (a > .36f) {
            const float webA = unit((a - .36f) / .35f);
            const int ringOrder[] = {0, 7, 1, 2, 5, 6, 4, 3, 8};
            for (int k = 1; k < rays; ++k) {
                const int i0 = ringOrder[k - 1], i1 = ringOrder[k];
                if (i0 < rays && i1 < rays) crackSeg(innerRing[i0], innerRing[i1], .68f, webA * .78f);
            }
        }
        if (a > .68f) {
            const float web2A = unit((a - .68f) / .32f);
            for (int i = 1; i < rays; ++i) {
                crackSeg(outerRing[i - 1], outerRing[i], .58f, web2A * .68f);
            }
            // Secondary upper-left corner shatter cluster on severe damage
            const D2D1_POINT_2F hit2 = Point2F(c.x - r * .46f, c.y - r * .36f);
            const float secAng[] = {-28.f, 18.f, -72.f, 140.f};
            for (int j = 0; j < 4; ++j) {
                const float sa = secAng[j] * pi / 180.f;
                const D2D1_POINT_2F sp1 = clampIn(Point2F(hit2.x + std::cos(sa) * r * .45f, hit2.y - std::sin(sa) * r * .45f));
                const D2D1_POINT_2F sp2 = clampIn(Point2F(hit2.x + std::cos(sa + .12f) * r * .88f, hit2.y - std::sin(sa + .12f) * r * .88f));
                crackSeg(hit2, sp1, .82f, web2A * .85f);
                crackSeg(sp1, sp2, .62f, web2A * .68f);
            }
            disc(hit2, 1.5f, rgba(0xFFFFFF, .82f * web2A));
        }
        // Bright impact star core
        disc(hit, 2.2f, rgba(0xFFFFFF, .92f * a));
        disc(hit, 4.2f, rgba(0xDCEFFF, .24f * a));
    }

    void drawVehicleBanner(const State& s, float cx, float y) {
        if (s.vehicleNameAlpha <= .01f || !s.vehicleName[0]) return;
        if (vehBannerCached != s.vehicleName) {
            vehBannerCached = s.vehicleName;
            std::wstring ws;
            ws.reserve(vehBannerCached.size());
            for (unsigned char ch : vehBannerCached) ws.push_back(wchar_t(ch >= 'a' && ch <= 'z' ? ch - 32 : ch));
            vehBannerText = makeText(tiny.Get(), ws, 1.6f);
        }
        if (vehBannerText.layout) {
            putCentred(vehBannerText, cx, y, rgba(s.isElectric ? kEmerald : kWhite, .84f * unit(s.vehicleNameAlpha)));
        }
    }

    void drawSubBanner(const State& s, float cx, float y) {
        if (s.subBannerAlpha <= .01f || !s.subBanner[0]) return;
        if (subBannerCached != s.subBanner) {
            subBannerCached = s.subBanner;
            std::wstring ws;
            ws.reserve(subBannerCached.size());
            for (unsigned char ch : subBannerCached) ws.push_back(wchar_t(ch));
            subBannerText = makeText(micro.Get(), ws, 1.2f);
        }
        if (subBannerText.layout) {
            const float a = unit(s.subBannerAlpha);
            const unsigned col = s.subBannerAccent ? kEmerald : kIceBlue;
            const float padX = 8.f, bw = subBannerText.w + padX * 2.f, bh = 16.f;
            ink->SetColor(rgba(0x090C11, .68f * a * alpha));
            dc->FillRoundedRectangle(RoundedRect(RectF(cx - bw * .5f, y - bh * .5f, cx + bw * .5f, y + bh * .5f), 4.f, 4.f), ink.Get());
            ink->SetColor(rgba(col, .52f * a * alpha));
            dc->DrawRoundedRectangle(RoundedRect(RectF(cx - bw * .5f, y - bh * .5f, cx + bw * .5f, y + bh * .5f), 4.f, 4.f), ink.Get(), 1.0f);
            putCentred(subBannerText, cx, y + 3.2f, rgba(s.subBannerAccent ? 0xD8FFE9 : 0xE6F6FF, .96f * a));
        }
    }

    // ---- Green turn-signal arrows (<- ->) cleanly synced to the vehicle's live indicator state ----
    void drawTurnSignals(const State& s, const Motion& m, float cx, float y, float spread) {
        (void)s;
        const float visL = unit(m.blinkVisL.x);
        const float visR = unit(m.blinkVisR.x);
        if (visL <= .01f && visR <= .01f) return;
        // Adaptive cadence: stays 100% bright for the first 0.55s (so if _GET_LIGHTS_STATE pulses with the car's
        // hardware flasher, the arrow follows the bulbs in exact lockstep with zero mid-flash stutter). If held
        // continuously ON (> 0.55s), pulses cleanly between bright (1.0) and dark (0.04) every 0.72s.
        const double held = std::max(0.0, m.t - m.blinkStart);
        float pulse = 1.f;
        if (held > .55) {
            const double phase = std::fmod(held - .55, .72);
            pulse = phase < .32 ? float(std::max(0.0, 1.0 - phase / .08))
                  : (phase < .40 ? float((phase - .32) / .08) : 1.f);
        }
        const float flashA = .04f + .96f * pulse;
        auto drawArrow = [&](float x, float dir, float vis) {
            if (vis <= .01f) return;
            const unsigned col = kEmerald;
            const D2D1_POINT_2F tip = Point2F(x + dir * 10.f, y);
            const D2D1_POINT_2F top = Point2F(x + dir * 1.5f, y - 5.5f);
            const D2D1_POINT_2F bot = Point2F(x + dir * 1.5f, y + 5.5f);
            const D2D1_POINT_2F tail = Point2F(x - dir * 8.f, y);
            const float lit = pulse * vis;
            if (lit > .08f) {
                softGlow(Point2F(x + dir * 2.f, y), 13.f, col, .26f * lit);
                line(tail, tip, 4.4f, rgba(col, .26f * lit), true);
            }
            const D2D1_COLOR_F c = rgba(col, flashA * vis * .98f);
            line(tail, Point2F(x + dir * 7.5f, y), 2.4f, c, true);
            line(top, tip, 2.2f, c, true);
            line(bot, tip, 2.2f, c, true);
        };
        drawArrow(cx - spread, -1.f, visL);
        drawArrow(cx + spread, +1.f, visR);
    }

    // ---- Enlarged BeamNG-style circular dashboard lamps (dynamically reflows & respects lampsScale) ----
    // alignRight = false: centered on anchorX; alignRight = true: right edge of last lamp flush with anchorX.
    void drawDashLamps(const State& s, const Motion& m, float anchorX, float y, bool alignRight = false) {
        if (!s.assists && s.engineHealth >= .85f) return;
        const bool showEng = s.engineHealth < .85f;
        const int count = (s.assists ? 4 : 0) + (showEng ? 1 : 0);
        const float ls = s.lampsScale;
        const float r = 11.8f, step = 28.5f;
        const float span = (count - 1) * step;
        const D2D1_MATRIX_3X2_F savedBase = base;
        if (std::abs(ls - 1.f) > .005f) {
            base = Matrix3x2F::Scale(ls, ls, Point2F(anchorX, y)) * base;
            setT(Matrix3x2F::Identity());
        }
        float x = alignRight ? (anchorX - r - span) : (anchorX - span * .5f);

        auto drawLampShell = [&](float lx, bool on, unsigned onCol, float pulseA = 1.f) {
            const D2D1_POINT_2F p = Point2F(lx, y);
            disc(p, r, rgba(0x0B0D11, on ? .86f : .48f));
            if (on) {
                softGlow(p, r + 4.5f, onCol, .20f * pulseA);
                ring(p, r, 1.45f, rgba(onCol, .95f * pulseA));
            } else {
                ring(p, r, 1.0f, rgba(kWhite, .20f));
            }
        };

        if (s.assists) {
            // 1. (P) Handbrake / Parking Brake — bold P flanked by curved brake-shoe arcs
            {
                const bool on = s.handbrake;
                const unsigned col = kCrimson;
                const D2D1_POINT_2F p = Point2F(x, y);
                drawLampShell(x, on, col);
                const D2D1_COLOR_F ic = rgba(on ? col : kWhite, on ? .98f : .34f);
                fastArc(p, r * .68f, 140.f, 220.f, 1.4f, ic, true);
                fastArc(p, r * .68f, 40.f, -40.f, 1.4f, ic, true);
                putCentred(pLampText, x, y + pLampText.top * .36f, ic);
                x += step;
            }
            // 2. (ABS) Brake indicator — crisp ABS flanked by brake-shoe arcs
            {
                const bool on = s.abs;
                const unsigned col = kAmber;
                const D2D1_POINT_2F p = Point2F(x, y);
                drawLampShell(x, on, col);
                const D2D1_COLOR_F ic = rgba(on ? col : kWhite, on ? .98f : .34f);
                fastArc(p, r * .76f, 145.f, 215.f, 1.25f, ic, true);
                fastArc(p, r * .76f, 35.f, -35.f, 1.25f, ic, true);
                putCentred(absLampText, x, y + absLampText.top * .36f, ic);
                x += step;
            }
            // 3. Car-skidding / Wheelspin / Slip — bold car silhouette + wavy skid tracks
            {
                const bool on = s.tcs;
                const unsigned col = kAmber;
                drawLampShell(x, on, col);
                const D2D1_COLOR_F ic = rgba(on ? col : kWhite, on ? .98f : .34f);
                // Car body & roof
                line(Point2F(x - 5.2f, y - 1.5f), Point2F(x + 5.2f, y - 1.5f), 2.0f, ic, true);
                line(Point2F(x - 3.2f, y - 4.8f), Point2F(x + 3.2f, y - 4.8f), 1.5f, ic, true);
                line(Point2F(x - 4.8f, y - 1.5f), Point2F(x - 3.0f, y - 4.8f), 1.3f, ic, true);
                line(Point2F(x + 4.8f, y - 1.5f), Point2F(x + 3.0f, y - 4.8f), 1.3f, ic, true);
                // Bold wavy tire skid tracks
                line(Point2F(x - 3.4f, y + .8f), Point2F(x - 5.0f, y + 3.6f), 1.35f, ic, true);
                line(Point2F(x - 5.0f, y + 3.6f), Point2F(x - 3.0f, y + 6.2f), 1.35f, ic, true);
                line(Point2F(x + 3.4f, y + .8f), Point2F(x + 1.8f, y + 3.6f), 1.35f, ic, true);
                line(Point2F(x + 1.8f, y + 3.6f), Point2F(x + 3.8f, y + 6.2f), 1.35f, ic, true);
                x += step;
            }
            // 4. Off-road indicator — unmistakable vector mountain/terrain peaks + ground line
            {
                const bool on = s.offroad;
                const unsigned col = 0xFF9138;
                drawLampShell(x, on, col);
                const D2D1_COLOR_F ic = rgba(on ? col : kWhite, on ? .98f : .34f);
                // Left peak + taller right peak + rocky base
                line(Point2F(x - 6.2f, y + 3.8f), Point2F(x - 2.4f, y - 2.6f), 1.5f, ic, true);
                line(Point2F(x - 2.4f, y - 2.6f), Point2F(x + .4f, y + 1.4f), 1.5f, ic, true);
                line(Point2F(x - .6f, y + .4f), Point2F(x + 2.6f, y - 4.6f), 1.5f, ic, true);
                line(Point2F(x + 2.6f, y - 4.6f), Point2F(x + 6.2f, y + 3.8f), 1.5f, ic, true);
                line(Point2F(x - 6.2f, y + 3.8f), Point2F(x + 6.2f, y + 3.8f), 1.4f, ic, true);
                x += step;
            }
        }
        // 5. Check-Engine warning — classic automotive engine block silhouette (amber < 85%, pulsing red < 40%)
        if (showEng) {
            const bool crit = s.engineHealth < .40f;
            const float blink = crit ? (.45f + .55f * (std::sin(float(m.t) * 14.f) > 0 ? 1.f : 0.f)) : 1.f;
            const unsigned col = crit ? kCrimson : kAmber;
            drawLampShell(x, true, col, blink);
            const D2D1_COLOR_F ic = rgba(col, .98f * blink);
            // Engine block outline: top cap + main body + rear exhaust stub + front fan stub
            line(Point2F(x - 2.6f, y - 4.6f), Point2F(x + 2.2f, y - 4.6f), 1.4f, ic, true);
            line(Point2F(x - .2f, y - 4.6f), Point2F(x - .2f, y - 2.8f), 1.4f, ic, true);
            line(Point2F(x - 4.2f, y - 2.8f), Point2F(x + 3.2f, y - 2.8f), 1.5f, ic, true);
            line(Point2F(x - 4.2f, y - 2.8f), Point2F(x - 4.2f, y + 3.4f), 1.5f, ic, true);
            line(Point2F(x - 4.2f, y + 3.4f), Point2F(x + 3.8f, y + 3.4f), 1.5f, ic, true);
            line(Point2F(x + 3.2f, y - 2.8f), Point2F(x + 5.2f, y - 1.0f), 1.5f, ic, true);
            line(Point2F(x + 5.2f, y - 1.0f), Point2F(x + 5.2f, y + 2.2f), 1.5f, ic, true);
            line(Point2F(x + 5.2f, y + 2.2f), Point2F(x + 3.8f, y + 3.4f), 1.5f, ic, true);
            line(Point2F(x - 6.0f, y - 1.6f), Point2F(x - 6.0f, y + 2.2f), 1.5f, ic, true);
            line(Point2F(x - 6.0f, y + .3f), Point2F(x - 4.2f, y + .3f), 1.4f, ic, true);
        }
        if (std::abs(ls - 1.f) > .005f) {
            base = savedBase;
            setT(Matrix3x2F::Identity());
        }
    }

    // ---- Dual horizontal Fuel/EV PWR + N2O/ERS bar strip (auto-reflows when either is off, glows & blinks!) ----
    void drawAuxBars(const State& s, const Motion& m, float x0, float y, float totalW, bool anchorLeft = false) {
        if (!s.showFuel && !s.showNos) return;
        const float gs = s.gaugesScale;
        const D2D1_MATRIX_3X2_F savedBase = base;
        if (std::abs(gs - 1.f) > .005f) {
            base = Matrix3x2F::Scale(gs, gs, Point2F(anchorLeft ? x0 : (x0 + totalW * .5f), y)) * base;
            setT(Matrix3x2F::Identity());
        }
        const bool both = s.showFuel && s.showNos;
        const float gap = both ? 16.f : 0.f;
        const float halfW = both ? (totalW - gap) * .5f : totalW;
        const float bh = 4.2f;

        // 1. Fuel / EV Power bar (glows & blinks when < 15%!)
        if (s.showFuel) {
            const float lvl = unit(m.fuelBar.x);
            const bool ev = s.isElectric;
            const bool low = lvl < .15f;
            const float blink = low ? (.35f + .65f * (.5f + .5f * float(std::sin(m.t * 10.5)))) : 1.f;
            const unsigned fillCol = low ? (lvl < .08f ? kCrimson : kAmber) : (ev ? kEmerald : kWhite);
            const auto& lbl = ev ? evText : fuelText;
            put(lbl, x0, y + 2.6f, rgba(fillCol, (low ? .98f * blink : (ev ? .94f : .58f))));
            const float bx = x0 + lbl.w + 7.f;
            const float bw = std::max(36.f, halfW - lbl.w - 7.f);
            ink->SetColor(rgba(kWhite, .14f * alpha));
            dc->FillRoundedRectangle(RoundedRect(RectF(bx, y - 2.f, bx + bw, y - 2.f + bh), 2.f, 2.f), ink.Get());
            if (lvl > .01f) {
                const float fw = bw * lvl;
                if (low || ev) {
                    const float glowA = low ? (.34f * blink) : .20f;
                    ink->SetColor(rgba(fillCol, glowA * alpha));
                    dc->FillRoundedRectangle(RoundedRect(RectF(bx - 2.f, y - 4.5f, bx + fw + 2.f, y + bh + .5f), 4.f, 4.f), ink.Get());
                }
                ink->SetColor(rgba(fillCol, (low ? .98f * blink : (ev ? .96f : .82f)) * alpha));
                dc->FillRoundedRectangle(RoundedRect(RectF(bx, y - 2.f, bx + fw, y - 2.f + bh), 2.f, 2.f), ink.Get());
            }
        }

        // 2. N2O / ERS Boost bar beside Fuel (glows brightly & pulses at the draining tip when activated!)
        if (s.showNos) {
            const float nx0 = both ? (x0 + halfW + gap) : x0;
            const float lvl = unit(m.nosBar.x);
            const bool ev = s.isElectric;
            const bool active = s.nosActive;
            const float pulse = active ? (.78f + .22f * float(std::sin(m.t * 26.0))) : 1.f;
            const unsigned baseCol = ev ? kEmerald : kIceBlue;
            const unsigned activeCol = ev ? 0x72FFBC : kCyan;
            const unsigned col = active ? activeCol : baseCol;
            const auto& lbl = ev ? ersText : n2oText;
            put(lbl, nx0, y + 2.6f, rgba(col, active ? 1.f * pulse : .72f));
            const float bx = nx0 + lbl.w + 7.f;
            const float bw = std::max(36.f, halfW - lbl.w - 7.f);
            ink->SetColor(rgba(kWhite, .14f * alpha));
            dc->FillRoundedRectangle(RoundedRect(RectF(bx, y - 2.f, bx + bw, y - 2.f + bh), 2.f, 2.f), ink.Get());
            if (lvl > .01f) {
                const float fw = bw * lvl;
                if (active) {
                    // Wide volumetric glow + bright pulsing tip right at the draining edge!
                    ink->SetColor(rgba(col, .32f * pulse * alpha));
                    dc->FillRoundedRectangle(RoundedRect(RectF(bx - 2.5f, y - 5.5f, bx + fw + 2.5f, y + bh + 1.5f), 4.5f, 4.5f), ink.Get());
                    ink->SetColor(rgba(0xFFFFFF, .22f * pulse * alpha));
                    dc->FillRoundedRectangle(RoundedRect(RectF(bx, y - 3.2f, bx + fw, y + bh - .8f), 3.f, 3.f), ink.Get());
                } else if (ev) {
                    ink->SetColor(rgba(kEmerald, .16f * alpha));
                    dc->FillRoundedRectangle(RoundedRect(RectF(bx - 1.f, y - 3.5f, bx + fw + 1.f, y + bh - .5f), 3.f, 3.f), ink.Get());
                }
                ink->SetColor(rgba(col, (active ? .98f * pulse : .84f) * alpha));
                dc->FillRoundedRectangle(RoundedRect(RectF(bx, y - 2.f, bx + fw, y - 2.f + bh), 2.f, 2.f), ink.Get());
                if (active) {
                    const D2D1_POINT_2F tip = Point2F(bx + fw, y - 2.f + bh * .5f);
                    softGlow(tip, 7.5f, col, .42f * pulse);
                    disc(tip, 2.2f, rgba(0xFFFFFF, 1.f));
                }
            }
        }
        if (std::abs(gs - 1.f) > .005f) {
            base = savedBase;
            setT(Matrix3x2F::Identity());
        }
    }

    // ---- sequential shift-light strip (GT7 / Cyber) ----
    void drawShiftLights(const Look& look, const State& s, const Motion& m, const Scale& k, float cx, float y, bool compact) {
        if (!s.shiftLights || !k.rpm) return;
        const float needle = unit(m.needleNow());
        const float startF = k.redFrom * .68f;
        const float endF = std::min(1.f, k.redFrom + (1.f - k.redFrom) * .82f);
        if (endF <= startF) return;
        const float prog = unit((needle - startF) / (endF - startF));
        const bool flashWindow = needle >= std::min(.99f, k.redFrom + (1.f - k.redFrom) * .65f);
        const float blink = flashWindow ? (.35f + .65f * (std::sin(float(m.t) * 34.f) > 0 ? 1.f : 0.f)) : 1.f;

        if (look.shiftStyle == ShiftLeds7) {
            constexpr int N = 7;
            const float ledR = compact ? 2.8f : 3.2f;
            const float step = compact ? 10.5f : 12.f;
            const float x0 = cx - (N - 1) * step * .5f;
            for (int i = 0; i < N; ++i) {
                const bool on = prog > float(i) / float(N) + .02f;
                const unsigned ledCol = i < 2 ? kEmerald : (i < 4 ? kAmber : pink);
                const D2D1_POINT_2F p = Point2F(x0 + i * step, y);
                if (on) {
                    const unsigned finalCol = flashWindow ? (blink > .7f ? 0xFFFFFF : pink) : ledCol;
                    const float a = flashWindow ? blink : .95f;
                    disc(p, ledR * 2.1f, rgba(finalCol, .18f * a));
                    disc(p, ledR, rgba(finalCol, a));
                } else {
                    disc(p, ledR * .85f, rgba(kWhite, .14f));
                }
            }
        } else if (look.shiftStyle == ShiftCyber5) {
            constexpr int N = 5;
            const float w = compact ? 9.f : 11.f, h = 3.2f, gap = 4.5f;
            const float total = N * w + (N - 1) * gap;
            const float x0 = cx - total * .5f;
            for (int i = 0; i < N; ++i) {
                const bool on = prog > float(i) / float(N) + .02f;
                const unsigned col = i < 3 ? kCyan : pink;
                const float sx = x0 + i * (w + gap);
                if (on) {
                    const unsigned fc = flashWindow ? (blink > .7f ? 0xFFFFFF : pink) : col;
                    const float a = flashWindow ? blink : .95f;
                    ink->SetColor(rgba(fc, .22f * a * alpha));
                    dc->FillRectangle(RectF(sx - 1.5f, y - 1.5f, sx + w + 1.5f, y + h + 1.5f), ink.Get());
                    ink->SetColor(rgba(fc, a * alpha));
                    dc->FillRectangle(RectF(sx, y, sx + w, y + h), ink.Get());
                } else {
                    ink->SetColor(rgba(kWhite, .14f * alpha));
                    dc->FillRectangle(RectF(sx, y, sx + w, y + h), ink.Get());
                }
            }
        }
    }

    // ---- the gear badge, shared by both styles (now with shattered glass crack overlay!) ----
    void badge(const Look& look, const State& s, const Motion& m, D2D1_POINT_2F c, float r, int theme) {
        const float shown = unit(m.badge.x);
        if (shown <= .01f) return;
        struct Fade { float& a; float keep; ~Fade() { a = keep; } } fade{alpha, alpha};
        alpha *= shown;
        const float gs = s.gearScale;
        const D2D1_MATRIX_3X2_F savedBase = base;
        if (std::abs(gs - 1.f) > .005f) {
            base = Matrix3x2F::Scale(gs, gs, c) * base;
            setT(Matrix3x2F::Identity());
        }
        r *= mix(.6f, 1.f, easeOut(shown));
        const float red = unit(m.red.x);
        const float flash = m.shiftAge < .35f ? 1 - m.shiftAge / .35f : 0;
        const bool perfFlash = m.wasPerfectShift && m.shiftAge < .75f;
        const unsigned shiftCol = perfFlash ? kEmerald : pink;
        const bool shiftAlert = s.shiftLights && red > .65f && look.shiftStyle == ShiftHalo;
        const float alertPulse = shiftAlert ? (.5f + .5f * float(std::sin(m.t * 28.0))) : 0.f;

        if (look.badgeStyle == BadgeHex) {
            setT(Matrix3x2F::Scale(r * 1.12f, r * 1.12f) * Matrix3x2F::Translation(c.x, c.y));
            ink->SetColor(blend(0x101C24, maroon, red, .94f * alpha));
            dc->FillGeometry(hexBadge.Get(), ink.Get());
            if (red > .05f || flash > .05f) {
                ink->SetColor(rgba(shiftCol, (.22f * red + .32f * flash) * alpha));
                dc->DrawGeometry(hexBadge.Get(), ink.Get(), 4.5f / (r * 1.12f));
            }
            ink->SetColor(blend(kCyan, shiftCol, std::max(red, flash * .85f), (.85f + .15f * flash) * alpha));
            dc->DrawGeometry(hexBadge.Get(), ink.Get(), (1.6f + flash * .8f) / (r * 1.12f));
            setT(Matrix3x2F::Identity());
        } else if (look.badgeStyle == BadgeHollow) {
            disc(c, r, blend(0x0B0C10, maroon, red, .56f));
            drawBadgeGloss(c, r, .20f);
            if (alertPulse > .05f) ring(c, r + 3.5f, 2.2f, rgba(pink, .24f * alertPulse));
            ring(c, r, 1.1f + flash * .8f, blend(kWhite, shiftCol, std::max(red, flash), .64f + .34f * std::max(red, flash)));
        } else if (look.badgeStyle == BadgeMidnight) {
            // Backlit Midnight glowing glass ring badge (respects user Accent & perfect-shift emerald)
            disc(c, r, rgba(0x06101C, .78f));
            drawBadgeGloss(c, r, .26f);
            const unsigned mCol = perfFlash ? kEmerald : (red > .4f ? pink : kIceBlue);
            ring(c, r + 1.5f, 5.f, rgba(mCol, .24f));
            ring(c, r, 1.6f + flash * .8f, rgba(mCol, .94f));
        } else {
            if (look.badgeStyle == BadgeStreet) disc(c, r + 2.5f, rgba(0x08090C, .68f));
            disc(c, r, blend(kTeal, maroon, red, .96f));
            drawBadgeGloss(c, r, .32f);
            if (perfFlash) softGlow(c, r * .95f, kEmerald, .28f * (1.f - m.shiftAge / .75f));
            else if (red > .05f) softGlow(c, r * .85f, pink, .22f * red);
            if (look.badgeStyle == BadgeMotorsport) ring(c, r - 3.2f, .95f, rgba(kWhite, .22f));
            if (alertPulse > .05f || (look.badgeStyle == BadgeStreet && red > .2f)) {
                ring(c, r + 3.f, 3.4f, rgba(pink, (.20f * alertPulse + (look.badgeStyle == BadgeStreet ? .18f * red : 0.f))));
            }
            const float ringW = (look.badgeStyle == BadgeStreet ? 2.2f : 1.35f) + flash * .95f;
            ring(c, r, ringW, blend(shiftCol, 0xFFFFFF, flash * .38f, .88f + .12f * flash));
        }

        if (m.shiftAge < .8f) {
            const float e = easeOut(m.shiftAge / .45f);
            const float startA = 90 - m.shiftDir * 360 * e;
            const float len = mix(300, 24, e);
            const float a = (1 - m.shiftAge / .8f) * .95f;
            fastArc(c, r + 7, startA, startA - m.shiftDir * len, perfFlash ? 2.4f : 1.8f, rgba(perfFlash ? kEmerald : (look.backlitGlow ? kIceBlue : pink), a));
            if (look.badgeStyle == BadgeStreet) {
                fastArc(c, r + 11, startA + 180, startA + 180 - m.shiftDir * (len * .55f), 1.2f, rgba(kWhite, a * .65f));
            }
        }
        if (m.shiftAge < 1.1f && m.oldGear != m.gear) {
            const float e = easeOut(m.shiftAge / .22f);
            const float a = m.shiftAge < .55f ? mix(1, .45f, e) : .45f * (1 - (m.shiftAge - .55f) / .55f);
            const float sc = mix(1, .42f, e);
            const auto& t = gearGlyph(theme, m.oldGear);
            const D2D1_POINT_2F to = Point2F(c.x - r * .52f, c.y - r * .40f);
            const D2D1_POINT_2F p = Point2F(mix(c.x, to.x, e), mix(c.y, to.y, e));
            setT(Matrix3x2F::Scale(sc, sc, p));
            putCentred(t, p.x, p.y + t.h * .30f, rgba(kWhite, a * .9f));
        }
        const float age = m.shiftAge;
        const float pop = age < 1.2f ? 1 + .38f * std::exp(-7.5f * age) * std::cos(13.f * age) : 1;
        const float in = age < 1.2f ? unit(age / .08f) : 1;
        const auto& t = gearGlyph(theme, m.gear);
        const D2D1_POINT_2F p = m.shiftAge < 1.1f && m.oldGear != m.gear ? Point2F(c.x + 1.5f, c.y + 1.5f) : c;
        setT(Matrix3x2F::Scale(pop, pop, p));
        putCentredShadowed(t, p.x, p.y + t.h * .30f, rgba(kWhite, in * .98f));
        setT(Matrix3x2F::Identity());

        // Shattered glass crack overlay when crashed
        if (s.gearDamage > .05f) drawGlassCracks(c, r, s.gearDamage);
        if (std::abs(gs - 1.f) > .005f) {
            base = savedBase;
            setT(Matrix3x2F::Identity());
        }
    }

    // ---- speed digits (optional ice-blue backlit glow for Midnight — no ugly box!) ----
    void digits(int theme, bool isDigital, const Look& look, const Motion& m, float right, float baseline, float ghost,
                unsigned fgColor = kWhite, unsigned ghostColor = 0x8A8B92, bool neonGlow = false) {
        const auto& table = isDigital ? digitalDigitText[theme] : analogDigitText[theme];
        const float size = isDigital ? look.digitalSize : look.analogSize;
        const float cw = table[0].w * .98f;
        const float top = baseline - size * .82f, bottom = baseline + size * .09f;
        const float travel = bottom - top;
        if (look.skew != 0.f) setT(Matrix3x2F::Skew(-look.skew, 0, Point2F(right, baseline)));
        dc->PushAxisAlignedClip(RectF(right - 3 * cw - size * .35f, top, right + size * .35f, bottom), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        const bool cyberEcho = theme == Cyber;
        for (int p = 0; p < 3; ++p) {
            const float x = right - (p + 1) * cw;
            const float present = mix(ghost, 1, unit(m.sig[p].x));
            if (present <= .01f) continue;
            const float tint = unit(m.sig[p].x);
            const float pos = m.roll[p].x;
            const float lo = std::floor(pos), frac = pos - lo;
            const int a = ((int(lo) % 10) + 10) % 10, b = (a + 1) % 10;
            const auto colour = [&](float vis) { return blend(ghostColor, fgColor, tint, present * vis); };
            auto drawOne = [&](int d, float y, float vis) {
                const D2D1_COLOR_F col = colour(vis);
                if (neonGlow && tint > .5f) {
                    // Pure floating backlit neon glow (4-way soft ice-blue halo, no background box)
                    const D2D1_COLOR_F g1 = rgba(kIceBlue, col.a * .22f);
                    put(table[d], x - 2.0f, y, g1);
                    put(table[d], x + 2.0f, y, g1);
                    put(table[d], x, y - 2.0f, g1);
                    put(table[d], x, y + 2.0f, g1);
                } else if (cyberEcho && tint > .5f) {
                    put(table[d], x + 2.2f, y + .6f, rgba(kCyan, col.a * .22f));
                }
                put(table[d], x, y, col);
            };
            if (frac < .999f) drawOne(a, baseline - frac * travel, 1 - .6f * frac);
            if (frac > .001f) drawOne(b, baseline + (1 - frac) * travel, .4f + .6f * frac);
        }
        dc->PopAxisAlignedClip();
        if (look.skew != 0.f) setT(Matrix3x2F::Identity());
    }

    // ---- tapered luminous needle blade with dynamic motion-blur wake trail ----
    void drawNeedle(D2D1_POINT_2F c, float innerR, float outerR, float ang, float needleVel, float red, float pulse, bool minimal) {
        const auto from = at(c, innerR, ang), to = at(c, outerR, ang);
        // Subtle feathered motion-blur wake behind a fast-sweeping needle (GT7 / Forza feel)
        const float wakeDeg = std::clamp(needleVel * 18.f, -14.f, 14.f);
        if (std::abs(wakeDeg) > 1.2f) {
            const float aWake = ang + wakeDeg;
            const unsigned wCol = red > .3f ? pink : kWhite;
            fastArc(c, outerR - 14.f, aWake, ang, 24.f, rgba(wCol, .06f), false);
            fastArc(c, outerR - 8.f, mix(aWake, ang, .45f), ang, 12.f, rgba(wCol, .09f), false);
        }
        if (minimal) {
            line(at(c, outerR - 22, ang), to, 2.5f, rgba(kWhite, .96f), true);
            softGlow(to, 9.f, red > .3f ? pink : kWhite, .26f * pulse);
            disc(to, 2.4f, rgba(kWhite, 1.f));
            return;
        }
        const float len = outerR - innerR;
        line(from, to, 8.5f, blend(kWhite, pink, red * .65f, .10f * pulse), true);
        const auto m = Matrix3x2F::Scale(len, 1.95f) *
                       Matrix3x2F::Translation(innerR, 0.f) *
                       Matrix3x2F::Rotation(-ang) *
                       Matrix3x2F::Translation(c.x, c.y);
        setT(m);
        ink->SetColor(rgba(kWhite, .98f * alpha));
        dc->FillGeometry(needleBlade.Get(), ink.Get());
        setT(Matrix3x2F::Identity());
        if (red > .05f) softGlow(to, 9.5f, pink, .34f * red * pulse);
        disc(to, 1.8f, rgba(kWhite, 1.f));
    }

    // ---- Midnight (NFS Underground) pure backlit-glow analog dial ----
    void analogMidnight(const Look& look, const State& s, const Motion& m) {
        const auto k = scaleOf(s);
        const D2D1_POINT_2F c = Point2F(238, 166);
        const float R = 132.f * std::clamp(s.dialScale, .7f, 1.12f);
        const float needle = unit(m.needleNow());
        const float red = unit(m.red.x);
        const float pulse = .80f + .20f * float(std::sin(m.t * 17)) * unit(m.limiter.x);
        const float reveal = m.ignAge < 1.5f ? m.ignAge * 2.4f : 99;
        const auto shownAt = [&](float f) { return unit((reveal - f) * 5); };

        // Adaptive day/night contrast: slightly richer vignette in bright noon sunlight, lighter at night
        const float dayBoost = mix(.78f, 1.22f, s.daylight);
        vignette(c, 198.f, 152.f, .44f * dayBoost);

        // Glowing floating backlit ticks (NO solid dial plate — just the glowing lights!)
        const int marks = k.labels * 5;
        for (int i = 0; i <= marks; ++i) {
            const float f = float(i) / marks;
            const bool major = i % 5 == 0;
            const bool hot = f >= k.redFrom - .0001f;
            const float vis = shownAt(f);
            const float len = major ? look.majorLen : look.minorLen;
            const float w = major ? look.majorW : look.minorW;
            const float ang = angleOf(f);
            const auto p0 = at(c, R, ang), p1 = at(c, R - len, ang);
            const unsigned glowCol = hot ? pink : kIceBlue;
            const unsigned coreCol = hot ? pink : 0xEAF7FF;
            // Needle physically illuminates nearby dial ticks with warm accent light as it sweeps past!
            const float nearN = unit(1.f - std::abs(needle - f) * 14.f);
            // Backlit soft halo behind each tick
            line(p0, p1, w * 3.4f, nearN > .1f && !hot ? blend(glowCol, pink, nearN * .55f, vis * (major ? .32f : .18f)) : rgba(glowCol, vis * (major ? .28f : .14f) * (hot ? pulse : 1.f)), true);
            line(p0, p1, w, hot ? blend(pink, 0xFFFFFF, .32f, vis * (major ? .96f : .70f) * pulse) : blend(coreCol, 0xFFFFFF, nearN * .35f, vis * (major ? .98f : .72f)), true);
        }

        // Backlit glowing numbers (pure glyph-shaped neon glow — no circular discs behind them!)
        if (!k.rpm) ensureSpeedNumbers(k.labels, k.max);
        for (int n = 0; n <= k.labels; ++n) {
            const float f = float(n) / k.labels;
            const bool hot = f >= k.redFrom - .0001f;
            const auto& t = k.rpm ? rpmNumBoldText[n] : speedNumCache[n];
            const auto p = at(c, R - look.majorLen - 17.f, angleOf(f));
            const float vis = shownAt(f);
            const float by = p.y + t.h * .28f;
            const D2D1_COLOR_F halo = rgba(hot ? pink : kIceBlue, vis * (hot ? .28f * pulse : .20f));
            putCentred(t, p.x - 1.4f, by, halo);
            putCentred(t, p.x + 1.4f, by, halo);
            putCentred(t, p.x, by - 1.4f, halo);
            putCentred(t, p.x, by + 1.4f, halo);
            putCentred(t, p.x, by, hot ? blend(pink, 0xFFFFFF, .22f, vis * .98f) : rgba(0xE2F6FF, vis * .98f));
        }

        if (k.rpm) putCentred(rpmLabelText, c.x, c.y - 58, rgba(kIceBlue, .72f));

        // Neon glowing needle + glowing ring hub (respects user Accent color!)
        {
            const float ang = angleOf(needle);
            const auto back = at(c, -28.f, ang), tip = at(c, R - 4.f, ang);
            line(back, tip, 11.f, rgba(pink, .22f * pulse), true);
            line(back, tip, 5.5f, rgba(pink, .52f * pulse), true);
            line(back, tip, 2.2f, blend(pink, 0xFFFFFF, .75f, .98f), true);
            disc(c, 15.f, rgba(pink, .18f));
            ring(c, 13.f, 5.5f, rgba(pink, .28f));
            ring(c, 13.f, 2.4f, blend(pink, 0xFFFFFF, .28f, .96f));
            disc(c, 10.5f, rgba(0x0A0E16, .85f));
        }

        // Pure floating backlit glowing speed digits centered optically under the dial (respects speedScale)
        {
            const float cw = analogDigitText[Midnight][0].w * .98f;
            const float activeDigits = 1.f + unit(m.sig[1].x) + unit(m.sig[2].x);
            const float right = c.x + activeDigits * cw * .5f;
            const float baseline = c.y + 92.f;
            const D2D1_MATRIX_3X2_F savedBase = base;
            if (std::abs(s.speedScale - 1.f) > .005f) {
                base = Matrix3x2F::Scale(s.speedScale, s.speedScale, Point2F(c.x, baseline - 12.f)) * base;
                setT(Matrix3x2F::Identity());
            }
            digits(Midnight, false, look, m, right, baseline, 0.f, 0xE8F7FF, 0x3A6E94, true);
            putCentred(unitText[s.units], c.x, baseline + 17.f, rgba(kIceBlue, .82f));
            if (std::abs(s.speedScale - 1.f) > .005f) {
                base = savedBase;
                setT(Matrix3x2F::Identity());
            }
        }

        // Clean Midnight gear badge at bottom-left + blinking green turn signals + vehicle entry banner
        badge(look, s, m, Point2F(78.f, 258.f), 23.f, Midnight);
        drawTurnSignals(s, m, c.x, c.y - 38.f, 34.f);
        drawVehicleBanner(s, c.x, c.y - 74.f);
        drawSubBanner(s, c.x, c.y - 94.f);

        // Dashboard lamps centered under speed + dual Fuel/EV & N2O/ERS glowing bar strip aligned cleanly below
        drawDashLamps(s, m, c.x, c.y + 135.f);
        drawAuxBars(s, m, c.x - 126.f, 346.f, 252.f);
    }

    void analog(int theme, const State& s, const Motion& m) {
        const Look& look = kLooks[theme];
        if (look.backlitGlow) { analogMidnight(look, s, m); return; }

        const auto k = scaleOf(s);
        const D2D1_POINT_2F c = Point2F(200, 165);
        const float R = 134.f * std::clamp(s.dialScale, .7f, 1.12f);
        const float needle = unit(m.needleNow());
        const float red = unit(m.red.x);
        const float pulse = .78f + .22f * float(std::sin(m.t * 17)) * unit(m.limiter.x);
        // Strictly inside 460x365 window with adaptive day/night contrast
        const float dayBoost = mix(.80f, 1.22f, s.daylight);
        vignette(c, 190.f, 155.f, (theme == Minimal ? .42f : .58f) * dayBoost);

        const float reveal = m.ignAge < 1.5f ? m.ignAge * 2.4f : 99;
        const auto shownAt = [&](float f) { return unit((reveal - f) * 5); };

        if (look.sweepRibbon && needle > .005f) {
            const float nAng = angleOf(needle);
            const float warnF = k.redFrom * .78f;
            const float midF = std::min(needle, warnF);
            if (midF > .002f) fastArc(c, R - 8, A0, angleOf(midF), 15.f, rgba(kSilver, .14f), false);
            if (needle > warnF) {
                const float rEnd = std::min(needle, k.redFrom);
                if (rEnd > warnF) fastArc(c, R - 8, angleOf(warnF), angleOf(rEnd), 15.f, rgba(kAmber, .18f), false);
            }
            if (needle > k.redFrom) {
                fastArc(c, R - 8, angleOf(k.redFrom), nAng, 16.f, rgba(pink, .26f * pulse), false);
            }
        }

        if (look.cyberBrackets) {
            const float br = R + 16;
            line(Point2F(c.x - br * .82f, c.y - br * .64f), Point2F(c.x - br * .65f, c.y - br * .81f), 1.4f, rgba(kCyan, .42f));
            line(Point2F(c.x - br * .65f, c.y - br * .81f), Point2F(c.x - br * .45f, c.y - br * .81f), 1.4f, rgba(kCyan, .42f));
            line(Point2F(c.x + br * .82f, c.y - br * .64f), Point2F(c.x + br * .65f, c.y - br * .81f), 1.4f, rgba(kCyan, .42f));
            line(Point2F(c.x + br * .65f, c.y - br * .81f), Point2F(c.x + br * .45f, c.y - br * .81f), 1.4f, rgba(kCyan, .42f));
            constexpr int chunks = 24;
            const float chunkSpan = (A1 - A0) / chunks;
            for (int i = 0; i < chunks; ++i) {
                const float f0 = float(i) / chunks;
                const bool hot = f0 >= k.redFrom;
                const bool lit = needle >= f0;
                const unsigned col = hot ? pink : kCyan;
                const float a = lit ? (hot ? .92f * pulse : .72f) : (hot ? .22f : .12f);
                fastArc(c, R + 6, A0 + i * chunkSpan, A0 + (i + .72f) * chunkSpan, lit ? 3.2f : 1.8f, rgba(col, a * shownAt(f0)), false);
            }
        } else if (look.outerW > 0) {
            if (look.litArc) {
                const float litEnd = std::min(needle, k.redFrom);
                if (litEnd > .003f) {
                    const unsigned litCol = s.isElectric ? kEmerald : (theme == Minimal ? kWhite : kSilver);
                    if (theme == Minimal) fastArc(c, R + look.outerOff, A0, angleOf(litEnd), look.outerW * 3.f, rgba(litCol, .10f));
                    fastArc(c, R + look.outerOff, A0, angleOf(litEnd), look.outerW + (theme == Minimal ? .8f : .3f), rgba(litCol, theme == Minimal ? .92f : .84f));
                }
                cachedArc(c, R + look.outerOff, A0, angleOf(k.redFrom), look.outerW, rgba(kSilver, look.outerA));
            } else {
                cachedArc(c, R + look.outerOff, A0, angleOf(k.redFrom), look.outerW, rgba(kWhite, look.outerA));
            }
        }
        if (look.innerW > 0) cachedArc(c, R + look.innerOff, A0, A1, look.innerW, rgba(kWhite, look.innerA));

        if (look.wedgeTicks) {
            line(Point2F(c.x - R - 14, c.y + 72), Point2F(c.x - R - 2, c.y + 52), 2.2f, rgba(pink, .60f + .35f * red));
            line(Point2F(c.x - R - 20, c.y + 68), Point2F(c.x - R - 11, c.y + 53), 1.2f, rgba(kWhite, .28f));
        }

        if (k.redFrom < 1 && !look.cyberBrackets) {
            const float a0 = angleOf(k.redFrom);
            const float rr = R + look.redOff;
            if (red > .01f) {
                cachedArc(c, rr, a0, A1, look.redW * 6.f, rgba(pink, .06f * red * pulse));
                cachedArc(c, rr, a0, A1, look.redW * 3.f, rgba(pink, .15f * red * pulse));
            }
            cachedArc(c, rr, a0, A1, look.redW + 1.2f * red, rgba(pink, (.56f + .44f * red) * pulse));
        }

        const int marks = k.labels * 5;
        for (int i = 0; i <= marks; ++i) {
            const bool major = i % 5 == 0;
            if (look.minimalTicks && !major) continue;
            const float f = float(i) / marks;
            const bool hot = f >= k.redFrom - .0001f;
            const float lit = unit((needle - f) * 60 + .5f);
            const float vis = shownAt(f);
            float len = major ? look.majorLen : look.minorLen;
            float w = major ? look.majorW : look.minorW;
            if (look.wedgeTicks) {
                const float ramp = .65f + .55f * f;
                len *= ramp;
                w *= major ? (.75f + .45f * f) : 1.f;
            }
            const float baseA = major ? look.majorA : look.minorA;
            const float a = vis * (hot ? (major ? .92f : .62f) * mix(.8f, 1.f, red) : mix(baseA * .55f, baseA, lit));
            const float ang = angleOf(f);
            const unsigned tickCol = hot ? pink : (s.isElectric && lit > .5f ? kEmerald : (theme == Cyber && lit > .5f ? kCyan : kWhite));
            line(at(c, R, ang), at(c, R - len, ang), w, rgba(tickCol, a));
        }

        if (!k.rpm) ensureSpeedNumbers(k.labels, k.max);
        for (int n = 0; n <= k.labels; ++n) {
            const float f = float(n) / k.labels;
            const bool hot = f >= k.redFrom - .0001f;
            const auto& t = k.rpm ? rpmNumText[n] : speedNumCache[n];
            const float numOff = look.majorLen + (look.minimalTicks ? 14.f : 15.f);
            const auto p = at(c, R - numOff, angleOf(f));
            const float nearNeedle = unit(1.f - std::abs(needle - f) * 8.f);
            const float a = shownAt(f) * (hot ? (.76f + .20f * red) : (.58f + .30f * nearNeedle));
            putCentred(t, p.x, p.y + t.h * .28f, rgba(hot ? pink : kWhite, a));
        }

        if (k.rpm) putCentred(rpmLabelText, c.x, c.y - 58, rgba(kWhite, .44f));

        if (look.shiftStyle == ShiftLeds7 || look.shiftStyle == ShiftCyber5) {
            drawShiftLights(look, s, m, k, c.x, c.y - 42, true);
        }
        drawTurnSignals(s, m, c.x, c.y - 42.f, 54.f);
        drawVehicleBanner(s, c.x, c.y - 74.f);
        drawSubBanner(s, 392.f, 168.f);

        // Circular dashboard lamps under the gear badge
        drawDashLamps(s, m, c.x, c.y + 68.f);

        // Dual horizontal Fuel/EV + N2O/ERS glowing bar strip at bottom-left (auto-reflows when either is off!)
        drawAuxBars(s, m, 44.f, 336.f, 248.f, true);

        // Volumetric redline ambient light bleed onto the dial face when at redline
        if (red > .02f) softGlow(at(c, R * .62f, angleOf((k.redFrom + 1.f) * .5f)), 72.f, pink, .12f * red * pulse);

        // Needle
        {
            const float ang = angleOf(needle);
            const float hub = unit(m.badge.x);
            drawNeedle(c, mix(9.f, 27.f, hub), R - 4.f, ang, m.needle.v, red, pulse, look.minimalTicks);
            if (hub < .99f) {
                ring(c, 5.5f, 1.2f, rgba(kWhite, .55f * (1 - hub)));
                disc(c, 2.2f, rgba(s.isElectric ? kEmerald : pink, .9f * (1 - hub)));
            }
        }
        badge(look, s, m, c, theme == Street ? 26.f : 24.f, theme);

        // Speed digits + unit label (respects speedScale)
        const float right = 446, baseline = 316;
        {
            const D2D1_MATRIX_3X2_F savedBase = base;
            if (std::abs(s.speedScale - 1.f) > .005f) {
                base = Matrix3x2F::Scale(s.speedScale, s.speedScale, Point2F(right - 40.f, baseline - 20.f)) * base;
                setT(Matrix3x2F::Identity());
            }
            digits(theme, false, look, m, right, baseline, 0);
            if (look.speedUnderline) {
                line(Point2F(right - 148, baseline + 10), Point2F(right - 4, baseline + 10), 2.2f, rgba(pink, .75f + .25f * red));
            }
            const auto& u = unitText[s.units];
            put(u, right - 24 - u.w, baseline + 26, rgba(kWhite, .66f));
            if (std::abs(s.speedScale - 1.f) > .005f) {
                base = savedBase;
                setT(Matrix3x2F::Identity());
            }
        }
    }

    void digital(int theme, const State& s, const Motion& m) {
        const Look& look = kLooks[theme];
        const auto k = scaleOf(s);
        const float red = unit(m.red.x);
        const float pulse = .78f + .22f * float(std::sin(m.t * 17)) * unit(m.limiter.x);
        const float x0 = 40, x1 = 442, y = 166, h = 10;
        // Strictly inside 540x240 window with adaptive day/night contrast
        const float dayBoost = mix(.78f, 1.24f, s.daylight);
        vignette(Point2F(255, 118), 240.f, 108.f, (theme == Minimal ? .30f : .42f) * dayBoost);
        badge(look, s, m, Point2F(66, 104), theme == Street ? 27.f : 25.f, theme);

        const float cw = digitalDigitText[theme][0].w * .98f;
        const float slide = (1 - easeOut(unit(m.badge.x))) * 52;
        const float left = 118 - slide, baseline = 146, right = left + 3 * cw;

        if (look.shiftStyle == ShiftLeds7 || look.shiftStyle == ShiftCyber5) {
            drawShiftLights(look, s, m, k, left + 1.5f * cw, 28.f, false);
        }
        drawTurnSignals(s, m, left + 1.5f * cw, 28.f, 76.f);
        drawVehicleBanner(s, left + 1.5f * cw, 16.f);
        drawSubBanner(s, right + 54.f, 30.f);

        {
            const D2D1_MATRIX_3X2_F savedBase = base;
            if (std::abs(s.speedScale - 1.f) > .005f) {
                base = Matrix3x2F::Scale(s.speedScale, s.speedScale, Point2F(left + 1.5f * cw, baseline - 40.f)) * base;
                setT(Matrix3x2F::Identity());
            }
            if (look.backlitGlow) {
                digits(theme, true, look, m, right, baseline, look.digitalGhost, 0xE8F7FF, 0x2B587A, true);
            } else {
                digits(theme, true, look, m, right, baseline, look.digitalGhost);
            }
            put(unitText[s.units], right + 16.f, 66.f, rgba(look.backlitGlow ? 0xD8F2FF : kWhite, .76f));
            if (std::abs(s.speedScale - 1.f) > .005f) {
                base = savedBase;
                setT(Matrix3x2F::Identity());
            }
        }

        // RPM bar (respects dialScale)
        const float barW = x1 - x0;
        const D2D1_MATRIX_3X2_F savedBarBase = base;
        if (std::abs(s.dialScale - 1.f) > .005f) {
            base = Matrix3x2F::Scale(s.dialScale, s.dialScale, Point2F((x0 + x1) * .5f, y + h * .5f)) * base;
            setT(Matrix3x2F::Identity());
        }

        if (look.barStyle == BarContinuous) {
            const float needle = unit(m.needleNow());
            const float ty = y + 3.f, th = 4.2f;
            ink->SetColor(rgba(kWhite, .14f * alpha));
            dc->FillRoundedRectangle(RoundedRect(RectF(x0, ty, x1, ty + th), 2.f, 2.f), ink.Get());
            if (k.redFrom < 1.f) {
                const float rx0 = x0 + barW * k.redFrom;
                ink->SetColor(rgba(pink, (.35f + .35f * red) * pulse * alpha));
                dc->FillRoundedRectangle(RoundedRect(RectF(rx0, ty, x1, ty + th), 2.f, 2.f), ink.Get());
            }
            const float fillW = barW * needle;
            if (fillW > 1.f) {
                const float splitW = barW * std::min(needle, k.redFrom);
                const unsigned mainCol = s.isElectric ? kEmerald : kWhite;
                ink->SetColor(rgba(mainCol, .92f * alpha));
                dc->FillRoundedRectangle(RoundedRect(RectF(x0, ty, x0 + splitW, ty + th), 2.f, 2.f), ink.Get());
                if (needle > k.redFrom) {
                    const float rx0 = x0 + barW * k.redFrom;
                    ink->SetColor(rgba(pink, .24f * red * pulse * alpha));
                    dc->FillRoundedRectangle(RoundedRect(RectF(rx0 - 2, ty - 3, x0 + fillW + 2, ty + th + 3), 4.f, 4.f), ink.Get());
                    ink->SetColor(rgba(pink, pulse * alpha));
                    dc->FillRoundedRectangle(RoundedRect(RectF(rx0, ty, x0 + fillW, ty + th), 2.f, 2.f), ink.Get());
                }
                const D2D1_POINT_2F tip = Point2F(x0 + fillW, ty + th * .5f);
                disc(tip, 6.f, rgba(needle >= k.redFrom ? pink : mainCol, .22f * pulse));
                disc(tip, 2.4f, rgba(kWhite, 1.f));
            }
            const float peakX = x0 + barW * unit(m.peak / kSegs);
            if (m.peakAge < 1.2f && m.peak > 1.f && peakX > x0 + fillW + 3.f) {
                line(Point2F(peakX, ty - 2.f), Point2F(peakX, ty + th + 2.f), 1.6f, rgba(kWhite, .75f));
            }
        } else {
            const int groups = look.segGroup ? kSegs / look.segGroup : 1;
            const float groupGap = look.segGroup ? 9.f : 0.f, gap = 3.2f;
            const float segW = (barW - groupGap * (groups - 1) - gap * (kSegs - 1)) / kSegs;
            const int peakSeg = int(std::floor(m.peak - .001f));
            const bool uniformH = look.barStyle != BarRamp;
            if (uniformH) ensureExactSeg(segW, h, look.barStyle);
            ID2D1PathGeometry* geo = uniformH && exactSegGeo ? exactSegGeo.Get() : (look.barStyle == BarChevron ? chevronSeg.Get() : unitSeg.Get());
            const float warnFrom = k.redFrom * .78f;

            for (int i = 0; i < kSegs; ++i) {
                const int g = look.segGroup ? i / look.segGroup : 0;
                const float sx = x0 + i * (segW + gap) + g * groupGap;
                const float frac = (i + .5f) / kSegs;
                const bool hot = frac >= k.redFrom;
                const bool warn = !hot && frac >= warnFrom;
                const float lit = m.seg[i];
                const bool isPeak = i == peakSeg && m.peakAge < 1.2f && m.peak > 1;

                float segH = h, sy = y;
                if (!uniformH) {
                    segH = mix(6.5f, 15.5f, float(i) / (kSegs - 1));
                    sy = y + (h - segH);
                }

                D2D1_COLOR_F col;
                if (hot) {
                    col = blend(pinkDim, pink, lit, (.72f + .28f * lit) * (lit > 0 ? pulse : 1));
                } else if (s.isElectric) {
                    col = blend(0x1E4234, kEmerald, lit, .48f + .48f * lit);
                } else if (look.barStyle == BarPowerBand && warn) {
                    col = blend(0x5B4A28, kAmber, lit, .52f + .44f * lit);
                } else if (look.barStyle == BarChevron || look.barStyle == BarBacklit) {
                    col = blend(0x1E3D52, look.barStyle == BarBacklit ? kIceBlue : kCyan, lit, .44f + .52f * lit);
                } else {
                    col = blend(0x55565D, kWhite, lit, .52f + .44f * lit);
                }
                if (isPeak && !hot) col = rgba(kWhite, 1);
                col.a *= alpha;

                if (uniformH && exactSegGeo) setT(Matrix3x2F::Translation(sx, sy));
                else setT(Matrix3x2F::Scale(segW, segH) * Matrix3x2F::Translation(sx, sy));
                ink->SetColor(col);
                dc->FillGeometry(geo, ink.Get());
                // Subtle top-edge LED specular sheen on brightly lit segments
                const bool drawHot = hot && lit > .05f && red > .01f;
                if (lit > .65f) {
                    setT(Matrix3x2F::Identity());
                    line(Point2F(sx + segW * .36f, sy + .8f), Point2F(sx + segW * 1.24f, sy + .8f), 1.1f, rgba(0xFFFFFF, .32f * lit));
                    if (drawHot) {
                        if (uniformH && exactSegGeo) setT(Matrix3x2F::Translation(sx, sy));
                        else setT(Matrix3x2F::Scale(segW, segH) * Matrix3x2F::Translation(sx, sy));
                    }
                }
                if (drawHot) {
                    ink->SetColor(rgba(pink, .26f * red * lit * alpha * pulse));
                    dc->DrawGeometry(geo, ink.Get(), uniformH && exactSegGeo ? 3.0f : 3.0f / std::min(segW, segH));
                }
            }
            setT(Matrix3x2F::Identity());
        }

        if (std::abs(s.dialScale - 1.f) > .005f) {
            base = savedBarBase;
            setT(Matrix3x2F::Identity());
        }
        // Bottom strip: Dual Fuel/EV + N2O/ERS bar flush left (x0), enlarged circular Dashboard Lamps flush right (x1)
        drawAuxBars(s, m, x0, y + h + 25.f, 248.f, true);
        drawDashLamps(s, m, x1, y + h + 25.f, true);
    }

    // ---- Dedicated Aviation Glass-Cockpit PFD (Planes & Helicopters) ----
    void flightHud(const State& s, const Motion& m) {
        const D2D1_POINT_2F c = Point2F(250.f, 192.f);
        const float R = 92.f;
        const unsigned hudCol = s.isHelicopter ? kEmerald : kCyan;
        const unsigned warnCol = kCrimson;
        const float dayBoost = mix(.78f, 1.24f, s.daylight);
        vignette(Point2F(250.f, 190.f), 228.f, 168.f, .52f * dayBoost);

        // 1. Top Compass Heading Tape (N/NE/E/SE/S/SW/W/NW + boxed HDG readout)
        {
            const float cy = 46.f, halfW = 128.f, pxPerDeg = 2.6f;
            const float hdg = s.headingDeg;
            line(Point2F(c.x - halfW, cy + 12.f), Point2F(c.x + halfW, cy + 12.f), 1.2f, rgba(hudCol, .38f));
            const int baseDeg = int(std::floor(hdg / 5.f)) * 5;
            static const wchar_t* const kCard[8] = {L"N", L"NE", L"E", L"SE", L"S", L"SW", L"W", L"NW"};
            for (int d = baseDeg - 50; d <= baseDeg + 50; d += 5) {
                const float dx = (float(d) - hdg) * pxPerDeg;
                if (std::abs(dx) > halfW - 6.f) continue;
                const float edgeFade = unit(1.f - std::abs(dx) / halfW * 1.05f);
                const int normD = ((d % 360) + 360) % 360;
                const bool card = (normD % 45 == 0);
                const bool maj = (normD % 15 == 0);
                const float x = c.x + dx;
                line(Point2F(x, cy + 12.f), Point2F(x, cy + (card ? 3.f : (maj ? 6.f : 9.f))), card ? 1.5f : 1.0f, rgba(hudCol, (card ? .88f : .48f) * edgeFade));
                if (card) {
                    const auto& ct = captionText(micro.Get(), kCard[normD / 45], 0.5f);
                    putCentred(ct, x, cy - 2.f, rgba(normD == 0 ? 0xFFFFFF : hudCol, .92f * edgeFade));
                }
            }
            // Center lubber triangle + boxed heading digits
            line(Point2F(c.x, cy + 13.f), Point2F(c.x - 4.5f, cy + 19.f), 1.5f, rgba(kWhite, .95f), true);
            line(Point2F(c.x, cy + 13.f), Point2F(c.x + 4.5f, cy + 19.f), 1.5f, rgba(kWhite, .95f), true);
            const int hInt = ((int(std::lround(hdg)) % 360) + 360) % 360;
            if (hInt != fHdgVal) {
                fHdgVal = hInt;
                wchar_t hbuf[16];
                swprintf_s(hbuf, L"%03d\u00b0", hInt);
                fHdgText = makeText(label.Get(), hbuf, 1.0f);
            }
            ink->SetColor(rgba(0x090C11, .78f * alpha));
            dc->FillRoundedRectangle(RoundedRect(RectF(c.x - 24.f, cy - 22.f, c.x + 24.f, cy - 5.f), 3.f, 3.f), ink.Get());
            ink->SetColor(rgba(hudCol, .62f * alpha));
            dc->DrawRoundedRectangle(RoundedRect(RectF(c.x - 24.f, cy - 22.f, c.x + 24.f, cy - 5.f), 3.f, 3.f), ink.Get(), 1.1f);
            if (fHdgText.layout) putCentred(fHdgText, c.x, cy - 10.f, rgba(kWhite, .98f));
        }

        // 2. Center Artificial Horizon (Attitude Indicator: real pitch + roll + bank arc + heli hover drift)
        {
            // Subtle glass disc + outer attitude ring
            disc(c, R, rgba(0x080C12, .42f));
            ring(c, R, 1.6f, rgba(hudCol, .36f));
            // Top bank-angle tick arc (-45..+45 deg)
            const float bankTicks[] = {-45.f, -30.f, -15.f, 0.f, 15.f, 30.f, 45.f};
            for (float bt : bankTicks) {
                const float a = 90.f - bt;
                const float len = bt == 0.f ? 8.f : (std::abs(bt) == 30.f ? 6.5f : 4.5f);
                line(at(c, R, a), at(c, R - len, a), bt == 0.f ? 2.0f : 1.2f, rgba(bt == 0.f ? kWhite : hudCol, bt == 0.f ? .92f : .58f));
            }
            // Live roll pointer caret along top bank arc
            const float rollClamped = std::clamp(m.fRoll.x, -60.f, 60.f);
            const float rpAng = 90.f - rollClamped;
            const auto rpTip = at(c, R - 2.f, rpAng);
            const auto rpL = at(c, R - 9.f, rpAng - 3.2f);
            const auto rpR = at(c, R - 9.f, rpAng + 3.2f);
            line(rpTip, rpL, 1.6f, rgba(kWhite, .95f), true);
            line(rpTip, rpR, 1.6f, rgba(kWhite, .95f), true);

            // Pitch ladder & horizon line rotated by -roll and shifted by pitch (mathematically clipped inside R - 13)
            const float rollRad = -m.fRoll.x * pi / 180.f;
            const float cs = std::cos(rollRad), sn = std::sin(rollRad);
            const float pxPerPitch = 2.6f;
            const float clipR = R - 13.f;
            auto drawHorizSeg = [&](float pitchOffDeg, float xStart, float xEnd, float w, D2D1_COLOR_F col) {
                const float ly = (m.fPitch.x - pitchOffDeg) * pxPerPitch;
                if (std::abs(ly) >= clipR) return;
                const float maxX = std::sqrt(std::max(0.f, clipR * clipR - ly * ly));
                const float x0 = std::clamp(xStart, -maxX, maxX);
                const float x1 = std::clamp(xEnd, -maxX, maxX);
                if (x1 - x0 < 2.f) return;
                auto xform = [&](float lx, float yv) {
                    return Point2F(c.x + lx * cs - yv * sn, c.y + lx * sn + yv * cs);
                };
                line(xform(x0, ly), xform(x1, ly), w, col, true);
            };
            // Main 0-deg horizon line (split at center for bore-sight clarity)
            drawHorizSeg(0.f, -clipR, -16.f, 1.8f, rgba(hudCol, .88f));
            drawHorizSeg(0.f,  16.f,  clipR, 1.8f, rgba(hudCol, .88f));
            // Pitch rungs: +10, +20 (solid) and -10, -20 (dashed/shorter)
            for (int p = -20; p <= 20; p += 10) {
                if (p == 0) continue;
                const float hw = (std::abs(p) == 10) ? 28.f : 18.f;
                if (p > 0) {
                    drawHorizSeg(float(p), -hw, -10.f, 1.3f, rgba(hudCol, .66f));
                    drawHorizSeg(float(p),  10.f,  hw, 1.3f, rgba(hudCol, .66f));
                } else {
                    drawHorizSeg(float(p), -hw, -hw + 9.f, 1.2f, rgba(kAmber, .62f));
                    drawHorizSeg(float(p), -hw + 13.f, -10.f, 1.2f, rgba(kAmber, .62f));
                    drawHorizSeg(float(p),  10.f, hw - 13.f, 1.2f, rgba(kAmber, .62f));
                    drawHorizSeg(float(p),  hw - 9.f, hw, 1.2f, rgba(kAmber, .62f));
                }
            }

            // Helicopter Hover Drift Vector (live lateral/longitudinal drift dot inside horizon!)
            if (s.isHelicopter) {
                ring(c, 16.f, 1.0f, rgba(hudCol, .28f));
                const float dx = std::clamp(m.fDriftX.x, -1.f, 1.f) * 44.f;
                const float dy = -std::clamp(m.fDriftY.x, -1.f, 1.f) * 44.f;
                const D2D1_POINT_2F dp = Point2F(c.x + dx, c.y + dy);
                if (std::hypot(dx, dy) > 2.f) {
                    line(c, dp, 1.6f, rgba(kEmerald, .78f), true);
                }
                softGlow(dp, 7.f, kEmerald, .42f);
                disc(dp, 2.8f, rgba(0xE8FFF4, .98f));
            }

            // Fixed center aircraft bore-sight chevron (- v -)
            line(Point2F(c.x - 22.f, c.y), Point2F(c.x - 8.f, c.y), 2.2f, rgba(kWhite, .96f), true);
            line(Point2F(c.x + 8.f, c.y),  Point2F(c.x + 22.f, c.y), 2.2f, rgba(kWhite, .96f), true);
            line(Point2F(c.x - 8.f, c.y),  Point2F(c.x, c.y + 6.5f), 2.2f, rgba(kWhite, .96f), true);
            line(Point2F(c.x + 8.f, c.y),  Point2F(c.x, c.y + 6.5f), 2.2f, rgba(kWhite, .96f), true);
            disc(c, 1.8f, rgba(hudCol, .98f));

            // Sink-rate / Pull-up ground proximity warning
            const bool sinkWarn = m.fAlt.x < (s.altFeet ? 150.f : 45.f) && m.fVs.x < (s.altFeet ? -28.f : -8.5f);
            if (sinkWarn) {
                const float blink = std::sin(float(m.t) * 14.f) > 0 ? 1.f : .25f;
                const auto& wt = captionText(micro.Get(), L"SINK RATE", 1.6f);
                ink->SetColor(rgba(warnCol, .28f * blink * alpha));
                dc->FillRoundedRectangle(RoundedRect(RectF(c.x - 36.f, c.y + 42.f, c.x + 36.f, c.y + 58.f), 3.f, 3.f), ink.Get());
                ink->SetColor(rgba(warnCol, .85f * blink * alpha));
                dc->DrawRoundedRectangle(RoundedRect(RectF(c.x - 36.f, c.y + 42.f, c.x + 36.f, c.y + 58.f), 3.f, 3.f), ink.Get(), 1.1f);
                putCentred(wt, c.x, c.y + 53.f, rgba(0xFFE8EC, .98f * blink));
            }
        }

        // 3. Left Airspeed Column (IAS / KT + vertical tape ticks)
        {
            const float lx = 74.f, ly = c.y;
            line(Point2F(132.f, ly - 74.f), Point2F(132.f, ly + 74.f), 1.3f, rgba(hudCol, .42f));
            for (int t = -3; t <= 3; ++t) {
                const float ty = ly + t * 22.f;
                line(Point2F(132.f, ty), Point2F(t == 0 ? 123.f : 126.f, ty), t == 0 ? 1.6f : 1.0f, rgba(hudCol, t == 0 ? .90f : .44f));
            }
            // Boxed speed readout
            ink->SetColor(rgba(0x090C11, .76f * alpha));
            dc->FillRoundedRectangle(RoundedRect(RectF(26.f, ly - 24.f, 122.f, ly + 22.f), 5.f, 5.f), ink.Get());
            ink->SetColor(rgba(hudCol, .56f * alpha));
            dc->DrawRoundedRectangle(RoundedRect(RectF(26.f, ly - 24.f, 122.f, ly + 22.f), 5.f, 5.f), ink.Get(), 1.2f);
            const int sInt = std::clamp(int(std::lround(m.speed.x)), 0, 999);
            if (sInt != fSpdVal) {
                fSpdVal = sInt;
                wchar_t sbuf[16];
                swprintf_s(sbuf, L"%d", sInt);
                fSpdText = makeText(gearFont[GranTurismo].Get(), sbuf, 0.5f);
            }
            if (fSpdText.layout) putCentred(fSpdText, lx, ly + 8.f, rgba(kWhite, .98f));
            putCentred(captionText(micro.Get(), L"IAS", 1.5f), lx, ly - 30.f, rgba(hudCol, .78f));
            putCentred(unitText[s.units], lx, ly + 36.f, rgba(hudCol, .88f));
        }

        // 4. Right Altitude Column (ALT FT/M + live Vertical Speed bar & VS readout)
        {
            const float rx = 426.f, ry = c.y;
            line(Point2F(368.f, ry - 74.f), Point2F(368.f, ry + 74.f), 1.3f, rgba(hudCol, .42f));
            for (int t = -3; t <= 3; ++t) {
                const float ty = ry + t * 22.f;
                line(Point2F(368.f, ty), Point2F(t == 0 ? 377.f : 374.f, ty), t == 0 ? 1.6f : 1.0f, rgba(hudCol, t == 0 ? .90f : .44f));
            }
            // Live Vertical Speed bar along the inner altitude rail
            const float vsMax = s.altFeet ? 60.f : 18.f;
            const float vsNorm = std::clamp(m.fVs.x / vsMax, -1.f, 1.f);
            if (std::abs(vsNorm) > .03f) {
                const unsigned vsCol = vsNorm >= 0 ? kEmerald : (vsNorm < -.55f ? warnCol : kAmber);
                line(Point2F(362.f, ry), Point2F(362.f, ry - vsNorm * 68.f), 3.2f, rgba(vsCol, .88f), true);
            }
            // Boxed altitude readout
            ink->SetColor(rgba(0x090C11, .76f * alpha));
            dc->FillRoundedRectangle(RoundedRect(RectF(378.f, ry - 24.f, 476.f, ry + 22.f), 5.f, 5.f), ink.Get());
            ink->SetColor(rgba(hudCol, .56f * alpha));
            dc->DrawRoundedRectangle(RoundedRect(RectF(378.f, ry - 24.f, 476.f, ry + 22.f), 5.f, 5.f), ink.Get(), 1.2f);
            const int aInt = std::clamp(int(std::lround(m.fAlt.x)), 0, 99999);
            if (aInt != fAltVal) {
                fAltVal = aInt;
                wchar_t abuf[24];
                swprintf_s(abuf, L"%d", aInt);
                fAltText = makeText(gearFont[GranTurismo].Get(), abuf, 0.2f);
            }
            if (fAltText.layout) putCentred(fAltText, rx, ry + 8.f, rgba(kWhite, .98f));
            putCentred(captionText(micro.Get(), s.altFeet ? L"ALT FT" : L"ALT M", 1.4f), rx, ry - 30.f, rgba(hudCol, .78f));
            const int vInt = int(std::lround(m.fVs.x));
            if (vInt != fVsVal) {
                fVsVal = vInt;
                wchar_t vbuf[24];
                swprintf_s(vbuf, L"VS %+d", vInt);
                fVsText = makeText(micro.Get(), vbuf, 1.0f);
            }
            const unsigned vsTxtCol = m.fVs.x >= 0.5f ? kEmerald : (m.fVs.x < -0.5f ? kAmber : hudCol);
            if (fVsText.layout) putCentred(fVsText, rx, ry + 36.f, rgba(vsTxtCol, .92f));
        }

        // 5. Bottom Strip: Aircraft Title + Clean Fuel Gauge
        drawVehicleBanner(s, c.x, 308.f);
        drawAuxBars(s, m, c.x - 108.f, 336.f, 216.f, false);
    }

    void ensureGearFont(int theme) {
        if (gearFont[theme]) return;
        const Look& look = kLooks[theme];
        const auto weight = theme == Minimal ? DWRITE_FONT_WEIGHT_LIGHT : DWRITE_FONT_WEIGHT_SEMI_BOLD;
        gearFont[theme] = format(look.family, weight, DWRITE_FONT_STRETCH_NORMAL,
            theme == Street ? 29.f : (theme == Midnight ? 22.f : 27.f));
    }

    void ensureLook(int theme, bool digital, bool flight) {
        if (flight) {
            ensureGearFont(GranTurismo);
            return;
        }
        ensureGearFont(theme);
        if (!gearText[theme][0].layout) {
            auto* font = gearFont[theme].Get();
            gearText[theme][0] = makeText(font, L"R");
            gearText[theme][1] = makeText(font, L"N");
            for (int gear = 1; gear <= 12; ++gear)
                gearText[theme][gear + 1] = makeText(font, std::to_wstring(gear));
            gearText[theme][14] = makeText(font, L"\u2013");
        }
        auto& font = digital ? digitalDigits[theme] : analogDigits[theme];
        if (font) return;
        const Look& look = kLooks[theme];
        font = format(look.family, look.weight, look.stretch, digital ? look.digitalSize : look.analogSize);
        auto& glyphs = digital ? digitalDigitText[theme] : analogDigitText[theme];
        for (size_t digit = 0; digit < glyphs.size(); ++digit)
            glyphs[digit] = makeText(font.Get(), std::to_wstring(digit));
    }

public:
    void init(ID2D1DeviceContext* context, ID2D1Factory1* f, IDWriteFactory* w) {
        dc = context; factory = f; write = w;
        captionTexts.clear();
        speedCacheLabels = -1;
        exactSegGeo.Reset(); exactSegStyle = -1;
        for (auto& slot : arcCache) slot.geo.Reset();
        arcCacheNext = 0;

        check(dc->CreateSolidColorBrush(rgba(kWhite, 1), &ink), "Create brush");
        // Smooth Gaussian-like falloff to exact 0.0 before the ellipse boundary (zero clipped box edges)
        const D2D1_GRADIENT_STOP stops[] = {
            {0.00f, ColorF(0x0A0B0E, .62f)},
            {0.28f, ColorF(0x0A0B0E, .46f)},
            {0.52f, ColorF(0x0A0B0E, .24f)},
            {0.72f, ColorF(0x0A0B0E, .09f)},
            {0.88f, ColorF(0x0A0B0E, .02f)},
            {1.00f, ColorF(0x0A0B0E, .00f)},
        };
        ComPtr<ID2D1GradientStopCollection> coll;
        check(dc->CreateGradientStopCollection(stops, 6, &coll), "Create gradient stops");
        check(dc->CreateRadialGradientBrush(RadialGradientBrushProperties(Point2F(0, 0), Point2F(0, 0), 100, 100), coll.Get(), &shade), "Create vignette");

        // Top-left automotive glass specular highlight for gear badges
        {
            const D2D1_GRADIENT_STOP gStops[] = {
                {0.00f, ColorF(0xFFFFFF, .55f)},
                {0.35f, ColorF(0xE0F0FF, .18f)},
                {0.70f, ColorF(0x000000, .00f)},
                {1.00f, ColorF(0x000000, .28f)},
            };
            ComPtr<ID2D1GradientStopCollection> gcoll;
            check(dc->CreateGradientStopCollection(gStops, 4, &gcoll), "Create gloss stops");
            check(dc->CreateRadialGradientBrush(RadialGradientBrushProperties(Point2F(0, 0), Point2F(0, 0), 25, 25), gcoll.Get(), &badgeGloss), "Create gloss brush");
        }

        D2D1_STROKE_STYLE_PROPERTIES1 rp = StrokeStyleProperties1(D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_ROUND);
        D2D1_STROKE_STYLE_PROPERTIES1 fp = StrokeStyleProperties1(D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_FLAT);
        ComPtr<ID2D1StrokeStyle1> r1, f1;
        check(factory->CreateStrokeStyle(rp, nullptr, 0, &r1), "Create round stroke");
        check(factory->CreateStrokeStyle(fp, nullptr, 0, &f1), "Create flat stroke");
        round = r1; flat = f1;

        {
            check(factory->CreatePathGeometry(&unitSeg), "Create unit segment");
            ComPtr<ID2D1GeometrySink> sink;
            check(unitSeg->Open(&sink), "Open unit segment");
            sink->BeginFigure(Point2F(.35f, 0.f), D2D1_FIGURE_BEGIN_FILLED);
            sink->AddLine(Point2F(1.35f, 0.f));
            sink->AddLine(Point2F(1.f, 1.f));
            sink->AddLine(Point2F(0.f, 1.f));
            sink->EndFigure(D2D1_FIGURE_END_CLOSED);
            check(sink->Close(), "Close unit segment");
        }
        {
            check(factory->CreatePathGeometry(&chevronSeg), "Create chevron segment");
            ComPtr<ID2D1GeometrySink> sink;
            check(chevronSeg->Open(&sink), "Open chevron segment");
            sink->BeginFigure(Point2F(.25f, 0.f), D2D1_FIGURE_BEGIN_FILLED);
            sink->AddLine(Point2F(1.15f, 0.f));
            sink->AddLine(Point2F(1.38f, .5f));
            sink->AddLine(Point2F(1.f, 1.f));
            sink->AddLine(Point2F(.05f, 1.f));
            sink->AddLine(Point2F(.35f, .5f));
            sink->EndFigure(D2D1_FIGURE_END_CLOSED);
            check(sink->Close(), "Close chevron segment");
        }
        {
            check(factory->CreatePathGeometry(&needleBlade), "Create needle blade");
            ComPtr<ID2D1GeometrySink> sink;
            check(needleBlade->Open(&sink), "Open needle blade");
            sink->BeginFigure(Point2F(0.f, -1.0f), D2D1_FIGURE_BEGIN_FILLED);
            sink->AddLine(Point2F(1.f, -0.32f));
            sink->AddLine(Point2F(1.f,  0.32f));
            sink->AddLine(Point2F(0.f,  1.0f));
            sink->EndFigure(D2D1_FIGURE_END_CLOSED);
            check(sink->Close(), "Close needle blade");
        }
        {
            check(factory->CreatePathGeometry(&hexBadge), "Create hex badge");
            ComPtr<ID2D1GeometrySink> sink;
            check(hexBadge->Open(&sink), "Open hex badge");
            for (int i = 0; i < 6; ++i) {
                const float a = (i * 60.f - 30.f) * pi / 180.f;
                const D2D1_POINT_2F pt = Point2F(std::cos(a), std::sin(a));
                if (i == 0) sink->BeginFigure(pt, D2D1_FIGURE_BEGIN_FILLED);
                else sink->AddLine(pt);
            }
            sink->EndFigure(D2D1_FIGURE_END_CLOSED);
            check(sink->Close(), "Close hex badge");
        }

        dialNumbers = format(L"Bahnschrift", DWRITE_FONT_WEIGHT_LIGHT, DWRITE_FONT_STRETCH_NORMAL, 13);
        dialNumbersBold = format(L"Bahnschrift", DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STRETCH_NORMAL, 16.5f);
        label = format(L"Bahnschrift", DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 10.5f);
        tiny = format(L"Bahnschrift", DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, 9);
        micro = format(L"Bahnschrift", DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STRETCH_CONDENSED, 8.8f);

        for (int n = 0; n <= 20; ++n) {
            rpmNumText[n] = makeText(dialNumbers.Get(), std::to_wstring(n));
            rpmNumBoldText[n] = makeText(dialNumbersBold.Get(), std::to_wstring(n));
        }
        rpmLabelText = makeText(tiny.Get(), L"RPM \u00d71000", 1.4f);
        n2oText = makeText(tiny.Get(), L"N\u2082O", 1.1f);
        ersText = makeText(tiny.Get(), L"ERS", 1.1f);
        fuelText = makeText(tiny.Get(), L"FUEL", 1.1f);
        evText = makeText(tiny.Get(), L"EV PWR", 1.1f);
        pLampText = makeText(label.Get(), L"P");
        absLampText = makeText(micro.Get(), L"ABS");

        const wchar_t* uNames[4] = {L"MPH", L"KM/H", L"M/S", L"KT"};
        for (int i = 0; i < 4; ++i) unitText[i] = makeText(label.Get(), uNames[i], 1.6f);
    }
    void release() {
        captionTexts.clear(); speedNumCache.clear(); speedCacheLabels = -1;
        exactSegGeo.Reset(); exactSegStyle = -1;
        for (auto& slot : arcCache) slot.geo.Reset();
        unitSeg.Reset(); chevronSeg.Reset(); needleBlade.Reset(); hexBadge.Reset();
        ink.Reset(); shade.Reset(); badgeGloss.Reset(); round.Reset(); flat.Reset();
        for (auto& arr : analogDigitText) for (auto& t : arr) t.layout.Reset();
        for (auto& arr : digitalDigitText) for (auto& t : arr) t.layout.Reset();
        for (auto& arr : gearText) for (auto& t : arr) t.layout.Reset();
        for (auto& t : unitText) t.layout.Reset();
        for (auto& t : rpmNumText) t.layout.Reset();
        for (auto& t : rpmNumBoldText) t.layout.Reset();
        rpmLabelText.layout.Reset(); n2oText.layout.Reset(); ersText.layout.Reset(); fuelText.layout.Reset(); evText.layout.Reset();
        pLampText.layout.Reset(); absLampText.layout.Reset(); vehBannerText.layout.Reset(); vehBannerCached.clear();
        subBannerText.layout.Reset(); subBannerCached.clear();
        fHdgText.layout.Reset(); fSpdText.layout.Reset(); fAltText.layout.Reset(); fVsText.layout.Reset();
        fHdgVal = fSpdVal = fAltVal = -1; fVsVal = -99999;
        for (auto& f : analogDigits) f.Reset();
        for (auto& f : digitalDigits) f.Reset();
        for (auto& f : gearFont) f.Reset();
        dialNumbers.Reset(); dialNumbersBold.Reset(); label.Reset(); tiny.Reset(); micro.Reset();
        dc = nullptr; factory = nullptr; write = nullptr;
    }
    void paint(const State& s, const Motion& m, const D2D1_MATRIX_3X2_F& origin) {
        const int theme = std::clamp(s.theme, 0, ThemeCount - 1);
        alpha = m.shown() * std::clamp(s.opacity, .1f, 1.f);
        pink = s.accent & 0xFFFFFF;
        maroon = darken(pink, .76f);
        pinkDim = darken(pink, .52f);
        if (alpha <= .002f) return;
        ensureLook(theme, s.style == Digital, s.flightHud);
        const D2D1_POINT_2F pivot = (s.style == Digital && !s.flightHud) ? Point2F(255, 118) : Point2F(250, 190);
        const float sc = mix(.94f, 1, easeOut(alpha));
        const D2D1_MATRIX_3X2_F sway = s.flightHud ? Matrix3x2F::Identity() : Matrix3x2F::Translation(m.gx.x, m.gy.x);
        unswayedBase = Matrix3x2F::Scale(sc, sc, pivot) * origin;
        base = Matrix3x2F::Scale(sc, sc, pivot) * sway * origin;
        setT(Matrix3x2F::Identity());
        if (s.flightHud) flightHud(s, m);
        else if (s.style == Digital) digital(theme, s, m);
        else analog(theme, s, m);
        dc->SetTransform(origin);
    }
    void caption(const std::wstring& s, float cx, float baseline) {
        alpha = 1;
        base = Matrix3x2F::Identity();
        setT(Matrix3x2F::Identity());
        putCentred(captionText(label.Get(), s, 3.f), cx, baseline, rgba(kWhite, .58f));
    }
};

// ---- the game's window -------------------------------------------------------------------------------------------------
LRESULT CALLBACK windowProc(HWND w, UINT msg, WPARAM wp, LPARAM lp) {
    switch (msg) {
        case WM_NCHITTEST: return HTTRANSPARENT;
        case WM_MOUSEACTIVATE: return MA_NOACTIVATEANDEAT;
        case WM_ERASEBKGND: return 1;
    }
    return DefWindowProcW(w, msg, wp, lp);
}
HINSTANCE self() {
    HMODULE module = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        reinterpret_cast<LPCWSTR>(&windowProc), &module);
    return module;
}
HWND findGame(HWND own) {
    struct Search { DWORD pid; HWND own, best; long area; bool sga; } s{GetCurrentProcessId(), own, nullptr, 0, false};
    EnumWindows([](HWND h, LPARAM l) -> BOOL {
        auto& s = *reinterpret_cast<Search*>(l);
        DWORD pid = 0;
        GetWindowThreadProcessId(h, &pid);
        if (pid != s.pid || h == s.own || !IsWindowVisible(h)) return TRUE;
        wchar_t cls[64]{};
        GetClassNameW(h, cls, 64);
        if (!_wcsicmp(cls, L"SpeedFXDial") || !_wcsicmp(cls, L"ViceFXCard")) return TRUE;
        RECT r{};
        if (!GetClientRect(h, &r)) return TRUE;
        const long area = (r.right - r.left) * (r.bottom - r.top);
        const bool sga = !_wcsicmp(cls, L"sgaWindowClass");
        if ((sga && !s.sga) || (sga == s.sga && area > s.area)) { s.best = h; s.area = area; s.sga = sga; }
        return TRUE;
    }, reinterpret_cast<LPARAM>(&s));
    return s.area > 0 ? s.best : nullptr;
}

class Renderer {
    HWND hwnd = nullptr, game = nullptr;
    HANDLE timer = nullptr;
    float scale = 1;
    int style = -1;
    UINT pxW = 0, pxH = 0;
    bool shown = false, rebuilding = false, dirty = true;
    double recoverAt = 0, nextPlace = 0, lastStep = 0, lastFrame = -never;
    double statFrom = 0, drawTime = 0;
    int frames = 0;
    ComPtr<ID3D11Device> d3d;
    ComPtr<ID3D11DeviceContext> immediate;
    ComPtr<IDXGISwapChain1> swap;
    ComPtr<IDCompositionDevice> comp;
    ComPtr<IDCompositionTarget> windowTarget;
    ComPtr<IDCompositionVisual> visual;
    ComPtr<ID2D1Factory1> factory;
    ComPtr<ID2D1DeviceContext> dc;
    ComPtr<ID2D1Bitmap1> target;
    ComPtr<IDWriteFactory> write;
    Painter painter;
    Motion motion;
    State st;
    bool hasState = false;
    double staleUntil = 0;
    HANDLE frameReady = nullptr;

    static float boxWFor(int stMode) { return stMode == Digital ? digitalW : analogW; }
    static float boxHFor(int stMode) { return stMode == Digital ? digitalH : analogH; }
    void makeWindow() {
        WNDCLASSW wc{};
        wc.lpfnWndProc = windowProc;
        wc.hInstance = self();
        wc.lpszClassName = L"SpeedFXDial";
        if (!RegisterClassW(&wc) && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) check(HRESULT_FROM_WIN32(GetLastError()), "RegisterClass");
        hwnd = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wc.lpszClassName, L"Better Speedometer", WS_POPUP, 0, 0, 1, 1, game, nullptr, wc.hInstance, nullptr);
        if (!hwnd) check(HRESULT_FROM_WIN32(GetLastError()), "CreateWindowEx");
        SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
    }
    bool place() {
        if (!game || !IsWindow(game)) game = findGame(hwnd);
        if (!game || IsIconic(game)) return false;
        if (hwnd && reinterpret_cast<HWND>(GetWindowLongPtrW(hwnd, GWLP_HWNDPARENT)) != game)
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, reinterpret_cast<LONG_PTR>(game));
        RECT client{};
        POINT origin{0, 0};
        if (!GetClientRect(game, &client) || !ClientToScreen(game, &origin)) return false;
        const float W = float(client.right), H = float(client.bottom);
        if (W < 200 || H < 150) return false;
        const int want = (!st.flightHud && st.style == Digital) ? Digital : Analog;
        const float bw = boxWFor(want), bh = boxHFor(want);
        const float s = std::clamp(std::min({H / 1080.f * .72f * st.size / 100.f, W / bw, H / bh}), .35f, 4.f);
        if (want != style || std::abs(s - scale) > .001f || !pxW) { style = want; resize(s); }
        const int x = origin.x + int((W - pxW) * unit(st.x / 100.f));
        const int y = origin.y + int((H - pxH) * unit(st.y / 100.f));
        RECT now{};
        GetWindowRect(hwnd, &now);
        if (now.left != x || now.top != y || UINT(now.right - now.left) != pxW || UINT(now.bottom - now.top) != pxH)
            SetWindowPos(hwnd, nullptr, x, y, int(pxW), int(pxH), SWP_NOACTIVATE | SWP_NOZORDER);
        return true;
    }
    void resize(float s) {
        scale = s;
        pxW = UINT(std::ceil(boxWFor(style) * s));
        pxH = UINT(std::ceil(boxHFor(style) * s));
        if (!swap) return;
        dc->SetTarget(nullptr);
        target.Reset();
        immediate->ClearState();
        immediate->Flush();
        check(swap->ResizeBuffers(0, pxW, pxH, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT), "Resize swap chain");
        bindTarget();
        dirty = true;
    }
    void setShown(bool on) {
        if (on == shown) return;
        shown = on;
        ShowWindow(hwnd, on ? SW_SHOWNOACTIVATE : SW_HIDE);
        if (on) dirty = true;
    }
    void bindTarget() {
        ComPtr<IDXGISurface> surface;
        check(swap->GetBuffer(0, IID_PPV_ARGS(&surface)), "Get swap-chain surface");
        const auto props = BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED), 96 * scale, 96 * scale);
        check(dc->CreateBitmapFromDxgiSurface(surface.Get(), &props, &target), "Create swap target");
        dc->SetTarget(target.Get());
        dc->SetDpi(96 * scale, 96 * scale);
    }
    void gpu() {
        const UINT flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        HRESULT hr = D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, &d3d, nullptr, &immediate);
        if (FAILED(hr)) check(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_WARP, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, &d3d, nullptr, &immediate), "Create D3D11 device");
        ComPtr<IDXGIDevice> dxgi;
        check(d3d.As(&dxgi), "Query DXGI device");
        ComPtr<IDXGIAdapter> adapter;
        check(dxgi->GetAdapter(&adapter), "Get adapter");
        ComPtr<IDXGIFactory2> dxFactory;
        check(adapter->GetParent(IID_PPV_ARGS(&dxFactory)), "Get DXGI factory");
        DXGI_SWAP_CHAIN_DESC1 desc{};
        desc.Width = pxW; desc.Height = pxH; desc.Format = DXGI_FORMAT_B8G8R8A8_UNORM; desc.SampleDesc.Count = 1;
        desc.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT; desc.BufferCount = 2;
        desc.Scaling = DXGI_SCALING_STRETCH; desc.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL;
        desc.AlphaMode = DXGI_ALPHA_MODE_PREMULTIPLIED;
        desc.Flags = DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT;
        check(dxFactory->CreateSwapChainForComposition(d3d.Get(), &desc, nullptr, &swap), "Create composition swap chain");
        ComPtr<IDXGISwapChain2> swap2;
        if (SUCCEEDED(swap.As(&swap2))) { swap2->SetMaximumFrameLatency(1); frameReady = swap2->GetFrameLatencyWaitableObject(); }
        check(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, factory.GetAddressOf()), "Create D2D factory");
        ComPtr<ID2D1Device> device;
        check(factory->CreateDevice(dxgi.Get(), &device), "Create D2D device");
        check(device->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE, &dc), "Create D2D context");
        bindTarget();
        dc->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        check(DCompositionCreateDevice(dxgi.Get(), IID_PPV_ARGS(&comp)), "Create DirectComposition device");
        check(comp->CreateTargetForHwnd(hwnd, TRUE, &windowTarget), "Create composition target");
        check(comp->CreateVisual(&visual), "Create composition visual");
        check(visual->SetContent(swap.Get()), "Set composition content");
        check(windowTarget->SetRoot(visual.Get()), "Set composition root");
        check(comp->Commit(), "Commit composition");
        if (!write) check(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), reinterpret_cast<IUnknown**>(write.GetAddressOf())), "Create DirectWrite");
        painter.init(dc.Get(), factory.Get(), write.Get());
    }
    void releaseGraphics() noexcept {
        painter.release();
        if (dc) dc->SetTarget(nullptr);
        if (visual) visual->SetContent(nullptr);
        if (windowTarget) windowTarget->SetRoot(nullptr);
        if (comp) comp->Commit();
        if (immediate) { immediate->ClearState(); immediate->Flush(); }
        target.Reset(); dc.Reset(); factory.Reset();
        if (frameReady) { CloseHandle(frameReady); frameReady = nullptr; }
        visual.Reset(); windowTarget.Reset(); comp.Reset(); swap.Reset();
        immediate.Reset(); d3d.Reset();
    }
    void scheduleRecovery(HRESULT hr, const char* source) noexcept {
        say("graphics device lost in %s (0x%08lx), rebuilding", source, static_cast<unsigned long>(hr));
        releaseGraphics();
        rebuilding = true;
        recoverAt = clockNow();
    }
    void recover() noexcept {
        try {
            gpu();
            rebuilding = false;
            dirty = true;
            say("graphics rebuilt");
        } catch (const GraphicsError& e) {
            releaseGraphics();
            recoverAt = clockNow() + 1;
            say("rebuild failed: %s, retrying", e.what());
        }
    }
    State drawn;
    HRESULT draw() {
        dc->BeginDraw();
        dc->Clear(ColorF(0, 0.f));
        painter.paint(drawn, motion, Matrix3x2F::Identity());
        return dc->EndDraw();
    }
    void waitUntil(double wake, bool wakeOnUpdate = true) {
        const double delay = wake - clockNow();
        if (delay <= 0) return;
        HANDLE handles[2]{};
        DWORD count = 0;
        if (wakeOnUpdate) handles[count++] = g_wake;
        DWORD timeout = INFINITE;
        if (std::isfinite(delay)) {
            timeout = DWORD(std::clamp(std::ceil(delay * 1000), 1., 1000.));
            if (timer) {
                LARGE_INTEGER due{};
                due.QuadPart = -static_cast<LONGLONG>((std::max)(1., delay * 10000000));
                if (SetWaitableTimer(timer, &due, 0, nullptr, nullptr, FALSE)) {
                    handles[count++] = timer;
                    timeout = INFINITE;
                }
            }
        }
        MsgWaitForMultipleObjectsEx(count, handles, timeout, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }

public:
    ~Renderer() {
        releaseGraphics();
        if (timer) CloseHandle(timer);
        if (hwnd) DestroyWindow(hwnd);
        UnregisterClassW(L"SpeedFXDial", self());
    }
    void run() {
        constexpr double period = 1. / 60;
        timer = CreateWaitableTimerExW(nullptr, nullptr, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
        if (!timer) timer = CreateWaitableTimerW(nullptr, FALSE, nullptr);
        lastStep = statFrom = clockNow();
        bool graphicsUp = false;
        while (!g_quit) {
            MSG msg{};
            while (PeekMessageW(&msg, nullptr, 0, 0, PM_REMOVE)) { TranslateMessage(&msg); DispatchMessageW(&msg); }
            const double now = clockNow();
            bool layoutChanged = false;
            double lastNews = 0;
            try {
                {
                    std::lock_guard<std::mutex> guard(g_lock);
                    if (g_hasState) {
                        layoutChanged = !hasState || g_pending.show != st.show || g_pending.style != st.style ||
                            g_pending.flightHud != st.flightHud || g_pending.x != st.x || g_pending.y != st.y || g_pending.size != st.size;
                        if (!hasState) {
                            State off = g_pending;
                            off.show = false;
                            motion.settle(off);
                            hasState = true;
                        }
                        st = g_pending;
                        g_hasState = false;
                        dirty = true; // Keep a pending redraw even if the frame deadline hasn't arrived.
                    }
                }
                lastNews = g_lastUpdateTime.load(std::memory_order_relaxed);
                const bool stale = hasState && now - lastNews > .35;
                if (stale) staleUntil = now + .6;
                const bool visible = hasState && st.show && !stale;
                if (!visible && !shown) {
                    lastStep = now;
                    waitUntil(never);
                    continue;
                }

                if (!graphicsUp) {
                    if (!hwnd) {
                        game = findGame(nullptr);
                        if (!game) { waitUntil(std::min(now + .5, lastNews + .35)); continue; }
                        makeWindow();
                    }
                    if (!place()) { waitUntil(std::min(now + .5, lastNews + .35)); continue; }
                    gpu();
                    graphicsUp = true;
                    nextPlace = now + .25;
                    layoutChanged = false;
                    setShown(true);
                    say("dial ready (%ux%u px)", pxW, pxH);
                }
                if (rebuilding) {
                    if (now >= recoverAt) recover();
                    if (rebuilding) { waitUntil(recoverAt); continue; }
                }
                // Visible overlays still track game-window placement at 4 Hz.
                if (now >= nextPlace || layoutChanged) {
                    nextPlace = now + .25;
                    const bool where = place();
                    setShown(where && (visible || motion.entry.x > 0 || motion.entry.active()));
                }
            } catch (const GraphicsError& e) {
                if (graphicsUp && lostDevice(e.code)) { scheduleRecovery(e.code, e.what()); continue; }
                throw;
            }
            const bool stale = now - lastNews > .35;
            State eff = st;
            if (stale) eff.show = false;
            else if (now < staleUntil) eff.sweep = false;
            if (!shown) { lastStep = now; waitUntil(std::min(nextPlace, lastNews + .35)); continue; }
            const bool busy = dirty || motion.busy(eff) || eff.show != motion.wasShown;
            const double renderAt = lastFrame + period;
            const double idleUntil = stale ? nextPlace : std::min(nextPlace, lastNews + .35);
            if (busy && now >= renderAt) {
                if (frameReady) {
                    // Wait for DXGI to offer a back buffer instead of rechecking at 2 ms intervals.
                    const HANDLE handles[] = {frameReady, g_wake};
                    if (MsgWaitForMultipleObjectsEx(2, handles, 50, QS_ALLINPUT, MWMO_INPUTAVAILABLE) != WAIT_OBJECT_0)
                        continue;
                }
                const double frameAt = frameReady ? clockNow() : now;
                const double real = frameAt - lastStep;
                motion.step(eff, real > .1 ? 1. / 60 : std::max(0., real));
                lastStep = frameAt;
                const double t0 = clockNow();
                this->drawn = eff;
                const HRESULT drawResult = draw();
                if (FAILED(drawResult)) {
                    if (lostDevice(drawResult)) { scheduleRecovery(drawResult, "EndDraw"); continue; }
                    say("drawing stopped (0x%08lx)", static_cast<unsigned long>(drawResult));
                    return;
                }
                const HRESULT hr = swap->Present(0, DXGI_PRESENT_DO_NOT_WAIT);
                if (FAILED(hr) && hr != DXGI_ERROR_WAS_STILL_DRAWING) {
                    if (lostDevice(hr)) { scheduleRecovery(hr, "Present"); continue; }
                    say("present stopped (0x%08lx)", static_cast<unsigned long>(hr));
                    return;
                }
                drawTime += clockNow() - t0;
                ++frames;
                lastFrame = frameAt;
                dirty = hr == DXGI_ERROR_WAS_STILL_DRAWING;
                if (!eff.show && !motion.entry.active() && motion.entry.x <= 0) setShown(false);
                if (now - statFrom > 10) {
                    say("%d frames in %.0f s, %.2f ms each to draw", frames, now - statFrom, frames ? drawTime * 1000 / frames : 0.);
                    statFrom = now; frames = 0; drawTime = 0;
                }
            } else {
                if (!busy) lastStep = now;
                waitUntil(busy ? renderAt : idleUntil, !busy);
            }
        }
    }
};

void threadMain() {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    const HRESULT co = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    try {
        Renderer r;
        r.run();
    } catch (const std::exception& e) {
        say("dial stopped: %s", e.what());
    } catch (...) {
        say("dial stopped");
    }
    if (SUCCEEDED(co)) CoUninitialize();
    g_alive = false;
}

// ---- shared offscreen PNG writer helper ----
void writePng(IWICImagingFactory* wic, const wchar_t* path, UINT W, UINT H, const D2D1_MAPPED_RECT& mapped) {
    ComPtr<IWICStream> stream;
    check(wic->CreateStream(&stream), "Create stream");
    check(stream->InitializeFromFilename(path, GENERIC_WRITE), "Open PNG");
    ComPtr<IWICBitmapEncoder> enc;
    check(wic->CreateEncoder(GUID_ContainerFormatPng, nullptr, &enc), "Create PNG encoder");
    check(enc->Initialize(stream.Get(), WICBitmapEncoderNoCache), "Init encoder");
    ComPtr<IWICBitmapFrameEncode> frame;
    check(enc->CreateNewFrame(&frame, nullptr), "New frame");
    check(frame->Initialize(nullptr), "Init frame");
    check(frame->SetSize(W, H), "Frame size");
    WICPixelFormatGUID pf = GUID_WICPixelFormat32bppPBGRA;
    check(frame->SetPixelFormat(&pf), "Frame format");
    check(frame->WritePixels(H, mapped.pitch, mapped.pitch * H, mapped.bits), "Write pixels");
    check(frame->Commit(), "Commit frame");
    check(enc->Commit(), "Commit PNG");
}

}  // namespace

bool start() {
    if (g_alive) return true;
    if (g_thread.joinable()) g_thread.join();
    if (!g_wake) g_wake = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    if (!g_wake) return false;
    {
        std::lock_guard<std::mutex> guard(g_lock);
        g_everSent = false;
        g_hasState = false;
    }
    g_quit = false;
    g_alive = true;
    try { g_thread = std::thread(threadMain); }
    catch (...) { g_alive = false; return false; }
    return true;
}

void stop() {
    g_quit = true;
    if (g_wake) SetEvent(g_wake);
    if (g_thread.joinable()) g_thread.join();
    if (g_wake) { CloseHandle(g_wake); g_wake = nullptr; }
    g_alive = false;
}

bool running() { return g_alive; }

void update(const State& rawState) {
    const double now = clockNow();
    const double previous = g_lastUpdateTime.exchange(now, std::memory_order_relaxed);
    // Hidden updates have no visible telemetry. Preserve only the first hide and the next show.
    const State clean = rawState.show ? sanitize(rawState) : State{};
    bool shouldWake = false;
    {
        std::lock_guard<std::mutex> guard(g_lock);
        if (!g_everSent || (clean.show && now - previous > .35) || (clean.show ? stateChanged(clean, g_pending) : g_pending.show)) {
            if (!clean.show && g_everSent) {
                // Fade the last complete frame rather than fading to a different theme or position.
                g_pending.show = false;
            } else {
                g_pending = clean;
            }
            shouldWake = !g_hasState;
            g_hasState = true;
            g_everSent = true;
        }
    }
    if (shouldWake && g_wake) SetEvent(g_wake);
}

std::vector<std::string> takeLog() {
    std::lock_guard<std::mutex> guard(g_logLock);
    std::vector<std::string> out;
    out.swap(g_log);
    return out;
}

// ---- reference sheets ----------------------------------------------------------------------------------------------------
bool renderSheet(int theme, const wchar_t* pngPath, std::string* error) {
    try {
        constexpr UINT W = 2560, H = 1440;
        ComPtr<ID3D11Device> d3d;
        ComPtr<ID3D11DeviceContext> imm;
        const UINT flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        if (FAILED(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, &d3d, nullptr, &imm)))
            check(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_WARP, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, &d3d, nullptr, &imm), "Create D3D11 device");
        ComPtr<IDXGIDevice> dxgi;
        check(d3d.As(&dxgi), "Query DXGI");
        ComPtr<ID2D1Factory1> factory;
        check(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, factory.GetAddressOf()), "Create D2D factory");
        ComPtr<ID2D1Device> device;
        check(factory->CreateDevice(dxgi.Get(), &device), "Create D2D device");
        ComPtr<ID2D1DeviceContext> dc;
        check(device->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE, &dc), "Create D2D context");
        const auto fmt = PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED);
        ComPtr<ID2D1Bitmap1> canvas, readback;
        auto p1 = BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET, fmt);
        check(dc->CreateBitmap(SizeU(W, H), nullptr, 0, &p1, &canvas), "Create canvas");
        auto p2 = BitmapProperties1(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, fmt);
        check(dc->CreateBitmap(SizeU(W, H), nullptr, 0, &p2, &readback), "Create readback");
        ComPtr<IDWriteFactory> write;
        check(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), reinterpret_cast<IUnknown**>(write.GetAddressOf())), "Create DirectWrite");
        Painter painter;
        painter.init(dc.Get(), factory.Get(), write.Get());
        dc->SetTarget(canvas.Get());
        dc->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        dc->BeginDraw();
        dc->Clear(ColorF(theme == Midnight ? 0x0B0F17 : 0x222327));

        struct Shot { const wchar_t* name; float speed, rpm; int gear, old; float shiftAge; float nos, fuel; bool nosOn, hb, abs, tcs; };
        const Shot shots[4] = {
            {L"idle",    0,   800,  0, 0, 9.f,  .95f, .86f, false, true,  false, false},
            {L"cruise",  87,  2900, 4, 4, 9.f,  .78f, .72f, false, false, false, false},
            {L"redline", 164, 7700, 5, 5, 9.f,  .52f, .64f, true,  false, false, true},
            {L"shift",   164, 6250, 6, 5, .16f, .44f, .61f, false, false, false, false},
        };
        const float sc = 1.18f;
        for (int style = 0; style < 2; ++style) {
            for (int i = 0; i < 4; ++i) {
                State s;
                s.show = true; s.theme = theme; s.style = style; s.units = 1;
                s.hasRpm = true; s.rpm = shots[i].rpm; s.idleRpm = 800; s.redlineRpm = 7000; s.limitRpm = 7800;
                s.hasGear = true; s.gear = shots[i].gear; s.speed = shots[i].speed;
                s.nos = shots[i].nos; s.nosActive = shots[i].nosOn; s.fuel = shots[i].fuel;
                s.handbrake = shots[i].hb; s.abs = shots[i].abs; s.tcs = shots[i].tcs;
                Motion m;
                m.settle(s);
                m.oldGear = shots[i].old; m.shiftAge = shots[i].shiftAge; m.shiftDir = 1;
                m.t = 1.3;
                const float cx = 350 + i * 620.f;
                const float boxW = style ? digitalW : analogW;
                const float x = cx - boxW * sc / 2;
                const float y = style ? 840.f : 115.f;
                painter.paint(s, m, Matrix3x2F::Scale(sc, sc) * Matrix3x2F::Translation(x, y));
                dc->SetTransform(Matrix3x2F::Identity());
                painter.caption(shots[i].name, cx, style ? 1240.f : 700.f);
            }
        }
        dc->SetTransform(Matrix3x2F::Identity());
        ComPtr<ID2D1SolidColorBrush> rule;
        dc->CreateSolidColorBrush(ColorF(0xFFFFFF, .06f), &rule);
        dc->DrawLine(Point2F(140, 775), Point2F(2420, 775), rule.Get(), 1);
        check(dc->EndDraw(), "Draw sheet");
        check(readback->CopyFromBitmap(nullptr, canvas.Get(), nullptr), "Copy sheet");
        D2D1_MAPPED_RECT mapped{};
        check(readback->Map(D2D1_MAP_OPTIONS_READ, &mapped), "Map sheet");
        ComPtr<IWICImagingFactory> wic;
        check(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&wic)), "Create WIC");
        writePng(wic.Get(), pngPath, W, H, mapped);
        readback->Unmap();
        painter.release();
        return true;
    } catch (const std::exception& e) {
        if (error) *error = e.what();
        return false;
    }
}

// ---- dedicated feature showcase sheet (shattered gear, lamps, EV green power, N2O, bright-sand edge test) ----
bool renderFeatureSheet(const wchar_t* pngPath, std::string* error) {
    try {
        constexpr UINT W = 2560, H = 1440;
        ComPtr<ID3D11Device> d3d;
        ComPtr<ID3D11DeviceContext> imm;
        const UINT flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        if (FAILED(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, &d3d, nullptr, &imm)))
            check(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_WARP, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, &d3d, nullptr, &imm), "Create D3D11 device");
        ComPtr<IDXGIDevice> dxgi;
        check(d3d.As(&dxgi), "Query DXGI");
        ComPtr<ID2D1Factory1> factory;
        check(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, factory.GetAddressOf()), "Create D2D factory");
        ComPtr<ID2D1Device> device;
        check(factory->CreateDevice(dxgi.Get(), &device), "Create D2D device");
        ComPtr<ID2D1DeviceContext> dc;
        check(device->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE, &dc), "Create D2D context");
        const auto fmt = PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED);
        ComPtr<ID2D1Bitmap1> canvas, readback;
        auto p1 = BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET, fmt);
        check(dc->CreateBitmap(SizeU(W, H), nullptr, 0, &p1, &canvas), "Create canvas");
        auto p2 = BitmapProperties1(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, fmt);
        check(dc->CreateBitmap(SizeU(W, H), nullptr, 0, &p2, &readback), "Create readback");
        ComPtr<IDWriteFactory> write;
        check(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), reinterpret_cast<IUnknown**>(write.GetAddressOf())), "Create DirectWrite");
        Painter painter;
        painter.init(dc.Get(), factory.Get(), write.Get());
        dc->SetTarget(canvas.Get());
        dc->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        dc->BeginDraw();
        dc->Clear(ColorF(0x14171F));

        // Bottom-right quadrant: bright sand/concrete backdrop to prove ZERO rectangular gradient edges!
        ComPtr<ID2D1SolidColorBrush> sand;
        dc->CreateSolidColorBrush(ColorF(0xD8CCBA), &sand);
        dc->FillRectangle(RectF(1280, 720, 2560, 1440), sand.Get());

        const float sc = 1.45f;
        // 1. Top-Left: Midnight Backlit Dial + Active N2O Boost + Blinking Turn Signal
        {
            State s;
            s.show = true; s.theme = Midnight; s.style = Analog; s.units = 0;
            s.hasRpm = true; s.rpm = 7350; s.redlineRpm = 7000; s.limitRpm = 8000;
            s.hasGear = true; s.gear = 4; s.speed = 148;
            s.nos = .72f; s.nosActive = true; s.fuel = .68f; s.blinkRight = true; s.daylight = 0.1f;
            Motion m; m.settle(s); m.t = 0.15;
            painter.paint(s, m, Matrix3x2F::Scale(sc, sc) * Matrix3x2F::Translation(640 - analogW * sc / 2, 70));
            dc->SetTransform(Matrix3x2F::Identity());
            painter.caption(L"MIDNIGHT DIAL + ACTIVE N2O + TURN SIGNAL ARROW", 640, 665);
        }
        // 2. Top-Right: Crashed Shattered Gear + Perfect Shift / All Lamps + Blinking Low Fuel
        {
            State s;
            s.show = true; s.theme = GranTurismo; s.style = Analog; s.units = 1;
            s.hasRpm = true; s.rpm = 4200; s.redlineRpm = 7000; s.limitRpm = 7800;
            s.hasGear = true; s.gear = 1; s.speed = 38;
            s.gearDamage = 1.0f; s.engineHealth = 0.25f;
            s.handbrake = true; s.abs = true; s.tcs = true; s.offroad = true;
            s.blinkLeft = true; s.blinkRight = true;
            s.fuel = .12f; s.nos = .35f;
            Motion m; m.settle(s); m.t = 0.15;
            painter.paint(s, m, Matrix3x2F::Scale(sc, sc) * Matrix3x2F::Translation(1920 - analogW * sc / 2, 70));
            dc->SetTransform(Matrix3x2F::Identity());
            painter.caption(L"CRASHED GEAR + HAZARDS + ALL 5 LAMPS + BLINKING LOW FUEL", 1920, 665);
        }
        // 3. Bottom-Left: Electric Car Mode (Emerald EV PWR + ERS + 0-100 Launch Timer + Vehicle Banner)
        {
            State s;
            s.show = true; s.theme = Minimal; s.style = Digital; s.units = 1;
            s.hasRpm = true; s.rpm = 5600; s.redlineRpm = 7200; s.limitRpm = 8000;
            s.hasGear = false; s.isElectric = true; s.speed = 112;
            s.fuel = .84f; s.showNos = true; s.nos = .82f; s.nosActive = true;
            snprintf(s.vehicleName, sizeof s.vehicleName, "NEON"); s.vehicleNameAlpha = 1.f;
            snprintf(s.subBanner, sizeof s.subBanner, "0-100  3.14s"); s.subBannerAlpha = 1.f; s.subBannerAccent = true;
            Motion m; m.settle(s); m.t = 1.3;
            painter.paint(s, m, Matrix3x2F::Scale(sc, sc) * Matrix3x2F::Translation(640 - digitalW * sc / 2, 870));
            dc->SetTransform(Matrix3x2F::Identity());
            painter.caption(L"EV MODE (NEON) + EMERALD EV PWR / ERS + 0-100 LAUNCH TIMER", 640, 1340);
        }
        // 4. Bottom-Right: Dedicated Aviation Glass-Cockpit PFD (Helicopter Hover Drift + Horizon + Compass + ALT/VS)
        {
            State s;
            s.show = true; s.flightHud = true; s.isHelicopter = true; s.units = 3; s.altFeet = true;
            s.speed = 24; s.fuel = .78f; s.showNos = false; s.daylight = .85f;
            s.pitchDeg = 6.5f; s.rollDeg = -14.f; s.headingDeg = 274.f;
            s.altVal = 1240.f; s.vsVal = 18.f; s.driftX = .42f; s.driftY = .28f;
            snprintf(s.vehicleName, sizeof s.vehicleName, "MAVERICK"); s.vehicleNameAlpha = 1.f;
            Motion m; m.settle(s); m.t = 1.1;
            painter.paint(s, m, Matrix3x2F::Scale(sc, sc) * Matrix3x2F::Translation(1920 - analogW * sc / 2, 790));
            dc->SetTransform(Matrix3x2F::Identity());
            painter.caption(L"AVIATION GLASS-COCKPIT PFD (HELICOPTER HOVER DRIFT + HORIZON + COMPASS)", 1920, 1340);
        }

        check(dc->EndDraw(), "Draw feature sheet");
        check(readback->CopyFromBitmap(nullptr, canvas.Get(), nullptr), "Copy feature sheet");
        D2D1_MAPPED_RECT mapped{};
        check(readback->Map(D2D1_MAP_OPTIONS_READ, &mapped), "Map feature sheet");
        ComPtr<IWICImagingFactory> wic;
        check(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&wic)), "Create WIC");
        writePng(wic.Get(), pngPath, W, H, mapped);
        readback->Unmap();
        painter.release();
        return true;
    } catch (const std::exception& e) {
        if (error) *error = e.what();
        return false;
    }
}

bool recordGrid(int style, double seconds, int fps, float scale, State (*drive)(double), const wchar_t* folder, std::string* error) {
    try {
        const float boxW = style == Digital ? digitalW : analogW, boxH = style == Digital ? digitalH : analogH;
        const float cellW = boxW * scale, cellH = boxH * scale, gap = 18 * scale;
        const int cols = ThemeCount;
        const UINT W = UINT(std::ceil(cols * cellW + (cols + 1) * gap));
        const UINT H = UINT(std::ceil(cellH + 2 * gap));
        ComPtr<ID3D11Device> d3d;
        ComPtr<ID3D11DeviceContext> imm;
        const UINT flags = D3D11_CREATE_DEVICE_BGRA_SUPPORT;
        if (FAILED(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, &d3d, nullptr, &imm)))
            check(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_WARP, nullptr, flags, nullptr, 0, D3D11_SDK_VERSION, &d3d, nullptr, &imm), "Create D3D11 device");
        ComPtr<IDXGIDevice> dxgi;
        check(d3d.As(&dxgi), "Query DXGI");
        ComPtr<ID2D1Factory1> factory;
        check(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, factory.GetAddressOf()), "Create D2D factory");
        ComPtr<ID2D1Device> device;
        check(factory->CreateDevice(dxgi.Get(), &device), "Create D2D device");
        ComPtr<ID2D1DeviceContext> dc;
        check(device->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE, &dc), "Create D2D context");
        const auto fmt = PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED);
        ComPtr<ID2D1Bitmap1> canvas, readback;
        auto p1 = BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET, fmt);
        check(dc->CreateBitmap(SizeU(W, H), nullptr, 0, &p1, &canvas), "Create canvas");
        auto p2 = BitmapProperties1(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, fmt);
        check(dc->CreateBitmap(SizeU(W, H), nullptr, 0, &p2, &readback), "Create readback");
        ComPtr<IDWriteFactory> write;
        check(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), reinterpret_cast<IUnknown**>(write.GetAddressOf())), "Create DirectWrite");
        ComPtr<IWICImagingFactory> wic;
        check(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&wic)), "Create WIC");
        Painter painter;
        painter.init(dc.Get(), factory.Get(), write.Get());
        dc->SetTarget(canvas.Get());
        dc->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        ComPtr<ID2D1LinearGradientBrush> sky;
        {
            const D2D1_GRADIENT_STOP stops[] = {{0, ColorF(0x2A2D36)}, {1, ColorF(0x15161A)}};
            ComPtr<ID2D1GradientStopCollection> coll;
            check(dc->CreateGradientStopCollection(stops, 2, &coll), "Background stops");
            check(dc->CreateLinearGradientBrush(LinearGradientBrushProperties(Point2F(0, 0), Point2F(0, float(H))), coll.Get(), &sky), "Background");
        }
        Motion m;
        State first = drive(0);
        first.show = false;
        m.settle(first);
        const int frames = int(seconds * fps);
        for (int f = 0; f < frames; ++f) {
            State s = drive(double(f) / fps);
            s.style = style;
            m.step(s, 1.0 / fps);
            dc->BeginDraw();
            dc->SetTransform(Matrix3x2F::Identity());
            dc->FillRectangle(RectF(0, 0, float(W), float(H)), sky.Get());
            for (int t = 0; t < ThemeCount; ++t) {
                State one = s;
                one.theme = t;
                const float x = gap + t * (cellW + gap);
                painter.paint(one, m, Matrix3x2F::Scale(scale, scale) * Matrix3x2F::Translation(x, gap));
            }
            check(dc->EndDraw(), "Draw frame");
            check(readback->CopyFromBitmap(nullptr, canvas.Get(), nullptr), "Copy frame");
            D2D1_MAPPED_RECT mapped{};
            check(readback->Map(D2D1_MAP_OPTIONS_READ, &mapped), "Map frame");
            wchar_t path[600];
            swprintf(path, 600, L"%ls\\frame-%04d.png", folder, f);
            writePng(wic.Get(), path, W, H, mapped);
            readback->Unmap();
        }
        painter.release();
        return true;
    } catch (const std::exception& e) {
        if (error) *error = e.what();
        return false;
    }
}

}  // namespace speedfx
