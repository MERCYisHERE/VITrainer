#pragma once

#include <vise/offline_plugin_manager.hpp>

#include <algorithm>
#include <atomic>
#include <condition_variable>
#include <cstdint>

namespace vise::offline {

struct PluginWorkerWait {
    std::mutex& mutex;
    std::condition_variable& cv;
    const bool& stop_requested;
    std::vector<std::filesystem::path>& reload_requests;
    std::atomic_bool* compat_reload_requested = nullptr;
};

// Both runtime hosts use the same worker for commands, directory scans, and
// fallback ticks. With a script hook and watching disabled, it sleeps until
// shutdown or an explicit reload request.
template <typename Tick, typename PublishCounts, typename CompatReload = void (*)()>
uint64_t run_plugin_worker(PluginManager& manager, PluginWorkerWait wait,
                           bool watch, bool fallback_ticks,
                           PluginManager::Clock::duration tick_interval,
                           Tick tick, PublishCounts publish_counts, CompatReload compat_reload = nullptr)
{
    using Clock = PluginManager::Clock;
    using namespace std::chrono_literals;
    constexpr auto watch_interval = 100ms;
    const auto never = Clock::time_point::max();
    auto last_tick = Clock::now();
    auto next_tick = fallback_ticks ? last_tick + tick_interval : never;
    auto next_poll = watch ? last_tick + watch_interval : never;
    uint64_t total_ticks = 0;
    std::vector<std::filesystem::path> requests;

    while (true) {
        bool reload_compat = false;
        {
            std::unique_lock lock(wait.mutex);
            const auto ready = [&] {
                return wait.stop_requested || !wait.reload_requests.empty() ||
                    (wait.compat_reload_requested &&
                     wait.compat_reload_requested->load(std::memory_order_relaxed));
            };
            const auto deadline = std::min(next_poll, next_tick);
            if (deadline == never)
                wait.cv.wait(lock, ready);
            else
                wait.cv.wait_until(lock, deadline, ready);
            if (wait.stop_requested)
                return total_ticks;
            requests.swap(wait.reload_requests);
            reload_compat = wait.compat_reload_requested &&
                wait.compat_reload_requested->exchange(false, std::memory_order_relaxed);
        }
        if (reload_compat)
            compat_reload();
        for (const auto& request : requests) {
            if (request.empty())
                manager.reload_all_eligible();
            else
                (void)manager.reload_plugin(request);
        }
        const auto now = Clock::now();
        const bool poll_due = now >= next_poll;
        if (poll_due) {
            manager.poll(now);
            next_poll = now + watch_interval;
        }
        if (poll_due || !requests.empty() || reload_compat)
            publish_counts(manager.counts());
        requests.clear();

        const auto tick_time = Clock::now();
        if (tick_time >= next_tick) {
            const double dt = std::chrono::duration<double>(tick_time - last_tick).count();
            last_tick = tick_time;
            tick(std::clamp(dt, 0.001, 0.25), ++total_ticks);
            next_tick += tick_interval;
            if (next_tick < tick_time)
                next_tick = tick_time + tick_interval;
        }
    }
}

} // namespace vise::offline
