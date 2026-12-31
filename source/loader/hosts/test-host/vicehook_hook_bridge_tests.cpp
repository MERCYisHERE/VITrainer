#ifndef _WIN32
#error "vicehook_hook_bridge_tests.cpp is Windows-only"
#endif

#include <vise/compat/vicehook_host.hpp>
#include <vise/compat/vicehook_v017.h>
#include <vise/offline_core.hpp>

#include "hook_test_page.hpp"

#include <array>
#include <atomic>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>

namespace {

using HookFn = int64_t(int64_t);

constexpr uint64_t kStockARva = 0x000u;
constexpr uint64_t kStockBRva = 0x080u;
constexpr uint64_t kStockCRva = 0x100u;
constexpr uint64_t kChainARva = 0x200u;
constexpr uint64_t kChainBRva = 0x280u;
constexpr uint64_t kForeignARva = 0x300u;
constexpr uint64_t kForeignBRva = 0x380u;

// 64-byte function prologue modeled after 1.0.2.1 title functions:
// pushes callee-saved regs, computes rcx + imm8, restores regs, returns, NOP-padded to 64 bytes.
std::array<uint8_t, 64> make_stock_fn64(uint8_t add_imm) noexcept
{
    std::array<uint8_t, 64> code{};
    code.fill(0x90u);
    const uint8_t body[] = {
        0x41, 0x57,                         // push r15
        0x41, 0x56,                         // push r14
        0x41, 0x54,                         // push r12
        0x56,                               // push rsi
        0x57,                               // push rdi
        0x53,                               // push rbx
        0x48, 0x83, 0xEC, 0x28,             // sub rsp, 28h
        0x48, 0x8D, 0x41, add_imm,          // lea rax, [rcx + add_imm]
        0x48, 0x83, 0xC4, 0x28,             // add rsp, 28h
        0x5B,                               // pop rbx
        0x5F,                               // pop rdi
        0x5E,                               // pop rsi
        0x41, 0x5C,                         // pop r12
        0x41, 0x5E,                         // pop r14
        0x41, 0x5F,                         // pop r15
        0xC3,                               // ret
    };
    std::memcpy(code.data(), body, sizeof(body));
    // Distinct tail marker past byte 32 (at byte 40) to test >32-byte verification.
    code[40] = static_cast<uint8_t>(0xCCu);
    code[41] = static_cast<uint8_t>(add_imm ^ 0x5Au);
    code[63] = static_cast<uint8_t>(0x66u);
    return code;
}

HookFn* g_orig_a = nullptr;
HookFn* g_orig_b = nullptr;
HookFn* g_orig_c = nullptr;
HookFn* g_orig_chain_a = nullptr;
HookFn* g_orig_chain_b = nullptr;
std::atomic<int> g_detour_a_calls{0};
std::atomic<int> g_detour_chain_a_calls{0};

int64_t detour_a(int64_t x)
{
    g_detour_a_calls.fetch_add(1, std::memory_order_relaxed);
    return g_orig_a(x) + 1000;
}

int64_t detour_b(int64_t x)
{
    return g_orig_b(x) + 2000;
}

int64_t detour_c(int64_t x)
{
    return g_orig_c ? (g_orig_c(x) + 3000) : (x + 3000);
}

int64_t detour_chain_a(int64_t x)
{
    g_detour_chain_a_calls.fetch_add(1, std::memory_order_relaxed);
    return g_orig_chain_a(x) + 4000;
}

int64_t detour_chain_b(int64_t x)
{
    return g_orig_chain_b(x) + 5000;
}

struct BridgeTestImage {
    hook_test::CodePage page;
    std::array<uint8_t, 64> stock_a_bytes{};
    std::array<uint8_t, 64> stock_b_bytes{};
    std::array<uint8_t, 64> stock_c_bytes{};
    std::array<uint8_t, 64> chain_a_stock_bytes{};
    std::array<uint8_t, 64> chain_a_live_bytes{};
    std::array<uint8_t, 64> chain_b_live_bytes{};
    std::array<uint8_t, hook_test::CodePage::size> pristine{};

