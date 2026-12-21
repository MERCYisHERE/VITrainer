#include "vise/map_shapes.hpp"

#include <array>
#include <cmath>
#include <cstdint>
#include <iostream>
#include <string>
#include <vector>

namespace {

int g_failures = 0;

#define CHECK(cond)                                                                                \
    do {                                                                                           \
        if (!(cond)) {                                                                             \
            std::cerr << __func__ << ":" << __LINE__ << ": CHECK failed: " << #cond << "\n";      \
            ++g_failures;                                                                          \
            return false;                                                                          \
        }                                                                                          \
    } while (false)

using namespace vise::core;

MapRgbaImage make_plain(uint32_t w, uint32_t h, uint8_t r, uint8_t g, uint8_t b, uint8_t a)
{
    MapRgbaImage img;
    img.width = w;
    img.height = h;
    img.pixels.resize(static_cast<std::size_t>(w) * h * 4u);
    for (std::size_t i = 0u; i < static_cast<std::size_t>(w) * h; ++i) {
        img.pixels[i * 4u + 0u] = r;
        img.pixels[i * 4u + 1u] = g;
        img.pixels[i * 4u + 2u] = b;
        img.pixels[i * 4u + 3u] = a;
    }
    return img;
}

uint8_t alpha_at(const MapRgbaImage& img, uint32_t x, uint32_t y)
{
    return img.pixels[(static_cast<std::size_t>(y) * img.width + x) * 4u + 3u];
}

std::array<uint8_t, 4> rgba_at(const MapRgbaImage& img, uint32_t x, uint32_t y)
{
    const std::size_t off = (static_cast<std::size_t>(y) * img.width + x) * 4u;
    return {img.pixels[off], img.pixels[off + 1u], img.pixels[off + 2u], img.pixels[off + 3u]};
}

bool test_built_in_shapes_and_symmetry()
{
    const auto src = make_plain(32u, 32u, 220u, 80u, 20u, 255u);
    constexpr std::array<MapShapeKind, 6> shapes = {
        MapShapeKind::circle,  MapShapeKind::rounded, MapShapeKind::diamond,
        MapShapeKind::hexagon, MapShapeKind::shield,  MapShapeKind::pin,
    };

    for (const auto kind : shapes) {
        MapShapeSpec spec{};
        spec.shape = kind;
        spec.fit = MapFitKind::cover;
        BakedMapSprite baked{};
        std::string err;
        CHECK(bake_map_sprite(src, spec, baked, &err));
        CHECK(baked.image.width == kMapSpriteSide && baked.image.height == kMapSpriteSide);
        CHECK(!baked.uses_stock_frame);
        CHECK(baked.scale > 1.0f);
        CHECK(alpha_at(baked.image, 64u, 64u) == 255u);
        CHECK(alpha_at(baked.image, 0u, 0u) == 0u);
        CHECK(alpha_at(baked.image, 127u, 0u) == 0u);
        CHECK(alpha_at(baked.image, 0u, 127u) == 0u);
        CHECK(alpha_at(baked.image, 127u, 127u) == 0u);

        // Anti-aliased edge produces fractional alpha.
        bool has_aa = false;
        for (std::size_t i = 0u; i < baked.image.pixels.size(); i += 4u) {
            const uint8_t a = baked.image.pixels[i + 3u];
            if (a > 0u && a < 255u) {
                has_aa = true;
                break;
            }
        }
        CHECK(has_aa);

        // Left-right alpha symmetry holds for all 6 built-in shapes.
        for (uint32_t y = 0u; y < kMapSpriteSide; ++y) {
            for (uint32_t x = 0u; x < kMapSpriteSide; ++x)
                CHECK(alpha_at(baked.image, x, y) == alpha_at(baked.image, kMapSpriteSide - 1u - x, y));
        }

        const bool has_list = (kind == MapShapeKind::pin);
        CHECK(baked.list_image.valid() == has_list);
    }
    return true;
}

bool test_pin_tip_and_list_head()
{
    const auto src = make_plain(24u, 24u, 255u, 0u, 0u, 255u);
    MapShapeSpec spec{};
    spec.shape = MapShapeKind::pin;
    spec.fit = MapFitKind::cover;
    spec.rim = kMapShapeDefaultRim;
    spec.rim_color = 0xFFFFFFu;
    BakedMapSprite baked{};
    CHECK(bake_map_sprite(src, spec, baked));

    // Tip reaches y=125 at only the two center columns (63, 64).
    uint32_t lowest = 0u;
    for (uint32_t y = 0u; y < kMapSpriteSide; ++y) {
        for (uint32_t x = 0u; x < kMapSpriteSide; ++x) {
            if (alpha_at(baked.image, x, y) > 0u)
                lowest = y;
        }
    }
    CHECK(lowest == 125u);
    std::vector<uint32_t> tip_xs;
    for (uint32_t x = 0u; x < kMapSpriteSide; ++x) {
        if (alpha_at(baked.image, x, lowest) > 0u)
            tip_xs.push_back(x);
    }
    CHECK(tip_xs == std::vector<uint32_t>({63u, 64u}));
    // Head scale compensates for 96-texel head vs stock head.
    CHECK(baked.scale > 1.3f && baked.scale < 1.4f);

    // List head fills the full 128x128 box on both axes, with transparent corners.
    CHECK(baked.list_image.valid());
    CHECK(alpha_at(baked.list_image, 0u, 64u) == 255u);
    CHECK(alpha_at(baked.list_image, 127u, 64u) == 255u);
    CHECK(alpha_at(baked.list_image, 64u, 0u) == 255u);
    CHECK(alpha_at(baked.list_image, 64u, 127u) == 255u);
    CHECK(alpha_at(baked.list_image, 0u, 127u) == 0u);
    CHECK(rgba_at(baked.list_image, 64u, 64u) == (std::array<uint8_t, 4>{255u, 0u, 0u, 255u}));
    return true;
}

bool test_inside_fit_preserves_picture_in_diamond()
{
    // Solid blue picture with a white rim and green explicit ground.
    const auto src = make_plain(32u, 32u, 0u, 0u, 255u, 255u);
    MapShapeSpec spec{};
    spec.shape = MapShapeKind::diamond;
    spec.fit = MapFitKind::inside;
    spec.rim = 6u;
    spec.rim_color = 0xFFFFFFu;
    spec.has_ground = true;
    spec.ground_color = 0x00FF00u;

    BakedMapSprite baked{};
    CHECK(bake_map_sprite(src, spec, baked));
    // Center is the blue picture.
    CHECK(rgba_at(baked.image, 64u, 64u) == (std::array<uint8_t, 4>{0u, 0u, 255u, 255u}));
    // Near the top vertex inside the room (outside the inscribed square) is the green ground.
    const auto near_top = rgba_at(baked.image, 64u, 24u);
    CHECK(near_top[1] > 200u && near_top[2] < 50u && near_top[3] == 255u);
    return true;
}

bool test_stock_frames_and_bare_none()
{
    const auto src = make_plain(32u, 16u, 10u, 200u, 50u, 255u);

    MapShapeSpec safehouse{};
    safehouse.shape = MapShapeKind::safehouse;
    BakedMapSprite sh_out{};
    CHECK(bake_map_sprite(src, safehouse, sh_out));
    CHECK(sh_out.uses_stock_frame && sh_out.model_sprite == kMapStockSafehouseSprite);
    CHECK(sh_out.scale == 1.0f);
    CHECK(alpha_at(sh_out.image, 64u, 64u) == 255u);
    CHECK(alpha_at(sh_out.image, 2u, 2u) == 0u);

    MapShapeSpec bank{};
    bank.shape = MapShapeKind::bank;
    BakedMapSprite bank_out{};
    CHECK(bake_map_sprite(src, bank, bank_out));
    CHECK(bank_out.uses_stock_frame && bank_out.model_sprite == kMapStockBankSprite);
    CHECK(alpha_at(bank_out.image, 64u, 64u) == 255u);
    CHECK(alpha_at(bank_out.image, 12u, 12u) == 0u); // octagon cuts corner

    MapShapeSpec bare{};
    bare.shape = MapShapeKind::none;
    BakedMapSprite bare_out{};
    CHECK(bake_map_sprite(src, bare, bare_out));
    CHECK(!bare_out.uses_stock_frame && bare_out.scale == 1.0f);
    CHECK(rgba_at(bare_out.image, 0u, 0u) == (std::array<uint8_t, 4>{10u, 200u, 50u, 255u}));

    // Contrasting wide 32x16 source (red left/right wings, green center) distinguishes
    // contain (letterboxed transparent top/bottom, red wings kept), cover (wings cropped,
    // green fills full height), and a plain stretch.
    auto wide = make_plain(32u, 16u, 20u, 220u, 40u, 255u);
    for (uint32_t y = 0u; y < 16u; ++y) {
        for (uint32_t x = 0u; x < 8u; ++x) {
            const std::size_t left = (static_cast<std::size_t>(y) * 32u + x) * 4u;
            const std::size_t right = (static_cast<std::size_t>(y) * 32u + (31u - x)) * 4u;
            wide.pixels[left + 0u] = 230u;
            wide.pixels[left + 1u] = 20u;
            wide.pixels[left + 2u] = 20u;
            wide.pixels[right + 0u] = 230u;
            wide.pixels[right + 1u] = 20u;
            wide.pixels[right + 2u] = 20u;
        }
    }
    BakedMapSprite wide_bare{};
    CHECK(bake_map_sprite(wide, bare, wide_bare));
    // Contain pads top/bottom with the top-left pixel (red) rather than stretching green to the edges.
    const auto bare_top = rgba_at(wide_bare.image, 64u, 4u);
    const auto bare_bot = rgba_at(wide_bare.image, 64u, 123u);
    const auto bare_left = rgba_at(wide_bare.image, 4u, 64u);
    const auto bare_mid = rgba_at(wide_bare.image, 64u, 64u);
    CHECK(bare_top[0] > 200u && bare_top[1] < 50u && bare_top[3] == 255u);
    CHECK(bare_bot[0] > 200u && bare_bot[1] < 50u && bare_bot[3] == 255u);
    CHECK(bare_left[0] > 200u && bare_left[1] < 50u && bare_left[3] == 255u);
    CHECK(bare_mid[1] > 180u && bare_mid[0] < 50u && bare_mid[3] == 255u);

    MapShapeSpec rounded_contain{};
    rounded_contain.shape = MapShapeKind::rounded;
    rounded_contain.fit = MapFitKind::contain;
    rounded_contain.rim = 6u;
    rounded_contain.has_ground = true;
    rounded_contain.ground_color = 0x0000FFu;
    BakedMapSprite contain_out{};
    CHECK(bake_map_sprite(wide, rounded_contain, contain_out));
    const auto contain_top = rgba_at(contain_out.image, 64u, 18u);
    const auto contain_left = rgba_at(contain_out.image, 18u, 64u);
    CHECK(contain_top[2] > 200u && contain_top[1] < 50u);   // blue ground letterbox
    CHECK(contain_left[0] > 200u && contain_left[1] < 50u); // red left wing preserved

    MapShapeSpec rounded_cover = rounded_contain;
    rounded_cover.fit = MapFitKind::cover;
    BakedMapSprite cover_out{};
    CHECK(bake_map_sprite(wide, rounded_cover, cover_out));
    const auto cover_top = rgba_at(cover_out.image, 64u, 18u);
    const auto cover_left = rgba_at(cover_out.image, 18u, 64u);
    CHECK(cover_top[1] > 180u && cover_top[2] < 50u);   // green fills top (no letterbox)
    CHECK(cover_left[1] > 180u && cover_left[0] < 50u); // red wings cropped out

    // Transparent pixels with non-black RGB do not bleed colour into opaque neighbours on resize.
    MapRgbaImage alpha_edge{};
    alpha_edge.width = 2u;
    alpha_edge.height = 1u;
    alpha_edge.pixels = {255u, 0u, 0u, 255u, 0u, 0u, 255u, 0u};
    BakedMapSprite edge_out{};
    CHECK(bake_map_sprite(alpha_edge, bare, edge_out));
    const auto mid_edge = rgba_at(edge_out.image, 64u, 64u);
    CHECK(mid_edge[3] > 0u && mid_edge[3] < 255u);
    CHECK(mid_edge[0] == 255u && mid_edge[1] == 0u && mid_edge[2] == 0u);
    return true;
}

bool test_silhouette_and_validation_errors()
{
    const auto src = make_plain(16u, 16u, 200u, 100u, 50u, 255u);
    // Custom centered square silhouette (alpha 255 in middle, 0 around border).
    auto mask = make_plain(64u, 64u, 0u, 0u, 0u, 0u);
    for (uint32_t y = 8u; y < 56u; ++y) {
        for (uint32_t x = 8u; x < 56u; ++x)
            mask.pixels[(static_cast<std::size_t>(y) * 64u + x) * 4u + 3u] = 255u;
    }
    MapShapeSpec spec{};
    spec.shape = MapShapeKind::silhouette;
    spec.silhouette = &mask;
    BakedMapSprite baked{};
    CHECK(bake_map_sprite(src, spec, baked));
    CHECK(alpha_at(baked.image, 64u, 64u) == 255u);
    CHECK(alpha_at(baked.image, 2u, 2u) == 0u);

    // Non-square silhouette with an opaque top-left pixel pads letterbox bands transparently.
    const auto wide_mask = make_plain(128u, 64u, 255u, 255u, 255u, 255u);
    spec.silhouette = &wide_mask;
    BakedMapSprite wide_baked{};
    CHECK(bake_map_sprite(src, spec, wide_baked));
    CHECK(alpha_at(wide_baked.image, 64u, 64u) == 255u);
    CHECK(alpha_at(wide_baked.image, 64u, 4u) == 0u);
    CHECK(alpha_at(wide_baked.image, 64u, 123u) == 0u);

    // Missing silhouette fails.
    spec.silhouette = nullptr;
    std::string err;
    CHECK(!bake_map_sprite(src, spec, baked, &err));
    CHECK(!err.empty());

    // Rim exceeding max fails.
    spec.shape = MapShapeKind::circle;
    spec.rim = kMapShapeMaxRim + 1u;
    CHECK(!bake_map_sprite(src, spec, baked, &err));

    // Tiny silhouette eroded away by rim leaves no room and fails.
    auto tiny = make_plain(64u, 64u, 0u, 0u, 0u, 0u);
    tiny.pixels[(32u * 64u + 32u) * 4u + 3u] = 255u;
    spec.shape = MapShapeKind::silhouette;
    spec.rim = 8u;
    spec.silhouette = &tiny;
    CHECK(!bake_map_sprite(src, spec, baked, &err));

    // scale_map_blip_icons rejects non-finite / non-positive results.
    float o0 = 0.0f;
    float o1 = 0.0f;
    CHECK(scale_map_blip_icons(0.5f, 0.25f, 2.0f, 1.25f, o0, o1));
    CHECK(std::fabs(o0 - 1.25f) < 1e-6f && std::fabs(o1 - 0.625f) < 1e-6f);
    CHECK(!scale_map_blip_icons(0.0f, 0.25f, 1.0f, 1.0f, o0, o1));
    CHECK(!scale_map_blip_icons(0.5f, 0.25f, std::nanf(""), 1.0f, o0, o1));
    return true;
}

} // namespace

int main()
{
    test_built_in_shapes_and_symmetry();
    test_pin_tip_and_list_head();
    test_inside_fit_preserves_picture_in_diamond();
    test_stock_frames_and_bare_none();
    test_silhouette_and_validation_errors();
    if (g_failures != 0) {
        std::cerr << "map_shapes_tests: " << g_failures << " failure(s)\n";
        return 1;
    }
    return 0;
}
