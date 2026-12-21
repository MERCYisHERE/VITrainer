#include <vise.hpp>

#include <atomic>
#include <cstdint>

namespace {

constexpr std::uint64_t kInitialVerboseTicks = 3;
constexpr std::uint64_t kHeartbeatIntervalTicks = 600;

std::atomic<std::uint64_t> g_tick_count{0};

void VISE_CALL on_tick(void* user, double /*dt_seconds*/)
{
    const std::uint64_t tick = g_tick_count.fetch_add(1, std::memory_order_relaxed) + 1;
    if (tick <= kInitialVerboseTicks || (tick % kHeartbeatIntervalTicks) == 0) {
        const auto* host = static_cast<const vise_host_api_v1*>(user);
        vise::Host(host).log(VISE_LOG_INFO, "hello-asi tick");
    }
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1 *host, vise_plugin_info_v1 *info)
{
    vise::Host api(host);
    const auto checked = api.check();
    if (checked != VISE_OK)
        return checked;

    const auto filled = vise::fill_info(info, "hello-asi", "0.1.0", "example");
    if (filled != VISE_OK)
        return filled;

    g_tick_count.store(0, std::memory_order_relaxed);
    api.log(VISE_LOG_INFO, "hello-asi loaded");

    vise_handle_t tick{};
    return api.register_tick(&on_tick, const_cast<vise_host_api_v1*>(host), &tick);
}
