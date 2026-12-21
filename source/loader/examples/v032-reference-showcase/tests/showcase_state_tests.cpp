#include "showcase_state.hpp"

#include <cmath>
#include <cstdio>
#include <limits>
#include <string>
#include <string_view>

namespace {

int g_failures = 0;

void check_true(bool cond, const char* expr, int line)
{
    if (!cond) {
        std::fprintf(stderr, "FAIL [line %d]: %s\n", line, expr);
        ++g_failures;
    }
}

void check_near(float actual, float expected, float eps, const char* expr, int line)
{
    if (!std::isfinite(actual) || std::fabs(actual - expected) > eps) {
        std::fprintf(stderr, "FAIL [line %d]: %s -> actual=%.6f expected=%.6f\n",
                     line, expr, static_cast<double>(actual), static_cast<double>(expected));
        ++g_failures;
    }
}

#define CHECK(expr) check_true((expr), #expr, __LINE__)
#define CHECK_NEAR(a, b, eps) check_near((a), (b), (eps), #a, __LINE__)

void test_dt_and_float_guards()
{
    using namespace vise::showcase;

    CHECK(is_valid_dt(0.016));
    CHECK(!is_valid_dt(0.0));
    CHECK(!is_valid_dt(-0.01));
    CHECK(!is_valid_dt(std::numeric_limits<double>::quiet_NaN()));
    CHECK(!is_valid_dt(std::numeric_limits<double>::infinity()));

    CHECK(clamp_dt(0.016) == 0.016);
    CHECK(clamp_dt(5.0) == kMaxTickDtSeconds);
    CHECK(clamp_dt(std::numeric_limits<double>::quiet_NaN()) == 0.0);

    CHECK_NEAR(sanitize_finite(42.5f), 42.5f, 1e-6f);
    CHECK_NEAR(sanitize_finite(std::numeric_limits<float>::quiet_NaN(), 1.0f), 1.0f, 1e-6f);
    CHECK_NEAR(sanitize_finite(std::numeric_limits<float>::infinity(), 0.0f), 0.0f, 1e-6f);

    CHECK(is_finite_vec3({1.0f, -2.0f, 3.0f}));
    CHECK(!is_finite_vec3({1.0f, std::numeric_limits<float>::quiet_NaN(), 3.0f}));

    CHECK_NEAR(sanitize_unit_scale(-0.5f), 0.0f, 1e-6f);
    CHECK_NEAR(sanitize_unit_scale(0.4f), 0.4f, 1e-6f);
    CHECK_NEAR(sanitize_unit_scale(2.5f), 1.0f, 1e-6f);
    CHECK_NEAR(sanitize_unit_scale(std::numeric_limits<float>::quiet_NaN()), 0.0f, 1e-6f);
}

void test_heading_and_presets()
{
    using namespace vise::showcase;

    CHECK_NEAR(normalize_heading_deg(0.0f), 0.0f, 1e-4f);
    CHECK_NEAR(normalize_heading_deg(kPi * 0.5f), 90.0f, 1e-3f);
    CHECK_NEAR(normalize_heading_deg(-kPi * 0.5f), 270.0f, 1e-3f);
    CHECK_NEAR(normalize_heading_deg(std::numeric_limits<float>::quiet_NaN()), 0.0f, 1e-6f);

    CHECK(next_preset_index(0u) == 1u);
    CHECK(next_preset_index(1u) == 2u);
    CHECK(next_preset_index(2u) == 0u);
    CHECK(protagonist_label(0x072B3FF4u) == "Jason");
    CHECK(protagonist_label(0xD058819Fu) == "Lucia");
    CHECK(protagonist_label(0x12345678u) == "Unknown");
}

void test_restore_flags_and_formatting()
{
    using namespace vise::showcase;

    RestoreFlags flags{};
    CHECK(!flags.any_dirty());
    flags.slow_motion_active = true;
    flags.godmode_active = true;
    CHECK(flags.any_dirty());

    ShowcaseSnapshot snap{};
    snap.protagonist_hash = 0xD058819Fu;
    snap.position = {-1102.2f, 789.8f, 5.5f};
    snap.heading_rad = kPi;
    snap.ground_z = 5.0f;
    snap.ground_valid = true;
    snap.in_vehicle = true;
    snap.speed_mps = 20.0f;
    snap.clock_hours = 18;
    snap.clock_minutes = 30;
    snap.valid = true;

    const std::string line = format_snapshot(snap, flags);
    CHECK(line.find("Lucia") != std::string::npos);
    CHECK(line.find("ground=5.0(ok)") != std::string::npos);
    CHECK(line.find("180.0 deg") != std::string::npos);
    CHECK(line.find("72.0 KPH [VEH]") != std::string::npos);
    CHECK(line.find("god=1 slowmo=1 stealth=0") != std::string::npos);

    flags.clear();
    CHECK(!flags.any_dirty());
}

} // namespace

int main()
{
    test_dt_and_float_guards();
    test_heading_and_presets();
    test_restore_flags_and_formatting();

    if (g_failures != 0) {
        std::fprintf(stderr, "showcase_state_tests: %d failure(s)\n", g_failures);
        return 1;
    }
    std::printf("showcase_state_tests: all checks passed\n");
    return 0;
}