    bool build()
    {
        CHECK(page.allocate());
        std::memset(page.bytes, 0xCC, hook_test::CodePage::size);

        stock_a_bytes = make_stock_fn64(1u);
        stock_b_bytes = make_stock_fn64(10u);
        stock_c_bytes = make_stock_fn64(20u);
        const auto foreign_a_bytes = make_stock_fn64(100u);
        const auto foreign_b_bytes = make_stock_fn64(110u);

        std::memcpy(page.bytes + kStockARva, stock_a_bytes.data(), stock_a_bytes.size());
        std::memcpy(page.bytes + kStockBRva, stock_b_bytes.data(), stock_b_bytes.size());
        std::memcpy(page.bytes + kStockCRva, stock_c_bytes.data(), stock_c_bytes.size());
        std::memcpy(page.bytes + kForeignARva, foreign_a_bytes.data(), foreign_a_bytes.size());
        std::memcpy(page.bytes + kForeignBRva, foreign_b_bytes.data(), foreign_b_bytes.size());

        // Chain sites: foreign 5-byte E9 jump followed by stock prologue tail [5..64).
        chain_a_stock_bytes = make_stock_fn64(30u);
        chain_a_live_bytes = chain_a_stock_bytes;
        chain_a_live_bytes[0] = 0xE9u;
        const int32_t disp_a = static_cast<int32_t>(kForeignARva - (kChainARva + 5u));
        std::memcpy(chain_a_live_bytes.data() + 1u, &disp_a, sizeof(disp_a));
        std::memcpy(page.bytes + kChainARva, chain_a_live_bytes.data(), chain_a_live_bytes.size());

        chain_b_live_bytes = make_stock_fn64(40u);
        chain_b_live_bytes[0] = 0xE9u;
        const int32_t disp_b = static_cast<int32_t>(kForeignBRva - (kChainBRva + 5u));
        std::memcpy(chain_b_live_bytes.data() + 1u, &disp_b, sizeof(disp_b));
        std::memcpy(page.bytes + kChainBRva, chain_b_live_bytes.data(), chain_b_live_bytes.size());

        std::memcpy(pristine.data(), page.bytes, pristine.size());
        CHECK(page.protect(0u, hook_test::CodePage::size, PAGE_EXECUTE_READ));
        return true;
    }

    HookFn* fn(uint64_t rva) const noexcept
    {
        return hook_test::void_to_fn_ptr<HookFn*>(page.bytes + rva);
    }

