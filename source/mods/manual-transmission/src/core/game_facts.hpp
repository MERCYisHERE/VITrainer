// Game facts for GTA VI Xbox Series build 1.0.2.1 (game_scarlett_master.exe).
//
// All values come from Manual-6's SPEC.md by jackonick (GPL-3.0-or-later),
// https://github.com/jackonick/Manual-6, commit b81bb19. What each value means,
// where it came from and how sure we are: docs/facts/.
// RVAs are relative to the image base; VISE's target_image() gives the base.
#pragma once

#include <array>
#include <cstdint>
#include <string_view>

namespace mt::game {

inline constexpr std::string_view kSupportedBuild = "1.0.2.1";

// ---- Gearbox update ----------------------------------------------------------
// rcx = gearbox, xmm1 = throttle 0..1, xmm2 = idle rad/s, xmm3 = top rad/s,
// 5th arg ([rsp+0x28] at entry) = engine speed rad/s, then 9 more stack args
// (14 in all); returns nothing its caller reads. Signature: plugin/gearbox_hook.cpp.
inline constexpr std::uint64_t kGearboxUpdateRva = 0x5199c60;
// push r15; push r14; push r13; push r12
inline constexpr std::array<std::uint8_t, 8> kGearboxUpdatePrologue = {
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54};

// ---- The driver's pedals ------------------------------------------------------
// The player's vehicle input turns the triggers into throttle and brake here, once a frame:
//   (rcx = input, xmm1 = gas - brake, xmm2 = throttle now, r9 = &throttle, 5th = &brake)
// Its one caller (0x381d730) keeps gas right below the throttle it passes, and brake below that.
// input+0x08 = the vehicle's controls; controls+0x08 = the vehicle (low 4 bits are flags);
// vehicle+0x9c = its entity id. input+0x104 = since when the car has stood still.
inline constexpr std::uint64_t kPedalsRva = 0x381f840;
// push r15; push r14; push rsi; push rdi; push rbp; push rbx; sub rsp, 0x88
inline constexpr std::array<std::uint8_t, 15> kPedalsPrologue = {0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53,
                                                                 0x48, 0x81, 0xec, 0x88, 0x00, 0x00, 0x00};
inline constexpr std::uint32_t kInputControls = 0x08;
inline constexpr std::uint32_t kInputStoppedAt = 0x104;
inline constexpr std::uint32_t kControlsVehicle = 0x08;
inline constexpr std::uint32_t kVehicleId = 0x9c;

// Both pedals down: whether this is a burnout, in which case the game uses the raw pedals.
//   (rcx = controls, xmm1 = gas, xmm2 = brake, r9b, two more bytes on the stack) -> bool
inline constexpr std::uint64_t kBurnoutRva = 0x3d1f3e0;
inline constexpr std::array<std::uint8_t, 14> kBurnoutPrologue = {0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec,
                                                                  0x68, 0xc5, 0xf8, 0x29, 0x7c, 0x24, 0x50};

// (entity id) -> the vehicle's gearbox component or null; the gearbox is 0x10 into it.
inline constexpr std::uint64_t kGearboxOfRva = 0x5056860;
inline constexpr std::uint32_t kGearboxInComponent = 0x10;

// ---- The game's GameInput import ----------------------------------------------
// Its import descriptor and what that has to say (the same one VISE and VITrainer check).
inline constexpr std::uint32_t kGameInputImport = 0x06791dd4;
inline constexpr std::uint32_t kGameInputName = 0x06798b45;   // "GameInput.dll"
inline constexpr std::uint32_t kGameInputNames = 0x06792a98;  // OriginalFirstThunk
inline constexpr std::uint32_t kGameInputThunk = 0x06793f10;  // FirstThunk: GameInputCreate

// ---- Gearbox fields (offsets from the gearbox pointer) -----------------------
namespace gearbox {
inline constexpr std::uint32_t kHandling = 0x08;      // ptr
inline constexpr std::uint32_t kRatios = 0x28;        // ptr to f32 per gear index
inline constexpr std::uint32_t kDriveState = 0x50;    // i32: 0 full, 1/2 full unless kNoTorque, 3 none, 4 x clutch
inline constexpr std::uint32_t kClutchNow = 0x58;     // f32
inline constexpr std::uint32_t kClutchTarget = 0x60;  // f32
inline constexpr std::uint32_t kNoTorque = 0x6c;      // u8
inline constexpr std::uint32_t kShiftTimer = 0x70;    // f32
inline constexpr std::uint32_t kEngaged = 0xc4;       // i32
inline constexpr std::uint32_t kWanted = 0xcc;        // i32
inline constexpr std::uint32_t kCount = 0xd4;         // i32
inline constexpr std::uint32_t kHighest = 0xd8;       // i32
inline constexpr std::uint32_t kLowest = 0xdc;        // i32
inline constexpr std::uint32_t kLimiterTop = 0xe0;    // i32
inline constexpr std::uint32_t kReverse = 0xe4;       // i32, -1 = none
inline constexpr std::uint32_t kFirst = 0xe8;         // i32

inline constexpr std::int32_t kDriveStateNone = 3;    // no torque to the wheels (the clutch)
}  // namespace gearbox

// ---- Natives (called by hash through VISE) -----------------------------------
namespace native {
inline constexpr std::uint64_t kPlayerPedId = 0x6471F11FF69D8A77ull;  // () -> ped (2 cells)
inline constexpr std::uint64_t kIsPedSittingInAnyVehicle = 0x124601077D955A79ull;
inline constexpr std::uint64_t kIsPedOnFoot = 0x4C80A64DFE011982ull;
inline constexpr std::uint64_t kGetEntitySpeed = 0x5ACC207E04945AEFull;
inline constexpr std::uint64_t kIsScreenFadedOut = 0x20D007B80AB8D37Full;         // () -> bool
inline constexpr std::uint64_t kGetIsLoadingScreenActive = 0x6F9A64F38E2B40A7ull;  // () -> bool
// GRAPHICS::_DRAW_SCRIPT_SPRITE_WITH_UV: dict key u64, texture hash u32, centre x, centre y, w, h (screen
// shares), heading (rad), r, g, b, a (0..255 ints), u1, v1, u2, v2 -> nothing (VISE's UI kit).
inline constexpr std::uint64_t kDrawScriptSpriteWithUv = 0x9F47B86CD5A28148ull;
inline constexpr std::uint64_t kGetFrameCount = 0x030EFF3E882056A7ull;  // MISC::GET_FRAME_COUNT () -> int
}  // namespace native

// ---- Tuning from Manual-6 ----------------------------------------------------
inline constexpr float kOverRevLimit = 1.15f;  // refuse a downshift above 115% of top speed (xmm3, the redline)

}  // namespace mt::game
