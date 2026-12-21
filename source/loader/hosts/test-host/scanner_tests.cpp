#include <vise/pattern_scanner.hpp>

#include <array>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <initializer_list>
#include <limits>
#include <span>
#include <string>
#include <vector>

namespace {

using vise::core::Pattern;
using vise::core::PatternByte;
using vise::core::PatternError;
using vise::core::max_pattern_bytes;
using vise::core::parse_pattern;
using vise::core::resolve_rip_relative;
using vise::core::scan_all_patterns;
using vise::core::scan_pattern;

#define CHECK(...) do { \
    if (!(__VA_ARGS__)) { \
        std::fprintf(stderr, "%s:%d: check failed: %s\n", __func__, __LINE__, #__VA_ARGS__); \
        return false; \
    } \
} while (false)

std::vector<std::byte> make_bytes(std::initializer_list<std::uint8_t> values)
{
    std::vector<std::byte> out;
    out.reserve(values.size());
    for (std::uint8_t v : values)
        out.push_back(static_cast<std::byte>(v));
    return out;
}

bool test_parse_valid()
{
    const auto parsed = parse_pattern("48 8b 05 ? ?? aF 00 ff");
    CHECK(parsed.error == PatternError::none);
    CHECK(parsed.error_offset == std::size_t{0});
    CHECK(parsed.pattern.length == std::size_t{8});

    const std::array<PatternByte, 8> expected{{
        {0x48, false},
        {0x8B, false},
        {0x05, false},
        {0x00, true},
        {0x00, true},
        {0xAF, false},
        {0x00, false},
        {0xFF, false},
    }};
    for (std::size_t i = 0; i < expected.size(); ++i) {
        CHECK(parsed.pattern.bytes[i].value == expected[i].value);
        CHECK(parsed.pattern.bytes[i].wildcard == expected[i].wildcard);
    }

    const auto spaced = parse_pattern(" \t 90  \t\t ? \t c3 \t ");
    CHECK(spaced.error == PatternError::none);
    CHECK(spaced.pattern.length == std::size_t{3});
    CHECK(spaced.pattern.bytes[0].value == 0x90 && !spaced.pattern.bytes[0].wildcard);
    CHECK(spaced.pattern.bytes[1].wildcard);
    CHECK(spaced.pattern.bytes[2].value == 0xC3 && !spaced.pattern.bytes[2].wildcard);

    std::string max_text;
    max_text.reserve(max_pattern_bytes * 3);
    for (std::size_t i = 0; i < max_pattern_bytes; ++i) {
        if (i != 0)
            max_text.push_back(' ');
        max_text += (i % 2 == 0) ? "AB" : "??";
    }
    const auto exact_max = parse_pattern(max_text);
    CHECK(exact_max.error == PatternError::none);
    CHECK(exact_max.pattern.length == max_pattern_bytes);
    CHECK(exact_max.pattern.bytes[0].value == 0xAB && !exact_max.pattern.bytes[0].wildcard);
    CHECK(exact_max.pattern.bytes[max_pattern_bytes - 1].wildcard);

    return true;
}

bool test_parse_errors()
{
    {
        const auto r = parse_pattern("");
        CHECK(r.error == PatternError::empty);
        CHECK(r.pattern.length == std::size_t{0});
    }
    {
        const auto r = parse_pattern("   \t\t   ");
        CHECK(r.error == PatternError::empty);
        CHECK(r.pattern.length == std::size_t{0});
    }
    {
        const auto r = parse_pattern("?");
        CHECK(r.error == PatternError::all_wildcards);
        CHECK(r.pattern.length == std::size_t{0});
    }
    {
        const auto r = parse_pattern("  ? \t ??  ? ");
        CHECK(r.error == PatternError::all_wildcards);
        CHECK(r.pattern.length == std::size_t{0});
    }

    // Invalid syntax cases with exact error_offset verification.
    {
        const auto r = parse_pattern("48 A 05");
        CHECK(r.error == PatternError::invalid_syntax);
        CHECK(r.error_offset == std::size_t{3});
        CHECK(r.pattern.length == std::size_t{0});
    }
    {
        const auto r = parse_pattern("48 ABC");
        CHECK(r.error == PatternError::invalid_syntax);
        CHECK(r.error_offset == std::size_t{3});
    }
    {
        const auto r = parse_pattern("48 ??? 05");
        CHECK(r.error == PatternError::invalid_syntax);
        CHECK(r.error_offset == std::size_t{3});
    }
    {
        const auto r = parse_pattern("48 A? 05");
        CHECK(r.error == PatternError::invalid_syntax);
        CHECK(r.error_offset == std::size_t{3});
    }
    {
        const auto r = parse_pattern("48 ?A 05");
        CHECK(r.error == PatternError::invalid_syntax);
        CHECK(r.error_offset == std::size_t{3});
    }
    {
        const auto r = parse_pattern("48 GG");
        CHECK(r.error == PatternError::invalid_syntax);
        CHECK(r.error_offset == std::size_t{3});
    }
    {
        const auto r = parse_pattern("0x48 8B");
        CHECK(r.error == PatternError::invalid_syntax);
        CHECK(r.error_offset == std::size_t{0});
    }
    {
        const auto r = parse_pattern("48,8B");
        CHECK(r.error == PatternError::invalid_syntax);
        CHECK(r.error_offset == std::size_t{0});
    }
    {
        const auto r = parse_pattern("48\n8B");
        CHECK(r.error == PatternError::invalid_syntax);
        CHECK(r.error_offset == std::size_t{0});
    }

    // Too long (> max_pattern_bytes tokens).
    std::string over_max;
    over_max.reserve((max_pattern_bytes + 1) * 3);
    for (std::size_t i = 0; i < max_pattern_bytes; ++i) {
        if (i != 0)
            over_max.push_back(' ');
        over_max += "90";
    }
    over_max.push_back(' ');
    const std::size_t expected_offset = over_max.size();
    over_max += "C3";

    const auto too_long = parse_pattern(over_max);
    CHECK(too_long.error == PatternError::too_long);
    CHECK(too_long.error_offset == expected_offset);
    CHECK(too_long.pattern.length == std::size_t{0});

    return true;
}

bool test_scan_basic_and_bounds()
{
    const auto region = make_bytes({
        0x48, 0x89, 0x5C, 0x24, 0x08,
        0x48, 0x8B, 0x05, 0x11, 0x22, 0x33, 0x44,
        0x90, 0x90, 0xC3,
    });

    // Match at start.
    const auto p_start = parse_pattern("48 89 5C");
    CHECK(p_start.error == PatternError::none);
    CHECK(scan_pattern(region, p_start.pattern) == std::size_t{0});

    // Match in middle with wildcards.
    const auto p_mid = parse_pattern("48 8B 05 ?? ?? ?? 44");
    CHECK(p_mid.error == PatternError::none);
    CHECK(scan_pattern(region, p_mid.pattern) == std::size_t{5});

    // Match at exact end.
    const auto p_end = parse_pattern("90 90 C3");
    CHECK(p_end.error == PatternError::none);
    CHECK(scan_pattern(region, p_end.pattern) == std::size_t{12});

    // Leading wildcards.
    const auto p_lead = parse_pattern("? ?? 48 8B 05");
    CHECK(p_lead.error == PatternError::none);
    CHECK(scan_pattern(region, p_lead.pattern) == std::size_t{3});

    // Leading wildcards must not underflow when concrete bytes appear at offset 0/1.
    const auto p_lead_miss = parse_pattern("? ?? 48 89 5C");
    CHECK(p_lead_miss.error == PatternError::none);
    CHECK(!scan_pattern(region, p_lead_miss.pattern).has_value());

    // Trailing wildcards.
    const auto p_trail = parse_pattern("44 90 ? ??");
    CHECK(p_trail.error == PatternError::none);
    CHECK(scan_pattern(region, p_trail.pattern) == std::size_t{11});

    // Trailing wildcards must not overrun end of region.
    const auto p_trail_miss = parse_pattern("90 C3 ?");
    CHECK(p_trail_miss.error == PatternError::none);
    CHECK(!scan_pattern(region, p_trail_miss.pattern).has_value());

    // start_offset handling.
    const auto p_nop = parse_pattern("90");
    CHECK(p_nop.error == PatternError::none);
    CHECK(scan_pattern(region, p_nop.pattern, 0) == std::size_t{12});
    CHECK(scan_pattern(region, p_nop.pattern, 12) == std::size_t{12});
    CHECK(scan_pattern(region, p_nop.pattern, 13) == std::size_t{13});
    CHECK(!scan_pattern(region, p_nop.pattern, 14).has_value());
    CHECK(!scan_pattern(region, p_nop.pattern, region.size()).has_value());
    CHECK(!scan_pattern(region, p_nop.pattern, region.size() + 10).has_value());
    CHECK(!scan_pattern(region, p_nop.pattern, std::numeric_limits<std::size_t>::max()).has_value());

    // Empty region and pattern longer than region.
    const std::span<const std::byte> empty_region{};
    CHECK(!scan_pattern(empty_region, p_start.pattern).has_value());

    const auto tiny_region = make_bytes({0x48, 0x89});
    CHECK(!scan_pattern(tiny_region, p_start.pattern).has_value());

    // Invalid hand-constructed Pattern lengths.
    Pattern empty_pat{};
    CHECK(!scan_pattern(region, empty_pat).has_value());

    Pattern oversize_pat{};
    oversize_pat.length = max_pattern_bytes + 1;
    CHECK(!scan_pattern(region, oversize_pat).has_value());

    // No match in region.
    const auto p_missing = parse_pattern("DE AD BE EF");
    CHECK(p_missing.error == PatternError::none);
    CHECK(!scan_pattern(region, p_missing.pattern).has_value());

    return true;
}

bool test_scan_all_and_overlaps()
{
    // Overlapping runs: "AA AA" in 4x AA -> offsets 0, 1, 2.
    const auto overlap_region = make_bytes({0xAA, 0xAA, 0xAA, 0xAA});
    const auto p_aa = parse_pattern("AA AA");
    CHECK(p_aa.error == PatternError::none);

    std::array<std::size_t, 8> offsets{};
    CHECK(scan_all_patterns(overlap_region, p_aa.pattern, offsets) == std::size_t{3});
    CHECK(offsets[0] == std::size_t{0});
    CHECK(offsets[1] == std::size_t{1});
    CHECK(offsets[2] == std::size_t{2});

    // Wildcard overlapping matches: "AB ? AB" at offsets 0, 2, 4.
    const auto wild_overlap = make_bytes({0xAB, 0x01, 0xAB, 0x02, 0xAB, 0x03, 0xAB});
    const auto p_wild = parse_pattern("AB ? AB");
    CHECK(p_wild.error == PatternError::none);

    // Small output span truncation: 3 total matches, buffer holds only 2.
    std::array<std::size_t, 3> guarded{999, 999, 999};
    const std::size_t total = scan_all_patterns(
        wild_overlap, p_wild.pattern, std::span<std::size_t>{guarded.data(), 2});
    CHECK(total == std::size_t{3});
    CHECK(guarded[0] == std::size_t{0});
    CHECK(guarded[1] == std::size_t{2});
    CHECK(guarded[2] == std::size_t{999});

    // Empty output span counts matches without writing.
    CHECK(scan_all_patterns(wild_overlap, p_wild.pattern, {}) == std::size_t{3});

    // Zero matches and empty inputs.
    const auto p_none = parse_pattern("FF FE");
    CHECK(p_none.error == PatternError::none);
    CHECK(scan_all_patterns(wild_overlap, p_none.pattern, offsets) == std::size_t{0});
    CHECK(scan_all_patterns({}, p_aa.pattern, offsets) == std::size_t{0});
    CHECK(scan_all_patterns(overlap_region, Pattern{}, offsets) == std::size_t{0});

    return true;
}

bool test_resolve_rip_relative()
{
    // Build a 32-byte region with multiple RIP-relative instructions.
    std::vector<std::byte> region(32, std::byte{0x90});

    // At offset 4: 48 8B 05 10 00 00 00 (instr_len = 7, next_rip = 11, disp = +16 -> target = 27)
    region[4] = std::byte{0x48};
    region[5] = std::byte{0x8B};
    region[6] = std::byte{0x05};
    region[7] = std::byte{0x10};
    region[8] = std::byte{0x00};
    region[9] = std::byte{0x00};
    region[10] = std::byte{0x00};
    region[27] = std::byte{0xEE};

    const auto fwd = resolve_rip_relative(region, 4, 3, 7);
    CHECK(fwd.has_value());
    CHECK(*fwd == std::size_t{27});
    CHECK(region[*fwd] == std::byte{0xEE});

    // Combine with pattern scan.
    const auto pat = parse_pattern("48 8B 05 ?? ?? ?? ??");
    CHECK(pat.error == PatternError::none);
    const auto found = scan_pattern(region, pat.pattern);
    CHECK(found == std::size_t{4});
    CHECK(resolve_rip_relative(region, *found, 3, 7) == std::size_t{27});

    // Backward negative displacement at offset 16:
    // 48 8D 0D F1 FF FF FF (instr_len = 7, next_rip = 23, disp = -15 -> target = 8)
    region[16] = std::byte{0x48};
    region[17] = std::byte{0x8D};
    region[18] = std::byte{0x0D};
    region[19] = std::byte{0xF1};
    region[20] = std::byte{0xFF};
    region[21] = std::byte{0xFF};
    region[22] = std::byte{0xFF};
    CHECK(resolve_rip_relative(region, 16, 3, 7) == std::size_t{8});

    // Exact boundary target == 0: offset 16, next_rip = 23, disp = -23 (0xFFFFFFE9).
    region[19] = std::byte{0xE9};
    CHECK(resolve_rip_relative(region, 16, 3, 7) == std::size_t{0});

    // Underflow target == -1: disp = -24 (0xFFFFFFE8).
    region[19] = std::byte{0xE8};
    CHECK(!resolve_rip_relative(region, 16, 3, 7).has_value());

    // Exact boundary target == region.size() (32): offset 16, next_rip = 23, disp = +9.
    region[19] = std::byte{0x09};
    region[20] = std::byte{0x00};
    region[21] = std::byte{0x00};
    region[22] = std::byte{0x00};
    CHECK(resolve_rip_relative(region, 16, 3, 7) == std::size_t{32});

    // Overflow target == region.size() + 1 (33): disp = +10.
    region[19] = std::byte{0x0A};
    CHECK(!resolve_rip_relative(region, 16, 3, 7).has_value());

    // Zero displacement -> next_rip (23).
    region[19] = std::byte{0x00};
    CHECK(resolve_rip_relative(region, 16, 3, 7) == std::size_t{23});

    // INT32_MIN (-2147483648 = 0x80000000 little-endian) -> out of range, no UB.
    region[19] = std::byte{0x00};
    region[20] = std::byte{0x00};
    region[21] = std::byte{0x00};
    region[22] = std::byte{0x80};
    CHECK(!resolve_rip_relative(region, 16, 3, 7).has_value());

    // INT32_MAX (+2147483647 = 0x7FFFFFFF little-endian) -> out of range, no overflow.
    region[19] = std::byte{0xFF};
    region[20] = std::byte{0xFF};
    region[21] = std::byte{0xFF};
    region[22] = std::byte{0x7F};
    CHECK(!resolve_rip_relative(region, 16, 3, 7).has_value());

    // Instruction with trailing immediate (instr_len = 8, disp_offset = 3):
    // 48 83 3D 01 00 00 00 00 -> next_rip = 16 + 8 = 24, disp = +1 -> target = 25.
    region[19] = std::byte{0x01};
    region[20] = std::byte{0x00};
    region[21] = std::byte{0x00};
    region[22] = std::byte{0x00};
    region[23] = std::byte{0x00};
    CHECK(resolve_rip_relative(region, 16, 3, 8) == std::size_t{25});

    // Invalid offsets / lengths / overflow guards.
    constexpr auto max_sz = std::numeric_limits<std::size_t>::max();
    CHECK(!resolve_rip_relative({}, 0, 0, 4).has_value());
    CHECK(!resolve_rip_relative(region, 33, 0, 4).has_value());
    CHECK(!resolve_rip_relative(region, 28, 3, 7).has_value());
    CHECK(!resolve_rip_relative(region, 16, 4, 7).has_value());
    CHECK(!resolve_rip_relative(region, 16, 0, 3).has_value());
    CHECK(!resolve_rip_relative(region, max_sz, 0, 4).has_value());
    CHECK(!resolve_rip_relative(region, 0, max_sz, 7).has_value());
    CHECK(!resolve_rip_relative(region, 0, 3, max_sz).has_value());

    return true;
}

} // namespace

int main()
{
    if (!test_parse_valid())
        return 1;
    if (!test_parse_errors())
        return 1;
    if (!test_scan_basic_and_bounds())
        return 1;
    if (!test_scan_all_and_overlaps())
        return 1;
    if (!test_resolve_rip_relative())
        return 1;
    return 0;
}
