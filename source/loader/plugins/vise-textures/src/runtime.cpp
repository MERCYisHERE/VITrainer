#include "runtime.hpp"

#include "budget.hpp"
#include "planner.hpp"
#include "pool_io.hpp"
#include "pool_match.hpp"
#include "residency.hpp"
#include "runner_files.hpp"
#include "native_file_bridge.hpp"
#include "start_gate.hpp"

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <Windows.h>

#include "game_root.hpp"

#include <vise/mod_package.hpp>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdarg>
#include <cstdio>
#include <cstring>
#include <deque>
#include <filesystem>
#include <fstream>
#include <limits>
#include <memory>
#include <mutex>
#include <shared_mutex>
#include <thread>
#include <vector>

namespace vise_textures {

namespace {

// ---- GTA VI 1.0.2.1 DirectStorage layout --------------------------------------------------------
constexpr DWORD kExpectedImageSize = 0x0B06D000u;    // 184,995,840 bytes
constexpr DWORD kExpectedTimestamp = 0x6AF783D4u;    // COFF TimeDateStamp
constexpr std::uintptr_t kGetFactoryIatRva = 0x6793FB8;  // game import slot for DStorageGetFactory
constexpr GUID kFactoryIid = {0x62959D11, 0xD45F, 0x4884, {0xA0, 0xA3, 0xF7, 0x86, 0x2E, 0xA2, 0x43, 0xAE}};
constexpr int kOpenFileSlot = 4;
constexpr int kCreateQueueSlot = 10;
constexpr int kEnqueueSlot = 3;
constexpr std::uint64_t kZlibFlag = 1;
constexpr std::uint64_t kMemorySourceFlag = 1ull << 22;
constexpr std::size_t kMaxPathChars = 1024;

// ---- log queue (drained on the VISE tick thread) -----------------------------------------------
std::mutex g_log_mx;
std::deque<std::string> g_log_lines;
constexpr std::size_t kMaxQueuedLogs = 4096;
constexpr std::size_t kMaxListedOverBudget = 32;

ULONGLONG g_t0 = 0;

double secs() { return static_cast<double>(GetTickCount64() - g_t0) / 1000.0; }

std::string format(const char* fmt, ...) {
    char buf[1024];
    va_list ap;
    va_start(ap, fmt);
    std::vsnprintf(buf, sizeof(buf), fmt, ap);
    va_end(ap);
    return buf;
}

void log_line(std::string line) {
    try {
        std::lock_guard<std::mutex> lock(g_log_mx);
        if (g_log_lines.size() < kMaxQueuedLogs) {
            g_log_lines.push_back(std::move(line));
        }
    } catch (...) {
    }
}

std::string narrow(const std::wstring& w) {
    std::string s;
    s.reserve(w.size());
    for (const wchar_t c : w) {
        s.push_back(c < 128 ? static_cast<char>(c) : '?');
    }
    return s;
}

// ---- pool state -----------------------------------------------------------------------------------
struct PoolState {
    PoolPlan plan;
    std::vector<BaseMipSet> base_sets;
    PoolHandleTable handles;
    std::atomic<ULONGLONG> keys_served{0};
    std::atomic<int> reads{0};
};

std::vector<std::unique_ptr<PoolState>> g_pools;
EarlyOpenQueue g_early_opens;

// A runner that reads the pools with file code of its own (runner_files.hpp): the
// plans are shown to it as files, and DirectStorage is left alone. g_pools is empty then.
struct FilePool {
    PoolFileView view;
    std::vector<BaseMipSet> base_sets;  // only the tick and stop() use them once the list is filled
    std::atomic<bool> opened{false};
    bool keys_logged = false;  // the tick's
};
// The lock is for the list. A view that was found in it is kept by drop_file_pools().
std::shared_mutex g_file_pools_mx;
std::vector<std::unique_ptr<FilePool>> g_file_pools;
// Those of an earlier start() that a thread of the runner was still reading: kept.
std::vector<std::unique_ptr<FilePool>> g_file_pools_in_use;
std::atomic<bool> g_by_files{false};
const NativeFileBridge* g_native_bridge = nullptr;

bool file_hooks_idle() noexcept {
    return g_native_bridge ? g_native_bridge->idle() : runner_files::idle();
}

void remove_file_hooks() noexcept {
    if (g_native_bridge) g_native_bridge->remove();
    else runner_files::remove();
}
std::uintptr_t g_game = 0;
std::atomic<bool> g_stop{false};
std::atomic<bool> g_early_active{false};
std::atomic<bool> g_before_game{false};
std::atomic<int> g_in_hook{0};
// Detach joinable threads on static destruction so an abrupt runner exit that
// skips vise_plugin_shutdown() never triggers std::terminate() (0xc0000409).
struct DetachOnExitThread {
    std::thread thread;

    DetachOnExitThread() noexcept = default;
    ~DetachOnExitThread() noexcept {
        if (thread.joinable()) {
            thread.detach();
        }
    }
    DetachOnExitThread(const DetachOnExitThread&) = delete;
    DetachOnExitThread& operator=(const DetachOnExitThread&) = delete;

    DetachOnExitThread& operator=(std::thread&& other) noexcept {
        if (thread.joinable()) {
            thread.detach();
        }
        thread = std::move(other);
        return *this;
    }

