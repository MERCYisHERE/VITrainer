#include <vise/entry_hook.hpp>
#include <array>
#include <cstdint>
#include <cstdio>
#include <cstring>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#endif
using namespace vise::core;
#define CHECK(x) do { if (!(x)) { std::fprintf(stderr, "line %d: %s\n", __LINE__, #x); return false; } } while (false)

static bool planner()
{
    EntryPlan plan;
    std::array<uint8_t, 14> bytes{0xE9, 0xFB, 0, 0, 0};
    CHECK(plan_entry_hook(bytes, 0x1000u, 0x2000u, plan) == nullptr);
    CHECK(plan.code_len == 14u && plan.checked_len == 5u && !plan.resumes);
    uint64_t destination = 0;
    std::memcpy(&destination, plan.code.data() + 6u, 8u);
    CHECK(destination == 0x1100u && plan.code[0] == 0xFF && plan.code[1] == 0x25);
    bytes = {0xFF, 0x25, 0, 0, 0, 0};
    destination = 0x123456789ull;
    std::memcpy(bytes.data() + 6u, &destination, 8u);
    CHECK(plan_entry_hook(bytes, 0x1000u, 0x2000u, plan) == nullptr);
    CHECK(plan.checked_len == 14u && plan.code_len == 14u && !plan.resumes);
    CHECK(std::memcmp(bytes.data(), plan.code.data(), 14u) == 0);
    CHECK(plan_entry_hook(std::span(bytes).first(13u), 0x1000u, 0x2000u, plan) != nullptr);
    bytes[2] = 1u; // noncanonical RIP-indirect thunk remains refused
    CHECK(plan_entry_hook(bytes, 0x1000u, 0x2000u, plan) != nullptr);
    bytes = {0xEB, 0x40, 0x90, 0x90, 0x90};
    CHECK(plan_entry_hook(bytes, 0x1000u, 0x2000u, plan) != nullptr);
    bytes = {0xE9, 0xFC, 0xFF, 0xFF, 0xFF}; // into the patched operand
    CHECK(plan_entry_hook(bytes, 0x1000u, 0x2000u, plan) != nullptr);
    return true;
}
#ifdef _WIN32
using Fn = int (*)();
static Fn original;
static std::array<int, 3> order{};
static int visits = 0;
static int real_original() { order[static_cast<std::size_t>(visits++)] = 3; return 10; }
static int prior_hook() { order[static_cast<std::size_t>(visits++)] = 2; return real_original() + 1; }
static int vise_hook() { order[static_cast<std::size_t>(visits++)] = 1; return original() + 100; }
static bool live(bool absolute)
{
    auto* page = static_cast<uint8_t*>(VirtualAlloc(nullptr, 4096, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE));
    CHECK(page != nullptr);
    std::memset(page, 0xCC, 4096);
    const uint64_t previous = reinterpret_cast<uintptr_t>(&prior_hook);
    page[64] = 0xFF; page[65] = 0x25;
    std::memset(page + 66, 0, 4);
    std::memcpy(page + 70, &previous, 8);
    if (absolute) {
        std::memcpy(page, page + 64, 14);
    } else {
        page[0] = 0xE9;
        const int32_t disp = 59;
        std::memcpy(page + 1, &disp, 4);
    }
    std::array<uint8_t, 32> before{};
    std::memcpy(before.data(), page, before.size());
    DWORD old = 0;
    CHECK(VirtualProtect(page, 4096, PAGE_EXECUTE_READ, &old));
    CHECK(FlushInstructionCache(GetCurrentProcess(), page, 4096));
    EntryHook hook;
    void* trampoline = nullptr;
    const char* reason = nullptr;
    CHECK(hook.install(page, reinterpret_cast<void*>(&vise_hook), {}, &trampoline, &reason) == EntryHookResult::ok);
    original = reinterpret_cast<Fn>(trampoline);
    CHECK(std::memcmp(page + 5, before.data() + 5, before.size() - 5u) == 0);
    visits = 0;
    CHECK(reinterpret_cast<Fn>(page)() == 111);
    CHECK(visits == 3 && (order == std::array<int, 3>{1, 2, 3}));
    CHECK(hook.uninstall());
    CHECK(std::memcmp(page, before.data(), before.size()) == 0);
    visits = 0;
    CHECK(reinterpret_cast<Fn>(page)() == 11 && visits == 2 && order[0] == 2 && order[1] == 3);
    CHECK(VirtualFree(page, 0, MEM_RELEASE));
    return true;
}
#endif
int main()
{
    if (!planner()) return 1;
#ifdef _WIN32
    if (!live(false) || !live(true)) return 1;
#endif
    return 0;
}
