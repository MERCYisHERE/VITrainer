#include <vise/anim_pose.hpp>
#include <vise/jump_hook.hpp>

#include "hook_test_page.hpp"

#include <array>
#include <atomic>
#include <cstdint>
#include <cstring>
#include <limits>
#include <span>
#include <string>

namespace {

using vise::core::JumpHook;
#if VISE_TEST_WIN64
using namespace hook_test;
#endif

bool test_checks_relocation_bounds()
{
    alignas(8) uint8_t code[] = {0x90, 0x48, 0x8B, 0x05, 0, 0, 0, 0, 0xC3, 0x90};
    uint8_t detour = 0;
    JumpHook hook;
    std::string error;
    std::atomic<void*> published{&detour};

    for (const auto relative : {JumpHook::RipRelative{1u, 5u},
                               JumpHook::RipRelative{0u, 16u},
                               JumpHook::RipRelative{std::numeric_limits<std::size_t>::max(), 7u},
                               JumpHook::RipRelative{2u, 7u}}) {
        CHECK(!hook.install(code, &detour, code, 8u, relative, &error, &published));
        CHECK(error.find("fit in the moved bytes") != std::string::npos);
    }
    CHECK(!hook.install(code, &detour, code, 0u, JumpHook::RipRelative{1u, 7u}, &error));
    CHECK(error.find("fit in the moved bytes") != std::string::npos);
    CHECK(!hook.install(code, &detour, code, 8u, JumpHook::RipRelative{0u, 7u}, &error));
    CHECK(error.find("ModRM and disp32") != std::string::npos);

    // movzx eax, byte ptr [rip + disp32]; ret, reading the first and the fifth
    // patched byte. The trampoline would read the jump there.
    alignas(8) uint8_t self_read[] = {0x0F, 0xB6, 0x05, 0, 0, 0, 0, 0xC3};
    for (const int32_t displacement : {-7, -3}) {
        std::memcpy(self_read + 3u, &displacement, sizeof(displacement));
        CHECK(!hook.install(self_read, &detour, self_read, 7u, JumpHook::RipRelative{0u, 7u},
                            &error, &published));
        CHECK(error.find("patched bytes") != std::string::npos);
    }
    CHECK(published.load() == &detour);
    CHECK(!hook.installed());
    return true;
}

bool test_checks_patch_bounds()
{
    alignas(8) std::array<uint8_t, 16> code{};
    uint8_t detour = 0;
    JumpHook hook;
    std::string error;
    CHECK(!hook.install(code.data(), &detour, std::span(code).first(4u), 0u, {}, &error));
    CHECK(error.find("cover the patch") != std::string::npos);
    CHECK(!hook.install(code.data() + 4u, &detour, std::span(code).subspan(4u), 0u, {}, &error));
    CHECK(error.find("aligned 8-byte word") != std::string::npos);
#if !VISE_TEST_WIN64
    CHECK(!hook.install(code.data(), &detour, code, 0u, {}, &error));
    CHECK(error.find("only supported on Windows x64") != std::string::npos);
#endif
    CHECK(!hook.installed());
    return true;
}

bool test_inspect_jump_hook_chain_portable()
{
    constexpr std::uintptr_t kEntry = 0x144DA5740ull;
    constexpr std::uintptr_t kPriorDetour = 0x145000000ull;
    constexpr std::uintptr_t kOurDetour = 0x146000000ull;
    constexpr std::uintptr_t kSlotAddr = 0x144DA6000ull;

    struct FakeProc {
        std::uintptr_t slot_addr = 0u;
        uint64_t slot_value = 0u;
        std::uintptr_t exec_addr = 0u;
    };
    FakeProc proc{kSlotAddr, static_cast<uint64_t>(kPriorDetour), kPriorDetour};
    const auto reader = [](std::uintptr_t addr, std::span<uint8_t> out, void* user) noexcept -> bool {
        const auto& p = *static_cast<const FakeProc*>(user);
        if (addr != p.slot_addr || out.size() != sizeof(p.slot_value))
            return false;
        std::memcpy(out.data(), &p.slot_value, sizeof(p.slot_value));
        return true;
    };
    const auto is_exec = [](std::uintptr_t addr, void* user) noexcept -> bool {
        const auto& p = *static_cast<const FakeProc*>(user);
        return addr == p.exec_addr;
    };

    const auto expected = std::span<const uint8_t>(vise::kPoseFkPrologue, vise::kPoseFkPrologueSize);
    vise::core::JumpHookChain chain{};

    // 1. E9 rel32 (5 bytes) + 0x90 NOP covering the 6-byte push r15/r14/r13 prefix.
    {
        std::array<uint8_t, vise::kPoseFkPrologueSize> live{};
        std::memcpy(live.data(), expected.data(), expected.size());
        const int32_t disp = static_cast<int32_t>(
            static_cast<int64_t>(kPriorDetour) - static_cast<int64_t>(kEntry + 5u));
        live[0] = 0xE9u;
        std::memcpy(live.data() + 1u, &disp, sizeof(disp));
        live[5] = 0x90u;
        CHECK(vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                  &proc, chain));
        CHECK(chain.target == kPriorDetour && chain.consumed_len == 6u);

        // Same with 0xCC padding.
        live[5] = 0xCCu;
        CHECK(vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                  &proc, chain));
        CHECK(chain.target == kPriorDetour && chain.consumed_len == 6u);

