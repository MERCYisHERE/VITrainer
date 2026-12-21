#pragma once

// VISE::_CREATE_OBJECT: asks the game to create one world object/prop at a
// position, through OBJECT::CREATE_OBJECT_NO_OFFSET with the current script
// program's object task token and a pinned async task holder. The game queues
// the spawn; this call only submits it and does not block.
//
// Lua:
//   local ok = vise.native.call("VISE::_CREATE_OBJECT", "u64,v3,b->i32",
//                               model_hash, x, y, z, dynamic)
//   -- or 3-cell shorthand (defaults dynamic = true):
//   local ok = vise.native.call("VISE::_CREATE_OBJECT", "u64,v3->i32",
//                               model_hash, x, y, z)
//   model_hash   the model's 64-bit hash as a hex string ("0x...") or number
//   x, y, z      must satisfy |x| < 32768, |y| < 32768, and |z| < 2700
//   dynamic      optional bool (cell 3); true for dynamic/physics prop,
//                false for static prop (defaults to true when omitted)
//   returns      1 when the game queued the request, 0 when it did not
//
// The model is requested from streaming first; a model that is still loading
// may arrive later, so callers can retry or poll near the coordinates.

#include <vise.h>
#include <vise/fault_guard.hpp>
#include <vise/native_registry.hpp>

#include <array>
#include <atomic>
#include <cstdint>

namespace vise::core {

inline constexpr uint64_t object_spawn_native_hash = 0x5649534543524F31ull; // "VISECRO1"
inline constexpr const char* object_spawn_native_name = "VISE::_CREATE_OBJECT";
inline constexpr uint32_t object_spawn_native_min_args = 3u; // model + v3 (+ optional dynamic bool)

// GTA VI native handlers take a context of two qword arrays. The same shape is
// in core_dll.cpp; the offline fixtures use this layout as well.
struct ObjectSpawnCall {
    uint64_t* args;
    uint64_t* result;
    int32_t arg_count;
    int32_t reserved;
};

// The game functions the native calls, at their addresses in the running game
// (or fakes, in tests). Both are GTA VI native handlers: void(ctx*) where ctx
// points at 32-byte-aligned arg/result qword arrays.
struct ObjectSpawnGame {
    void* request_model = nullptr; // STREAMING::REQUEST_MODEL (model)
    void* create_object = nullptr; // OBJECT::CREATE_OBJECT_NO_OFFSET (11 cells)
};

// What the native needs at run time; `user` of object_spawn_native.
struct ObjectSpawnNative {
    ObjectSpawnGame game{};
    // Production path: the core's game-native dispatcher. The spawn goes
    // through it with OBJECT::CREATE_OBJECT_NO_OFFSET and the current script's
    // object task token; without a valid token the task cannot be bound safely.
    NativeRegistry* natives = nullptr;
    // Returns the current script program's object task token, or 0. A spawn
    // with no token is refused rather than submitted.
    uint32_t (*find_object_task_token)() noexcept = nullptr;
    // True on a thread where the game's functions may be called (the game
    // script thread). Required.
    bool (*thread_ready)() noexcept = nullptr;
    // Pins the async task object returned by the create call into `holder`, so
    // the collector keeps it alive until the spawn finishes. Optional: tests
    // leave it null and skip pinning.
    void (*pin_task)(void* holder, void* task) = nullptr;
    // Owned and serviced on the script thread. A collector can move a task,
    // so only its handle and owning table survive across ticks.
    struct Holder {
        std::array<uint32_t, 4> words{};
        uintptr_t collector = 0u;
    };
    std::array<Holder, 32> holders{};
    uintptr_t (*collector)() noexcept = nullptr;
    bool (*finished)(uintptr_t collector, uint32_t handle) noexcept = nullptr;
    void (*unpin_task)(void*, void*) = nullptr;
    std::atomic<bool> stopping{false};
    std::atomic<std::size_t> pending{0u};
    // Told about a fault in one call ("request_model", "create_object",
    // "pin_task", "unpin_task"). Optional.
    void (*on_fault)(const char* step, const void* target,
                     const FaultReport& report) noexcept = nullptr;
    // Set after any fault: the native then refuses every call.
    std::atomic<bool> disabled{false};
};

void collect_object_tasks(ObjectSpawnNative& native) noexcept;

vise_status_t object_spawn_native(void* user, NativeCallContext& ctx) noexcept;

} // namespace vise::core
