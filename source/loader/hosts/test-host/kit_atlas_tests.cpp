// UTF-8 decode and sorted codepoint lookup for the kit atlas.
#include <vise/kit_atlas.hpp>

#include <algorithm>
#include <cstdio>
#include <initializer_list>
#include <iterator>
#include <string>
#include <vector>

namespace {

int fails = 0;

void expect(bool ok, const char* what)
{
    if (ok)
        return;
    std::fprintf(stderr, "FAIL %s\n", what);
    ++fails;
}

std::vector<uint32_t> decode(std::string_view text)
{
    std::vector<uint32_t> codes;
    vise::core::kit_utf8_decode(text, codes);
    return codes;
}

bool same(const std::vector<uint32_t>& got, std::initializer_list<uint32_t> want)
{
    return got.size() == want.size() && std::equal(got.begin(), got.end(), want.begin());
}

vise::core::KitGlyph glyph(uint32_t code)
{
    vise::core::KitGlyph g;
    g.code = code;
    g.advance = 1;
    return g;
}

} // namespace

int main()
{
    using vise::core::KitCharset;
    using vise::core::find_kit_glyph;
    using vise::core::append_kit_charset;

    expect(same(decode("Hello"), {0x48u, 0x65u, 0x6Cu, 0x6Cu, 0x6Fu}), "ascii");
    expect(same(decode("A"), {0x41u}), "latin A stays U+0041");
    expect(same(decode("\xC3\xA9"), {0xE9u}), "utf-8 e-acute");
    expect(same(decode("\xE9"), {0xE9u}), "latin-1 e-acute byte");
    expect(same(decode("Привет"), {0x041Fu, 0x0440u, 0x0438u, 0x0432u, 0x0435u, 0x0442u}), "cyrillic");
    expect(same(decode("中文"), {0x4E2Du, 0x6587u}), "cjk");
    expect(same(decode("日本語"), {0x65E5u, 0x672Cu, 0x8A9Eu}), "kana-kanji");
    expect(same(decode("한국어"), {0xD55Cu, 0xAD6Du, 0xC5B4u}), "hangul");
    expect(same(decode("A中"), {0x41u, 0x4E2Du}), "ascii beside cjk");
    expect(same(decode("\xE4\xB8"), {0xE4u, 0xB8u}), "truncated cjk");
    expect(same(decode("\xD0"), {0xD0u}), "truncated cyrillic");
    expect(same(decode("\xE4\xB8Z"), {0xE4u, 0xB8u, 0x5Au}), "truncated then ascii");
    expect(decode("").empty(), "empty");

    std::vector<vise::core::KitGlyph> table = {
        glyph(0x20u), glyph(0x41u), glyph(0x7Eu), glyph(0x041Fu), glyph(0x0442u),
        glyph(0x4E2Du), glyph(0x6587u), glyph(0x65E5u), glyph(0x672Cu), glyph(0x8A9Eu),
        glyph(0xAD6Du), glyph(0xC5B4u), glyph(0xD55Cu),
    };
    expect(find_kit_glyph(table, 0x41u) != nullptr && find_kit_glyph(table, 0x41u)->code == 0x41u, "lookup A");
    expect(find_kit_glyph(table, 0x041Fu) != nullptr, "lookup cyrillic");
    expect(find_kit_glyph(table, 0x4E2Du) != nullptr, "lookup cjk");
    expect(find_kit_glyph(table, 0xD55Cu) != nullptr, "lookup hangul");
    expect(find_kit_glyph(table, 0x4E2Eu) == nullptr, "missing ideograph");
    expect(find_kit_glyph(table, 0x00u) == nullptr, "missing nul");

    std::vector<uint32_t> latin;
    append_kit_charset(KitCharset::Latin, latin);
    expect(!latin.empty() && latin.front() == 32u && latin[94] == 126u, "latin span");
    expect(latin.size() == (126u - 32u + 1u) + std::size(vise::core::kit_extra_codes), "latin count");

    std::vector<uint32_t> cyr;
    append_kit_charset(KitCharset::Cyrillic, cyr);
    expect(cyr.front() == 0x0400u && cyr.back() == 0x04FFu && cyr.size() == 256u, "cyrillic range");

    std::vector<uint32_t> cjk;
    append_kit_charset(KitCharset::Cjk, cjk);
    expect(cjk.front() == 0x3000u && cjk.back() == 0xD7AFu, "cjk ends at hangul");
    expect(cjk.size() == (0x9FFFu - 0x3000u + 1u) + (0xD7AFu - 0xAC00u + 1u), "cjk count");

    if (fails != 0) {
        std::fprintf(stderr, "%d failed\n", fails);
        return 1;
    }
    std::puts("kit_atlas unicode ok");
    return 0;
}