        // Tampered trailing byte must fail.
        live[15] ^= 0x01u;
        CHECK(!vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                   &proc, chain));
        live[15] ^= 0x01u;

        // Self-looping detour (dest == our detour) must fail.
        CHECK(!vise::core::inspect_jump_hook_chain(kEntry, kPriorDetour, live, expected, reader, is_exec,
                                                   &proc, chain));

        // Non-executable target must fail.
        proc.exec_addr = 0u;
        CHECK(!vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                   &proc, chain));
        proc.exec_addr = kPriorDetour;
    }

    // 2. 6-byte RIP-indirect FF 25 disp32 (IAT / runner relay).
    {
        std::array<uint8_t, vise::kPoseFkPrologueSize> live{};
        std::memcpy(live.data(), expected.data(), expected.size());
        const int32_t disp = static_cast<int32_t>(
            static_cast<int64_t>(kSlotAddr) - static_cast<int64_t>(kEntry + 6u));
        live[0] = 0xFFu;
        live[1] = 0x25u;
        std::memcpy(live.data() + 2u, &disp, sizeof(disp));
        CHECK(vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                  &proc, chain));
        CHECK(chain.target == kPriorDetour && chain.consumed_len == 6u);
    }

    // 3. 14-byte inline FF 25 00 00 00 00 <u64> absolute jump.
    {
        std::array<uint8_t, vise::kPoseFkPrologueSize> live{};
        std::memcpy(live.data(), expected.data(), expected.size());
        live[0] = 0xFFu;
        live[1] = 0x25u;
        live[2] = live[3] = live[4] = live[5] = 0x00u;
        const uint64_t dest64 = static_cast<uint64_t>(kPriorDetour);
        std::memcpy(live.data() + 6u, &dest64, sizeof(dest64));
        CHECK(vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                  &proc, chain));
        CHECK(chain.target == kPriorDetour && chain.consumed_len == 14u);

        // Tampered tail byte at offset 15 must still fail.
        live[15] ^= 0x01u;
        CHECK(!vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                   &proc, chain));
    }

    // 4. 12-byte mov rax, imm64; jmp rax (48 B8 <u64> FF E0).
    {
        std::array<uint8_t, vise::kPoseFkPrologueSize> live{};
        std::memcpy(live.data(), expected.data(), expected.size());
        live[0] = 0x48u;
        live[1] = 0xB8u;
        const uint64_t dest64 = static_cast<uint64_t>(kPriorDetour);
        std::memcpy(live.data() + 2u, &dest64, sizeof(dest64));
        live[10] = 0xFFu;
        live[11] = 0xE0u;
        CHECK(vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                  &proc, chain));
        CHECK(chain.target == kPriorDetour && chain.consumed_len == 12u);

        live[12] ^= 0x01u;
        CHECK(!vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                   &proc, chain));
    }

    // 5. 2-byte EB rel8 hotpatch jump must be refused (patching 5 bytes would clobber +2 resume).
    {
        std::array<uint8_t, vise::kPoseFkPrologueSize> live{};
        std::memcpy(live.data(), expected.data(), expected.size());
        live[0] = 0xEBu;
        live[1] = 0x08u;
        CHECK(!vise::core::inspect_jump_hook_chain(kEntry, kOurDetour, live, expected, reader, is_exec,
                                                   &proc, chain));
    }
    return true;
}

