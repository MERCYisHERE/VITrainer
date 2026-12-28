#include <vise/native_registry.hpp>
#include <vise/soft_raster.hpp>
#include <vise/sprite_budget.hpp>

#include <cmath>
#include <cstdlib>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>
#include <vector>

namespace {

int g_failures = 0;
int g_warns = 0;
int g_overs = 0;

void budget_log(uint32_t, int over) noexcept
{
    if (over)
        ++g_overs;
    else
        ++g_warns;
}

void fail(const char* expr, int line)
{
    std::fprintf(stderr, "FAIL soft_raster_tests.cpp:%d: %s\n", line, expr);
    ++g_failures;
}

#define CHECK(expr)                 \
    do {                            \
        if (!(expr))                \
            fail(#expr, __LINE__);  \
    } while (0)

using vise::core::SoftGlyph;
using vise::core::SoftGlyphSource;
using vise::core::SoftRasterCache;
using vise::core::SoftRasterImage;
using vise::core::SoftRasterRequest;

void add_u8(std::vector<uint8_t>& out, uint8_t v) { out.push_back(v); }

void add_u16(std::vector<uint8_t>& out, uint16_t v)
{
    out.push_back(static_cast<uint8_t>(v & 0xffu));
    out.push_back(static_cast<uint8_t>((v >> 8) & 0xffu));
}

void add_f32(std::vector<uint8_t>& out, float v)
{
    uint32_t bits = 0u;
    std::memcpy(&bits, &v, 4u);
    for (int i = 0; i < 4; ++i)
        out.push_back(static_cast<uint8_t>((bits >> (8 * i)) & 0xffu));
}

void add_rgba(std::vector<uint8_t>& out, uint8_t r, uint8_t g, uint8_t b, uint8_t a)
{
    out.push_back(r);
    out.push_back(g);
    out.push_back(b);
    out.push_back(a);
}

const uint8_t* px(const std::vector<uint8_t>& img, int x, int y, int w)
{
    return img.data() + (static_cast<std::size_t>(y) * static_cast<std::size_t>(w) + static_cast<std::size_t>(x)) * 4u;
}

bool nearly(const uint8_t* p, int r, int g, int b, int a, int slop)
{
    return std::abs(p[0] - r) <= slop && std::abs(p[1] - g) <= slop && std::abs(p[2] - b) <= slop &&
           std::abs(p[3] - a) <= slop;
}

struct GlyphUser {
    uint8_t alpha[16]{};
};

bool lookup_glyph(void*, uint8_t, uint32_t code, float, SoftGlyph& out) noexcept
{
    static uint8_t block[16];
    static uint8_t dots[16];
    std::memset(block, 255, sizeof(block));
    std::memset(dots, 255, sizeof(dots));
    out = {};
    if (code == 32u) {
        out.advance = 4.f;
        return true;
    }
    if (code == 0x2026u) {
        out.w = 4;
        out.h = 4;
        out.advance = 4.f;
        out.src_w = 4;
        out.src_h = 4;
        out.samples = dots;
        out.channels = 1;
        return true;
    }
    if (code == static_cast<uint32_t>('A')) {
        out.w = 4;
        out.h = 4;
        out.advance = 4.f;
        out.src_w = 4;
        out.src_h = 4;
        out.samples = block;
        out.channels = 1;
        return true;
    }
    return false;
}

vise_status_t draw(const std::vector<uint8_t>& cmds, std::vector<uint8_t>& img, int w, int h,
                   const SoftGlyphSource* glyphs = nullptr, const SoftRasterImage* images = nullptr,
                   uint32_t image_count = 0u, uint64_t* hash = nullptr)
{
    img.assign(static_cast<std::size_t>(w) * static_cast<std::size_t>(h) * 4u, 7u);
    SoftRasterRequest request{};
    request.width = static_cast<uint32_t>(w);
    request.height = static_cast<uint32_t>(h);
    request.commands = cmds.data();
    request.command_bytes = cmds.size();
    request.images = images;
    request.image_count = image_count;
    request.glyphs = glyphs;
    uint64_t local = 0u;
    const auto status = vise::core::soft_raster_render(request, img.data(), hash ? hash : &local);
    return status;
}

vise_status_t noop(void*, vise::core::NativeCallContext&) noexcept
{
    return VISE_OK;
}

} // namespace

int main()
{
    std::vector<uint8_t> img;
    std::vector<uint8_t> cmds;
    CHECK(draw(cmds, img, 4, 3) == VISE_OK);
    CHECK(img.size() == 4u * 3u * 4u);
    for (std::size_t i = 0; i < img.size(); i += 4u)
        CHECK(img[i] == 0 && img[i + 1] == 0 && img[i + 2] == 0 && img[i + 3] == 255);

    cmds.clear();
    add_u8(cmds, 1);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 16.f); add_f32(cmds, 16.f); add_f32(cmds, 0.f);
    add_rgba(cmds, 10, 20, 30, 255);
    CHECK(draw(cmds, img, 16, 16) == VISE_OK);
    CHECK(nearly(px(img, 8, 8, 16), 10, 20, 30, 255, 0));
    const uint8_t* edge = px(img, 0, 8, 16);
    CHECK(edge[0] == 10);

