#include <vise/overlay_hdr.hpp>

#include <cmath>
#include <cstdio>
#include <cstring>

namespace {

int g_failures = 0;

void check(bool cond, const char* expr, int line)
{
    if (!cond) {
        std::fprintf(stderr, "FAIL line %d: %s\n", line, expr);
        ++g_failures;
    }
}

#define CHECK(expr) check((expr), #expr, __LINE__)

bool near(float a, float b, float eps = 1.0e-4f)
{
    return std::fabs(a - b) <= eps;
}

bool near_rgb(vise::core::OverlayRgb c, float r, float g, float b, float eps = 1.0e-4f)
{
    return near(c.r, r, eps) && near(c.g, g, eps) && near(c.b, b, eps);
}

using vise::core::OverlayHdrMode;
using vise::core::OverlayRgb;
using vise::core::OverlayRgba;

void test_settings()
{
    const auto def = vise::core::overlay_hdr_settings_from_env(nullptr, nullptr);
    CHECK(def.enabled);
    CHECK(near(def.paper_white_nits, 200.0f));

    const auto empty = vise::core::overlay_hdr_settings_from_env("", "");
    CHECK(empty.enabled);
    CHECK(near(empty.paper_white_nits, 200.0f));

    const auto off = vise::core::overlay_hdr_settings_from_env(" off ", "150");
    CHECK(!off.enabled);
    CHECK(near(off.paper_white_nits, 150.0f));

    CHECK(!vise::core::overlay_hdr_settings_from_env("OFF", nullptr).enabled);
    CHECK(!vise::core::overlay_hdr_settings_from_env("0", nullptr).enabled);
    CHECK(!vise::core::overlay_hdr_settings_from_env("false", nullptr).enabled);
    CHECK(!vise::core::overlay_hdr_settings_from_env("No", nullptr).enabled);
    CHECK(vise::core::overlay_hdr_settings_from_env("on", nullptr).enabled);

    CHECK(near(vise::core::overlay_hdr_settings_from_env(nullptr, "50").paper_white_nits, 80.0f));
    CHECK(near(vise::core::overlay_hdr_settings_from_env(nullptr, "5000").paper_white_nits, 1000.0f));
    CHECK(near(vise::core::overlay_hdr_settings_from_env(nullptr, "abc").paper_white_nits, 200.0f));
    CHECK(near(vise::core::overlay_hdr_settings_from_env(nullptr, "200nits").paper_white_nits, 200.0f));
    CHECK(near(vise::core::overlay_hdr_settings_from_env(nullptr, " 320.5 ").paper_white_nits, 320.5f));
    CHECK(near(vise::core::overlay_hdr_settings_from_env(nullptr, "-10").paper_white_nits, 200.0f));
}

void test_classify()
{
    using vise::core::classify_overlay_hdr;
    constexpr int32_t unk = vise::core::kOverlayColorSpaceUnknown;
    constexpr int32_t g22 = vise::core::kOverlayColorSpaceRgbFullG22NoneP709;
    constexpr int32_t g10 = vise::core::kOverlayColorSpaceRgbFullG10NoneP709;
    constexpr int32_t pq = vise::core::kOverlayColorSpaceRgbFullG2084NoneP2020;
    constexpr int32_t pq_studio = vise::core::kOverlayColorSpaceRgbStudioG2084NoneP2020;
    constexpr uint32_t r8 = vise::core::kOverlayFormatR8G8B8A8Unorm;
    constexpr uint32_t b8 = vise::core::kOverlayFormatB8G8R8A8Unorm;
    constexpr uint32_t r8t = vise::core::kOverlayFormatR8G8B8A8Typeless;
    constexpr uint32_t r10 = vise::core::kOverlayFormatR10G10B10A2Unorm;
    constexpr uint32_t r10t = vise::core::kOverlayFormatR10G10B10A2Typeless;
    constexpr uint32_t f16 = vise::core::kOverlayFormatR16G16B16A16Float;
    constexpr uint32_t f16t = vise::core::kOverlayFormatR16G16B16A16Typeless;

    CHECK(classify_overlay_hdr(r8, pq, pq, false) == OverlayHdrMode::sdr);
    CHECK(classify_overlay_hdr(b8, g10, pq, false) == OverlayHdrMode::sdr);
    CHECK(classify_overlay_hdr(r8t, unk, pq, false) == OverlayHdrMode::sdr);
    CHECK(classify_overlay_hdr(vise::core::kOverlayFormatB8G8R8A8Typeless, unk, pq, false) ==
          OverlayHdrMode::sdr);

    CHECK(classify_overlay_hdr(r10, g22, pq, false) == OverlayHdrMode::sdr);
    CHECK(classify_overlay_hdr(r10, unk, g22, false) == OverlayHdrMode::sdr);
    CHECK(classify_overlay_hdr(r10, unk, unk, false) == OverlayHdrMode::sdr);
    CHECK(classify_overlay_hdr(r10t, pq, g22, false) == OverlayHdrMode::pq);
    CHECK(classify_overlay_hdr(r10, unk, pq, false) == OverlayHdrMode::pq);
    CHECK(classify_overlay_hdr(r10, pq_studio, g22, false) == OverlayHdrMode::pq);
    CHECK(classify_overlay_hdr(r10, unk, pq, true) == OverlayHdrMode::sdr);

    CHECK(classify_overlay_hdr(f16, g10, g22, false) == OverlayHdrMode::scrgb);
    CHECK(classify_overlay_hdr(f16t, unk, pq, false) == OverlayHdrMode::scrgb);
    CHECK(classify_overlay_hdr(f16, unk, g10, false) == OverlayHdrMode::scrgb);
    CHECK(classify_overlay_hdr(f16, g22, pq, false) == OverlayHdrMode::sdr);
    CHECK(classify_overlay_hdr(f16, unk, g22, false) == OverlayHdrMode::sdr);
    CHECK(classify_overlay_hdr(f16, unk, unk, false) == OverlayHdrMode::sdr);
    CHECK(classify_overlay_hdr(f16, g10, pq, true) == OverlayHdrMode::sdr);

    char label[64]{};
    vise::core::overlay_dxgi_format_label(f16, label, sizeof(label));
    CHECK(std::strcmp(label, "R16G16B16A16_FLOAT") == 0);
    vise::core::overlay_dxgi_format_label(r10t, label, sizeof(label));
    CHECK(std::strcmp(label, "R10G10B10A2_TYPELESS") == 0);
    vise::core::overlay_dxgi_format_label(99u, label, sizeof(label));
    CHECK(std::strcmp(label, "fmt99") == 0);
    CHECK(std::strcmp(vise::core::overlay_hdr_mode_name(OverlayHdrMode::scrgb), "scRGB") == 0);
    CHECK(std::strcmp(vise::core::overlay_hdr_mode_name(OverlayHdrMode::pq), "pq") == 0);
}

void test_color_math()
{
    CHECK(near(vise::core::srgb_channel_to_linear(0.0f), 0.0f));
    CHECK(near(vise::core::srgb_channel_to_linear(1.0f), 1.0f));
    CHECK(near(vise::core::srgb_channel_to_linear(0.04045f), 0.04045f / 12.92f));
    CHECK(near(vise::core::srgb_channel_to_linear(-1.0f), 0.0f));
    const float mid = vise::core::srgb_channel_to_linear(0.5f);
    CHECK(mid > 0.2f && mid < 0.22f);

    const OverlayRgb white{1.0f, 1.0f, 1.0f};
    CHECK(near_rgb(vise::core::srgb_to_scrgb(white, 80.0f), 1.0f, 1.0f, 1.0f));
    CHECK(near_rgb(vise::core::srgb_to_scrgb(white, 200.0f), 2.5f, 2.5f, 2.5f));
    CHECK(near_rgb(vise::core::srgb_to_scrgb(OverlayRgb{}, 200.0f), 0.0f, 0.0f, 0.0f));
    // Below the clamp the helper still floors at 80 nits, so 1.0 linear.
    CHECK(near_rgb(vise::core::srgb_to_scrgb(white, 10.0f), 1.0f, 1.0f, 1.0f));

    const OverlayRgb rec2020 = vise::core::linear_rec709_to_rec2020(white);
    CHECK(near_rgb(rec2020, 1.0f, 1.0f, 1.0f, 2.0e-4f));

    CHECK(near(vise::core::pq_oetf(0.0f), 0.0f));
    CHECK(near(vise::core::pq_oetf(1.0f), 1.0f, 2.0e-4f));
    // 100 nits is the published ST.2084 code ~0.50807842.
    CHECK(near(vise::core::pq_oetf(0.01f), 0.50807842f, 2.0e-4f));
    CHECK(near(vise::core::pq_eotf(0.0f), 0.0f));
    CHECK(near(vise::core::pq_eotf(1.0f), 1.0f, 2.0e-3f));
    CHECK(near(vise::core::pq_eotf(vise::core::pq_oetf(0.02f)), 0.02f, 2.0e-4f));

    const OverlayRgb pq_white = vise::core::srgb_to_pq(white, 200.0f);
    CHECK(near(pq_white.r, pq_white.g, 1.0e-5f));
    CHECK(near(pq_white.g, pq_white.b, 1.0e-5f));
    CHECK(pq_white.r > 0.50f && pq_white.r < 0.70f);
    CHECK(near(pq_white.r, vise::core::pq_oetf(0.02f), 2.0e-4f));
}

void test_blend_has_no_code_space_fringe()
{
    const OverlayRgba clear_scrgb{};
    const OverlayRgba half_white_premul{0.5f, 0.5f, 0.5f, 0.5f};
    const OverlayRgba over_scrgb =
        vise::core::composite_premul_srgb_over_scrgb(half_white_premul, clear_scrgb, 200.0f);
    // Linear 2.5 * coverage 0.5. Encoding the white first and scaling the code
    // would leave 1.25 as well only by accident for this one point; a partial
    // grey distinguishes them.
    CHECK(near(over_scrgb.r, 1.25f));
    CHECK(near(over_scrgb.a, 0.0f));

    const OverlayRgba grey_premul{0.25f, 0.25f, 0.25f, 0.5f}; // straight sRGB 0.5
    const OverlayRgba grey_over =
        vise::core::composite_premul_srgb_over_scrgb(grey_premul, clear_scrgb, 80.0f);
    const float linear_grey = vise::core::srgb_channel_to_linear(0.5f);
    CHECK(near(grey_over.r, linear_grey * 0.5f));
    const float wrong_gamma_blend = 0.5f * 0.5f;
    CHECK(!near(grey_over.r, wrong_gamma_blend, 1.0e-3f));

    const OverlayRgba clear_pq{};
    const OverlayRgba pq_over =
        vise::core::composite_premul_srgb_over_pq(half_white_premul, clear_pq, 200.0f);
    const float encoded_then_scaled = vise::core::pq_oetf(0.02f) * 0.5f;
    const float linear_then_encoded = vise::core::pq_oetf(0.02f * 0.5f);
    CHECK(near(pq_over.r, linear_then_encoded, 2.0e-4f));
    CHECK(!near(pq_over.r, encoded_then_scaled, 1.0e-3f));
    CHECK(near(pq_over.a, 0.0f));

    const OverlayRgba game_pq{0.3f, 0.3f, 0.3f, 0.75f};
    const OverlayRgba opaque = vise::core::composite_straight_srgb_over_pq(
        OverlayRgba{1.0f, 1.0f, 1.0f, 1.0f}, game_pq, 200.0f);
    CHECK(near(opaque.r, vise::core::srgb_to_pq(OverlayRgb{1.0f, 1.0f, 1.0f}, 200.0f).r, 2.0e-4f));
    CHECK(near(opaque.a, 0.75f));

    const OverlayRgba zero_a =
        vise::core::composite_premul_srgb_over_pq(OverlayRgba{0.0f, 0.0f, 0.0f, 0.0f}, game_pq, 200.0f);
    CHECK(near(zero_a.r, game_pq.r));
    CHECK(near(zero_a.a, game_pq.a));
}

} // namespace

int main()
{
    test_settings();
    test_classify();
    test_color_math();
    test_blend_has_no_code_space_fringe();
    if (g_failures != 0) {
        std::fprintf(stderr, "overlay_hdr_tests: %d failure(s)\n", g_failures);
        return 1;
    }
    std::printf("overlay_hdr_tests: all passed\n");
    return 0;
}