#if VISE_TEST_WIN64

constexpr uint8_t sum_args[] = {
    0x48, 0x89, 0xC8, // mov rax, rcx
    0x48, 0x01, 0xD0, // add rax, rdx
    0x4C, 0x01, 0xC0, // add rax, r8
    0xC3,
};

using TargetFn = int64_t (*)(int64_t, int64_t, int64_t);
std::atomic<void*> g_trampoline{nullptr};

int64_t detour_replace(int64_t a, int64_t b, int64_t c)
{
    return a + 10 * b + 100 * c;
}

int64_t detour_forward(int64_t a, int64_t b, int64_t c)
{
    const auto trampoline = reinterpret_cast<TargetFn>(g_trampoline.load(std::memory_order_acquire));
    return trampoline == nullptr ? -1 : trampoline(a, b, c) + 100;
}

bool test_three_argument_replacement()
{
    CodePage page;
    CHECK(page.allocate());
    auto* entry = page.bytes;
    std::memcpy(entry, sum_args, sizeof(sum_args));
    CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));
    const auto fn = reinterpret_cast<TargetFn>(entry);
    CHECK(fn(1, 2, 3) == 6);

    JumpHook hook;
    std::atomic<void*> published{entry};
    std::array<uint8_t, sizeof(sum_args)> wrong{};
    std::memcpy(wrong.data(), sum_args, wrong.size());
    wrong.back() ^= 0x01u;
    std::string error;
    auto* replacement = reinterpret_cast<void*>(&detour_replace);
    CHECK(!hook.install(entry, replacement, wrong, 0u, {}, &error, &published));
    CHECK(error.find("expected bytes") != std::string::npos);
    CHECK(published.load() == entry);
    CHECK(fn(1, 2, 3) == 6);

    CHECK(hook.install(entry, replacement, sum_args, 0u, {}, &error, &published));
    CHECK(hook.trampoline() == nullptr);
    CHECK(published.load() == nullptr);
    CHECK(entry[0] == 0xE9u);
    CHECK(std::memcmp(entry + 5u, sum_args + 5u, sizeof(sum_args) - 5u) == 0);
    CHECK(fn(1, 2, 3) == 321);
    CHECK(hook.uninstall());
    CHECK(fn(1, 2, 3) == 6);
    return true;
}

bool test_plain_trampoline_and_restore()
{
    CodePage page;
    CHECK(page.allocate());
    auto* entry = page.bytes;
    std::memcpy(entry, sum_args, sizeof(sum_args));
    CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));
    const auto fn = reinterpret_cast<TargetFn>(entry);
    JumpHook hook;
    g_trampoline = nullptr;
    CHECK(hook.install(entry, reinterpret_cast<void*>(&detour_forward), sum_args, 6u,
                       {}, nullptr, &g_trampoline));
    const auto trampoline = reinterpret_cast<TargetFn>(g_trampoline.load());
    CHECK(trampoline != nullptr);
    CHECK(trampoline == reinterpret_cast<TargetFn>(hook.trampoline()));
    CHECK(fn(1, 2, 3) == 106);

    const uint8_t saved_jump_byte = entry[4];
    CHECK(write_code_byte(entry + 4u, static_cast<uint8_t>(saved_jump_byte ^ 0x01u)));
    CHECK(!hook.uninstall());
    CHECK(entry[4] == (saved_jump_byte ^ 0x01u));
    CHECK(write_code_byte(entry + 4u, saved_jump_byte));

    // Byte 7 shares the atomic word but belongs to a different writer.
    CHECK(write_code_byte(entry + 7u, 0xCCu));
    CHECK(hook.uninstall());
    CHECK(!hook.installed());
    CHECK(entry[7] == 0xCCu);
    CHECK(write_code_byte(entry + 7u, sum_args[7]));
    CHECK(std::memcmp(entry, sum_args, sizeof(sum_args)) == 0);
    CHECK(fn(1, 2, 3) == 6);
    CHECK(reinterpret_cast<TargetFn>(g_trampoline.load()) == trampoline);
    CHECK(trampoline(1, 2, 3) == 6);
    return true;
}

