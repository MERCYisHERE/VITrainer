#include <vise/program_task_cache.hpp>

#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <optional>

namespace {

int g_failures = 0;

void check(bool condition, const char* expr, int line)
{
    if (!condition) {
        std::fprintf(stderr, "FAIL [line %d]: %s\n", line, expr);
        ++g_failures;
    }
}

#define CHECK(expr) check((expr), #expr, __LINE__)

void test_zero_inputs_bypass_scanner()
{
    vise::core::ProgramTaskFlagsCache<4u> cache{};
    int scans = 0;
    auto scanner = [&](uintptr_t, uint32_t) noexcept -> std::optional<uint8_t> {
        ++scans;
        return static_cast<uint8_t>(0x07u);
    };

    CHECK(cache.lookup_or_scan(0u, 4u, scanner) == 0u);
    CHECK(cache.lookup_or_scan(0x1000u, 0u, scanner) == 0u);
    CHECK(cache.lookup_or_scan(0u, 0u, scanner) == 0u);
    CHECK(scans == 0);
}

void test_hit_requires_both_program_and_range_count()
{
    vise::core::ProgramTaskFlagsCache<4u> cache{};
    int scans = 0;
    uint8_t next_flags = 0x01u;
    auto scanner = [&](uintptr_t, uint32_t) noexcept -> std::optional<uint8_t> {
        ++scans;
        return next_flags;
    };

    CHECK(cache.lookup_or_scan(0x1000u, 5u, scanner) == 0x01u);
    CHECK(scans == 1);

    // Same program and same range_count -> cache hit.
    next_flags = 0x07u;
    CHECK(cache.lookup_or_scan(0x1000u, 5u, scanner) == 0x01u);
    CHECK(scans == 1);

    // Same program pointer reused with a different range_count -> cache miss.
    CHECK(cache.lookup_or_scan(0x1000u, 12u, scanner) == 0x07u);
    CHECK(scans == 2);

    // Second lookup with the new (program, range_count) -> cache hit.
    next_flags = 0x03u;
    CHECK(cache.lookup_or_scan(0x1000u, 12u, scanner) == 0x07u);
    CHECK(scans == 2);

    // Returning to the old range_count must rescan (old entry was replaced in place).
    CHECK(cache.lookup_or_scan(0x1000u, 5u, scanner) == 0x03u);
    CHECK(scans == 3);
}

void test_faulting_scan_does_not_poison_cache()
{
    vise::core::ProgramTaskFlagsCache<4u> cache{};
    int scans = 0;
    bool fault = true;
    auto scanner = [&](uintptr_t, uint32_t) noexcept -> std::optional<uint8_t> {
        ++scans;
        if (fault)
            return std::nullopt;
        return static_cast<uint8_t>(0x07u);
    };

    // First scan faults -> returns 0 and must not cache or advance cursor.
    CHECK(cache.lookup_or_scan(0x2000u, 8u, scanner) == 0u);
    CHECK(scans == 1);
    CHECK(cache.cursor == 0u);

    // Retry once memory is readable -> rescans and caches real flags.
    fault = false;
    CHECK(cache.lookup_or_scan(0x2000u, 8u, scanner) == 0x07u);
    CHECK(scans == 2);
    CHECK(cache.cursor == 1u);

    // Subsequent lookup hits the cached non-zero flags.
    fault = true;
    CHECK(cache.lookup_or_scan(0x2000u, 8u, scanner) == 0x07u);
    CHECK(scans == 2);
}

void test_ring_eviction_and_clear()
{
    vise::core::ProgramTaskFlagsCache<2u> cache{};
    int scans = 0;
    auto scanner = [&](uintptr_t prog, uint32_t) noexcept -> std::optional<uint8_t> {
        ++scans;
        return static_cast<uint8_t>(prog & 0x07u);
    };

    CHECK(cache.lookup_or_scan(0x1001u, 1u, scanner) == 0x01u);
    CHECK(cache.lookup_or_scan(0x1002u, 2u, scanner) == 0x02u);
    CHECK(scans == 2);

    // Inserting a third distinct program evicts slot 0 (0x1001).
    CHECK(cache.lookup_or_scan(0x1003u, 3u, scanner) == 0x03u);
    CHECK(scans == 3);

    // 0x1002 is still cached.
    CHECK(cache.lookup_or_scan(0x1002u, 2u, scanner) == 0x02u);
    CHECK(scans == 3);

    // 0x1001 was evicted and must rescan.
    CHECK(cache.lookup_or_scan(0x1001u, 1u, scanner) == 0x01u);
    CHECK(scans == 4);

    // clear() resets all entries and cursor.
    cache.clear();
    CHECK(cache.cursor == 0u);
    CHECK(cache.lookup_or_scan(0x1001u, 1u, scanner) == 0x01u);
    CHECK(scans == 5);
}

} // namespace

int main()
{
    test_zero_inputs_bypass_scanner();
    test_hit_requires_both_program_and_range_count();
    test_faulting_scan_does_not_poison_cache();
    test_ring_eviction_and_clear();

    if (g_failures != 0) {
        std::fprintf(stderr, "program_task_cache_tests: %d failure(s)\n", g_failures);
        return EXIT_FAILURE;
    }
    return EXIT_SUCCESS;
}
