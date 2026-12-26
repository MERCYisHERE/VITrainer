#include <vise/overlay_hdr.hpp>

#include <cmath>
#include <cstddef>

namespace vise::core {
namespace {

constexpr float kSrgbBreak = 0.04045f;
constexpr float kPqM1 = 0.1593017578125f; // 2610 / 16384
constexpr float kPqM2 = 78.84375f;        // 2523 / 32
constexpr float kPqC1 = 0.8359375f;       // 3424 / 4096
constexpr float kPqC2 = 18.8515625f;      // 2413 / 128
constexpr float kPqC3 = 18.6875f;         // 2392 / 128
constexpr float kCoverageEpsilon = 1.0e-4f;

[[nodiscard]] bool is_space(char c) noexcept
{
    return c == ' ' || c == '\t' || c == '\n' || c == '\r';
}

[[nodiscard]] const char* trim_start(const char* text) noexcept
{
    if (text == nullptr)
        return nullptr;
    while (*text != '\0' && is_space(*text))
        ++text;
    return text;
}

[[nodiscard]] bool equals_token(const char* text, const char* token) noexcept
{
    if (text == nullptr || token == nullptr)
        return false;
    while (*token != '\0') {
        char c = *text;
        if (c >= 'A' && c <= 'Z')
            c = static_cast<char>(c - 'A' + 'a');
        if (c != *token)
            return false;
        ++text;
        ++token;
    }
    while (*text != '\0' && is_space(*text))
        ++text;
    return *text == '\0';
}

[[nodiscard]] bool parse_nits(const char* text, float& out) noexcept
{
    text = trim_start(text);
    if (text == nullptr || *text == '\0')
        return false;
    const char* cur = text;
    if (*cur == '+')
        ++cur;
    if (*cur < '0' || *cur > '9')
        return false;
    double value = 0.0;
    while (*cur >= '0' && *cur <= '9') {
        value = value * 10.0 + static_cast<double>(*cur - '0');
        if (value > 100000.0)
            return false;
        ++cur;
    }
    if (*cur == '.') {
        ++cur;
        double place = 0.1;
        if (*cur < '0' || *cur > '9')
            return false;
        while (*cur >= '0' && *cur <= '9') {
            value += static_cast<double>(*cur - '0') * place;
            place *= 0.1;
            ++cur;
        }
    }
    while (*cur != '\0' && is_space(*cur))
        ++cur;
    if (*cur != '\0' || !std::isfinite(value))
        return false;
    out = static_cast<float>(value);
    return true;
}

[[nodiscard]] float clamp_nits(float nits) noexcept
{
    if (!std::isfinite(nits))
        return kOverlayHdrPaperWhiteDefaultNits;
    if (nits < kOverlayHdrPaperWhiteMinNits)
        return kOverlayHdrPaperWhiteMinNits;
    if (nits > kOverlayHdrPaperWhiteMaxNits)
        return kOverlayHdrPaperWhiteMaxNits;
    return nits;
}

[[nodiscard]] uint32_t normalize_format(uint32_t format) noexcept
{
    switch (format) {
    case kOverlayFormatR16G16B16A16Typeless:
        return kOverlayFormatR16G16B16A16Float;
    case kOverlayFormatR10G10B10A2Typeless:
        return kOverlayFormatR10G10B10A2Unorm;
    case kOverlayFormatR8G8B8A8Typeless:
        return kOverlayFormatR8G8B8A8Unorm;
    case kOverlayFormatB8G8R8A8Typeless:
        return kOverlayFormatB8G8R8A8Unorm;
    default:
        return format;
    }
}

[[nodiscard]] bool is_sdr_gamma_space(int32_t color_space) noexcept
{
    switch (color_space) {
    case kOverlayColorSpaceRgbFullG22NoneP709:
    case kOverlayColorSpaceRgbStudioG22NoneP709:
    case kOverlayColorSpaceRgbStudioG22NoneP2020:
    case kOverlayColorSpaceRgbFullG22NoneP2020:
        return true;
    default:
        return false;
    }
}

[[nodiscard]] bool is_pq_space(int32_t color_space) noexcept
{
    return color_space == kOverlayColorSpaceRgbFullG2084NoneP2020 ||
           color_space == kOverlayColorSpaceRgbStudioG2084NoneP2020;
}

[[nodiscard]] bool is_scrgb_space(int32_t color_space) noexcept
{
    return color_space == kOverlayColorSpaceRgbFullG10NoneP709;
}

[[nodiscard]] float clampf(float value, float lo, float hi) noexcept
{
    if (value < lo)
        return lo;
    if (value > hi)
        return hi;
    return value;
}

[[nodiscard]] float non_negative(float value) noexcept
{
    if (!(value > 0.0f))
        return 0.0f;
    return value;
}

[[nodiscard]] OverlayRgb unpremultiply(OverlayRgba src) noexcept
{
    if (!(src.a > kCoverageEpsilon))
        return {};
    return OverlayRgb{src.r / src.a, src.g / src.a, src.b / src.a};
}

[[nodiscard]] OverlayRgb lerp_rgb(OverlayRgb src, OverlayRgb dst, float coverage) noexcept
{
    const float keep = 1.0f - coverage;
    return OverlayRgb{
        src.r * coverage + dst.r * keep,
        src.g * coverage + dst.g * keep,
        src.b * coverage + dst.b * keep,
    };
}

void copy_label(char* out, std::size_t out_len, const char* text) noexcept
{
    if (out == nullptr || out_len == 0u)
        return;
    if (text == nullptr)
        text = "";
    std::size_t i = 0u;
    for (; i + 1u < out_len && text[i] != '\0'; ++i)
        out[i] = text[i];
    out[i] = '\0';
}

} // namespace

OverlayHdrSettings overlay_hdr_settings_from_env(const char* hdr_flag,
                                                  const char* nits_text) noexcept
{
    OverlayHdrSettings settings{};
    if (equals_token(trim_start(hdr_flag), "off") ||
        equals_token(trim_start(hdr_flag), "0") ||
        equals_token(trim_start(hdr_flag), "false") ||
        equals_token(trim_start(hdr_flag), "no")) {
        settings.enabled = false;
    }
    float parsed = 0.0f;
    if (parse_nits(nits_text, parsed))
        settings.paper_white_nits = clamp_nits(parsed);
    return settings;
}

OverlayHdrMode classify_overlay_hdr(uint32_t format,
                                    int32_t swapchain_color_space,
                                    int32_t output_color_space,
                                    bool hdr_disabled) noexcept
{
    if (hdr_disabled)
        return OverlayHdrMode::sdr;

    const uint32_t typed = normalize_format(format);
    if (typed == kOverlayFormatR8G8B8A8Unorm || typed == kOverlayFormatB8G8R8A8Unorm)
        return OverlayHdrMode::sdr;

    const bool swapchain_known = swapchain_color_space >= 0;
    const int32_t space = swapchain_known ? swapchain_color_space : output_color_space;

    if (typed == kOverlayFormatR16G16B16A16Float) {
        if (is_sdr_gamma_space(space))
            return OverlayHdrMode::sdr;
        if (is_scrgb_space(space) || is_pq_space(space))
            return OverlayHdrMode::scrgb;
        return OverlayHdrMode::sdr;
    }

    if (typed == kOverlayFormatR10G10B10A2Unorm) {
        if (is_pq_space(space))
            return OverlayHdrMode::pq;
        return OverlayHdrMode::sdr;
    }

    return OverlayHdrMode::sdr;
}

const char* overlay_hdr_mode_name(OverlayHdrMode mode) noexcept
{
    switch (mode) {
    case OverlayHdrMode::scrgb:
        return "scRGB";
    case OverlayHdrMode::pq:
        return "pq";
    case OverlayHdrMode::sdr:
    default:
        return "sdr";
    }
}

void overlay_dxgi_format_label(uint32_t format, char* out, std::size_t out_len) noexcept
{
    const char* name = nullptr;
    switch (format) {
    case kOverlayFormatR16G16B16A16Typeless:
        name = "R16G16B16A16_TYPELESS";
        break;
    case kOverlayFormatR16G16B16A16Float:
        name = "R16G16B16A16_FLOAT";
        break;
    case kOverlayFormatR10G10B10A2Typeless:
        name = "R10G10B10A2_TYPELESS";
        break;
    case kOverlayFormatR10G10B10A2Unorm:
        name = "R10G10B10A2_UNORM";
        break;
    case kOverlayFormatR8G8B8A8Typeless:
        name = "R8G8B8A8_TYPELESS";
        break;
    case kOverlayFormatR8G8B8A8Unorm:
        name = "R8G8B8A8_UNORM";
        break;
    case kOverlayFormatB8G8R8A8Unorm:
        name = "B8G8R8A8_UNORM";
        break;
    case kOverlayFormatB8G8R8A8Typeless:
        name = "B8G8R8A8_TYPELESS";
        break;
    default:
        break;
    }
    if (name != nullptr) {
        copy_label(out, out_len, name);
        return;
    }
    if (out == nullptr || out_len == 0u)
        return;
    // Small unsigned decimal, no iostreams.
    char tmp[16]{};
    uint32_t value = format;
    std::size_t n = 0u;
    do {
        tmp[n++] = static_cast<char>('0' + (value % 10u));
        value /= 10u;
    } while (value != 0u && n < sizeof(tmp));
    std::size_t pos = 0u;
    if (pos + 1u < out_len)
        out[pos++] = 'f';
    if (pos + 1u < out_len)
        out[pos++] = 'm';
    if (pos + 1u < out_len)
        out[pos++] = 't';
    while (n > 0u && pos + 1u < out_len)
        out[pos++] = tmp[--n];
    out[pos] = '\0';
}

float srgb_channel_to_linear(float channel) noexcept
{
    const float c = non_negative(channel);
    if (c <= kSrgbBreak)
        return c / 12.92f;
    return std::pow((c + 0.055f) / 1.055f, 2.4f);
}

OverlayRgb srgb_to_linear(OverlayRgb srgb) noexcept
{
    return OverlayRgb{
        srgb_channel_to_linear(srgb.r),
        srgb_channel_to_linear(srgb.g),
        srgb_channel_to_linear(srgb.b),
    };
}

OverlayRgb linear_rec709_to_rec2020(OverlayRgb linear709) noexcept
{
    const float r = linear709.r;
    const float g = linear709.g;
    const float b = linear709.b;
    return OverlayRgb{
        0.6274039149f * r + 0.3292830384f * g + 0.0433130468f * b,
        0.0690972894f * r + 0.9195403951f * g + 0.0113623155f * b,
        0.0163914389f * r + 0.0880133078f * g + 0.8955952534f * b,
    };
}

float pq_oetf(float linear_10000) noexcept
{
    const float L = non_negative(linear_10000);
    const float Lm = std::pow(L, kPqM1);
    const float num = kPqC1 + kPqC2 * Lm;
    const float den = 1.0f + kPqC3 * Lm;
    if (!(den > 0.0f))
        return 0.0f;
    return clampf(std::pow(num / den, kPqM2), 0.0f, 1.0f);
}

float pq_eotf(float code) noexcept
{
    const float N = clampf(code, 0.0f, 1.0f);
    const float Np = std::pow(N, 1.0f / kPqM2);
    const float num = non_negative(Np - kPqC1);
    const float den = kPqC2 - kPqC3 * Np;
    if (!(den > 1.0e-6f))
        return 0.0f;
    return std::pow(num / den, 1.0f / kPqM1);
}

OverlayRgb srgb_to_scrgb(OverlayRgb srgb, float paper_white_nits) noexcept
{
    const OverlayRgb linear = srgb_to_linear(srgb);
    const float scale = clamp_nits(paper_white_nits) / kOverlayScRgbReferenceNits;
    return OverlayRgb{linear.r * scale, linear.g * scale, linear.b * scale};
}

OverlayRgb srgb_to_pq(OverlayRgb srgb, float paper_white_nits) noexcept
{
    const OverlayRgb rec2020 = linear_rec709_to_rec2020(srgb_to_linear(srgb));
    const float scale = clamp_nits(paper_white_nits) / kOverlayPqReferenceNits;
    return OverlayRgb{
        pq_oetf(rec2020.r * scale),
        pq_oetf(rec2020.g * scale),
        pq_oetf(rec2020.b * scale),
    };
}

OverlayRgba composite_straight_srgb_over_scrgb(OverlayRgba src_srgb,
                                               OverlayRgba dst_scrgb,
                                               float paper_white_nits) noexcept
{
    const float coverage = clampf(src_srgb.a, 0.0f, 1.0f);
    const OverlayRgb src = srgb_to_scrgb(OverlayRgb{src_srgb.r, src_srgb.g, src_srgb.b}, paper_white_nits);
    const OverlayRgb out = lerp_rgb(src, OverlayRgb{dst_scrgb.r, dst_scrgb.g, dst_scrgb.b}, coverage);
    return OverlayRgba{out.r, out.g, out.b, dst_scrgb.a};
}

OverlayRgba composite_straight_srgb_over_pq(OverlayRgba src_srgb,
                                            OverlayRgba dst_pq,
                                            float paper_white_nits) noexcept
{
    const float coverage = clampf(src_srgb.a, 0.0f, 1.0f);
    const OverlayRgb src_linear = linear_rec709_to_rec2020(
        srgb_to_linear(OverlayRgb{src_srgb.r, src_srgb.g, src_srgb.b}));
    const float scale = clamp_nits(paper_white_nits) / kOverlayPqReferenceNits;
    const OverlayRgb dst_linear{
        pq_eotf(dst_pq.r),
        pq_eotf(dst_pq.g),
        pq_eotf(dst_pq.b),
    };
    const OverlayRgb blended = lerp_rgb(
        OverlayRgb{src_linear.r * scale, src_linear.g * scale, src_linear.b * scale},
        dst_linear,
        coverage);
    return OverlayRgba{pq_oetf(blended.r), pq_oetf(blended.g), pq_oetf(blended.b), dst_pq.a};
}

OverlayRgba composite_premul_srgb_over_scrgb(OverlayRgba src_premul,
                                             OverlayRgba dst_scrgb,
                                             float paper_white_nits) noexcept
{
    const OverlayRgb straight = unpremultiply(src_premul);
    return composite_straight_srgb_over_scrgb(
        OverlayRgba{straight.r, straight.g, straight.b, clampf(src_premul.a, 0.0f, 1.0f)},
        dst_scrgb,
        paper_white_nits);
}

OverlayRgba composite_premul_srgb_over_pq(OverlayRgba src_premul,
                                          OverlayRgba dst_pq,
                                          float paper_white_nits) noexcept
{
    const OverlayRgb straight = unpremultiply(src_premul);
    return composite_straight_srgb_over_pq(
        OverlayRgba{straight.r, straight.g, straight.b, clampf(src_premul.a, 0.0f, 1.0f)},
        dst_pq,
        paper_white_nits);
}

} // namespace vise::core