bool test_relocates_rip_relative_load()
{
    CodePage page;
    CHECK(page.allocate());
    auto* entry = page.bytes + 128u;
    constexpr int64_t value = 39;
    std::memcpy(page.bytes, &value, sizeof(value));
    uint8_t code[] = {
        0x56, 0x57, 0x53,                         // push rsi; push rdi; push rbx
        0x4C, 0x8B, 0x0D, 0x00, 0x00, 0x00, 0x00, // mov r9, [rip + disp32]
        0x4A, 0x8D, 0x04, 0x0A,                   // lea rax, [rdx + r9]
        0x5B, 0x5F, 0x5E, 0xC3,                   // pop rbx; pop rdi; pop rsi; ret
    };
    constexpr std::size_t move_len = 10u;
    const auto displacement = static_cast<int32_t>(page.bytes - (entry + move_len));
    std::memcpy(code + 6u, &displacement, sizeof(displacement));
    std::memcpy(entry, code, sizeof(code));
    CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));
    const auto fn = reinterpret_cast<TargetFn>(entry);
    CHECK(fn(0, 3, 0) == 42);

    g_trampoline = nullptr;
    {
        JumpHook hook;
        CHECK(hook.install(entry, reinterpret_cast<void*>(&detour_forward), code, move_len,
                           JumpHook::RipRelative{3u, 7u}, nullptr, &g_trampoline));
        const auto* trampoline = static_cast<const uint8_t*>(hook.trampoline());
        int32_t relocated = 0;
        std::memcpy(&relocated, trampoline + 6u, sizeof(relocated));
        // Check the reference before executing so a broken fixup fails cleanly.
        CHECK(reinterpret_cast<std::uintptr_t>(trampoline + move_len) +
                  static_cast<std::uintptr_t>(relocated) ==
              reinterpret_cast<std::uintptr_t>(page.bytes));
        CHECK(fn(0, 3, 0) == 142);
    }
    CHECK(fn(0, 3, 0) == 42);
    return true;
}

bool test_relocated_operand_may_follow_patch()
{
    CodePage page;
    CHECK(page.allocate());
    auto* entry = page.bytes;
    constexpr uint8_t code[] = {0x0F, 0xB6, 0x05, 0xFE, 0xFF, 0xFF, 0xFF, // movzx eax, byte ptr [rip - 2]
                                0xC3};
    std::memcpy(entry, code, sizeof(code));
    CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));
    const auto fn = reinterpret_cast<TargetFn>(entry);
    CHECK(fn(0, 0, 0) == 0xFF);

    g_trampoline = nullptr;
    JumpHook hook;
    CHECK(hook.install(entry, reinterpret_cast<void*>(&detour_forward), code, 7u,
                       JumpHook::RipRelative{0u, 7u}, nullptr, &g_trampoline));
    CHECK(fn(0, 0, 0) == 0xFF + 100);
    return true;
}

bool test_jump_refuses_thread_inside_patch()
{
    CodePage page;
    CHECK(page.allocate());
    std::memcpy(page.bytes, sum_args, sizeof(sum_args));
    CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));
    ParkedThread thread;
    CHECK(thread.park_at(page.bytes + 3u));
    JumpHook hook;
    std::string error;
    CHECK(!hook.install(page.bytes, reinterpret_cast<void*>(&detour_replace), sum_args,
                        0u, {}, &error));
    CHECK(error == "a thread stayed inside the hook patch");
    CHECK(std::memcmp(page.bytes, sum_args, sizeof(sum_args)) == 0);
    return true;
}

