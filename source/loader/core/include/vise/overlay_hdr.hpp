#pragma once

// SDR ImGui colors are sRGB in [0, 1]. An HDR10 PQ backbuffer stores ST.2084
// codes where 1.0 is 10,000 nits, and an scRGB float backbuffer stores linear
// light where 1.0 is 80 nits. Writing sRGB bytes into either washes the overlay
// out. This header is the portable classification and the color math the DX12
// composite shader repeats. Format and color-space integers match DXGI.

#include <cstddef>
#include <cstdint>

namespace vise::core {

inline constexpr float kOverlayHdrPaperWhiteDefaultNits = 200.0f;
inline constexpr float kOverlayHdrPaperWhiteMinNits = 80.0f;
inline constexpr float kOverlayHdrPaperWhiteMaxNits = 1000.0f;
inline constexpr float kOverlayScRgbReferenceNits = 80.0f;
inline constexpr float kOverlayPqReferenceNits = 10000.0f;

inline constexpr uint32_t kOverlayFormatR16G16B16A16Typeless = 9u;
inline constexpr uint32_t kOverlayFormatR16G16B16A16Float = 10u;
inline constexpr uint32_t kOverlayFormatR10G10B10A2Typeless = 23u;
inline constexpr uint32_t kOverlayFormatR10G10B10A2Unorm = 24u;
inline constexpr uint32_t kOverlayFormatR8G8B8A8Typeless = 27u;
inline constexpr uint32_t kOverlayFormatR8G8B8A8Unorm = 28u;
inline constexpr uint32_t kOverlayFormatB8G8R8A8Unorm = 87u;
inline constexpr uint32_t kOverlayFormatB8G8R8A8Typeless = 90u;

inline constexpr int32_t kOverlayColorSpaceUnknown = -1;
inline constexpr int32_t kOverlayColorSpaceRgbFullG22NoneP709 = 0;
inline constexpr int32_t kOverlayColorSpaceRgbFullG10NoneP709 = 1;
inline constexpr int32_t kOverlayColorSpaceRgbStudioG22NoneP709 = 2;
inline constexpr int32_t kOverlayColorSpaceRgbStudioG22NoneP2020 = 3;
inline constexpr int32_t kOverlayColorSpaceRgbFullG2084NoneP2020 = 12;
inline constexpr int32_t kOverlayColorSpaceRgbStudioG2084NoneP2020 = 14;
inline constexpr int32_t kOverlayColorSpaceRgbFullG22NoneP2020 = 17;

enum class OverlayHdrMode : std::uint8_t {
    sdr = 0,
    scrgb = 1,
    pq = 2,
};

struct OverlayHdrSettings {
    bool enabled = true;
    float paper_white_nits = kOverlayHdrPaperWhiteDefaultNits;
};

struct OverlayRgb {
    float r = 0.0f;
    float g = 0.0f;
    float b = 0.0f;
};

struct OverlayRgba {
    float r = 0.0f;
    float g = 0.0f;
    float b = 0.0f;
    float a = 0.0f;
};

// `hdr_flag` is VISE_OVERLAY_HDR. "off", "0", "false", and "no" disable
// conversion. `nits_text` is VISE_OVERLAY_HDR_NITS, clamped to [80, 1000].
// Null or unreadable nits keep 200.
[[nodiscard]] OverlayHdrSettings overlay_hdr_settings_from_env(const char* hdr_flag,
                                                               const char* nits_text) noexcept;

// Swapchain color space wins when it is known. Otherwise the output color
// space is used. 8-bit UNORM stays SDR. R10 + G22 stays SDR. R10 + PQ is
// HDR10. Float + G10, or float + a PQ output (the Windows HDR desktop) with
// no explicit G22 swapchain space, is scRGB.
[[nodiscard]] OverlayHdrMode classify_overlay_hdr(uint32_t format,
                                                  int32_t swapchain_color_space,
                                                  int32_t output_color_space,
                                                  bool hdr_disabled) noexcept;

[[nodiscard]] const char* overlay_hdr_mode_name(OverlayHdrMode mode) noexcept;

// Writes a stable format token into `out` (always NUL-terminated when out_len > 0).
void overlay_dxgi_format_label(uint32_t format, char* out, std::size_t out_len) noexcept;

[[nodiscard]] float srgb_channel_to_linear(float channel) noexcept;
[[nodiscard]] OverlayRgb srgb_to_linear(OverlayRgb srgb) noexcept;
[[nodiscard]] OverlayRgb linear_rec709_to_rec2020(OverlayRgb linear709) noexcept;

// ST.2084. `linear_10000` is nits / 10000.
[[nodiscard]] float pq_oetf(float linear_10000) noexcept;
[[nodiscard]] float pq_eotf(float code) noexcept;

[[nodiscard]] OverlayRgb srgb_to_scrgb(OverlayRgb srgb, float paper_white_nits) noexcept;
[[nodiscard]] OverlayRgb srgb_to_pq(OverlayRgb srgb, float paper_white_nits) noexcept;

// Straight-alpha source-over. Blends in linear light, then encodes. Destination
// alpha is preserved so the game's swapchain alpha is left alone.
[[nodiscard]] OverlayRgba composite_straight_srgb_over_scrgb(OverlayRgba src_srgb,
                                                             OverlayRgba dst_scrgb,
                                                             float paper_white_nits) noexcept;
[[nodiscard]] OverlayRgba composite_straight_srgb_over_pq(OverlayRgba src_srgb,
                                                          OverlayRgba dst_pq,
                                                          float paper_white_nits) noexcept;

// ImGui's SRC_ALPHA blend onto a cleared target stores premultiplied sRGB.
// Un-premultiply, then composite in linear light so coverage edges stay clean.
[[nodiscard]] OverlayRgba composite_premul_srgb_over_scrgb(OverlayRgba src_premul,
                                                           OverlayRgba dst_scrgb,
                                                           float paper_white_nits) noexcept;
[[nodiscard]] OverlayRgba composite_premul_srgb_over_pq(OverlayRgba src_premul,
                                                        OverlayRgba dst_pq,
                                                        float paper_white_nits) noexcept;

} // namespace vise::core
