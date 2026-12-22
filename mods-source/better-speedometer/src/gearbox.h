// The player's gearbox and engine: gear, engine speed, idle and redline, read from the game's own vehicle
// components (build 1.0.2.1 only; speed alone anywhere else). Read-only: nothing is patched or hooked.
// The component path comes from Kerosene 0.14's Drivetrain & Sound (MIT); see gearbox.cpp.
#pragma once
#include <cstdint>
#include <string>

namespace gearbox {

struct Reading {
    bool found = false;       // the player's gearbox is known
    bool hasRpm = false;      // the engine speed came in recently
    bool isElectric = false;  // electric powertrain (green power gauge)
    bool hasNativeNos = false;// real VC nitrous tank (C12 + 0xA8 > 0)
    bool nativeNosActive = false; // C12 + 0xAC
    float nativeNos = 0;      // 0..1 (C12 + 0xA4 / C12 + 0xA8)
    int gear = 0;             // -1 reverse, 0 neutral, 1.. forward
    int gears = 0;            // forward gears
    float rpm = 0, idleRpm = 0, limitRpm = 0;
    float wheelSpeedMps = -1; // driven wheel speed (m/s), < 0 when unavailable
};

bool supported();                         // the game build and the code we rely on match
bool attach();                            // kept for the add-on's start-up; nothing to install
void detach();
// Once a frame from the game's thread, with the player's vehicle (the 16-byte script handle) or nullptr on foot.
Reading update(const void* vehicleHandle, float speedMps, uint64_t modelKey = 0);
std::string describe();                   // for the menu: where things stand
std::string takeLog();                    // a line for the log, or ""

}  // namespace gearbox