    bool joinable() const noexcept { return thread.joinable(); }
    void join() { thread.join(); }
};

DetachOnExitThread g_thread;
DetachOnExitThread g_stage_thread;

struct HookScope {
    HookScope() noexcept { g_in_hook.fetch_add(1, std::memory_order_acq_rel); }
    ~HookScope() noexcept { g_in_hook.fetch_sub(1, std::memory_order_release); }
};

// Open once g_pools is final. The hooks go in before the texture files are read, so
// the game cannot open a pool unseen; a game thread that is early waits here. Nothing
// but stage_dgtex may touch g_pools while the gate is closed.
StartGate g_ready;
constexpr std::chrono::milliseconds kMaxHold{30000};
constexpr ULONGLONG kEarlyCallWaitMs = 5000u;
constexpr std::size_t kMaxReaders = 8;
TextureSetApi g_sets{};
std::uint64_t g_set_owner = 0;
ULONGLONG g_next_check = 0;
bool g_set_fault = false;

bool readable_ptr(const void* p, std::size_t n, bool exec) {
    if (p == nullptr || n == 0u) {
        return false;
    }
    const auto begin = reinterpret_cast<std::uintptr_t>(p);
    if (begin > std::numeric_limits<std::uintptr_t>::max() - n) {
        return false;
    }
    MEMORY_BASIC_INFORMATION mbi{};
    if (VirtualQuery(p, &mbi, sizeof(mbi)) == 0 || mbi.State != MEM_COMMIT ||
        (mbi.Protect & (PAGE_GUARD | PAGE_NOACCESS)) != 0u) {
        return false;
    }
    if (exec && (mbi.Protect & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)) == 0u) {
        return false;
    }
    const auto region = reinterpret_cast<std::uintptr_t>(mbi.BaseAddress);
    if (mbi.RegionSize > std::numeric_limits<std::uintptr_t>::max() - region) {
        return false;
    }
    return begin >= region && begin + n <= region + mbi.RegionSize;
}

bool safe_copy(void* dst, const void* src, std::size_t n) {
    __try {
        std::memcpy(dst, src, n);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

std::uint64_t word_at(const void* p) {
    std::uint64_t v = 0;
    safe_copy(&v, p, sizeof(v));
    return v;
}

// ---- GTA VI 1.0.2.1 texture sets -------------------------------------------------------------
// A set holds a streaming reference independently of the shader binding.
// Check the actual entry points in addition to the image identity gate.
constexpr std::uintptr_t kSetPool = texture_sets_1021::kSetPool;

std::uint64_t game_word(std::uintptr_t rva) {
    return word_at(reinterpret_cast<const void*>(g_game + rva));
}

bool bind_sets() {
    const auto bind = []<typename Fn>(Fn& fn, std::uintptr_t rva, std::uint64_t first) {
        const auto* p = reinterpret_cast<const void*>(g_game + rva);
        if (!readable_ptr(p, 8, true) || word_at(p) != first) {
            return false;
        }
        fn = reinterpret_cast<Fn>(g_game + rva);
        return true;
    };
    namespace ts = texture_sets_1021;
    const std::uintptr_t find = g_game + ts::kFind;
    const auto* code = reinterpret_cast<const std::uint8_t*>(find);
    if (!readable_ptr(code, kFindEntryBytes, true) || !is_find_entry(code)) {
        return false;
    }
    g_sets.find = reinterpret_cast<decltype(g_sets.find)>(find);
    return bind(g_sets.request, ts::kRequest, ts::kRequestFirst) &&
           bind(g_sets.loaded, ts::kLoaded, ts::kLoadedFirst) &&
           bind(g_sets.release, ts::kRelease, ts::kReleaseFirst);
}

bool can_request(std::size_t count) {
    return texture_sets_1021::has_room(g_game, count, [](std::uintptr_t address) {
        return word_at(reinterpret_cast<const void*>(address));
    });
}

bool seh_update_set(BaseMipSet& set, bool release) {
    __try {
        if (release) {
            set.release(g_sets);
        } else {
            set.update(g_sets);
        }
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

// ---- DirectStorage hooks --------------------------------------------------------------------------
struct DsRequest {
    std::uint64_t options;
    void* destination;
    std::uint64_t page_offset;
    std::uint32_t destination_size;
    std::uint32_t pad0;
    const void* source;
    std::uint64_t offset;
    std::uint32_t source_size;
    std::uint32_t intermediate_size;
    std::uint64_t tag;
    const char* name;
};
static_assert(sizeof(DsRequest) == 0x48, "DirectStorage request layout");

struct DsQueueDesc {
    std::uint64_t source_type;
    std::uint16_t capacity;
    std::int8_t priority;
    const char* name;
    std::uint64_t unknown;
};

using GetFactoryFn = HRESULT (*)(const GUID*, void**);
using OpenFileFn = HRESULT (*)(void*, const wchar_t*, const GUID*, void**);
using CreateQueueFn = HRESULT (*)(void*, const DsQueueDesc*, const GUID*, void**);
using EnqueueFn = void (*)(void*, const DsRequest*);

constexpr std::size_t kMaxQueueHooks = 8;
struct QueueHookEntry {
    void** vtable = nullptr;
    void** slot = nullptr;
    EnqueueFn original = nullptr;
};

std::array<QueueHookEntry, kMaxQueueHooks> g_queue_hooks{};
std::atomic<std::size_t> g_queue_hook_count{0};

std::mutex g_hook_mx;
std::atomic<OpenFileFn> g_open_file{nullptr};
std::atomic<CreateQueueFn> g_create_queue{nullptr};
void** g_open_file_slot = nullptr;
void** g_create_queue_slot = nullptr;
std::atomic<GetFactoryFn> g_real_factory{nullptr};
std::atomic<bool> g_iat_armed{false};
std::atomic<bool> g_early_done{false};
std::atomic<bool> g_factory_hooked{false};
std::mutex g_swap_mx;

void swap_tables();
bool hook_queue_vtable(void** qm);

bool is_pool_file(const wchar_t* path) {
    constexpr std::size_t m = 5;  // ".ttpf"
    const std::size_t n = std::wcslen(path);
    return n > m && _wcsicmp(path + n - m, L".ttpf") == 0;
}

bool seh_read_obj(void** dst, void** src) {
    __try {
        if (dst == nullptr || src == nullptr) {
            return false;
        }
        *dst = *src;
        return *dst != nullptr;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

bool seh_copy_request(DsRequest* dst, const DsRequest* src) {
    __try {
        if (dst == nullptr || src == nullptr) {
            return false;
        }
        *dst = *src;
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

HRESULT seh_call_get_factory(GetFactoryFn fn, const GUID* iid, void** obj) {
    __try {
        if (fn == nullptr) {
            return E_FAIL;
        }
        return fn(iid, obj);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return E_FAIL;
    }
}

HRESULT seh_call_open_file(OpenFileFn fn, void* factory, const wchar_t* path, const GUID* iid, void** obj) {
    __try {
        if (fn == nullptr) {
            return E_FAIL;
        }
        return fn(factory, path, iid, obj);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return E_FAIL;
    }
}

HRESULT seh_call_create_queue(CreateQueueFn fn, void* factory, const DsQueueDesc* desc, const GUID* iid, void** obj) {
    __try {
        if (fn == nullptr) {
            return E_FAIL;
        }
        return fn(factory, desc, iid, obj);
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return E_FAIL;
    }
}

bool seh_call_enqueue(EnqueueFn fn, void* queue, const DsRequest* req) {
    __try {
        if (fn == nullptr || req == nullptr) {
            return false;
        }
        fn(queue, req);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

EnqueueFn find_original_enqueue(void* queue) noexcept {
    const std::size_t count = g_queue_hook_count.load(std::memory_order_acquire);
    if (count == 0) {
        return nullptr;
    }
    void* vtable = nullptr;
    if (queue != nullptr && seh_read_obj(&vtable, static_cast<void**>(queue))) {
        auto** const qm = static_cast<void**>(vtable);
        for (std::size_t i = 0; i < count && i < kMaxQueueHooks; ++i) {
            if (g_queue_hooks[i].vtable == qm) {
                return g_queue_hooks[i].original;
            }
        }
    }
    return g_queue_hooks[0].original;
}

bool bind_opened_pool(std::wstring_view copied, const void* opened) {
    if (opened == nullptr || copied.empty()) {
        return false;
    }
    for (auto& pool : g_pools) {
        const PoolPlan& plan = pool->plan;
        if (path_matches_pool(copied, plan.rel, plan.in_pack)) {
            if (pool->handles.find(opened) == nullptr) {
                const std::size_t slot = pool->handles.bind(opened);
                if (slot < PoolHandleTable::kCapacity) {
                    log_line("the game opened " + narrow(std::wstring(copied)));
                } else {
                    log_line("too many open handles for " + plan.rel + "; keeping existing handles");
                }
            }
            return true;
        }
    }
    return false;
}

struct SwapCommit {
    volatile std::uint64_t* table_slot;
    std::uint64_t new_table;
    volatile std::uint32_t* count_slot;
    std::uint32_t new_count;
    volatile std::uint64_t* virtual_slot;
    std::uint64_t old_virtual;
    std::uint64_t new_virtual;
    bool update_virtual;
};

bool seh_commit_swap(const SwapCommit* w) {
    __try {
        if (w == nullptr || w->table_slot == nullptr || w->count_slot == nullptr) {
            return false;
        }
        InterlockedExchange64(reinterpret_cast<volatile LONG64*>(w->table_slot), static_cast<LONG64>(w->new_table));
        InterlockedExchange(reinterpret_cast<volatile LONG*>(w->count_slot), static_cast<LONG>(w->new_count));
        if (w->update_virtual && w->virtual_slot != nullptr) {
            InterlockedCompareExchange64(reinterpret_cast<volatile LONG64*>(w->virtual_slot),
                                         static_cast<LONG64>(w->new_virtual),
                                         static_cast<LONG64>(w->old_virtual));
        }
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

HRESULT ds_open_file(void* factory, const wchar_t* path, const GUID* iid, void** obj) noexcept {
    HookScope scope;
    const HRESULT hr = seh_call_open_file(g_open_file.load(std::memory_order_acquire), factory, path, iid, obj);
    void* opened = nullptr;
    wchar_t copied[kMaxPathChars]{};
    if (FAILED(hr) || !seh_read_obj(&opened, obj) || !copy_pool_path(copied, kMaxPathChars, path)) {
        return hr;
    }
    try {
        if (!g_ready.is_open()) {
            if (!is_pool_file(copied)) {
                return hr;
            }
            // Record early .ttpf opens before waiting so even if the hold times out,
            // stage_dgtex can still bind this handle before opening the gate.
            g_early_opens.record(std::wstring(copied), opened);
            const ULONGLONG since = GetTickCount64();
            const bool ready = g_ready.wait(kMaxHold);
            log_line(format("held %s for %.1f s until the texture files were read%s", narrow(copied).c_str(),
                            static_cast<double>(GetTickCount64() - since) / 1000.0, ready ? "" : "; gave up waiting"));
            if (!ready || g_stop.load(std::memory_order_acquire)) {
                return hr;
            }
        }
        if (!g_stop.load(std::memory_order_acquire)) {
            bind_opened_pool(copied, opened);
        }
    } catch (...) {
    }
    return hr;
}

HRESULT ds_create_queue(void* factory, const DsQueueDesc* desc, const GUID* iid, void** out_queue) noexcept {
    HookScope scope;
    const HRESULT hr =
        seh_call_create_queue(g_create_queue.load(std::memory_order_acquire), factory, desc, iid, out_queue);
    if (FAILED(hr) || g_stop.load(std::memory_order_acquire)) {
        return hr;
    }
    try {
        void* queue = nullptr;
        void* vtable = nullptr;
        if (seh_read_obj(&queue, out_queue) && seh_read_obj(&vtable, static_cast<void**>(queue))) {
            hook_queue_vtable(static_cast<void**>(vtable));
        }
    } catch (...) {
    }
    return hr;
}

void serve(EnqueueFn original, void* queue, const DsRequest* r, const void* bytes, std::uint32_t size) {
    DsRequest mine = *r;
    mine.options = (r->options & ~kZlibFlag) | kMemorySourceFlag;
    mine.source = bytes;
    mine.offset = 0;
    mine.source_size = size;
    mine.intermediate_size = 0;
    seh_call_enqueue(original, queue, &mine);
}

void ds_enqueue(void* queue, const DsRequest* r) noexcept {
    HookScope scope;
    const EnqueueFn original = find_original_enqueue(queue);
    DsRequest req{};
    if (!seh_copy_request(&req, r)) {
        seh_call_enqueue(original, queue, r);
        return;
    }
    bool served = false;
    try {
        if (g_ready.is_open() && !g_stop.load(std::memory_order_acquire) &&
            req.source != nullptr && (req.options & kMemorySourceFlag) == 0u) {
            for (auto& pool : g_pools) {
                PoolState& p = *pool;
                PoolHandleTable::Binding* const binding = p.handles.find(req.source);
                if (binding == nullptr) {
                    continue;
                }
                const auto ensure_swapped = [&] {
                    if (!binding->swapped.load(std::memory_order_acquire)) {
                        std::lock_guard<std::mutex> lock(g_swap_mx);
                        if (!binding->swapped.load(std::memory_order_relaxed)) {
                            swap_tables();
                        }
                    }
                };
                const PoolPlan& plan = p.plan;
                const std::uint64_t n1 = plan.keys.size();
                if (n1 > std::numeric_limits<std::uint64_t>::max() / 16u ||
                    plan.etpf > std::numeric_limits<std::uint64_t>::max() - 16u) {
                    break;
                }
                const std::uint64_t records_bytes = n1 * 16u;
                const std::uint64_t keys_bytes = n1 * 8u;
                const std::uint64_t records_at = plan.etpf + 16u;
                if (records_bytes > std::numeric_limits<std::uint64_t>::max() - records_at) {
                    break;
                }
                const std::uint64_t keys_at = records_at + records_bytes;
                if (req.offset == plan.etpf && req.destination_size == 16u) {
                    // The game has its chunk table and is about to read the index: swap in the longer table now.
                    ensure_swapped();
                    served = true;
                    serve(original, queue, &req, plan.header.data(), 16u);
                    break;
                }
                if (req.offset == records_at && records_bytes <= 0xFFFFFFFFu && req.destination_size == records_bytes &&
                    plan.records.size() >= static_cast<std::size_t>(records_bytes)) {
                    ensure_swapped();
                    served = true;
                    serve(original, queue, &req, plan.records.data(), static_cast<std::uint32_t>(records_bytes));
                    log_line("served the texture records of " + plan.rel);
                    break;
                }
                if (req.offset == keys_at && keys_bytes <= 0xFFFFFFFFu && req.destination_size == keys_bytes &&
                    plan.keys.size() * sizeof(std::uint64_t) >= static_cast<std::size_t>(keys_bytes)) {
                    ensure_swapped();
                    served = true;
                    serve(original, queue, &req, plan.keys.data(), static_cast<std::uint32_t>(keys_bytes));
                    p.keys_served.store(GetTickCount64(), std::memory_order_release);
                    log_line("served the keys of " + plan.rel);
                    break;
                }
                if (req.offset >= plan.file_size &&
                    plan.region.size() <= std::numeric_limits<std::uint64_t>::max() - plan.file_size &&
                    req.offset < plan.file_size + plan.region.size()) {
                    const std::uint64_t at = req.offset - plan.file_size;
                    if ((req.options & kZlibFlag) == 0u && req.source_size == req.destination_size &&
                        static_cast<std::uint64_t>(req.destination_size) <= plan.region.size() - at) {
                        // Serve BEFORE logging so a logging exception can never let a past-EOF
                        // read fall through to real DirectStorage.
                        served = true;
                        serve(original, queue, &req, plan.region.data() + static_cast<std::size_t>(at),
                              req.destination_size);
                        if (p.reads.fetch_add(1) == 0) {
                            log_line("the game read new texture data from " + plan.rel);
                        }
                        static std::atomic<int> logged{0};
                        if (logged.fetch_add(1) < 64) {
                            std::uint64_t key = 0;
                            std::uint64_t part = 0;
                            for (const PoolPlan::Span& span : plan.spans) {
                                if (at >= span.at && at < span.at + span.size) {
                                    key = span.key;
                                    part = at - span.at;
                                    break;
                                }
                            }
                            log_line(format("read %016llX: bytes %llu-%llu of its data",
                                            static_cast<unsigned long long>(key),
                                            static_cast<unsigned long long>(part),
                                            static_cast<unsigned long long>(part + req.destination_size)));
                        }
                        break;
                    }
                    log_line(format("a read of new data this plugin cannot answer: %s offset 0x%llX, %u -> %u bytes, options 0x%llX",
                                    plan.rel.c_str(), static_cast<unsigned long long>(req.offset), req.source_size,
                                    req.destination_size, static_cast<unsigned long long>(req.options)));
                }
                break;
            }
        }
    } catch (...) {
    }
    if (!served) {
        seh_call_enqueue(original, queue, r);
    }
}

HRESULT seh_get_factory(GetFactoryFn fn, void** o) {
    return seh_call_get_factory(fn, &kFactoryIid, o);
}

HRESULT seh_create_queue(CreateQueueFn fn, void* factory, const DsQueueDesc* desc, void** o) {
    return seh_call_create_queue(fn, factory, desc, nullptr, o);
}

bool seh_exchange_pointer(void** slot, void* fn) noexcept {
    __try {
        InterlockedExchangePointer(slot, fn);
        return true;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

bool patch_slot(void** slot, void* fn) {
    DWORD prot = 0;
    if (VirtualProtect(slot, sizeof(void*), PAGE_READWRITE, &prot) == 0) {
        return false;
    }
    const bool ok = seh_exchange_pointer(slot, fn);
    DWORD ignored = 0;
    VirtualProtect(slot, sizeof(void*), prot, &ignored);
    if (ok) {
        FlushInstructionCache(GetCurrentProcess(), slot, sizeof(void*));
    }
    return ok;
}

// Another hook can put itself in front of a DirectStorage slot after us and keep
// calling on to us, so this module stays mapped once a slot points at it.
void pin_self() noexcept {
    HMODULE self = nullptr;
    (void)GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                             reinterpret_cast<LPCWSTR>(&pin_self), &self);
}

// Larp More Better 0.9.1+ (larp_hal.dll) verifies every HAL IAT slot against its own
// exports during startup and aborts on any mismatch ("incorrect HAL IAT target for
// DStorageGetFactory"). Leave the IAT untouched and hook the COM factory directly instead.
bool runner_verifies_hal_iat() noexcept {
    return GetModuleHandleW(L"larp_hal.dll") != nullptr;
}

void** factory_slot() { return reinterpret_cast<void**>(g_game + kGetFactoryIatRva); }

bool hook_queue_vtable_locked(void** qm) {
    if (!readable_ptr(qm, sizeof(void*) * (kEnqueueSlot + 1), false) ||
        !readable_ptr(qm[kEnqueueSlot], 1, true)) {
        return false;
    }
    if (qm[kEnqueueSlot] == reinterpret_cast<void*>(&ds_enqueue)) {
        return true;
    }
    const std::size_t count = g_queue_hook_count.load(std::memory_order_relaxed);
    for (std::size_t i = 0; i < count && i < kMaxQueueHooks; ++i) {
        if (g_queue_hooks[i].vtable == qm) {
            return patch_slot(&qm[kEnqueueSlot], reinterpret_cast<void*>(&ds_enqueue));
        }
    }
    if (count >= kMaxQueueHooks) {
        return false;
    }
    g_queue_hooks[count] = QueueHookEntry{qm, &qm[kEnqueueSlot], reinterpret_cast<EnqueueFn>(qm[kEnqueueSlot])};
    g_queue_hook_count.store(count + 1u, std::memory_order_release);
    if (!patch_slot(&qm[kEnqueueSlot], reinterpret_cast<void*>(&ds_enqueue))) {
        g_queue_hook_count.store(count, std::memory_order_release);
        g_queue_hooks[count] = {};
        return false;
    }
    pin_self();
    return true;
}

bool hook_queue_vtable(void** qm) {
    if (!readable_ptr(qm, sizeof(void*) * (kEnqueueSlot + 1), false)) {
        return false;
    }
    if (qm[kEnqueueSlot] == reinterpret_cast<void*>(&ds_enqueue)) {
        return true;
    }
    std::lock_guard<std::mutex> lock(g_hook_mx);
    if (g_stop.load(std::memory_order_acquire)) {
        return false;
    }
    return hook_queue_vtable_locked(qm);
}

std::string hook_factory_object_locked(void* factory, bool probe_queue) {
    if (g_factory_hooked.load(std::memory_order_acquire)) {
        return {};
    }
    if (!readable_ptr(factory, sizeof(void*), false)) {
        return "DirectStorage did not hand out its factory";
    }
    auto** const fm = *static_cast<void***>(factory);
    if (!readable_ptr(fm, sizeof(void*) * (kCreateQueueSlot + 1), false) ||
        !readable_ptr(fm[kOpenFileSlot], 1, true) ||
        !readable_ptr(fm[kCreateQueueSlot], 1, true)) {
        return "DirectStorage's factory looks different";
    }
    auto* const orig_create_queue = reinterpret_cast<CreateQueueFn>(fm[kCreateQueueSlot]);
    auto* const orig_open_file = reinterpret_cast<OpenFileFn>(fm[kOpenFileSlot]);
    if (probe_queue) {
        const DsQueueDesc desc{0, 16, 0, "vise-textures", 1};
        void* queue = nullptr;
        if (FAILED(seh_create_queue(orig_create_queue, factory, &desc, &queue)) ||
            !readable_ptr(queue, sizeof(void*), false)) {
            return "DirectStorage did not make a queue";
        }
        auto** const qm = *static_cast<void***>(queue);
        if (!hook_queue_vtable_locked(qm)) {
            return "cannot change DirectStorage's queue method";
        }
    }
    // Patch CreateQueue and Enqueue BEFORE OpenFile so no opened pool can ever enqueue unhooked.
    g_create_queue.store(orig_create_queue, std::memory_order_release);
    if (fm[kCreateQueueSlot] != reinterpret_cast<void*>(&ds_create_queue)) {
        if (!patch_slot(&fm[kCreateQueueSlot], reinterpret_cast<void*>(&ds_create_queue))) {
            return "cannot change DirectStorage's queue-create method";
        }
        g_create_queue_slot = &fm[kCreateQueueSlot];
    }
    g_open_file.store(orig_open_file, std::memory_order_release);
    if (fm[kOpenFileSlot] != reinterpret_cast<void*>(&ds_open_file)) {
        if (!patch_slot(&fm[kOpenFileSlot], reinterpret_cast<void*>(&ds_open_file))) {
            if (g_create_queue_slot != nullptr) {
                patch_slot(g_create_queue_slot, reinterpret_cast<void*>(orig_create_queue));
                g_create_queue_slot = nullptr;
            }
            return "cannot change DirectStorage's file method";
        }
        g_open_file_slot = &fm[kOpenFileSlot];
    }
    pin_self();
    g_factory_hooked.store(true, std::memory_order_release);
    return {};
}

std::string install_ds_hooks_with(GetFactoryFn get_factory) {
    if (!readable_ptr(reinterpret_cast<void*>(get_factory), 1, true)) {
        return "DirectStorage is not set up yet";
    }
    void* factory = nullptr;
    if (FAILED(seh_get_factory(get_factory, &factory)) || !readable_ptr(factory, sizeof(void*), false)) {
        return "DirectStorage did not hand out its factory";
    }
    std::lock_guard<std::mutex> lock(g_hook_mx);
    if (g_stop.load(std::memory_order_acquire)) {
        return "stopped";
    }
    return hook_factory_object_locked(factory, /*probe_queue=*/true);
}

std::string install_ds_hooks() {
    void** const iat = factory_slot();
    if (!readable_ptr(iat, sizeof(void*), false)) {
        return "the game's DirectStorage import is not readable";
    }
    auto* const current = reinterpret_cast<GetFactoryFn>(word_at(iat));
    return install_ds_hooks_with(current);
}

// ---- start before the game ----------------------------------------------------------------------
HRESULT first_get_factory(const GUID* iid, void** out) noexcept {
    HookScope scope;
    const GetFactoryFn real_fn = g_real_factory.load(std::memory_order_acquire);
    const HRESULT hr = seh_call_get_factory(real_fn, iid, out);
    if (FAILED(hr)) {
        return hr;
    }
    try {
        if (!g_stop.load(std::memory_order_acquire)) {
            void* factory = nullptr;
            if (seh_read_obj(&factory, out)) {
                std::lock_guard<std::mutex> lock(g_hook_mx);
                if (!g_factory_hooked.load(std::memory_order_acquire) &&
                    !g_stop.load(std::memory_order_acquire)) {
                    // Hook the factory's CreateQueue + OpenFile BEFORE restoring the IAT slot so
                    // no concurrent thread can slip past first_get_factory unhooked.
                    const std::string err = hook_factory_object_locked(factory, /*probe_queue=*/false);
                    void** const slot = factory_slot();
                    if (g_iat_armed.load(std::memory_order_acquire) &&
                        word_at(slot) == reinterpret_cast<std::uint64_t>(&first_get_factory)) {
                        patch_slot(slot, reinterpret_cast<void*>(real_fn));
                        g_iat_armed.store(false, std::memory_order_release);
                    }
                    if (err.empty()) {
                        log_line(format("DirectStorage hooks set on the game's first DirectStorage call, at %.2f s",
                                        secs()));
                    } else {
                        log_line("early DirectStorage hook note: " + err);
                    }
                    g_early_done.store(true, std::memory_order_release);
                }
            }
        }
    } catch (...) {
    }
    return hr;
}

bool try_arm_iat_hook_now(std::string& error_out) {
    std::lock_guard<std::mutex> lock(g_hook_mx);
    if (g_factory_hooked.load(std::memory_order_acquire) || g_iat_armed.load(std::memory_order_acquire)) {
        return true;
    }
    void** const slot = factory_slot();
    if (!readable_ptr(slot, sizeof(void*), false)) {
        return false;
    }
    const std::uint64_t target_fn = word_at(slot);
    if (!readable_ptr(reinterpret_cast<const void*>(target_fn), 1, true)) {
        return false;
    }
    if (target_fn == reinterpret_cast<std::uint64_t>(&first_get_factory)) {
        g_iat_armed.store(true, std::memory_order_release);
        return true;
    }
    g_real_factory.store(reinterpret_cast<GetFactoryFn>(target_fn), std::memory_order_release);
    if (!patch_slot(slot, reinterpret_cast<void*>(&first_get_factory))) {
        g_real_factory.store(nullptr, std::memory_order_release);
        error_out = "cannot change the game's DirectStorage import";
        return false;
    }
    g_iat_armed.store(true, std::memory_order_release);
    log_line(format("ready before the game's first DirectStorage call, at %.2f s", secs()));
    return true;
}

void disarm_iat_hook_locked() {
    if (!g_iat_armed.load(std::memory_order_acquire)) {
        return;
    }
    void** const slot = factory_slot();
    const GetFactoryFn real_fn = g_real_factory.load(std::memory_order_acquire);
    if (real_fn != nullptr && readable_ptr(slot, sizeof(void*), false) &&
        word_at(slot) == reinterpret_cast<std::uint64_t>(&first_get_factory)) {
        patch_slot(slot, reinterpret_cast<void*>(real_fn));
    }
    g_iat_armed.store(false, std::memory_order_release);
}

std::string install_before_game() {
    const auto wait = [](int ms) {
        std::this_thread::sleep_for(std::chrono::milliseconds(ms));
        return !g_stop.load(std::memory_order_acquire);
    };
    const bool skip_iat = runner_verifies_hal_iat();
    bool iat_failed = false;
    if (!skip_iat) {
        const ULONGLONG begin = GetTickCount64();
        std::string arm_err;
        while (!g_iat_armed.load(std::memory_order_acquire) &&
               !g_factory_hooked.load(std::memory_order_acquire)) {
            if (try_arm_iat_hook_now(arm_err)) {
                break;
            }
            if (!arm_err.empty()) {
                log_line("early DirectStorage IAT hook skipped (" + arm_err +
                         "); falling back to direct factory hook");
                iat_failed = true;
                break;
            }
            if (GetTickCount64() - begin > 60000u) {
                return "the game's DirectStorage import was never bound";
            }
            if (!wait(1)) {
                return "stopped";
            }
        }
    } else {
        log_line("larp_hal.dll detected; skipping DStorageGetFactory IAT hook and hooking factory directly");
    }
    if (!skip_iat && !iat_failed) {
        const ULONGLONG armed_at = GetTickCount64();
        while (!g_early_done.load(std::memory_order_acquire) &&
               !g_factory_hooked.load(std::memory_order_acquire) &&
               GetTickCount64() - armed_at < kEarlyCallWaitMs) {
            if (!wait(5)) {
                std::lock_guard<std::mutex> lock(g_hook_mx);
                disarm_iat_hook_locked();
                return "stopped";
            }
        }
        if (g_factory_hooked.load(std::memory_order_acquire)) {
            return {};
        }
    }
    // Either the runner verifies/locks its IAT (LMB 0.9.1 / Tequila Native) or the game did not
    // call DStorageGetFactory within kEarlyCallWaitMs: ensure the IAT is untouched and hook the
    // DirectStorage factory COM vtable directly.
    GetFactoryFn real_fn = nullptr;
    {
        std::lock_guard<std::mutex> lock(g_hook_mx);
        if (g_factory_hooked.load(std::memory_order_acquire)) {
            return {};
        }
        disarm_iat_hook_locked();
        if (!skip_iat && !iat_failed) {
            real_fn = g_real_factory.load(std::memory_order_acquire);
        }
    }
    std::string error = "not tried";
    const int fast_tries = (skip_iat || iat_failed) ? 200 : 0;
    for (int tries = 0; !g_stop.load(std::memory_order_acquire) && tries < fast_tries + 120; ++tries) {
        error = real_fn != nullptr ? install_ds_hooks_with(real_fn) : install_ds_hooks();
        if (error.empty()) {
            log_line(format("DirectStorage hooks set on fallback probe, at %.2f s", secs()));
            return {};
        }
        if (tries < fast_tries) {
            if (!wait(50)) {
                return "stopped";
            }
        } else {
            for (int i = 0; i < 10 && !g_stop.load(std::memory_order_acquire); ++i) {
                std::this_thread::sleep_for(std::chrono::milliseconds(100));
            }
        }
    }
    return error;
}

void remove_ds_hooks() {
    std::lock_guard<std::mutex> lock(g_hook_mx);
    disarm_iat_hook_locked();
    const std::size_t qcount = g_queue_hook_count.load(std::memory_order_acquire);
    for (std::size_t i = 0; i < qcount && i < kMaxQueueHooks; ++i) {
        if (g_queue_hooks[i].slot != nullptr &&
            readable_ptr(g_queue_hooks[i].slot, sizeof(void*), false) &&
            *g_queue_hooks[i].slot == reinterpret_cast<void*>(&ds_enqueue)) {
            patch_slot(g_queue_hooks[i].slot, reinterpret_cast<void*>(g_queue_hooks[i].original));
        }
    }
    // The entries stay. A slot another hook (vise-vfs' byte ranges) took after us still
    // calls ds_enqueue, which passes on to the original it finds here; so does a call
    // that loaded ds_enqueue before the restore.
    if (g_open_file_slot != nullptr && readable_ptr(g_open_file_slot, sizeof(void*), false) &&
        *g_open_file_slot == reinterpret_cast<void*>(&ds_open_file)) {
        patch_slot(g_open_file_slot, reinterpret_cast<void*>(g_open_file.load(std::memory_order_acquire)));
    }
    if (g_create_queue_slot != nullptr && readable_ptr(g_create_queue_slot, sizeof(void*), false) &&
        *g_create_queue_slot == reinterpret_cast<void*>(&ds_create_queue)) {
        patch_slot(g_create_queue_slot, reinterpret_cast<void*>(g_create_queue.load(std::memory_order_acquire)));
    }
    g_open_file_slot = nullptr;
    g_create_queue_slot = nullptr;
    g_real_factory.store(nullptr, std::memory_order_release);
    g_factory_hooked.store(false, std::memory_order_release);
    g_early_done.store(false, std::memory_order_release);
}

// ---- pools as files -------------------------------------------------------------------------------
const PoolFileView* file_view_of(const wchar_t* path) noexcept {
    try {
        wchar_t copied[kMaxPathChars]{};
        if (!copy_pool_path(copied, kMaxPathChars, path)) {
            return nullptr;
        }
        if (!g_ready.is_open()) {
            const ULONGLONG since = GetTickCount64();
            const bool ready = g_ready.wait(kMaxHold);
            log_line(format("held %s for %.1f s until the texture files were read%s", narrow(copied).c_str(),
                            static_cast<double>(GetTickCount64() - since) / 1000.0, ready ? "" : "; gave up waiting"));
            if (!ready) {
                return nullptr;
            }
        }
        const std::wstring normal = without_dot_segments(copied);
        const std::shared_lock lock(g_file_pools_mx);
        if (g_stop.load(std::memory_order_acquire)) {
            return nullptr;
        }
        for (const auto& pool : g_file_pools) {
            const PoolPlan& plan = pool->view.plan();
            if (path_matches_pool(normal, plan.rel, plan.in_pack)) {
                if (!pool->opened.exchange(true)) {
                    log_line("the runner opened " + plan.rel + format("; it sees %u replaced and %u added texture(s)", plan.replaced, plan.added));
                }
                return &pool->view;
            }
        }
    } catch (...) {
    }
    return nullptr;
}

void log_runner_line(const char* line) noexcept {
    try {
        log_line(line);
    } catch (...) {
    }
}

void drop_file_pools() {
    const std::unique_lock lock(g_file_pools_mx);
    if (!g_file_pools.empty() && !file_hooks_idle()) {
        for (auto& pool : g_file_pools) {
            g_file_pools_in_use.push_back(std::move(pool));
        }
    }
    g_file_pools.clear();
}

// Whether the runner reads the pools itself and its file calls lead here now.
bool hook_runner_files(const std::filesystem::path& base_dir) {
    if (const auto* bridge = find_native_file_bridge(base_dir)) {
        if (!bridge->bind(&file_view_of, &log_runner_line)) {
            log_line("native file bridge could not bind texture views");
            return false;
        }
        g_native_bridge = bridge;
        g_by_files.store(true, std::memory_order_release);
        log_line("native file bridge active; early pool opens wait for texture views");
        return true;
    }
    const HMODULE runner = runner_files::find_runner();
    if (runner == nullptr) {
        return false;
    }
    const std::string error = runner_files::install(runner, &file_view_of, &log_runner_line);
    if (!error.empty()) {
        log_line(error + "; trying DirectStorage");
        return false;
    }
    g_by_files.store(true, std::memory_order_release);
    log_line(format("this runner reads the texture pools itself: watching its files from %.2f s", secs()));
    return true;
}

// ---- longer chunk tables --------------------------------------------------------------------------
bool swap_one(PoolState& pool, std::uint8_t* rec) {
    const PoolPlan& plan = pool.plan;
    const std::uint64_t table = word_at(rec + 32);
    const std::uint64_t count = word_at(rec + 40);
    if (plan.chunk_count < 3u || static_cast<std::uint32_t>(count) != plan.chunk_count ||
        plan.stock_chunks.size() < static_cast<std::size_t>(plan.chunk_count) ||
        static_cast<std::size_t>(plan.chunk_count) > (std::numeric_limits<std::size_t>::max() / 8u) ||
        !readable_ptr(reinterpret_cast<const void*>(table), static_cast<std::size_t>(plan.chunk_count) * 8u, false)) {
        return false;
    }
    for (const std::uint32_t k : {0u, 1u, plan.chunk_count / 2u, plan.chunk_count - 1u}) {
        if (word_at(reinterpret_cast<const std::uint8_t*>(table) + static_cast<std::size_t>(k) * 8u) != plan.stock_chunks[k]) {
            return false;
        }
    }
    const std::size_t words = plan.new_chunks.size();
    if (words == 0u || words > 8000000u || words > (std::numeric_limits<std::size_t>::max() / 8u)) {
        return false;
    }
    auto* const new_table = static_cast<std::uint64_t*>(VirtualAlloc(nullptr, words * 8u, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE));
    if (new_table == nullptr) {
        return false;
    }
    std::memcpy(new_table, plan.new_chunks.data(), words * 8u);
    SwapCommit commit{};
    commit.table_slot = reinterpret_cast<volatile std::uint64_t*>(rec + 32);
    commit.new_table = reinterpret_cast<std::uint64_t>(new_table);
    commit.count_slot = reinterpret_cast<volatile std::uint32_t*>(rec + 40);
    commit.new_count = static_cast<std::uint32_t>(words);
    commit.virtual_slot = reinterpret_cast<volatile std::uint64_t*>(rec + 8);
    commit.old_virtual = plan.virtual_size;
    commit.new_virtual = plan.new_virtual_size;
    commit.update_virtual = word_at(rec + 8) == plan.virtual_size;
    // Kept for the life of the process: game threads may still read the old or new table during a swap.
    // A failed commit is leaked on purpose, because a partial publish must stay readable.
    if (!seh_commit_swap(&commit)) {
        log_line("could not update the chunk table of " + plan.rel);
        return false;
    }
    log_line("swapped the chunk table of " + plan.rel);
    return true;
}

void swap_tables() {
    struct Target {
        PoolState* pool = nullptr;
        PoolHandleTable::Binding* binding = nullptr;
        std::uint64_t file_addr = 0;
    };
    std::vector<Target> want;
    for (auto& pool : g_pools) {
        const std::size_t count = pool->handles.size();
        for (std::size_t idx = 0; idx < count; ++idx) {
            auto& binding = pool->handles.at(idx);
            const void* const fobj = binding.file_object.load(std::memory_order_acquire);
            if (fobj != nullptr && !binding.swapped.load(std::memory_order_relaxed)) {
                want.push_back(Target{pool.get(), &binding, reinterpret_cast<std::uint64_t>(fobj)});
            }
        }
    }
    if (want.empty()) {
        return;
    }
    const ULONGLONG start = GetTickCount64();
    constexpr std::size_t kWindow = 1u << 20;
    static std::vector<std::uint8_t> buf(kWindow);
    const auto buf_addr = reinterpret_cast<std::uintptr_t>(buf.data());
    std::uintptr_t cursor = 0x10000u;
    MEMORY_BASIC_INFORMATION mbi{};
    std::size_t left = want.size();
    while (left > 0 && !g_stop.load(std::memory_order_relaxed) &&
           VirtualQuery(reinterpret_cast<LPCVOID>(cursor), &mbi, sizeof(mbi)) != 0) {
        const auto base = reinterpret_cast<std::uintptr_t>(mbi.BaseAddress);
        const auto end = base + mbi.RegionSize;
        if (end <= cursor) {
            break;
        }
        cursor = end;
        if (mbi.State != MEM_COMMIT || mbi.Type != MEM_PRIVATE || (mbi.Protect & 0xFFu) != PAGE_READWRITE ||
            (mbi.Protect & (PAGE_GUARD | PAGE_WRITECOMBINE | PAGE_NOCACHE)) != 0u) {
            continue;
        }
        // Scan with 40-byte overlap between 1 MiB windows so a 48-byte pool record straddling
        // a window boundary is never skipped.
        for_each_scan_window(base, end, kWindow, 48u, 8u, [&](std::uintptr_t at, std::size_t n) {
            if (left == 0 || g_stop.load(std::memory_order_relaxed)) {
                return false;
            }
            if (ranges_overlap(at, n, buf_addr, buf.size()) ||
                !safe_copy(buf.data(), reinterpret_cast<const void*>(at), n)) {
                return true;
            }
            for (std::size_t i = 0; i + 48 <= n && left > 0; i += 8u) {
                std::uint64_t v = 0;
                std::memcpy(&v, buf.data() + i, sizeof(v));
                for (Target& t : want) {
                    if (!t.binding->swapped.load(std::memory_order_relaxed) &&
                        v == t.file_addr &&
                        swap_one(*t.pool, reinterpret_cast<std::uint8_t*>(at + i))) {
                        t.binding->swapped.store(true, std::memory_order_release);
                        --left;
                    }
                }
            }
            return left > 0;
        });
    }
    log_line(format("looked for %zu pool record(s) in %.1f s; %zu not found yet", want.size(),
                    static_cast<double>(GetTickCount64() - start) / 1000.0, left));
}

void worker() {
 try {
    if (g_by_files.load(std::memory_order_acquire)) {
        // The runner's own threads do the rest.
        while (!g_ready.wait(std::chrono::milliseconds(250))) {
            if (g_stop.load(std::memory_order_acquire)) {
                return;
            }
        }
        if (g_stop.load(std::memory_order_acquire)) {
            return;  // stop() opened the gate: the texture files may still be read in
        }
        if (g_file_pools.empty()) {
            remove_file_hooks();
        }
        return;
    }
    // Keep NORMAL priority while arming/installing hooks so the hook setup is not starved
    // by parallel .dgtex reader threads on 6-core CPUs.
    std::string error = "not tried";
    if (g_before_game.load(std::memory_order_acquire)) {
        error = install_before_game();
    } else {
        for (int tries = 0; !g_stop.load(std::memory_order_acquire) && tries < 120; ++tries) {
            error = install_ds_hooks();
            if (error.empty()) {
                break;
            }
            for (int i = 0; i < 10 && !g_stop.load(std::memory_order_acquire); ++i) {
                std::this_thread::sleep_for(std::chrono::milliseconds(100));
            }
        }
    }
    if (!error.empty()) {
        if (!g_stop.load(std::memory_order_acquire)) {
            log_line("DirectStorage hook not active: " + error + "; texture files in mods/textures were not applied");
        }
        return;
    }
    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    log_line(format("watching DirectStorage from %.1f s", secs()));
    while (!g_ready.wait(std::chrono::milliseconds(250))) {
        if (g_stop.load(std::memory_order_acquire)) {
            return;
        }
    }
    if (g_stop.load(std::memory_order_acquire)) {
        return;
    }
    if (g_pools.empty()) {
        // Staging produced zero active pools: clean up the DirectStorage hooks we armed early.
        remove_ds_hooks();
        return;
    }
    int retries = 0;
    ULONGLONG last_report = GetTickCount64();
    while (!g_stop.load(std::memory_order_acquire)) {
        std::this_thread::sleep_for(std::chrono::milliseconds(100));
        bool pending = false;
        const ULONGLONG now = GetTickCount64();
        for (auto& pool : g_pools) {
            const ULONGLONG served = pool->keys_served.load(std::memory_order_acquire);
            if (pool->handles.any_unswapped() && served != 0 && now - served >= 100u) {
                pending = true;
            }
        }
        if (pending && retries < 60) {
            ++retries;
            {
                std::lock_guard<std::mutex> lock(g_swap_mx);
                swap_tables();
            }
            for (int i = 0; i < 2 && !g_stop.load(std::memory_order_acquire); ++i) {
                std::this_thread::sleep_for(std::chrono::milliseconds(100));
            }
        }
        if (GetTickCount64() - last_report >= 120000u) {
            last_report = GetTickCount64();
            std::string status = "status:";
            for (auto& pool : g_pools) {
                const PoolPlan& plan = pool->plan;
                status += format(" [%s: index %s, table %s, %d reads]", plan.rel.c_str(),
                                 pool->keys_served.load(std::memory_order_relaxed) != 0 ? "served" : "not read yet",
                                 pool->handles.any_swapped() ? "swapped" : "NOT swapped",
                                 pool->reads.load(std::memory_order_relaxed));
            }
            log_line(status);
        }
    }
 } catch (...) {
    log_line("texture worker stopped after an internal error; texture files may be only partly applied");
 }
}

std::filesystem::path exe_path() {
    wchar_t path[MAX_PATH * 4u]{};
    const DWORD len = GetModuleFileNameW(nullptr, path, static_cast<DWORD>(std::size(path)));
    if (len == 0u || len >= std::size(path)) {
        return {};
    }
    return std::filesystem::path(path);
}

// A texture file and its size as the folder listing gave it. Asking for the size by
// path opens the file each time, which costs milliseconds behind a virus scanner.
struct FoundFile {
    std::filesystem::path path;
    std::uint64_t size{};
    std::string display_name;
};

bool read_small_file(const std::filesystem::path& path, std::uint64_t size, std::vector<std::uint8_t>& out) {
    if (size == 0 || size > kMaxDgtexBytes) {
        return false;
    }
    out.resize(static_cast<std::size_t>(size));
    std::ifstream in(path, std::ios::binary);
    if (!in) {
        return false;
    }
    in.read(reinterpret_cast<char*>(out.data()), static_cast<std::streamsize>(out.size()));
    // More bytes than the listing said: the file is being written. Do not take the first part of it.
    return in && static_cast<std::size_t>(in.gcount()) == out.size() &&
           in.peek() == std::ifstream::traits_type::eof();
}

std::vector<FoundFile> find_dgtex(const std::filesystem::path& base_dir) {
    namespace fs = std::filesystem;
    namespace mp = vise::mod_package;
    constexpr std::size_t kMaxDgtexFiles = 4096u;
    const fs::path packages_dir = base_dir / L"packages";
    const fs::path textures_dir = base_dir / L"mods" / L"textures";
    std::vector<FoundFile> paths;

    auto is_dgtex_ext = [](const fs::path& p) {
        std::wstring ext = p.extension().wstring();
        for (wchar_t& c : ext) {
            if (c >= L'A' && c <= L'Z') {
                c = static_cast<wchar_t>(c - L'A' + L'a');
            }
        }
        return ext == L".dgtex";
    };

    // 1. Scan active packages/<id>/textures/**/*.dgtex in (load_order, id) order
    //    BEFORE loose mods/textures/*.dgtex so loose files win in plan_all (which keeps later entries).
    std::size_t package_count = 0u;
    const auto pkg_scan = mp::scan_packages(packages_dir);
    if (!pkg_scan.root_error.empty()) {
        log_line(pkg_scan.root_error);
    } else {
        for (const auto& entry : pkg_scan.active) {
            if (paths.size() >= kMaxDgtexFiles) {
                break;
            }
            const fs::path pkg_tex_dir = mp::package_subdir_if_valid(entry, "textures");
            if (pkg_tex_dir.empty()) {
                continue;
            }
            std::vector<FoundFile> pkg_files;
            std::error_code ec;
            fs::recursive_directory_iterator it(pkg_tex_dir, fs::directory_options::skip_permission_denied, ec);
            const fs::recursive_directory_iterator end;
            for (; !ec && it != end && (paths.size() + pkg_files.size()) < kMaxDgtexFiles; it.increment(ec)) {
                const fs::path item_path = it->path();
                if (mp::is_link_or_reparse_point(item_path)) {
                    std::error_code follow_ec;
                    if (fs::is_directory(it->status(follow_ec)) && !follow_ec) {
                        it.disable_recursion_pending();
                    }
                    continue;
                }
                std::error_code fec;
                const auto st = it->symlink_status(fec);
                if (fec || fs::is_symlink(st)) {
                    continue;
                }
                if (fs::is_directory(st)) {
                    const std::wstring dir_name = item_path.filename().wstring();
                    if (dir_name.empty() || dir_name.front() == L'.' ||
                        _wcsicmp(dir_name.c_str(), L".disabled") == 0) {
                        it.disable_recursion_pending();
                    }
                    continue;
                }
                if (!fs::is_regular_file(st) || !is_dgtex_ext(item_path)) {
                    continue;
                }
                std::string reason;
                if (!mp::contained_regular_file(item_path, entry.root, reason)) {
                    continue;
                }
                const auto size = it->file_size(fec);
                pkg_files.push_back({
                    item_path,
                    fec ? 0u : static_cast<std::uint64_t>(size),
                    entry.id + "/" + narrow(item_path.filename().wstring()),
                });
            }
            std::sort(pkg_files.begin(), pkg_files.end(),
                      [](const FoundFile& a, const FoundFile& b) { return a.path < b.path; });
            package_count += pkg_files.size();
            for (FoundFile& f : pkg_files) {
                paths.push_back(std::move(f));
            }
        }
    }

    // 2. Scan loose mods/textures/**/*.dgtex last so loose files override packages.
    std::vector<FoundFile> loose_files;
    std::error_code ec;
    if (fs::is_directory(textures_dir, ec) && !ec && !mp::is_link_or_reparse_point(textures_dir)) {
        fs::recursive_directory_iterator it(textures_dir, fs::directory_options::skip_permission_denied, ec);
        const fs::recursive_directory_iterator end;
        for (; !ec && it != end && (paths.size() + loose_files.size()) < kMaxDgtexFiles; it.increment(ec)) {
            const fs::path item_path = it->path();
            if (mp::is_link_or_reparse_point(item_path)) {
                std::error_code follow_ec;
                if (fs::is_directory(it->status(follow_ec)) && !follow_ec) {
                    it.disable_recursion_pending();
                }
                continue;
            }
            std::error_code fec;
            const auto st = it->symlink_status(fec);
            if (fec || fs::is_symlink(st)) {
                continue;
            }
            if (fs::is_directory(st)) {
                const std::wstring dir_name = item_path.filename().wstring();
                if (dir_name.empty() || dir_name.front() == L'.' ||
                    _wcsicmp(dir_name.c_str(), L".disabled") == 0) {
                    it.disable_recursion_pending();
                }
                continue;
            }
            if (!fs::is_regular_file(st) || !is_dgtex_ext(item_path)) {
                continue;
            }
            // The entry holds the size from the listing. 0 when it is not known.
            const auto size = it->file_size(fec);
            loose_files.push_back({
                item_path,
                fec ? 0u : static_cast<std::uint64_t>(size),
                narrow(item_path.filename().wstring()),
            });
        }
    }
    std::sort(loose_files.begin(), loose_files.end(),
              [](const FoundFile& a, const FoundFile& b) { return a.path < b.path; });
    const std::size_t loose_count = loose_files.size();
    for (FoundFile& f : loose_files) {
        paths.push_back(std::move(f));
    }

    if (package_count > 0u) {
        log_line("textures folder: " + narrow(textures_dir.wstring()) + " (" +
                 std::to_string(loose_count) + " loose, " + std::to_string(package_count) +
                 " package .dgtex file(s))");
    } else {
        log_line("textures folder: " + narrow(textures_dir.wstring()) + " (" +
                 std::to_string(paths.size()) + " .dgtex file(s))");
    }
    if (paths.empty()) {
        log_line("standby: no .dgtex texture files in mods/textures or packages (nothing hooked)");
    }
    return paths;
}

// The sets view the plan's keys: it must stay where it is. Blank added keys are left out
// so a placeholder slot is not pinned black; contiguous real keys still share a set.
std::vector<BaseMipSet> base_sets_of(const PoolPlan& plan) {
    std::vector<BaseMipSet> sets;
    const auto keys = plan.added_keys();
    std::size_t index = 0;
    while (index < keys.size()) {
        if (added_key_payload_is_blank(plan, keys[index])) {
            ++index;
            continue;
        }
        std::size_t end = index + 1u;
        while (end < keys.size() && (end - index) < BaseMipSet::max_keys &&
               !added_key_payload_is_blank(plan, keys[end])) {
            ++end;
        }
        sets.push_back(BaseMipSet{keys.subspan(index, end - index)});
        index = end;
    }
    return sets;
}

// A placeholder .dgtex (all-zero image) that a mod may fill in place later.
struct BlankSlot {
    std::filesystem::path path;
    std::uint64_t key = 0;
    std::string pool_rel;
    std::uint64_t payload_size = 0;
    std::uint64_t file_size = 0;
    FILETIME written{};
};

struct BlankSource {
    std::filesystem::path path;
    std::string pool_low;
    std::uint64_t key = 0;
    bool add = false;
};

std::mutex g_blank_mx;
std::vector<BlankSlot> g_blank_slots;

void clear_blank_slots() {
    std::lock_guard<std::mutex> lock(g_blank_mx);
    g_blank_slots.clear();
}

void publish_blank_slots(std::vector<BlankSlot> slots) {
    std::lock_guard<std::mutex> lock(g_blank_mx);
    if (g_stop.load(std::memory_order_acquire)) {
        g_blank_slots.clear();
        return;
    }
    g_blank_slots = std::move(slots);
}

std::string pool_key_of(std::string rel) {
    for (char& c : rel) {
        if (c == '/') {
            c = '\\';
        }
    }
    return lower_ascii(std::move(rel));
}

bool same_file_time(const FILETIME& a, const FILETIME& b) noexcept {
    return a.dwLowDateTime == b.dwLowDateTime && a.dwHighDateTime == b.dwHighDateTime;
}

bool file_stamp(const std::filesystem::path& path, std::uint64_t& size, FILETIME& written) {
    WIN32_FILE_ATTRIBUTE_DATA info{};
    if (GetFileAttributesExW(path.c_str(), GetFileExInfoStandard, &info) == 0 ||
        (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0u) {
        return false;
    }
    ULARGE_INTEGER wide{};
    wide.LowPart = info.nFileSizeLow;
    wide.HighPart = info.nFileSizeHigh;
    size = wide.QuadPart;
    written = info.ftLastWriteTime;
    return true;
}

void collect_blank_slots(const PoolPlan& plan, const std::vector<BlankSource>& sources, std::vector<BlankSlot>& out) {
    const std::string pool_low = pool_key_of(plan.rel);
    for (const std::uint64_t key : plan.added_keys()) {
        if (!added_key_payload_is_blank(plan, key)) {
            continue;
        }
        const BlankSource* winner = nullptr;
        for (const BlankSource& src : sources) {
            if (src.add && src.key == key && src.pool_low == pool_low) {
                winner = &src;
            }
        }
        const std::uint64_t payload = added_payload_bytes(plan, key);
        if (winner == nullptr || payload == 0u) {
            continue;
        }
        BlankSlot slot;
        slot.path = winner->path;
        slot.key = key;
        slot.pool_rel = plan.rel;
        slot.payload_size = payload;
        (void)file_stamp(slot.path, slot.file_size, slot.written);
        out.push_back(std::move(slot));
    }
}

// Calls fn(plan, sets, ready) for every pool, whichever way it is served. `ready`: the
// game has the added keys.
template <typename Fn>
void for_each_set_list(Fn&& fn) {
    for (auto& pool : g_pools) {
        fn(pool->plan, pool->base_sets,
           pool->handles.any_swapped() && pool->keys_served.load(std::memory_order_acquire) != 0u);
    }
    const std::shared_lock lock(g_file_pools_mx);
    for (auto& pool : g_file_pools) {
        fn(pool->view.plan(), pool->base_sets, pool->view.keys_read());
    }
}

void stage_dgtex(const std::vector<FoundFile>& paths, StockPoolReader& reader) {
    clear_blank_slots();
    struct Loaded {
        NamedDgtex entry;
        std::filesystem::path path;
        std::string why;
    };
    std::vector<const FoundFile*> take;
    take.reserve(paths.size());
    std::uint64_t total_bytes = 0;
    std::uint64_t over_budget_bytes = 0;
    std::vector<std::string> over_budget;
    std::vector<std::string> skipped;
    for (const FoundFile& file : paths) {
        const std::string& label = file.display_name.empty() ? narrow(file.path.filename().wstring()) : file.display_name;
        if (file.size == 0 || file.size > kMaxDgtexBytes) {
            skipped.push_back(label + ": empty, unreadable or too large; skipped");
            continue;
        }
        if (!fits_dgtex_budget(total_bytes, file.size)) {
            over_budget_bytes += file.size;
            over_budget.push_back(label);
            continue;
        }
        total_bytes += file.size;
        take.push_back(&file);
    }

    // One file after the other takes 10 ms and more each while a virus scanner looks at
    // them, half a minute for a few thousand. The results keep the path order.
    std::vector<Loaded> loaded(take.size());
    const std::size_t readers = std::clamp<std::size_t>(std::thread::hardware_concurrency(), 2u, kMaxReaders);
    const ULONGLONG read_start = GetTickCount64();
    for_each_index(take.size(), readers, [&](std::size_t i) {
        if (g_stop.load(std::memory_order_acquire)) {
            return;
        }
        Loaded& one = loaded[i];
        try {
            one.path = take[i]->path;
            one.entry.file = take[i]->display_name.empty()
                                 ? narrow(take[i]->path.filename().wstring())
                                 : take[i]->display_name;
            std::vector<std::uint8_t> bytes;
            one.why = read_small_file(take[i]->path, take[i]->size, bytes) ? parse_dgtex(bytes, one.entry.file, one.entry.item)
                                                                           : std::string("cannot read it");
        } catch (...) {
            one.why = "cannot read it";
        }
    });
    if (g_stop.load(std::memory_order_acquire)) {
        return;
    }
    log_line(format("read %zu file(s), %llu MiB, in %.1f s", take.size(), static_cast<unsigned long long>(total_bytes >> 20),
                    static_cast<double>(GetTickCount64() - read_start) / 1000.0));
    std::vector<NamedDgtex> valid;
    std::vector<BlankSource> sources;
    valid.reserve(loaded.size());
    sources.reserve(loaded.size());
    for (Loaded& one : loaded) {
        if (one.why.empty()) {
            BlankSource src;
            src.path = std::move(one.path);
            src.pool_low = pool_key_of(one.entry.item.pool_rel);
            src.key = one.entry.item.key;
            src.add = one.entry.item.action == DgtexAction::Add;
            sources.push_back(std::move(src));
            valid.push_back(std::move(one.entry));
        } else {
            skipped.push_back(one.entry.file + ": " + one.why + "; skipped");
        }
    }
    loaded.clear();
    // The log queue drops lines once it is full: put the budget lines before the
    // other skipped files, and list only some names to leave room for the plan.
    if (!over_budget.empty()) {
        log_line(format("texture budget full: skipped %zu of %zu file(s) (%llu MiB); using %llu of %llu MiB",
                        over_budget.size(), paths.size(), static_cast<unsigned long long>(over_budget_bytes >> 20),
                        static_cast<unsigned long long>(total_bytes >> 20),
                        static_cast<unsigned long long>(kMaxDgtexTotalBytes >> 20)));
        const std::size_t listed = std::min(over_budget.size(), kMaxListedOverBudget);
        for (std::size_t i = 0; i < listed; ++i) {
            log_line(over_budget[i] + ": the texture budget is full; skipped");
        }
        if (listed < over_budget.size()) {
            log_line(format("... and %zu more file(s) over the texture budget", over_budget.size() - listed));
        }
    }
    for (std::string& line : skipped) {
        log_line(std::move(line));
    }

    std::vector<PoolPlan> plans;
    std::vector<std::string> plan_log;
    const std::string error = plan_all(valid, reader, plans, plan_log);
    for (std::string& line : plan_log) {
        log_line(std::move(line));
    }
    if (!error.empty()) {
        log_line("doing nothing: " + error);
        return;
    }
    std::vector<BlankSlot> watched;
    if (g_by_files.load(std::memory_order_acquire)) {
        for (PoolPlan& plan : plans) {
            const std::string rel = plan.rel;
            auto pool = std::make_unique<FilePool>();
            if (const std::string why = PoolFileView::make(std::move(plan), pool->view); !why.empty()) {
                log_line(rel + ": NOT changing this pool: " + why);
                continue;
            }
            pool->base_sets = base_sets_of(pool->view.plan());
            collect_blank_slots(pool->view.plan(), sources, watched);
            const std::unique_lock lock(g_file_pools_mx);
            g_file_pools.push_back(std::move(pool));
        }
        publish_blank_slots(std::move(watched));
        log_line("applying " + std::to_string(g_file_pools.size()) + " pool(s) of texture changes");
        return;
    }
    g_pools.clear();
    g_pools.reserve(plans.size());
    for (PoolPlan& plan : plans) {
        auto state = std::make_unique<PoolState>();
        state->plan = std::move(plan);
        state->base_sets = base_sets_of(state->plan);
        collect_blank_slots(state->plan, sources, watched);
        g_pools.push_back(std::move(state));
    }
    publish_blank_slots(std::move(watched));
    // Replay any .ttpf opens that arrived before staging completed (including any whose
    // StartGate wait timed out) right before g_ready.open() publishes g_pools.
    for (const EarlyPoolOpen& early : g_early_opens.drain()) {
        bind_opened_pool(early.path, early.file_object);
    }
    log_line("applying " + std::to_string(g_pools.size()) + " pool(s) of texture changes");
}

bool has_dgtex_magic(const std::filesystem::path& path) {
    char magic[4]{};
    std::ifstream in(path, std::ios::binary);
    return static_cast<bool>(in.read(magic, sizeof(magic))) && std::memcmp(magic, "DGTX", sizeof(magic)) == 0;
}

// Whether at least one file starts like a texture file. Folders with nothing usable
// never touch DirectStorage.
bool any_dgtex_header(const std::vector<FoundFile>& paths) {
    for (const FoundFile& file : paths) {
        if (has_dgtex_magic(file.path)) {
            return true;
        }
    }
    return false;
}

// Short-circuiting discovery for vise_plugin_start_early: returns true on the very first
// regular .dgtex file carrying the DGTX header so early startup never blocks core_dll
// scanning thousands of files synchronously.
bool has_any_dgtex_candidate(const std::filesystem::path& base_dir) {
    namespace fs = std::filesystem;
    namespace mp = vise::mod_package;
    auto is_dgtex_ext = [](const fs::path& p) {
        std::wstring ext = p.extension().wstring();
        for (wchar_t& c : ext) {
            if (c >= L'A' && c <= L'Z') {
                c = static_cast<wchar_t>(c - L'A' + L'a');
            }
        }
        return ext == L".dgtex";
    };
    auto scan_dir = [&](const fs::path& root, const fs::path* contain_root) -> bool {
        std::error_code ec;
        if (!fs::is_directory(root, ec) || ec || mp::is_link_or_reparse_point(root)) {
            return false;
        }
        fs::recursive_directory_iterator it(root, fs::directory_options::skip_permission_denied, ec);
        const fs::recursive_directory_iterator end;
        for (; !ec && it != end; it.increment(ec)) {
            const fs::path item_path = it->path();
            if (mp::is_link_or_reparse_point(item_path)) {
                std::error_code follow_ec;
                if (fs::is_directory(it->status(follow_ec)) && !follow_ec) {
                    it.disable_recursion_pending();
                }
                continue;
            }
            std::error_code fec;
            const auto st = it->symlink_status(fec);
            if (fec || fs::is_symlink(st)) {
                continue;
            }
            if (fs::is_directory(st)) {
                const std::wstring dir_name = item_path.filename().wstring();
                if (dir_name.empty() || dir_name.front() == L'.' ||
                    _wcsicmp(dir_name.c_str(), L".disabled") == 0) {
                    it.disable_recursion_pending();
                }
                continue;
            }
            if (!fs::is_regular_file(st) || !is_dgtex_ext(item_path)) {
                continue;
            }
            if (contain_root != nullptr) {
                std::string reason;
                if (!mp::contained_regular_file(item_path, *contain_root, reason)) {
                    continue;
                }
            }
            if (has_dgtex_magic(item_path)) {
                return true;
            }
        }
        return false;
    };

    if (scan_dir(base_dir / L"mods" / L"textures", nullptr)) {
        return true;
    }
    const auto pkg_scan = mp::scan_packages(base_dir / L"packages");
    if (pkg_scan.root_error.empty()) {
        for (const auto& entry : pkg_scan.active) {
            const fs::path pkg_tex_dir = mp::package_subdir_if_valid(entry, "textures");
            if (!pkg_tex_dir.empty() && scan_dir(pkg_tex_dir, &entry.root)) {
                return true;
            }
        }
    }
    return false;
}

}  // namespace

bool copy_pool_path(wchar_t* dst, std::size_t cap, const wchar_t* src) {
    __try {
        if (dst == nullptr || cap < 2u || src == nullptr) {
            return false;
        }
        for (std::size_t i = 0; i + 1u < cap; ++i) {
            const wchar_t c = src[i];
            dst[i] = c == L'/' ? L'\\' : c;
            if (c == L'\0') {
                return true;
            }
        }
        return false;
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        return false;
    }
}

void start(const std::filesystem::path& base_dir, const TargetImage& target, bool before_game) {
    const bool stopped = g_stop.load(std::memory_order_acquire);
    if (before_game && stopped) {
        return;  // VISE restarted, the game is running already: the plain start() does it
    }
    if (g_early_active.load(std::memory_order_acquire) && !stopped) {
        return;  // running since before the game
    }

    if (before_game) {
        // Keep vise_plugin_start_early fast (< few ms) so core_dll is never stalled
        // loading vise-vfs and other plugins while large .dgtex packs stage in the background.
        if (!target.available || target.build != "1.0.2.1" ||
            target.image_size < kExpectedImageSize || target.timestamp != kExpectedTimestamp ||
            target.base == 0 || !has_any_dgtex_candidate(base_dir)) {
            if (const auto* bridge = find_native_file_bridge(base_dir)) (void)bridge->bind(nullptr, nullptr);
            return;  // Let vise_plugin_init run normal standby/diagnostics logging.
        }
        std::string tried;
        const auto game_root = vise::launcher::find_game_root(
            base_dir, exe_path().parent_path(), has_game_data, tried);
        if (!has_game_data(game_root)) {
            if (const auto* bridge = find_native_file_bridge(base_dir)) (void)bridge->bind(nullptr, nullptr);
            return;  // Let vise_plugin_init report the missing game folder cleanly.
        }
        g_ready.close();
        g_early_opens.clear();
        g_stop.store(false, std::memory_order_release);
        g_before_game.store(true, std::memory_order_release);
        g_early_active.store(true, std::memory_order_release);
        g_t0 = GetTickCount64();
        g_sets = {};
        g_set_owner = 0;
        g_set_fault = false;
        g_next_check = 0;
        g_pools.clear();
        drop_file_pools();
        clear_blank_slots();
        g_game = target.base;
        {
            std::lock_guard<std::mutex> lock(g_log_mx);
            g_log_lines.clear();
        }
        log_line(std::string("vise-textures 0.1.0 loaded (GTA VI 1.0.2.1 / VISE)"));
        log_line("game folder: " + narrow(game_root.wstring()));
        // Arm the DStorageGetFactory IAT hook synchronously BEFORE spawning staging/worker
        // so the game's first DirectStorage call cannot beat us — unless the runner reads
        // pools directly or verifies its HAL IAT slots on startup (LMB 0.9.1+).
        if (!hook_runner_files(base_dir) && !runner_verifies_hal_iat()) {
            std::string arm_err;
            (void)try_arm_iat_hook_now(arm_err);
        }
        g_thread = std::thread(worker);
        g_stage_thread = std::thread([base_dir, game_root] {
            struct OpenOnExit {
                ~OpenOnExit() { g_ready.open(); }
            } open_on_exit;
            try {
                const auto paths = find_dgtex(base_dir);
                if (paths.empty() || g_stop.load(std::memory_order_acquire)) {
                    return;
                }
                StockPoolReader reader = [game_root](const std::string& rel, StockPool& out) {
                    return read_stock_pool_file(game_root, rel, out);
                };
                stage_dgtex(paths, reader);
            } catch (...) {
                log_line("background texture staging failed; staying in standby");
            }
        });
        return;
    }

    g_ready.close();
    struct OpenOnExit {
        ~OpenOnExit() { g_ready.open(); }
    } open_on_exit;
    g_early_opens.clear();
    g_stop.store(false, std::memory_order_release);
    g_before_game.store(false, std::memory_order_release);
    g_early_active.store(false, std::memory_order_release);
    g_t0 = GetTickCount64();
    g_sets = {};
    g_set_owner = 0;
    g_set_fault = false;
    g_next_check = 0;
    g_pools.clear();
    drop_file_pools();
    clear_blank_slots();
    {
        std::lock_guard<std::mutex> lock(g_log_mx);
        g_log_lines.clear();
    }
    log_line(std::string("vise-textures 0.1.0 loaded (GTA VI 1.0.2.1 / VISE)"));
    if (!target.available) {
        if (const auto* bridge = find_native_file_bridge(base_dir)) (void)bridge->bind(nullptr, nullptr);
        log_line("no matched game image from VISE; standby (nothing hooked)");
        return;
    }
    // Empty installs never inspect game data, touch DirectStorage, or launch a worker.
    const auto paths = find_dgtex(base_dir);
    if (paths.empty()) {
        if (const auto* bridge = find_native_file_bridge(base_dir)) (void)bridge->bind(nullptr, nullptr);
        return;
    }
    if (target.build != "1.0.2.1" || target.image_size < kExpectedImageSize ||
        target.timestamp != kExpectedTimestamp || target.base == 0) {
        log_line("DirectStorage texture-add is only known for GTA VI 1.0.2.1; this image is build '" +
                 target.build + "'; standby (nothing hooked)");
        return;
    }
    g_game = target.base;
    std::string tried;
    const auto game_root = vise::launcher::find_game_root(
        base_dir, exe_path().parent_path(), has_game_data, tried);
    if (!has_game_data(game_root)) {
        log_line("game folder not found; set VISE_GAME_DIR to the folder containing data/ttdb; standby (nothing hooked); tried:" + tried);
        return;
    }
    log_line("game folder: " + narrow(game_root.wstring()));
    StockPoolReader reader = [game_root](const std::string& rel, StockPool& out) {
        return read_stock_pool_file(game_root, rel, out);
    };
    const auto start_worker = [] {
        g_stop.store(false, std::memory_order_release);
        g_thread = std::thread(worker);
    };
    // Before the texture files are read: it decides what they are made into.
    hook_runner_files(base_dir);
    const bool started = any_dgtex_header(paths);
    if (started) {
        start_worker();
    }
    stage_dgtex(paths, reader);
    if (!started) {
        if (!g_pools.empty() || !g_file_pools.empty()) {
            start_worker();  // The files could not be opened for the first look, but could be read now
        } else {
            remove_file_hooks();
        }
    }
}

namespace {

bool sets_contain(const std::vector<BaseMipSet>& sets, std::uint64_t key) noexcept {
    for (const BaseMipSet& set : sets) {
        for (const std::uint64_t one : set.keys) {
            if (one == key) {
                return true;
            }
        }
    }
    return false;
}

void include_added_key(std::vector<BaseMipSet>& sets, const PoolPlan& plan, std::uint64_t key) {
    if (added_key_payload_is_blank(plan, key) || sets_contain(sets, key)) {
        return;
    }
    const auto keys = plan.added_keys();
    for (std::size_t i = 0; i < keys.size(); ++i) {
        if (keys[i] == key) {
            sets.push_back(BaseMipSet{keys.subspan(i, 1)});
            return;
        }
    }
}

bool apply_filled_payload(const std::string& pool_rel, std::uint64_t key, std::span<const std::uint8_t> bytes) {
    const auto finish = [&](PoolPlan& plan, std::vector<BaseMipSet>& sets) {
        if (!write_added_payload(plan, key, bytes)) {
            return false;
        }
        include_added_key(sets, plan, key);
        return sets_contain(sets, key);
    };
    if (g_by_files.load(std::memory_order_acquire)) {
        const std::unique_lock lock(g_file_pools_mx);
        for (auto& pool : g_file_pools) {
            if (pool->view.plan().rel == pool_rel) {
                return finish(pool->view.plan(), pool->base_sets);
            }
        }
        return false;
    }
    for (auto& pool : g_pools) {
        if (pool->plan.rel == pool_rel) {
            return finish(pool->plan, pool->base_sets);
        }
    }
    return false;
}

// Re-read placeholder files. A mod that reserved an all-zero slot can fill the same
// .dgtex later; once the image bytes are not zero, pin that key like any other add.
void refresh_blank_slots() {
    try {
        std::vector<BlankSlot> slots;
        {
            std::lock_guard<std::mutex> lock(g_blank_mx);
            slots = g_blank_slots;
        }
        if (slots.empty() || g_stop.load(std::memory_order_acquire)) {
            return;
        }
        bool dirty = false;
        std::vector<BlankSlot> keep;
        keep.reserve(slots.size());
        for (BlankSlot& slot : slots) {
            if (g_stop.load(std::memory_order_acquire)) {
                keep.push_back(std::move(slot));
                continue;
            }
            std::uint64_t size = 0;
            FILETIME written{};
            if (!file_stamp(slot.path, size, written) ||
                (size == slot.file_size && same_file_time(written, slot.written))) {
                keep.push_back(std::move(slot));
                continue;
            }
            dirty = true;
            std::vector<std::uint8_t> file;
            const bool read = read_small_file(slot.path, size, file);
            DgtexItem item;
            const bool parsed = read && parse_dgtex(file, "placeholder.dgtex", item).empty();
            slot.file_size = size;
            slot.written = written;
            const bool filled =
                parsed && item.action == DgtexAction::Add && item.key == slot.key &&
                pool_key_of(item.pool_rel) == pool_key_of(slot.pool_rel) &&
                !image_payload_is_blank(item.data) &&
                static_cast<std::uint64_t>(item.data.size()) == slot.payload_size &&
                apply_filled_payload(slot.pool_rel, slot.key,
                                     std::span<const std::uint8_t>(item.data.data(), item.data.size()));
            if (!filled) {
                keep.push_back(std::move(slot));
                continue;
            }
            log_line(format("filled placeholder %016llX in %s; requesting its base mips",
                            static_cast<unsigned long long>(slot.key), slot.pool_rel.c_str()));
        }
        if (dirty) {
            std::lock_guard<std::mutex> lock(g_blank_mx);
            if (g_stop.load(std::memory_order_acquire)) {
                g_blank_slots.clear();
            } else {
                g_blank_slots = std::move(keep);
            }
        }
    } catch (...) {
    }
}

}  // namespace

void tick() {
    if (g_stop.load(std::memory_order_acquire) || !g_ready.is_open() || g_set_fault) {
        return;
    }
    const auto now = GetTickCount64();
    if (now < g_next_check) {
        return;
    }
    g_next_check = now + 250;
    refresh_blank_slots();
    {
        const std::shared_lock lock(g_file_pools_mx);
        for (auto& pool : g_file_pools) {
            if (!pool->keys_logged && pool->view.keys_read()) {
                pool->keys_logged = true;
                log_line("served the keys of " + pool->view.plan().rel);  // as with DirectStorage
            }
        }
    }
    // The manager destroys its pools at 0x3E43250. Handles are indices
    // into that instance and cannot be polled or released in another one.
    if (g_set_owner && game_word(kSetPool) != g_set_owner) {
        for_each_set_list([](const PoolPlan&, std::vector<BaseMipSet>& sets, bool) {
            for (auto& set : sets) {
                set = BaseMipSet{set.keys};
            }
        });
        g_set_owner = 0;
    }
    for_each_set_list([](const PoolPlan& plan, std::vector<BaseMipSet>& sets, bool ready) {
        if (!ready || g_set_fault) {
            return;
        }
        for (auto& set : sets) {
            if (set.resident) {
                continue;
            }
            if (!g_sets.find && !bind_sets()) {
                g_set_fault = true;
                log_line("texture-set entry points differ; cannot request added base mips");
                return;
            }
            const bool pending = set.requested();
            if (!pending) {
                if (!can_request(set.keys.size())) {
                    continue;
                }
                g_set_owner = game_word(kSetPool);
            }
            if (!seh_update_set(set, false)) {
                g_set_fault = true;
                log_line("texture-set call faulted; stopping base mip requests for " + plan.rel);
                return;
            }
            if (set.resident || (!pending && set.requested())) {
                log_line(format("base mips %s for %zu added texture(s) in %s",
                                set.resident ? "loaded" : "requested", set.keys.size(), plan.rel.c_str()));
            }
        }
    });
}

void stop() {
    g_stop.store(true, std::memory_order_release);
    g_ready.open();
    try {
        if (g_stage_thread.joinable()) {
            g_stage_thread.join();
        }
        if (g_thread.joinable()) {
            g_thread.join();
        }
    } catch (...) {
    }
    if (g_set_owner && game_word(kSetPool) == g_set_owner) {
        for_each_set_list([](const PoolPlan& plan, std::vector<BaseMipSet>& sets, bool) {
            for (auto& set : sets) {
                if (set.requested() && !seh_update_set(set, true)) {
                    log_line("could not release base mips for " + plan.rel);
                }
            }
        });
        g_set_owner = 0;
    }
    remove_file_hooks();
    g_by_files.store(false, std::memory_order_release);
    remove_ds_hooks();
    // Wait briefly for any game thread already inside a DirectStorage detour to exit cleanly.
    const ULONGLONG drain_start = GetTickCount64();
    while (g_in_hook.load(std::memory_order_acquire) > 0 &&
           GetTickCount64() - drain_start < 500u) {
        std::this_thread::sleep_for(std::chrono::milliseconds(1));
    }
    g_early_opens.clear();
    g_early_active.store(false, std::memory_order_release);
    g_before_game.store(false, std::memory_order_release);
    clear_blank_slots();
    // Planned pools stay allocated for the process lifetime: a game thread may still be
    // inside a detour that read a vtable slot just before the hooks were restored.
}

void drain_logs(std::vector<std::string>& out) {
    std::lock_guard<std::mutex> lock(g_log_mx);
    constexpr std::size_t kMaxPerTick = 24;
    for (std::size_t i = 0; i < kMaxPerTick && !g_log_lines.empty(); ++i) {
        out.push_back(std::move(g_log_lines.front()));
        g_log_lines.pop_front();
    }
}

}  // namespace vise_textures