using VirtualProtectFn = BOOL(WINAPI*)(LPVOID, SIZE_T, DWORD, PDWORD);
using FlushInstructionCacheFn = BOOL(WINAPI*)(HANDLE, LPCVOID, SIZE_T);

VirtualProtectFn g_real_virtual_protect = nullptr;
FlushInstructionCacheFn g_real_flush_icache = nullptr;
void* g_fail_word_addr = nullptr;
DWORD g_fail_prot = 0;
bool g_injected = true;

// Each shim fails the first matching call after g_injected is cleared, and sets it.
BOOL WINAPI fake_virtual_protect(LPVOID addr, SIZE_T size, DWORD new_prot, PDWORD old_prot)
{
    if (!g_injected && addr == g_fail_word_addr && size == sizeof(uint64_t) &&
        new_prot == g_fail_prot) {
        g_injected = true;
        SetLastError(ERROR_ACCESS_DENIED);
        return FALSE;
    }
    return g_real_virtual_protect(addr, size, new_prot, old_prot);
}

BOOL WINAPI fake_flush_icache(HANDLE process, LPCVOID addr, SIZE_T size)
{
    if (!g_injected && addr == g_fail_word_addr && size == sizeof(uint64_t)) {
        g_injected = true;
        SetLastError(ERROR_ACCESS_DENIED);
        return FALSE;
    }
    return g_real_flush_icache(process, addr, size);
}

