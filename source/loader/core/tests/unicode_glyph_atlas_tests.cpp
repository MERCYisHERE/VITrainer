#include <vise/unicode_glyph_atlas.hpp>

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>

namespace {

int g_failures = 0;

void fail(const char* expr, int line)
{
    std::fprintf(stderr, "FAIL unicode_glyph_atlas_tests.cpp:%d: %s\n", line, expr);
    ++g_failures;
}

#define CHECK(expr)               \
    do {                          \
        if (!(expr))              \
            fail(#expr, __LINE__); \
    } while (0)

bool fake_metrics(void*, vise::core::UnicodeFontMetrics& out)
{
    out.size = 36;
    out.line = 44;
    out.ascent = 34;
    out.descent = 10;
    out.pad = 2;
    out.cap_top = 8;
    out.cap = 26;
    return true;
}

bool fake_rasterize(void*, uint32_t code, int32_t, int32_t pad,
                    vise::core::RasterizedUnicodeGlyph& out)
{
    out = {};
    out.code = code;
    out.w = 24 + 2 * pad;
    out.h = 44 + 2 * pad;
    out.xoff = -pad;
    out.advance = (code >= 0x2E80u) ? 36 : 20;
    out.alpha.assign(static_cast<std::size_t>(out.w) * static_cast<std::size_t>(out.h), 0u);
    // Draw deterministic non-zero coverage inside the glyph body.
    for (int32_t y = pad + 4; y < out.h - pad - 4; ++y) {
        for (int32_t x = pad + 4; x < out.w - pad - 4; ++x) {
            out.alpha[static_cast<std::size_t>(y) * static_cast<std::size_t>(out.w) +
                      static_cast<std::size_t>(x)] = 200u;
        }
    }
    return true;
}

void test_codepoint_collection_and_dedup()
{
    std::vector<uint32_t> codes;
    // Base Latin and kit extras should be skipped; Traditional Chinese, Korean, Cyrillic kept.
    CHECK(!vise::core::collect_extra_unicode_codes("Hello world! 123 € … é", codes));
    CHECK(codes.empty());

    // Traditional Chinese ("車庫 價格"), Korean ("차고"), Cyrillic ("Гараж")
    const std::string sample =
        "\xE8\xBB\x8A\xE5\xBA\xAB \xE5\x83\xB9\xE6\xA0\xBC "
        "\xEC\xB0\xA8\xEA\xB3\xA0 "
        "\xD0\x93\xD0\xB0\xD1\x80\xD0\xB0\xD0\xB6";
    CHECK(vise::core::collect_extra_unicode_codes(sample, codes));
    CHECK(codes.size() == 10u); // Г, а, ж, р (4) + 車, 庫, 價, 格 (4) + 차, 고 (2)
    // Repeating the same text adds nothing new.
    CHECK(!vise::core::collect_extra_unicode_codes(sample, codes));
    // Verify strictly sorted order.
    for (std::size_t i = 1u; i < codes.size(); ++i)
        CHECK(codes[i - 1u] < codes[i]);
    // Verify cap is respected.
    std::vector<uint32_t> capped;
    CHECK(vise::core::collect_extra_unicode_codes(sample, capped, 3u));
    CHECK(capped.size() == 3u);
}

void test_custom_rasterizer_packing()
{
    std::vector<uint32_t> codes;
    const std::string sample =
        "\xE8\xBB\x8A\xE5\xBA\xAB\xE5\x83\xB9\xE6\xA0\xBC"
        "\xEC\xB0\xA8\xEA\xB3\xA0"
        "\xD0\x93\xD0\xB0\xD1\x80\xD0\xB6";
    CHECK(vise::core::collect_extra_unicode_codes(sample, codes));

    vise::core::UnicodeGlyphRasterizer custom{nullptr, &fake_metrics, &fake_rasterize};
    vise::core::KitAtlas atlas{};
    std::string reason;
    CHECK(vise::core::build_unicode_glyph_atlas(codes, atlas, reason, &custom));
    CHECK(atlas.width == vise::core::kit_atlas_width);
    CHECK(atlas.height >= 64u && atlas.height <= vise::core::unicode_glyph_atlas_max_height);
    CHECK((atlas.height & (atlas.height - 1u)) == 0u);
    CHECK(atlas.rgba.size() ==
          static_cast<std::size_t>(atlas.width) * atlas.height * 4u);
    CHECK(atlas.fonts.size() == 1u);
    CHECK(atlas.fonts[0].glyphs.size() == codes.size());

    // Look up Traditional Chinese '車' (U+8ECA) and Korean '차' (U+CC28).
    const auto* car_zh = vise::core::find_kit_glyph(atlas.fonts[0].glyphs, 0x8ECAu);
    const auto* car_ko = vise::core::find_kit_glyph(atlas.fonts[0].glyphs, 0xCC28u);
    const auto* cyr_g = vise::core::find_kit_glyph(atlas.fonts[0].glyphs, 0x0413u);
    CHECK(car_zh != nullptr && car_zh->advance == 36);
    CHECK(car_ko != nullptr && car_ko->advance == 36);
    CHECK(cyr_g != nullptr && cyr_g->advance == 20);
}

#ifdef _WIN32
void test_windows_gdi_cjk_korean_cyrillic_rasterization()
{
    std::vector<uint32_t> codes;
    // Traditional Chinese + Simplified Chinese + Korean + Japanese + Cyrillic + Polish
    const std::string text =
        "\xE8\xBB\x8A\xE5\xBA\xAB\xE5\x83\xB9\xE6\xA0\xBC"  // 車庫價格
        "\xE8\xBD\xA6\xE5\xBA\x93"                          // 车库
        "\xEC\xB0\xA8\xEA\xB3\xA0\xEC\x9E\xA5"              // 차고장
        "\xE3\x82\xAC\xE3\x83\xAC\xE3\x83\xBC\xE3\x82\xB8"  // ガレージ
        "\xD0\x93\xD0\xB0\xD1\x80\xD0\xB0\xD0\xB6"          // Гараж
        "\xC5\x81\xC3\xB3\xC5\xBC\xC4\x85";                 // Łóżą
    CHECK(vise::core::collect_extra_unicode_codes(text, codes));
    CHECK(!codes.empty());

    vise::core::KitAtlas atlas{};
    std::string reason;
    CHECK(vise::core::build_unicode_glyph_atlas(codes, atlas, reason));
    CHECK(atlas.fonts.size() == 1u);
    CHECK(atlas.fonts[0].glyphs.size() >= 12u);

    // Ensure at least one glyph produced non-zero alpha pixels in the packed RGBA buffer.
    bool saw_ink = false;
    for (std::size_t i = 3u; i < atlas.rgba.size(); i += 4u) {
        if (atlas.rgba[i] > 0u) {
            saw_ink = true;
            break;
        }
    }
    CHECK(saw_ink);

    // Traditional Chinese '車' (U+8ECA), Korean '차' (U+CC28), Cyrillic 'Г' (U+0413)
    const auto* zh = vise::core::find_kit_glyph(atlas.fonts[0].glyphs, 0x8ECAu);
    const auto* ko = vise::core::find_kit_glyph(atlas.fonts[0].glyphs, 0xCC28u);
    const auto* ru = vise::core::find_kit_glyph(atlas.fonts[0].glyphs, 0x0413u);
    CHECK(zh != nullptr && zh->advance > 0 && zh->w > 0 && zh->h > 0);
    CHECK(ko != nullptr && ko->advance > 0 && ko->w > 0 && ko->h > 0);
    CHECK(ru != nullptr && ru->advance > 0 && ru->w > 0 && ru->h > 0);
}
#endif

} // namespace

int main()
{
    test_codepoint_collection_and_dedup();
    test_custom_rasterizer_packing();
#ifdef _WIN32
    test_windows_gdi_cjk_korean_cyrillic_rasterization();
#endif
    if (g_failures != 0) {
        std::fprintf(stderr, "unicode_glyph_atlas_tests: %d failure(s)\n", g_failures);
        return EXIT_FAILURE;
    }
    std::printf("unicode_glyph_atlas_tests: all checks passed\n");
    return EXIT_SUCCESS;
}
