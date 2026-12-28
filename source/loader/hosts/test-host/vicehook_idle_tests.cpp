#include <vise/compat/vicehook_host.hpp>
#include <vise/compat/vicehook_v030.h>
#include <vise/entity_pools.hpp>
#include <vise/vehicle_mod_shop.hpp>
#include <vise_natives.hpp>

#include <array>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <thread>
#include <vector>

#define CHECK(x) do { if (!(x)) { std::fprintf(stderr, "line %d: %s\n", __LINE__, #x); return 1; } } while (false)

namespace {
using namespace vise::core;

struct Calls {
    unsigned paints = 0;
    unsigned pools = 0;
    unsigned ui = 0;
    bool available = false;
};

vise_status_t paint(void* user, NativeCallContext& ctx) noexcept
{
    auto& calls = *static_cast<Calls*>(user);
    ++calls.paints;
    ctx.set_return_i32(calls.available ? 1 : 0);
    return VISE_OK;
}

vise_status_t pool(void* user, NativeCallContext& ctx) noexcept
{
    auto& calls = *static_cast<Calls*>(user);
    ++calls.pools;
    ctx.set_return_i32(calls.available ? 42 : 0);
    return VISE_OK;
}

template <typename T>
void put(uint8_t* p, T value)
{
    std::memcpy(p, &value, sizeof(value));
}
} // namespace

int main(int argc, char** argv)
{
    using namespace vise::core;
    const bool profile = argc == 2 && std::strcmp(argv[1], "--profile") == 0;
    // One valid paint followed by empty catalog slots. The backend exists
    // but has no results yet, as during title startup.
    std::array<uint8_t, 32> catalog{}, meta{};
    std::array<uint8_t, 128> database{};
    std::array<uintptr_t, 2> globals{reinterpret_cast<uintptr_t>(catalog.data()),
                                     reinterpret_cast<uintptr_t>(database.data())};
    static_assert(kItemDatabaseBaseRva == kModItemCatalogRva + sizeof(uintptr_t));
    constexpr uint32_t count = 27000;
    std::vector<uint32_t> offsets(count);
    offsets[0] = 64u;
    put(catalog.data() + kCatalogCapacityOffset, count);
    put(catalog.data() + kCatalogCountOffset, count);
    put(catalog.data() + kCatalogOffsetsOffset, offsets.data());
    auto* entry = database.data() + offsets[0];
    put(entry + kModItemValidOffset, uint8_t{1});
    put(entry + kModItemHashOffset, 1234u);
    put(entry + kModItemMetaOffset, meta.data());
    put(meta.data() + kModItemMetaSlotOffset, 0xFDB508CBu);

    Calls calls{};
    NativeRegistry registry;
    CHECK(registry.register_native(vise::natives::VEHICLE::_GET_PURCHASABLE_PAINT_RGB, paint, &calls) == VISE_OK);
    CHECK(registry.register_native(pool_get_count_hash, pool, &calls) == VISE_OK);
    CHECK(registry.register_native(pool_get_capacity_hash, pool, &calls) == VISE_OK);
    vise::offline::Core core(nullptr, nullptr, true);
    core.set_native_registry(&registry);
    core.set_target_image(reinterpret_cast<uintptr_t>(globals.data()) - kModItemCatalogRva,
                          kGameImageSize_1_0_2_1, kGameCoffTimestamp_1_0_2_1, "1.0.2.1");
    vise_vh_compat_services_v1 services{};
    services.size = sizeof(services);
    services.live_game = 1;
    services.ctx = &calls;
    services.get_gameui_api = [](void* ctx, void*, uint32_t) {
        ++static_cast<Calls*>(ctx)->ui;
        return 0;
    };
    vise::compat::ViceHookHostAttachment attachment(core);
    wchar_t path[MAX_PATH]{};
    CHECK(GetModuleFileNameW(GetModuleHandleW(L"ViceHook.dll"), path, MAX_PATH));
    CHECK(attachment.attach_from_path(path, &services));
    calls.ui = 0;
    using Clock = std::chrono::steady_clock;
    double worst = 0;
    for (unsigned frame = 0; frame < 420; ++frame) {
        const auto start = Clock::now();
        CHECK(core.dispatch(1.0 / 60.0) == VISE_OK);
        const double ms = std::chrono::duration<double, std::milli>(Clock::now() - start).count();
        if (ms > worst)
            worst = ms;
        if (profile)
            std::this_thread::sleep_for(std::chrono::milliseconds(16));
    }
    std::printf("420 idle ticks: %u paint calls, %u pool calls, slowest tick %.3f ms\n",
                calls.paints, calls.pools, worst);
    CHECK(calls.paints == 0 && calls.pools == 0 && calls.ui == 0);
    calls.available = true;
    uint32_t part = 0;
    int used = 0;
    int capacity = 0;
    CHECK(!paintNearest(1, 0u, &part, nullptr, nullptr));
    CHECK(!poolCapacity(VH_WORLD_PEDS, &used, &capacity));
    CHECK(calls.paints == 0 && calls.pools == 0);
    CHECK(core.dispatch(1.0 / 60.0) == VISE_OK);
    CHECK(paintNearest(1, 0u, &part, nullptr, nullptr) && part == 1234u);
    CHECK(poolCapacity(VH_WORLD_PEDS, &used, &capacity) && used == 42 && capacity == 42);
    CHECK(calls.paints == 1 && calls.pools == 2);
    // The cache hit requested one refresh, never a permanent poll.
    for (int i = 0; i < 2; ++i) {
        std::this_thread::sleep_for(std::chrono::milliseconds(120));
        CHECK(core.dispatch(1.0 / 60.0) == VISE_OK);
        CHECK(calls.paints == 1 && calls.pools == 4);
    }
    return 0;
}