    bool untouched() const noexcept
    {
        return std::memcmp(page.bytes, pristine.data(), pristine.size()) == 0;
    }
};

bool run_tests()
{
    BridgeTestImage image;
    CHECK(image.build());
    CHECK(image.fn(kStockARva)(7) == 8);
    CHECK(image.fn(kStockBRva)(7) == 17);
    CHECK(image.fn(kStockCRva)(7) == 27);
    CHECK(image.fn(kChainARva)(5) == 105);
    CHECK(image.fn(kChainBRva)(5) == 115);

    wchar_t vh_path[MAX_PATH]{};
    CHECK(GetModuleFileNameW(GetModuleHandleW(L"ViceHook.dll"), vh_path, MAX_PATH) != 0);
    const HMODULE self_mod = GetModuleHandleW(nullptr);

    // Before bridge attach: fails closed immediately without touching *original or target.
    {
        void* sentinel = reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u));
        CHECK(hookInstall(self_mod, image.page.bytes + kStockARva,
                          hook_test::fn_ptr_to_void(&detour_a), &sentinel,
                          image.stock_a_bytes.data(),
                          static_cast<int>(image.stock_a_bytes.size())) == 0);
        CHECK(sentinel == reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u)));
        CHECK(image.untouched());
    }

    auto core_holder = std::make_unique<vise::offline::Core>(nullptr, nullptr, false);
    vise::offline::Core& core = *core_holder;
    core.set_target_image(reinterpret_cast<uint64_t>(image.page.bytes),
                          hook_test::CodePage::size, 0x1234u, "1.0.2.1");

    vise_vh_compat_services_v1 services{};
    services.size = sizeof(services);
    services.live_game = 0;

    {
        vise::compat::ViceHookHostAttachment attachment(core);
        CHECK(attachment.attach_from_path(vh_path, &services));

        // Hooks disabled on core -> feature reports 0 and install refuses.
        CHECK(getHookFeature("hookInstall") == 0);
        CHECK(getHookFeature("hookRemove") == 0);
        void* sentinel = reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u));
        CHECK(hookInstall(self_mod, image.page.bytes + kStockARva,
                          hook_test::fn_ptr_to_void(&detour_a), &sentinel,
                          image.stock_a_bytes.data(),
                          static_cast<int>(image.stock_a_bytes.size())) == 0);
        CHECK(sentinel == reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u)));
        CHECK(image.untouched());

        // Enable hooks on core -> feature reports 1.
        core.set_hooks_enabled(true);
        CHECK(getHookFeature("hookInstall") == 1);
        CHECK(getHookFeature("hookRemove") == 1);

        // H6: Invalid arguments fail clean.
        {
            int not_code = 0;
            CHECK(hookInstall(self_mod, nullptr, hook_test::fn_ptr_to_void(&detour_a),
                              &sentinel, image.stock_a_bytes.data(), 64) == 0);
            CHECK(hookInstall(self_mod, image.page.bytes + kStockARva, nullptr,
                              &sentinel, image.stock_a_bytes.data(), 64) == 0);
            CHECK(hookInstall(self_mod, image.page.bytes + kStockARva,
                              image.page.bytes + kStockARva, &sentinel,
                              image.stock_a_bytes.data(), 64) == 0);
            CHECK(hookInstall(self_mod, image.page.bytes + kStockARva, &not_code,
                              &sentinel, image.stock_a_bytes.data(), 64) == 0);
            CHECK(hookInstall(self_mod, image.page.bytes + kStockARva,
                              hook_test::fn_ptr_to_void(&detour_a), &sentinel,
                              nullptr, 64) == 0);
            CHECK(hookInstall(self_mod, image.page.bytes + kStockARva,
                              hook_test::fn_ptr_to_void(&detour_a), &sentinel,
                              image.stock_a_bytes.data(), -1) == 0);
            CHECK(hookInstall(self_mod, image.page.bytes + kStockARva,
                              hook_test::fn_ptr_to_void(&detour_a), &sentinel,
                              image.stock_a_bytes.data(), 257) == 0);
            // Outside target image.
            CHECK(hookInstall(self_mod, image.page.bytes + hook_test::CodePage::size,
                              hook_test::fn_ptr_to_void(&detour_a), &sentinel,
                              nullptr, 0) == 0);
            // Partial E9 expected span (< 5 bytes).
            CHECK(hookInstall(self_mod, image.page.bytes + kChainARva,
                              hook_test::fn_ptr_to_void(&detour_chain_a), &sentinel,
                              image.chain_a_live_bytes.data(), 4) == 0);
            CHECK(sentinel == reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u)));
            CHECK(image.untouched());
        }

        // H1: 64-byte stock prologue match succeeds.
        g_orig_a = nullptr;
        g_detour_a_calls.store(0, std::memory_order_relaxed);
        const int id_a = hookInstall(
            self_mod, image.page.bytes + kStockARva,
            hook_test::fn_ptr_to_void(&detour_a), reinterpret_cast<void**>(&g_orig_a),
            image.stock_a_bytes.data(), static_cast<int>(image.stock_a_bytes.size()));
        CHECK(id_a >= 1);
        CHECK(g_orig_a != nullptr);
        CHECK(image.page.bytes[kStockARva] == 0xE9u);
        CHECK(image.fn(kStockARva)(7) == 1008);
        CHECK(g_detour_a_calls.load(std::memory_order_relaxed) == 1);
        CHECK(g_orig_a(7) == 8);
        CHECK(g_detour_a_calls.load(std::memory_order_relaxed) == 1);

        // A second hook that doesn't give the jump that is there now fails and leaves sentinel intact.
        CHECK(hookInstall(self_mod, image.page.bytes + kStockARva,
                          hook_test::fn_ptr_to_void(&detour_b), &sentinel,
                          nullptr, 0) == 0);
        CHECK(sentinel == reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u)));

        // H2: Mismatch fails clean at byte 3 AND at byte 40 (> 32-byte core limit).
        {
            auto bad3 = image.stock_b_bytes;
            bad3[3] ^= 0x01u;
            CHECK(hookInstall(self_mod, image.page.bytes + kStockBRva,
                              hook_test::fn_ptr_to_void(&detour_b), &sentinel,
                              bad3.data(), static_cast<int>(bad3.size())) == 0);
            CHECK(sentinel == reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u)));
            CHECK(std::memcmp(image.page.bytes + kStockBRva,
                              image.stock_b_bytes.data(), image.stock_b_bytes.size()) == 0);

            auto bad40 = image.stock_b_bytes;
            bad40[40] ^= 0x01u;
            CHECK(hookInstall(self_mod, image.page.bytes + kStockBRva,
                              hook_test::fn_ptr_to_void(&detour_b), &sentinel,
                              bad40.data(), static_cast<int>(bad40.size())) == 0);
            CHECK(sentinel == reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u)));
            CHECK(std::memcmp(image.page.bytes + kStockBRva,
                              image.stock_b_bytes.data(), image.stock_b_bytes.size()) == 0);
        }

        // H3 & H4: hookRemove restores, double-remove and bad IDs return FALSE, IDs monotonic.
        CHECK(hookRemove(id_a) == TRUE);
        CHECK(std::memcmp(image.page.bytes + kStockARva,
                          image.stock_a_bytes.data(), image.stock_a_bytes.size()) == 0);
        CHECK(image.fn(kStockARva)(7) == 8);
        CHECK(hookRemove(id_a) == FALSE);
        CHECK(hookRemove(0) == FALSE);
        CHECK(hookRemove(-1) == FALSE);
        CHECK(hookRemove(99999) == FALSE);

        // Null/0 expected and null original both work on stock prologues.
        g_orig_c = nullptr;
        const int id_c1 = hookInstall(
            self_mod, image.page.bytes + kStockCRva,
            hook_test::fn_ptr_to_void(&detour_c), nullptr, nullptr, 0);
        CHECK(id_c1 > id_a);
        CHECK(image.fn(kStockCRva)(7) == 3007);
        // Stale id_a cannot unpatch newer id_c1.
        CHECK(hookRemove(id_a) == FALSE);
        CHECK(image.fn(kStockCRva)(7) == 3007);
        CHECK(hookRemove(id_c1) == TRUE);
        CHECK(image.fn(kStockCRva)(7) == 27);

        // H7: Two targets removed in install order, then reverse order.
        const int t1 = hookInstall(self_mod, image.page.bytes + kStockARva,
                                   hook_test::fn_ptr_to_void(&detour_a),
                                   reinterpret_cast<void**>(&g_orig_a),
                                   image.stock_a_bytes.data(), 64);
        const int t2 = hookInstall(self_mod, image.page.bytes + kStockBRva,
                                   hook_test::fn_ptr_to_void(&detour_b),
                                   reinterpret_cast<void**>(&g_orig_b),
                                   image.stock_b_bytes.data(), 64);
        CHECK(t1 > id_c1 && t2 > t1);
        CHECK(image.fn(kStockARva)(7) == 1008 && image.fn(kStockBRva)(7) == 2017);
        CHECK(hookRemove(t1) == TRUE);
        CHECK(image.fn(kStockARva)(7) == 8 && image.fn(kStockBRva)(7) == 2017);
        CHECK(hookRemove(t2) == TRUE);
        CHECK(image.fn(kStockBRva)(7) == 17);

        const int r1 = hookInstall(self_mod, image.page.bytes + kStockARva,
                                   hook_test::fn_ptr_to_void(&detour_a),
                                   reinterpret_cast<void**>(&g_orig_a),
                                   image.stock_a_bytes.data(), 64);
        const int r2 = hookInstall(self_mod, image.page.bytes + kStockBRva,
                                   hook_test::fn_ptr_to_void(&detour_b),
                                   reinterpret_cast<void**>(&g_orig_b),
                                   image.stock_b_bytes.data(), 64);
        CHECK(r1 > t2 && r2 > r1);
        CHECK(hookRemove(r2) == TRUE);
        CHECK(image.fn(kStockARva)(7) == 1008 && image.fn(kStockBRva)(7) == 17);
        CHECK(hookRemove(r1) == TRUE);
        CHECK(image.fn(kStockARva)(7) == 8);

        // H8: Pair rollback (copy succeeds, fix fails -> remove copy cleanly).
        {
            const int copy_id = hookInstall(self_mod, image.page.bytes + kStockARva,
                                            hook_test::fn_ptr_to_void(&detour_a),
                                            reinterpret_cast<void**>(&g_orig_a),
                                            image.stock_a_bytes.data(), 64);
            CHECK(copy_id > r2);
            auto bad_fix = image.stock_b_bytes;
            bad_fix[12] ^= 0xFFu;
            const int fix_id = hookInstall(self_mod, image.page.bytes + kStockBRva,
                                           hook_test::fn_ptr_to_void(&detour_b),
                                           reinterpret_cast<void**>(&g_orig_b),
                                           bad_fix.data(), 64);
            CHECK(fix_id == 0);
            CHECK(hookRemove(copy_id) == TRUE);
            CHECK(image.untouched());
        }

        // H5: 5-byte E9 jump chaining (LMB/TEXT_RVA pattern).
        {
            // Stock prologue expected (byte 0 = 0x41) mismatches live 0xE9 and leaves foreign E9 alone.
            CHECK(hookInstall(self_mod, image.page.bytes + kChainARva,
                              hook_test::fn_ptr_to_void(&detour_chain_a), &sentinel,
                              image.chain_a_stock_bytes.data(), 64) == 0);
            CHECK(sentinel == reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u)));
            CHECK(image.fn(kChainARva)(5) == 105);

            // Live 0xE9 with mismatched byte 40 fails clean.
            auto bad_chain40 = image.chain_a_live_bytes;
            bad_chain40[40] ^= 0x01u;
            CHECK(hookInstall(self_mod, image.page.bytes + kChainARva,
                              hook_test::fn_ptr_to_void(&detour_chain_a), &sentinel,
                              bad_chain40.data(), 64) == 0);
            CHECK(sentinel == reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u)));
            CHECK(image.fn(kChainARva)(5) == 105);

            // Matching 64 bytes starting with E9 chains cleanly!
            g_orig_chain_a = nullptr;
            g_detour_chain_a_calls.store(0, std::memory_order_relaxed);
            const int chain_id = hookInstall(
                self_mod, image.page.bytes + kChainARva,
                hook_test::fn_ptr_to_void(&detour_chain_a),
                reinterpret_cast<void**>(&g_orig_chain_a),
                image.chain_a_live_bytes.data(), 64);
            CHECK(chain_id >= 1);
            CHECK(g_orig_chain_a == image.fn(kForeignARva));
            CHECK(image.fn(kChainARva)(5) == 4105);
            CHECK(g_detour_chain_a_calls.load(std::memory_order_relaxed) == 1);

            // The same detour twice on one target is refused even with updated E9 bytes; another
            // plugin's is chained onto it and comes off again.
            std::array<uint8_t, 64> current_chain{};
            std::memcpy(current_chain.data(), image.page.bytes + kChainARva, 64);
            CHECK(hookInstall(self_mod, image.page.bytes + kChainARva,
                              hook_test::fn_ptr_to_void(&detour_chain_a), &sentinel,
                              current_chain.data(), 64) == 0);
            CHECK(sentinel == reinterpret_cast<void*>(static_cast<uintptr_t>(0x1u)));
            const int second_id = hookInstall(
                self_mod, image.page.bytes + kChainARva, hook_test::fn_ptr_to_void(&detour_chain_b),
                reinterpret_cast<void**>(&g_orig_chain_b), current_chain.data(), 64);
            CHECK(second_id > chain_id);
            CHECK(image.fn(kChainARva)(5) == 9105);
            CHECK(hookRemove(second_id) == TRUE);
            CHECK(std::memcmp(image.page.bytes + kChainARva, current_chain.data(), 64) == 0);
            CHECK(image.fn(kChainARva)(5) == 4105);

            // Third-party overwrite of our chained E9: hookRemove returns FALSE and preserves bytes.
            uint8_t* const chain_b4 = image.page.bytes + kChainARva + 4u;
            const uint8_t saved_b4 = *chain_b4;
            CHECK(hook_test::write_code_byte(chain_b4, static_cast<uint8_t>(saved_b4 ^ 0x01u)));
            CHECK(hookRemove(chain_id) == FALSE);
            CHECK(*chain_b4 == static_cast<uint8_t>(saved_b4 ^ 0x01u));

            // Restoring byte 4 allows clean removal back to original foreign E9.
            CHECK(hook_test::write_code_byte(chain_b4, saved_b4));
            CHECK(hookRemove(chain_id) == TRUE);
            CHECK(hookRemove(chain_id) == FALSE);
            CHECK(std::memcmp(image.page.bytes + kChainARva,
                              image.chain_a_live_bytes.data(), 64) == 0);
            CHECK(image.fn(kChainARva)(5) == 105);
        }

        // Per-module unload cleanup (before_unload) + bridge shutdown cleanup.
        const auto mod_a = reinterpret_cast<HMODULE>(static_cast<uintptr_t>(0x11110000u));
        const auto mod_b = reinterpret_cast<HMODULE>(static_cast<uintptr_t>(0x22220000u));
        const int a_stock = hookInstall(mod_a, image.page.bytes + kStockARva,
                                        hook_test::fn_ptr_to_void(&detour_a),
                                        reinterpret_cast<void**>(&g_orig_a),
                                        image.stock_a_bytes.data(), 64);
        const int a_chain = hookInstall(mod_a, image.page.bytes + kChainARva,
                                        hook_test::fn_ptr_to_void(&detour_chain_a),
                                        reinterpret_cast<void**>(&g_orig_chain_a),
                                        image.chain_a_live_bytes.data(), 64);
        const int b_stock = hookInstall(mod_b, image.page.bytes + kStockBRva,
                                        hook_test::fn_ptr_to_void(&detour_b),
                                        reinterpret_cast<void**>(&g_orig_b),
                                        image.stock_b_bytes.data(), 64);
        const int b_chain = hookInstall(mod_b, image.page.bytes + kChainBRva,
                                        hook_test::fn_ptr_to_void(&detour_chain_b),
                                        reinterpret_cast<void**>(&g_orig_chain_b),
                                        image.chain_b_live_bytes.data(), 64);
        CHECK(a_stock >= 1 && a_chain >= 1 && b_stock >= 1 && b_chain >= 1);
        CHECK(image.fn(kStockARva)(7) == 1008 && image.fn(kChainARva)(5) == 4105);
        CHECK(image.fn(kStockBRva)(7) == 2017 && image.fn(kChainBRva)(5) == 5115);

        CHECK(attachment.control().before_unload != nullptr);
        attachment.control().before_unload(mod_a);
        CHECK(image.fn(kStockARva)(7) == 8 && image.fn(kChainARva)(5) == 105);
        CHECK(image.fn(kStockBRva)(7) == 2017 && image.fn(kChainBRva)(5) == 5115);
        CHECK(hookRemove(a_stock) == FALSE && hookRemove(a_chain) == FALSE);
        // Leave mod_b's hooks live for attachment destructor / bridge shutdown to clean up!
    }

    // Bridge shutdown must have restored mod_b's stock and E9 chain hooks.
    CHECK(image.untouched());
    CHECK(image.fn(kStockBRva)(7) == 17);
    CHECK(image.fn(kChainBRva)(5) == 115);

    // Post-shutdown calls fail closed immediately.
    CHECK(hookInstall(self_mod, image.page.bytes + kStockARva,
                      hook_test::fn_ptr_to_void(&detour_a),
                      reinterpret_cast<void**>(&g_orig_a),
                      image.stock_a_bytes.data(), 64) == 0);
    return true;
}

} // namespace

int main()
{
    if (!run_tests())
        return 1;
    std::puts("ViceHook hookInstall/hookRemove bridge tests passed");
    return 0;
}
