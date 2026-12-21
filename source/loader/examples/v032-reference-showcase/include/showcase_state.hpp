#pragma once

/*
 * Pure C++20 state, validation, and formatting helpers for the VISE v0.3.2
 * Flagship Reference Showcase (GTA VI 1.0.2.1).
 *
 * Kept header-only and free of platform/host dependencies so unit tests can
 * verify finite-float sanitization, radian-to-degree heading conversion,
 * preset cycling, and deterministic shutdown-restore tracking offline.
 */

#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <string>
#include <string_view>

namespace vise::showcase {

inline constexpr float kPi = 3.14159265358979323846f;
inline constexpr float kRadToDeg = 180.0f / kPi;
inline constexpr double kMaxTickDtSeconds = 0.25;
inline constexpr float kDefaultSlowMoScale = 0.35f;

struct EnvironmentPreset {
    std::string_view label;
    int32_t hours;
    int32_t minutes;
    std::string_view weather_name;
};

inline constexpr std::array<EnvironmentPreset, 3> kPresets = {{
    {"Golden Hour", 18, 30, "extrasunny"},
    {"Neon Midnight", 23, 45, "clear"},
    {"Tropical Storm", 14, 15, "thunder"},
}};

struct RestoreFlags {
    bool godmode_active = false;
    bool slow_motion_active = false;
    bool police_ignore_active = false;
    bool clock_paused_by_mod = false;

    [[nodiscard]] constexpr bool any_dirty() const noexcept
    {
        return godmode_active || slow_motion_active || police_ignore_active || clock_paused_by_mod;
    }

    constexpr void clear() noexcept
    {
        godmode_active = false;
        slow_motion_active = false;
        police_ignore_active = false;
        clock_paused_by_mod = false;
    }
};

struct Vec3f {
    float x = 0.0f;
    float y = 0.0f;
    float z = 0.0f;
};

struct ShowcaseSnapshot {
    uint32_t protagonist_hash = 0u;
    Vec3f position{};
    float heading_rad = 0.0f;
    float ground_z = 0.0f;
    bool ground_valid = false;
    bool in_vehicle = false;
    float speed_mps = 0.0f;
    int32_t clock_hours = 0;
    int32_t clock_minutes = 0;
    bool valid = false;
};

[[nodiscard]] inline bool is_valid_dt(double dt_seconds) noexcept
{
    return std::isfinite(dt_seconds) && dt_seconds > 0.0;
}

[[nodiscard]] inline double clamp_dt(double dt_seconds) noexcept
{
    if (!is_valid_dt(dt_seconds))
        return 0.0;
    return dt_seconds > kMaxTickDtSeconds ? kMaxTickDtSeconds : dt_seconds;
}

[[nodiscard]] inline float sanitize_finite(float value, float fallback = 0.0f) noexcept
{
    return std::isfinite(value) ? value : fallback;
}

[[nodiscard]] inline bool is_finite_vec3(Vec3f v) noexcept
{
    return std::isfinite(v.x) && std::isfinite(v.y) && std::isfinite(v.z);
}

[[nodiscard]] inline float sanitize_unit_scale(float value) noexcept
{
    if (!std::isfinite(value))
        return 0.0f;
    if (value < 0.0f)
        return 0.0f;
    if (value > 1.0f)
        return 1.0f;
    return value;
}

[[nodiscard]] inline float normalize_heading_deg(float heading_rad) noexcept
{
    if (!std::isfinite(heading_rad))
        return 0.0f;
    float deg = std::fmod(heading_rad * kRadToDeg, 360.0f);
    if (deg < 0.0f)
        deg += 360.0f;
    if (deg >= 360.0f || deg == 0.0f)
        deg = 0.0f;
    return deg;
}

[[nodiscard]] constexpr std::size_t next_preset_index(std::size_t current) noexcept
{
    return (current + 1u) % kPresets.size();
}

[[nodiscard]] constexpr std::string_view protagonist_label(uint32_t hash) noexcept
{
    if (hash == 0x072B3FF4u)
        return "Jason";
    if (hash == 0xD058819Fu)
        return "Lucia";
    return "Unknown";
}

[[nodiscard]] inline std::string format_snapshot(const ShowcaseSnapshot& snap,
                                                 const RestoreFlags& flags)
{
    const std::string_view who = protagonist_label(snap.protagonist_hash);
    const float hdg_deg = normalize_heading_deg(snap.heading_rad);
    const float speed_kph = sanitize_finite(snap.speed_mps) * 3.6f;

    std::array<char, 256> buf{};
    const int written = std::snprintf(
        buf.data(), buf.size(),
        "v032-showcase: [%.*s] pos=(%.1f, %.1f, %.1f) ground=%.1f(%s) | hdg=%.1f deg | "
        "%.1f KPH [%s] | %02d:%02d | god=%d slowmo=%d stealth=%d",
        static_cast<int>(who.size()), who.data(),
        static_cast<double>(sanitize_finite(snap.position.x)),
        static_cast<double>(sanitize_finite(snap.position.y)),
        static_cast<double>(sanitize_finite(snap.position.z)),
        static_cast<double>(sanitize_finite(snap.ground_z)),
        snap.ground_valid ? "ok" : "n/a",
        static_cast<double>(hdg_deg),
        static_cast<double>(speed_kph),
        snap.in_vehicle ? "VEH" : "FOOT",
        snap.clock_hours, snap.clock_minutes,
        flags.godmode_active ? 1 : 0,
        flags.slow_motion_active ? 1 : 0,
        flags.police_ignore_active ? 1 : 0);

    if (written <= 0)
        return {};
    const auto len = static_cast<std::size_t>(written) < buf.size()
                         ? static_cast<std::size_t>(written)
                         : buf.size() - 1u;
    return std::string(buf.data(), len);
}

} /* namespace vise::showcase */