bool test_jump_reports_restore_and_flush_failures()
{
    // 1. Install: VirtualProtect restore fails after commit. The hook is
    //    installed and reports the error, and uninstall restores the entry.
    {
        CodePage page;
        CHECK(page.allocate());
        auto* entry = page.bytes;
        std::memcpy(entry, sum_args, sizeof(sum_args));
        CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));

        g_trampoline = nullptr;
        g_fail_word_addr = entry;
        g_injected = false;
        g_fail_prot = PAGE_EXECUTE_READ;
        JumpHook hook;
        std::string error;
        {
            IatOverride vp;
            CHECK(vp.install("VirtualProtect", &fake_virtual_protect, g_real_virtual_protect));
            CHECK(hook.install(entry, reinterpret_cast<void*>(&detour_forward), sum_args, 6u,
                               {}, &error, &g_trampoline));
        }
        CHECK(error.find("installed") != std::string::npos);
        CHECK(error.find("page protection") != std::string::npos);
        CHECK(hook.installed());
        CHECK(g_trampoline.load() != nullptr);
        const auto fn = reinterpret_cast<TargetFn>(entry);
        CHECK(fn(1, 2, 3) == 106);
        CHECK(hook.uninstall());
        CHECK(std::memcmp(entry, sum_args, sizeof(sum_args)) == 0);
        CHECK(fn(1, 2, 3) == 6);
        CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));
    }

    // 2. Install: FlushInstructionCache fails after commit. Same rule.
    {
        CodePage page;
        CHECK(page.allocate());
        auto* entry = page.bytes;
        std::memcpy(entry, sum_args, sizeof(sum_args));
        CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));

        g_trampoline = nullptr;
        g_fail_word_addr = entry;
        g_injected = false;
        JumpHook hook;
        std::string error;
        {
            IatOverride flush;
            CHECK(flush.install("FlushInstructionCache", &fake_flush_icache, g_real_flush_icache));
            CHECK(hook.install(entry, reinterpret_cast<void*>(&detour_forward), sum_args, 6u,
                               {}, &error, &g_trampoline));
        }
        CHECK(error.find("installed") != std::string::npos);
        CHECK(error.find("instruction cache") != std::string::npos);
        CHECK(hook.installed());
        CHECK(g_trampoline.load() != nullptr);
        // The shim failed the flush; run the new bytes only after a real one.
        CHECK(FlushInstructionCache(GetCurrentProcess(), entry, JumpHook::patch_len) != 0);
        const auto fn = reinterpret_cast<TargetFn>(entry);
        CHECK(fn(1, 2, 3) == 106);
        CHECK(hook.uninstall());
        CHECK(std::memcmp(entry, sum_args, sizeof(sum_args)) == 0);
        CHECK(fn(1, 2, 3) == 6);
    }

    // 3. Uninstall: VirtualProtect restore fails after restoring original bytes.
    {
        CodePage page;
        CHECK(page.allocate());
        auto* entry = page.bytes;
        std::memcpy(entry, sum_args, sizeof(sum_args));
        CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));

        g_trampoline = nullptr;
        JumpHook hook;
        CHECK(hook.install(entry, reinterpret_cast<void*>(&detour_forward), sum_args, 6u,
                           {}, nullptr, &g_trampoline));
        g_fail_word_addr = entry;
        g_injected = false;
        g_fail_prot = PAGE_EXECUTE_READ;
        {
            IatOverride vp;
            CHECK(vp.install("VirtualProtect", &fake_virtual_protect, g_real_virtual_protect));
            CHECK(hook.uninstall());
        }
        CHECK(g_injected);
        CHECK(!hook.installed());
        CHECK(std::memcmp(entry, sum_args, sizeof(sum_args)) == 0);
        const auto fn = reinterpret_cast<TargetFn>(entry);
        CHECK(fn(1, 2, 3) == 6);
        CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));
    }

    // 4. Making the word writable fails: install puts the output back, and
    //    uninstall keeps the hook.
    {
        CodePage page;
        CHECK(page.allocate());
        auto* entry = page.bytes;
        std::memcpy(entry, sum_args, sizeof(sum_args));
        CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));

        g_trampoline = entry;
        g_fail_word_addr = entry;
        g_injected = false;
        g_fail_prot = PAGE_EXECUTE_READWRITE;
        JumpHook hook;
        std::string error;
        {
            IatOverride vp;
            CHECK(vp.install("VirtualProtect", &fake_virtual_protect, g_real_virtual_protect));
            CHECK(!hook.install(entry, reinterpret_cast<void*>(&detour_forward), sum_args, 6u,
                                {}, &error, &g_trampoline));
        }
        CHECK(error.find("writable") != std::string::npos);
        CHECK(!hook.installed());
        CHECK(g_trampoline.load() == entry);
        CHECK(std::memcmp(entry, sum_args, sizeof(sum_args)) == 0);

        CHECK(hook.install(entry, reinterpret_cast<void*>(&detour_forward), sum_args, 6u,
                           {}, nullptr, &g_trampoline));
        g_injected = false;
        {
            IatOverride vp;
            CHECK(vp.install("VirtualProtect", &fake_virtual_protect, g_real_virtual_protect));
            CHECK(!hook.uninstall());
        }
        CHECK(g_injected);
        CHECK(hook.installed());
        CHECK(entry[0] == 0xE9u);
        CHECK(hook.uninstall());
        CHECK(std::memcmp(entry, sum_args, sizeof(sum_args)) == 0);
    }

    return true;
}

std::atomic<void*> g_outer_trampoline{nullptr};
std::atomic<void*> g_inner_trampoline{nullptr};

int64_t detour_inner(int64_t a, int64_t b, int64_t c)
{
    const auto trampoline =
        reinterpret_cast<TargetFn>(g_inner_trampoline.load(std::memory_order_acquire));
    return trampoline == nullptr ? -1 : trampoline(a, b, c) * 2;
}

int64_t detour_outer(int64_t a, int64_t b, int64_t c)
{
    const auto trampoline =
        reinterpret_cast<TargetFn>(g_outer_trampoline.load(std::memory_order_acquire));
    return trampoline == nullptr ? -1 : trampoline(a, b, c) + 7;
}