    std::vector<uint8_t> sharp = cmds;
    std::vector<uint8_t> round = cmds;
    round[1 + 16] = 0; // radius float starts after op + 4 floats; set radius to a sub-0.5 value below
    // Rebuild radius 0.25 explicitly.
    round.clear();
    add_u8(round, 1);
    add_f32(round, 0.f); add_f32(round, 0.f); add_f32(round, 16.f); add_f32(round, 16.f); add_f32(round, 0.25f);
    add_rgba(round, 10, 20, 30, 255);
    std::vector<uint8_t> img_r;
    CHECK(draw(sharp, img, 16, 16) == VISE_OK);
    CHECK(draw(round, img_r, 16, 16) == VISE_OK);
    CHECK(std::memcmp(img.data(), img_r.data(), img.size()) == 0);

    cmds.clear();
    add_u8(cmds, 1);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 32.f); add_f32(cmds, 32.f); add_f32(cmds, 12.f);
    add_rgba(cmds, 255, 255, 255, 255);
    CHECK(draw(cmds, img, 32, 32) == VISE_OK);
    const int center = px(img, 16, 16, 32)[0];
    const int corner = px(img, 0, 0, 32)[0];
    CHECK(corner < center);

    cmds.clear();
    add_u8(cmds, 2);
    add_f32(cmds, 2.f); add_f32(cmds, 2.f); add_f32(cmds, 28.f); add_f32(cmds, 28.f);
    add_f32(cmds, 4.f); add_f32(cmds, 2.f);
    add_rgba(cmds, 0, 255, 0, 255);
    CHECK(draw(cmds, img, 32, 32) == VISE_OK);
    CHECK(nearly(px(img, 16, 16, 32), 0, 0, 0, 255, 0));
    CHECK(px(img, 2, 16, 32)[1] > 0);

    cmds.clear();
    add_u8(cmds, 4);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 32.f); add_f32(cmds, 8.f);
    add_rgba(cmds, 0, 0, 0, 255);
    add_rgba(cmds, 255, 0, 0, 255);
    add_u8(cmds, 0);
    CHECK(draw(cmds, img, 32, 8) == VISE_OK);
    CHECK(px(img, 0, 4, 32)[0] < 40);
    CHECK(px(img, 31, 4, 32)[0] > 200);

    cmds.clear();
    add_u8(cmds, 6);
    add_f32(cmds, 4.f); add_f32(cmds, 4.f); add_f32(cmds, 4.f); add_f32(cmds, 4.f);
    add_u8(cmds, 1);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 16.f); add_f32(cmds, 16.f); add_f32(cmds, 0.f);
    add_rgba(cmds, 255, 0, 0, 255);
    add_u8(cmds, 7);
    add_u8(cmds, 1);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 16.f); add_f32(cmds, 16.f); add_f32(cmds, 0.f);
    add_rgba(cmds, 0, 0, 255, 255);
    CHECK(draw(cmds, img, 16, 16) == VISE_OK);
    CHECK(nearly(px(img, 1, 1, 16), 0, 0, 255, 255, 0));
    CHECK(nearly(px(img, 5, 5, 16), 0, 0, 255, 255, 0));

    SoftGlyphSource glyphs{nullptr, &lookup_glyph};
    cmds.clear();
    add_u8(cmds, 5);
    add_f32(cmds, 1.f); add_f32(cmds, 1.f); add_f32(cmds, 4.f); add_f32(cmds, 0.f);
    add_rgba(cmds, 0, 0, 255, 255);
    add_u8(cmds, 0); add_u8(cmds, 0); add_u16(cmds, 1); add_u8(cmds, 'A');
    CHECK(draw(cmds, img, 12, 8, &glyphs) == VISE_OK);
    CHECK(px(img, 2, 2, 12)[2] > 200);
    CHECK(nearly(px(img, 8, 2, 12), 0, 0, 0, 255, 0));

    cmds.clear();
    add_u8(cmds, 5);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 4.f); add_f32(cmds, 0.f);
    add_rgba(cmds, 255, 255, 255, 255);
    add_u8(cmds, 0); add_u8(cmds, 0); add_u16(cmds, 1); add_u8(cmds, ' ');
    CHECK(draw(cmds, img, 8, 8, &glyphs) == VISE_OK);
    CHECK(nearly(px(img, 1, 1, 8), 0, 0, 0, 255, 0));

    cmds.clear();
    add_u8(cmds, 5);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 4.f); add_f32(cmds, 6.f);
    add_rgba(cmds, 255, 0, 0, 255);
    add_u8(cmds, 0); add_u8(cmds, 0); add_u16(cmds, 3);
    add_u8(cmds, 'A'); add_u8(cmds, 'A'); add_u8(cmds, 'A');
    CHECK(draw(cmds, img, 16, 8, &glyphs) == VISE_OK);
    CHECK(px(img, 1, 1, 16)[0] > 200);
    CHECK(px(img, 5, 1, 16)[0] > 200);

    uint8_t image_px[16] = {255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 128};
    SoftRasterImage image{7u, 2u, 2u, image_px};
    cmds.clear();
    add_u8(cmds, 8);
    add_u16(cmds, 7);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 2.f); add_f32(cmds, 2.f);
    add_rgba(cmds, 255, 0, 0, 255);
    CHECK(draw(cmds, img, 2, 2, nullptr, &image, 1u) == VISE_OK);
    CHECK(img[0] > 200 && img[1] == 0 && img[2] == 0);

    uint64_t hash_a = 0u;
    uint64_t hash_b = 0u;
    cmds.clear();
    add_u8(cmds, 1);
    add_f32(cmds, 1.f); add_f32(cmds, 1.f); add_f32(cmds, 4.f); add_f32(cmds, 4.f); add_f32(cmds, 0.f);
    add_rgba(cmds, 1, 2, 3, 255);
    CHECK(draw(cmds, img, 8, 8, nullptr, nullptr, 0u, &hash_a) == VISE_OK);
    auto flipped = cmds;
    flipped.back() ^= 0x1u;
    CHECK(draw(flipped, img, 8, 8, nullptr, nullptr, 0u, &hash_b) == VISE_OK);
    CHECK(hash_a != 0u && hash_a != hash_b);

    SoftRasterCache cache{};
    SoftRasterRequest request{};
    request.width = 8;
    request.height = 8;
    request.commands = cmds.data();
    request.command_bytes = cmds.size();
    img.assign(8u * 8u * 4u, 9u);
    int32_t skipped = 0;
    CHECK(vise::core::soft_raster_render_cached(cache, request, img.data(), &skipped) == VISE_OK);
    CHECK(skipped == 0);
    img[0] = 123;
    CHECK(vise::core::soft_raster_render_cached(cache, request, img.data(), &skipped) == VISE_OK);
    CHECK(skipped == 1);
    CHECK(img[0] == 123);

    uint8_t tiny[4]{};
    uint64_t ignored = 0u;
    request.width = 0;
    request.height = 1;
    request.commands = nullptr;
    request.command_bytes = 0;
    CHECK(vise::core::soft_raster_render(request, tiny, &ignored) == VISE_ERR_INVALID_ARG);
    request.width = 4097;
    request.height = 1;
    CHECK(vise::core::soft_raster_render(request, tiny, &ignored) == VISE_ERR_INVALID_ARG);
    request.width = 4;
    request.height = 4;
    uint8_t short_cmd[3] = {1, 0, 0};
    request.commands = short_cmd;
    request.command_bytes = 3;
    CHECK(vise::core::soft_raster_render(request, tiny, &ignored) == VISE_ERR_INVALID_ARG);

    cmds.clear();
    add_u8(cmds, 1);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 4.f); add_f32(cmds, 4.f); add_f32(cmds, 0.f);
    add_rgba(cmds, 255, 0, 0, 255);
    add_u8(cmds, 1);
    add_f32(cmds, 0.f); add_f32(cmds, 0.f); add_f32(cmds, 4.f); add_f32(cmds, 4.f); add_f32(cmds, 0.f);
    add_rgba(cmds, 255, 255, 255, 128);
    CHECK(draw(cmds, img, 4, 4) == VISE_OK);
    CHECK(nearly(px(img, 2, 2, 4), 255, 128, 128, 255, 1));

    vise::core::sprite_budget_reset_for_tests();
    vise::core::NativeRegistry registry;
    CHECK(registry.register_native(vise::core::kScriptSpriteUvHash, &noop) == VISE_OK);
    CHECK(registry.register_native(vise::core::kDrawSpriteUvHash, &noop) == VISE_OK);
    vise::core::NativeCallContext ctx{};
    for (int i = 0; i < 401; ++i)
        CHECK(registry.invoke(vise::core::kScriptSpriteUvHash, ctx) == VISE_OK);
    CHECK(registry.invoke(vise::core::kDrawSpriteUvHash, ctx) == VISE_OK);
    auto view = vise::core::sprite_budget_view();
    CHECK(view.current == 401u);
    CHECK(view.other == 1u);

    vise::core::sprite_budget_reset_for_tests();
    vise::core::sprite_budget_set_log(&budget_log);
    for (int i = 0; i < 360; ++i)
        CHECK(registry.invoke(vise::core::kScriptSpriteUvHash, ctx) == VISE_OK);
    vise::core::sprite_budget_roll(1u);
    CHECK(g_warns == 1 && g_overs == 0);
    vise::core::sprite_budget_roll(1u);
    CHECK(g_warns == 1 && g_overs == 0);
    CHECK(vise::core::sprite_budget_view().current == 0u);
    CHECK(vise::core::sprite_budget_view().peak == 360u);

    for (int i = 0; i < 400; ++i)
        CHECK(registry.invoke(vise::core::kScriptSpriteUvHash, ctx) == VISE_OK);
    vise::core::sprite_budget_roll(2u);
    vise::core::sprite_budget_roll(2u);
    CHECK(g_overs == 1);
    CHECK(vise::core::sprite_budget_view().peak == 400u);
    vise::core::sprite_budget_reset_for_tests();

    if (g_failures != 0) {
        std::fprintf(stderr, "%d checks failed\n", g_failures);
        return 1;
    }
    return 0;
}
