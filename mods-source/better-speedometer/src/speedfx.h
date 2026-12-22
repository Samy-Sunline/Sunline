// SpeedFX: the Better Speedometer's dial, drawn on the GPU in its own small window over the game.
// Same engine as ViceWave's animated card: Direct2D on a DirectComposition swap chain, one thread of its own.
// The add-on fills a State on its tick and calls update(); SpeedFX animates between the values it gets.
#pragma once
#include <string>
#include <vector>

namespace speedfx {

enum Theme {
    GranTurismo = 0,
    Cyber = 1,
    Street = 2,
    Minimal = 3,
    Midnight = 4,
    ThemeCount = 5
};
enum Style { Analog = 0, Digital = 1 };

struct State {
    bool show = false;          // in a vehicle and the dial belongs on screen
    int theme = GranTurismo;
    int style = Analog;
    float speed = 0;            // already in display units
    int units = 1;              // 0 mph, 1 km/h, 2 m/s, 3 kt (label only)
    char vehicleName[48]{};     // optional vehicle title banner (fades in on entry)
    float vehicleNameAlpha = 0; // 0..1 visibility of vehicle title banner
    char subBanner[48]{};       // 0-100/0-60 launch timer or micro-readout
    float subBannerAlpha = 0;   // 0..1 visibility of sub-banner
    bool subBannerAccent = false; // true: emerald highlight (launch result), false: crisp ice/white
    bool flightHud = false;     // dedicated aviation glass-cockpit PFD (Planes & Helicopters)
    bool isHelicopter = false;  // enables hover drift vector inside artificial horizon
    bool altFeet = true;        // true: FT, false: M
    float pitchDeg = 0;         // aircraft nose pitch (-90..+90 deg)
    float rollDeg = 0;          // aircraft roll bank (-180..+180 deg)
    float headingDeg = 0;       // compass heading (0..360 deg, 0=N, 90=E)
    float altVal = 0;           // altitude in FT or M
    float vsVal = 0;            // vertical speed in FT/s or M/s
    float driftX = 0, driftY = 0; // normalized helicopter hover drift (-1..+1)
    bool hasRpm = false;        // false: the dial and bar follow speed instead
    float rpm = 0;              // engine speed now
    float idleRpm = 800;
    float redlineRpm = 6500;    // where the red zone starts
    float limitRpm = 7000;      // the engine's top speed (rev limiter)
    float topSpeed = 240;       // display units; used when there's no RPM
    bool hasGear = false;
    int gear = 0;               // -1 reverse, 0 neutral, 1.. forward
    bool abs = false, tcs = false, stm = false; // abs=brake, tcs=slip/skid, stm=offroad
    bool handbrake = false;     // (P) parking brake / handbrake lamp
    bool offroad = false;       // off-road surface indicator
    bool blinkLeft = false;     // left turn signal arrow
    bool blinkRight = false;    // right turn signal arrow
    bool assists = true;        // draw the dashboard lamps (P, ABS, Skid, Offroad)
    bool sweep = true;          // needle sweep when the dial comes on
    bool shiftLights = true;    // sequential shift-light LEDs / shift flash near redline
    bool perfectShift = true;   // emerald flash on gear ring when upshifting in optimal RPM window
    float gforceScale = 1.0f;   // 0 = off, 1.0 = default, up to 2.5 = strong physical HUD sway
    float daylight = 0.5f;      // 0 = night (deeper glow), 1 = bright noon (richer vignette contrast)
    float latG = 0;             // lateral G (+ right turn, - left turn)
    float lonG = 0;             // longitudinal G (+ accel, - braking)
    bool isElectric = false;    // electric vehicle (green power / battery gauge)
    float fuel = 1.0f;          // 0..1 fuel or battery level
    bool showFuel = true;       // draw fuel / EV power gauge
    float nos = 1.0f;           // 0..1 N2O tank level
    bool nosActive = false;     // currently firing N2O boost
    bool showNos = true;        // draw N2O arc gauge
    float engineHealth = 1.0f;  // 0..1 engine health (1=pristine, <0.65 amber, <0.35 red)
    float gearDamage = 0.0f;    // 0..1 shattered glass cracks on gear indicator after crash
    unsigned accent = 0xFF2D7A; // red zone, gear ring and shift arc colour (0xRRGGBB)
    float opacity = 1;          // 0.1 .. 1
    float x = 100, y = 100;     // percent of the free space in the game window
    float size = 100;           // master scale percent
    float dialScale = 1.0f;     // individual scale: main dial / RPM bar (0.6 .. 1.6)
    float speedScale = 1.0f;    // individual scale: speed digits + units (0.6 .. 1.6)
    float gearScale = 1.0f;     // individual scale: gear badge (0.6 .. 1.6)
    float lampsScale = 1.0f;    // individual scale: dashboard warning lamps (0.6 .. 1.6)
    float gaugesScale = 1.0f;   // individual scale: fuel & N2O/ERS bars (0.6 .. 1.6)
};

bool start();
void stop();
bool running();
void update(const State& state);
std::vector<std::string> takeLog();

// Draws reference sheets (4 states x analog/digital) for one theme into a PNG. For design checks; no window needed.
bool renderSheet(int theme, const wchar_t* pngPath, std::string* error = nullptr);

// Draws a dedicated showcase sheet highlighting new features (shattered gear, lamps, EV green power, N2O, G-force).
bool renderFeatureSheet(const wchar_t* pngPath, std::string* error = nullptr);

// Records all four themes side by side in one style as numbered PNG frames (frame-0000.png ...), driven by `drive`
// (the State at time t). For the README's animation; no window needed.
bool recordGrid(int style, double seconds, int fps, float scale, State (*drive)(double t), const wchar_t* folder,
                std::string* error = nullptr);

}  // namespace speedfx
