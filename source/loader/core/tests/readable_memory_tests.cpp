#include <vise/readable_memory.hpp>

#include <cstdint>
#include <cstdio>

#if defined(_WIN32)
namespace {

using vise::core::memory_readable;

#define CHECK(expr)                                                           \
    do {                                                                      \
        if (!(expr)) {                                                        \
            std::fprintf(stderr, "%s:%d: %s\n", __func__, __LINE__, #expr);   \
            return 1;                                                         \
        }                                                                     \
    } while (false)

constexpr std::size_t page = 0x1000u;

int run()
{
    // Six pages: read-write, read-only, no access, read-write, guard, reserved only.
    auto* const base = static_cast<uint8_t*>(VirtualAlloc(nullptr, 6u * page, MEM_RESERVE, PAGE_READWRITE));
    CHECK(base && VirtualAlloc(base, 5u * page, MEM_COMMIT, PAGE_READWRITE));
    DWORD old = 0u;
    CHECK(VirtualProtect(base + page, page, PAGE_READONLY, &old));
    CHECK(VirtualProtect(base + 2u * page, page, PAGE_NOACCESS, &old));
    CHECK(VirtualProtect(base + 4u * page, page, PAGE_READWRITE | PAGE_GUARD, &old));
    const auto at = reinterpret_cast<uintptr_t>(base);

    CHECK(memory_readable(at, 1u));
    CHECK(memory_readable(at, page));
    CHECK(memory_readable(at + page - 4u, 8u));
    CHECK(memory_readable(at, 2u * page));
    CHECK(memory_readable(at + 2u * page - 1u, 1u));
    CHECK(!memory_readable(at + 2u * page - 1u, 2u));
    CHECK(!memory_readable(at + page, 3u * page));
    CHECK(!memory_readable(at + 2u * page, 1u));
    CHECK(memory_readable(at + 3u * page, page));
    CHECK(!memory_readable(at + 4u * page, 1u));
    // The probe must not trip the guard, or it would disarm a stack's guard page.
    MEMORY_BASIC_INFORMATION guard{};
    CHECK(VirtualQuery(base + 4u * page, &guard, sizeof(guard)) && (guard.Protect & PAGE_GUARD) != 0u);
    CHECK(!memory_readable(at + 5u * page, 1u));

    CHECK(!memory_readable(0u, 8u));
    CHECK(!memory_readable(0xFFFFu, 8u));
    CHECK(!memory_readable(UINTPTR_MAX - 3u, 8u));
    CHECK(!memory_readable(UINTPTR_MAX, 1u));

    CHECK(VirtualFree(base, 0u, MEM_RELEASE));
    CHECK(!memory_readable(at, 1u));
    return 0;
}

} // namespace

int main()
{
    return run();
}
#else
int main()
{
    return 0;
}
#endif
