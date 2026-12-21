#include <vise/object_spawn.hpp>

#include <bit>
#include <cmath>
#include <cstddef>
#include <cstdint>

namespace vise::core {
namespace {

constexpr uint64_t kCreateObjectNoOffsetHash = 0xB5D931480F975EE7ull;

using GameNativeHandler = void (*)(ObjectSpawnCall*);

constexpr std::size_t kMaxArgs = 32u;
// World coordinate bounds verified from the game's spawn validator (0x04C217D0).
constexpr float kSpawnCoordLimitXY = 32768.0f;
constexpr float kSpawnCoordLimitZ = 2700.0f;

float pos_x(uint64_t lo) noexcept
{
    return std::bit_cast<float>(static_cast<uint32_t>(lo));
}

float pos_y(uint64_t lo) noexcept
{
    return std::bit_cast<float>(static_cast<uint32_t>(lo >> 32u));
}

float pos_z(uint64_t hi) noexcept
{
    return std::bit_cast<float>(static_cast<uint32_t>(hi));
}

struct HandlerCall {
    GameNativeHandler handler = nullptr;
    ObjectSpawnCall ctx{};
};

void call_handler_thunk(void* user)
{
    auto& call = *static_cast<HandlerCall*>(user);
    call.handler(&call.ctx);
}

struct PinCall {
    void (*fn)(void*, void*) = nullptr;
    void* holder = nullptr;
    void* task = nullptr;
};

void pin_thunk(void* user)
{
    auto& call = *static_cast<PinCall*>(user);
    call.fn(call.holder, call.task);
}

bool pin_task_guarded(ObjectSpawnNative& native, ObjectSpawnNative::Holder& holder,
                      uintptr_t owner, void* task) noexcept
{
    if (!native.pin_task || !task)
        return true;
    PinCall call{native.pin_task, holder.words.data(), task};
    const FaultReport report = invoke_guarded(pin_thunk, &call);
    if (report.faulted) {
        if (native.on_fault)
            native.on_fault("pin_task", reinterpret_cast<const void*>(native.pin_task), report);
        return false;
    }
    if (native.unpin_task && owner != 0u) {
        if (!holder.words[0])
            return false;
        holder.collector = owner;
        native.pending.fetch_add(1u, std::memory_order_release);
    }
    return true;
}

bool call_handler(const ObjectSpawnNative& native, const char* step, void* handler,
                  uint64_t* args, uint32_t count, uint64_t* result) noexcept
{
    if (!handler || count > kMaxArgs || (count > 0u && !args))
        return false;
    alignas(32) uint64_t arg_cells[kMaxArgs]{};
    alignas(32) uint64_t result_cells[16]{};
    for (uint32_t i = 0u; i < count && i < kMaxArgs; ++i)
        arg_cells[i] = args[i];

    HandlerCall call{
        reinterpret_cast<GameNativeHandler>(handler),
        ObjectSpawnCall{arg_cells, result_cells, static_cast<int32_t>(count), 0},
    };
    const FaultReport report = invoke_guarded(call_handler_thunk, &call);
    if (report.faulted) {
        if (native.on_fault)
            native.on_fault(step, handler, report);
        return false;
    }
    if (result)
        *result = result_cells[0];
    return true;
}

} // namespace

void collect_object_tasks(ObjectSpawnNative& native) noexcept
{
    if (!native.pending.load(std::memory_order_acquire) || !native.thread_ready ||
        !native.thread_ready() || !native.collector || !native.finished || !native.unpin_task)
        return;
    const auto owner = native.collector();
    if (!owner)
        return;
    for (auto& holder : native.holders) {
        if (holder.collector != owner || !native.finished(owner, holder.words[0]))
            continue;
        // The title's holder destructor takes the thread lock, reads the GC
        // flag and releases the handle through the collector's own table.
        PinCall call{native.unpin_task, holder.words.data(), nullptr};
        const auto report = invoke_guarded(pin_thunk, &call);
        if (report.faulted) {
            // A fault after release is ambiguous. Never free that handle twice.
            holder.collector = 0u;
            native.pending.fetch_sub(1u, std::memory_order_release);
            native.disabled.store(true, std::memory_order_release);
            if (native.on_fault)
                native.on_fault("unpin_task", reinterpret_cast<const void*>(native.unpin_task),
                                report);
            return;
        }
        holder = {};
        native.pending.fetch_sub(1u, std::memory_order_release);
    }
}

vise_status_t object_spawn_native(void* user, NativeCallContext& ctx) noexcept
{
    auto* const native_ptr = static_cast<ObjectSpawnNative*>(user);
    if (!native_ptr)
        return VISE_ERR_INTERNAL;
    auto& native = *native_ptr;
    if (native.disabled.load(std::memory_order_acquire))
        return VISE_ERR_UNAVAILABLE;
    if (!native.thread_ready || !native.thread_ready())
        return VISE_ERR_UNAVAILABLE;
    const bool use_dispatcher_path =
        (native.natives != nullptr && native.find_object_task_token != nullptr);
    if (!native.game.request_model || (!use_dispatcher_path && !native.game.create_object))
        return VISE_ERR_INTERNAL;
    if (ctx.arg_count < object_spawn_native_min_args)
        return VISE_ERR_INVALID_ARG;

    const uint64_t model = ctx.arg_u64(0);
    const uint64_t pos_lo = ctx.arg_u64(1);
    const uint64_t pos_hi = ctx.arg_u64(2);
    const bool dynamic = (ctx.arg_count >= 4u) ? (ctx.arg_u64(3) != 0u) : true;
    const float x = pos_x(pos_lo);
    const float y = pos_y(pos_lo);
    const float z = pos_z(pos_hi);
    if (model == 0u || !std::isfinite(x) || !std::isfinite(y) || !std::isfinite(z))
        return VISE_ERR_INVALID_ARG;

    // The game's validator refuses these coordinates, so report the refusal
    // without submitting a call the game would ignore.
    if (std::fabs(x) >= kSpawnCoordLimitXY || std::fabs(y) >= kSpawnCoordLimitXY ||
        std::fabs(z) >= kSpawnCoordLimitZ) {
        ctx.set_return_i32(0);
        return VISE_OK;
    }

    collect_object_tasks(native);
    if (native.stopping.load(std::memory_order_acquire) ||
        native.disabled.load(std::memory_order_acquire))
        return VISE_ERR_UNAVAILABLE;
    const auto owner = native.collector ? native.collector() : 0u;
    if (native.unpin_task && (!native.finished || !native.pin_task))
        return VISE_ERR_UNAVAILABLE;

    // Refuse the request before dispatch if every holder is still in use
    // (when collector tracking is active); if collector lookup fell back to 0,
    // recycle the oldest untracked holder so spawns remain available.
    ObjectSpawnNative::Holder* free_holder = nullptr;
    for (auto& holder : native.holders) {
        if (!holder.words[0]) {
            free_holder = &holder;
            break;
        }
    }
    if (!free_holder && owner == 0u) {
        for (auto& holder : native.holders) {
            if (holder.collector == 0u) {
                holder = {};
                free_holder = &holder;
                break;
            }
        }
    }
    if (!free_holder) {
        ctx.set_return_i32(0);
        return VISE_OK;
    }

    // Ask streaming to bring the model in. A model that is not ready yet can
    // still be spawned; the game finishes the request on its own.
    uint64_t request_args[1]{model};
    if (!call_handler(native, "request_model", native.game.request_model,
                      request_args, 1u, nullptr)) {
        native.disabled.store(true, std::memory_order_release);
        return VISE_ERR_INTERNAL;
    }

    // Production path: go through the game's native dispatcher with
    // OBJECT::CREATE_OBJECT_NO_OFFSET (11 cells) and the current script
    // program's object task token.
    if (use_dispatcher_path) {
        const uint32_t token = native.find_object_task_token();
        if (token == 0u) {
            // No task token means the dispatcher cannot bind the spawn; refuse
            // it instead of submitting a call that corrupts the script heap.
            ctx.set_return_i32(0);
            return VISE_OK;
        }
        NativeCallContext inner{};
        inner.push_u64(model);
        inner.push_u64(pos_lo);
        inner.push_u64(pos_hi);
        inner.push_u64(0u);                  // bRegisterAsNetworkObject = false
        inner.push_u64(1u);                  // bScriptHostObject = true
        inner.push_u64(0u);                  // mandatory unread padding
        inner.push_u64(dynamic ? 1u : 0u);   // bDynamic
        inner.push_u64(0u);                  // bForceToBeObject = false
        inner.push_u64(0u);                  // flags = 0
        inner.push_u64(0u);                  // owner/callback = 0
        inner.push_u64(static_cast<uint64_t>(token)); // kScriptObjectTaskTypeHash
        const vise_status_t status =
            native.natives->invoke(kCreateObjectNoOffsetHash, inner);
        if (status != VISE_OK) {
            ctx.set_return_i32(0);
            return VISE_OK;
        }
        const uint64_t task = inner.return_count != 0u ? inner.returns[0] : 0u;
        if (task >= 0x10000u &&
            !pin_task_guarded(native, *free_holder, owner,
                              reinterpret_cast<void*>(static_cast<uintptr_t>(task)))) {
            native.disabled.store(true, std::memory_order_release);
            return VISE_ERR_INTERNAL;
        }
        ctx.set_return_i32(task != 0u ? 1 : 0);
        return VISE_OK;
    }

    // Direct handler fallback (used by offline unit tests without a dispatcher):
    // OBJECT::CREATE_OBJECT_NO_OFFSET (11 cells).
    uint64_t create_args[11]{};
    create_args[0] = model;
    create_args[1] = pos_lo;
    create_args[2] = pos_hi;
    create_args[3] = 0u;                // bRegisterAsNetworkObject
    create_args[4] = 1u;                // bScriptHostObject
    create_args[5] = 0u;                // unread padding
    create_args[6] = dynamic ? 1u : 0u; // bDynamic
    create_args[7] = 0u;                // bForceToBeObject
    create_args[8] = 0u;                // flags
    create_args[9] = 0u;                // owner/callback
    create_args[10] = 0u;               // script task token

    uint64_t task = 0u;
    if (!call_handler(native, "create_object", native.game.create_object,
                      create_args, 11u, &task)) {
        native.disabled.store(true, std::memory_order_release);
        return VISE_ERR_INTERNAL;
    }
    if (task != 0u &&
        !pin_task_guarded(native, *free_holder, owner,
                          reinterpret_cast<void*>(static_cast<uintptr_t>(task)))) {
        native.disabled.store(true, std::memory_order_release);
        return VISE_ERR_INTERNAL;
    }

    ctx.set_return_i32(task != 0u ? 1 : 0);
    return VISE_OK;
}

} // namespace vise::core