bool test_cooperative_jump_chain_on_existing_detours()
{
    // Exact 16-byte prologue matching 0x04DA5740 (kPoseFkPrologue) followed by
    // an epilogue returning rcx + rdx + r8 so we can execute it live.
    constexpr uint8_t fk_shaped_fn[] = {
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, // push r15..r12
        0x56, 0x57, 0x55, 0x53,                         // push rsi, rdi, rbp, rbx
        0x48, 0x81, 0xEC, 0x28, 0x01, 0x00, 0x00,       // sub rsp, 0x128
        0x48, 0x89, 0xC8,                               // mov rax, rcx
        0x48, 0x01, 0xD0,                               // add rax, rdx
        0x4C, 0x01, 0xC0,                               // add rax, r8
        0x48, 0x81, 0xC4, 0x28, 0x01, 0x00, 0x00,       // add rsp, 0x128
        0x5B, 0x5D, 0x5F, 0x5E,                         // pop rbx, rbp, rdi, rsi
        0x41, 0x5C, 0x41, 0x5D, 0x41, 0x5E, 0x41, 0x5F, // pop r12..r15
        0xC3,
    };
    const auto expected = std::span<const uint8_t>(vise::kPoseFkPrologue, vise::kPoseFkPrologueSize);

    // 1. Two JumpHooks stacked cooperatively on the same 0x04DA5740-shaped function.
    {
        CodePage page;
        CHECK(page.allocate());
        auto* entry = page.bytes;
        std::memcpy(entry, fk_shaped_fn, sizeof(fk_shaped_fn));
        CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));
        const auto fn = reinterpret_cast<TargetFn>(entry);
        CHECK(fn(2, 3, 5) == 10);

        g_inner_trampoline = nullptr;
        g_outer_trampoline = nullptr;
        JumpHook inner;
        CHECK(inner.install(entry, reinterpret_cast<void*>(&detour_inner), expected, 6u,
                            std::nullopt, nullptr, &g_inner_trampoline));
        CHECK(fn(2, 3, 5) == 20);

        // Replacement hook (move_len == 0) must NOT silently chain over an existing detour.
        JumpHook replace_refused;
        std::string err;
        CHECK(!replace_refused.install(entry, reinterpret_cast<void*>(&detour_replace), expected,
                                       0u, std::nullopt, &err, nullptr));
        CHECK(err.find("expected bytes") != std::string::npos &&
              err.find("observed:") != std::string::npos);

        // Forwarding hook with null out_trampoline must NOT chain.
        CHECK(!replace_refused.install(entry, reinterpret_cast<void*>(&detour_outer), expected,
                                       6u, std::nullopt, &err, nullptr));

        // Forwarding hook with out_trampoline chains cleanly in front of `inner`.
        JumpHook outer;
        CHECK(outer.install(entry, reinterpret_cast<void*>(&detour_outer), expected, 6u,
                            std::nullopt, &err, &g_outer_trampoline));
        CHECK(fn(2, 3, 5) == 27); // outer(inner(orig(2,3,5))) = (10 * 2) + 7 = 27

        // Uninstalling outer restores inner's E9 jump cleanly.
        CHECK(outer.uninstall());
        CHECK(fn(2, 3, 5) == 20);
        // Uninstalling inner restores stock bytes cleanly.
        CHECK(inner.uninstall());
        CHECK(std::memcmp(entry, fk_shaped_fn, sizeof(fk_shaped_fn)) == 0);
        CHECK(fn(2, 3, 5) == 10);
    }

    // 2. Existing 6-byte RIP-indirect FF 25 disp32 runner relay (Vodka / LMB style),
    //    E9 + 0x90 NOP detour, 12-byte 48 B8 <u64> FF E0, and 14-byte inline FF 25 00 00 00 00 <u64>.
    for (int mode = 0; mode < 4; ++mode) {
        CodePage page;
        CHECK(page.allocate());
        auto* const entry = page.bytes;
        auto* const prior_tramp = page.bytes + 0x200u;
        auto* const prior_slot = page.bytes + 0x300u;
        std::memcpy(entry, fk_shaped_fn, sizeof(fk_shaped_fn));

        // Build the prior hook's trampoline: move first 6, 12, or 19 bytes + abs jmp back.
        const std::size_t moved = (mode == 2) ? 19u : (mode == 3 ? 12u : 6u);
        std::memcpy(prior_tramp, fk_shaped_fn, moved);
        prior_tramp[moved] = 0xFFu;
        prior_tramp[moved + 1u] = 0x25u;
        std::memset(prior_tramp + moved + 2u, 0, 4u);
        const uint64_t resume_addr = reinterpret_cast<uint64_t>(entry + moved);
        std::memcpy(prior_tramp + moved + 6u, &resume_addr, sizeof(resume_addr));
        g_inner_trampoline.store(prior_tramp, std::memory_order_release);

        // Prior detour stub at page + 0x100: FF 25 00 00 00 00 <&detour_inner>.
        auto* const prior_stub = page.bytes + 0x100u;
        prior_stub[0] = 0xFFu;
        prior_stub[1] = 0x25u;
        std::memset(prior_stub + 2u, 0, 4u);
        const uint64_t inner_addr = reinterpret_cast<uint64_t>(&detour_inner);
        std::memcpy(prior_stub + 6u, &inner_addr, sizeof(inner_addr));

        if (mode == 0) {
            // E9 rel32 + 0x90 NOP over the 6-byte push prefix.
            const int32_t disp = static_cast<int32_t>(prior_stub - (entry + 5u));
            entry[0] = 0xE9u;
            std::memcpy(entry + 1u, &disp, sizeof(disp));
            entry[5] = 0x90u;
        } else if (mode == 1) {
            // 6-byte FF 25 disp32 indirect jump through prior_slot.
            const uint64_t stub_addr = reinterpret_cast<uint64_t>(prior_stub);
            std::memcpy(prior_slot, &stub_addr, sizeof(stub_addr));
            const int32_t disp = static_cast<int32_t>(prior_slot - (entry + 6u));
            entry[0] = 0xFFu;
            entry[1] = 0x25u;
            std::memcpy(entry + 2u, &disp, sizeof(disp));
        } else if (mode == 2) {
            // 14-byte inline FF 25 00 00 00 00 <u64> (leaving bytes 14..15 = EC 28 intact).
            entry[0] = 0xFFu;
            entry[1] = 0x25u;
            std::memset(entry + 2u, 0, 4u);
            std::memcpy(entry + 6u, &inner_addr, sizeof(inner_addr));
        } else {
            // 12-byte mov rax, imm64; jmp rax (leaving bytes 12..15 = 48 81 EC 28 intact).
            entry[0] = 0x48u;
            entry[1] = 0xB8u;
            std::memcpy(entry + 2u, &inner_addr, sizeof(inner_addr));
            entry[10] = 0xFFu;
            entry[11] = 0xE0u;
        }
        std::array<uint8_t, vise::kPoseFkPrologueSize> before{};
        std::memcpy(before.data(), entry, before.size());
        CHECK(page.protect(0u, CodePage::size, PAGE_EXECUTE_READ));

        const auto fn = reinterpret_cast<TargetFn>(entry);
        CHECK(fn(2, 3, 5) == 20);

        g_outer_trampoline = nullptr;
        JumpHook outer;
        std::string err;
        CHECK(outer.install(entry, reinterpret_cast<void*>(&detour_outer), expected, 6u,
                            std::nullopt, &err, &g_outer_trampoline));
        CHECK(fn(2, 3, 5) == 27);
        CHECK(outer.uninstall());
        CHECK(std::memcmp(entry, before.data(), before.size()) == 0);
        CHECK(fn(2, 3, 5) == 20);
    }

    return true;
}

#endif

} // namespace

int main()
{
    if (!test_checks_relocation_bounds() || !test_checks_patch_bounds() ||
        !test_inspect_jump_hook_chain_portable())
        return 1;
#if VISE_TEST_WIN64
    if (!test_three_argument_replacement() || !test_plain_trampoline_and_restore() ||
        !test_relocates_rip_relative_load() || !test_relocated_operand_may_follow_patch() ||
        !test_jump_refuses_thread_inside_patch() ||
        !test_jump_reports_restore_and_flush_failures() ||
        !test_cooperative_jump_chain_on_existing_detours())
        return 1;
#else
    std::puts("Windows x64 jump hook execution tests skipped");
#endif
    std::puts("VISE jump hook tests passed");
    return 0;
}
