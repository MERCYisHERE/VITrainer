// install_save_blob_over_title_functions on a made-up title: nine functions
// that a runner replaces by jumps to its own code some time after VISE starts.
// (A test program of its own: save_blob installs once per process.)
#include <vise/save_blob.hpp>

#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <iterator>
#include <map>
#include <string>
#include <thread>

#ifndef WIN32_LEAN_AND_MEAN
#  define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#  define NOMINMAX
#endif
#include <windows.h>

using namespace vise::core;

namespace {

int g_failures = 0;

#define CHECK(expr)                                                                       \
    do {                                                                                  \
        if (!(expr)) {                                                                    \
            std::fprintf(stderr, "%s:%d: CHECK failed: %s\n", __FILE__, __LINE__, #expr); \
            ++g_failures;                                                                 \
        }                                                                                 \
    } while (0)

using HR = std::int32_t;
constexpr HR not_found = static_cast<HR>(0x80830008u);

// ---- The runner's side: a save is a map of blobs. No function gets an object.

struct Save {
    std::map<std::string, std::string> blobs;
};
struct Update {
    Save* save = nullptr;
    std::map<std::string, std::string> writes;
};
std::map<std::string, Save> g_saves;
int g_closed_providers = 0;
int g_closed_containers = 0;
int g_closed_updates = 0;
void* const g_provider = reinterpret_cast<void*>(static_cast<std::uintptr_t>(0xCAFE0001u));

void __stdcall runner_close_provider(void* provider)
{
    CHECK(provider == g_provider);
    ++g_closed_providers;
}

HR __stdcall runner_create_container(void* provider, const char* name, void** out)
{
    CHECK(provider == g_provider);
    *out = &g_saves[name];
    return 0;
}

void __stdcall runner_close_container(void*)
{
    ++g_closed_containers;
}

HR __stdcall runner_read_blobs(void* container, const char* const* names, std::uint32_t* count,
                               std::size_t size, std::uint8_t* out)
{
    auto& blobs = static_cast<Save*>(container)->blobs;
    const auto it = blobs.find(names[0]);
    if (*count != 1u || it == blobs.end())
        return not_found;
    if (size < 24u + it->second.size())
        return static_cast<HR>(0x8007007Au);
    std::memset(out, 0, 24u);
    std::uint8_t* const payload = out + 24u;
    std::memcpy(payload, it->second.data(), it->second.size());
    const auto bytes = static_cast<std::uint32_t>(it->second.size());
    std::memcpy(out + 8u, &bytes, sizeof(bytes));
    std::memcpy(out + 16u, &payload, sizeof(payload));
    return 0;
}

HR __stdcall runner_read_async(void* container, const char* const* names, std::uint32_t count,
                               void* block)
{
    CHECK(container != nullptr && count == 1u && std::strcmp(names[0], "Save Game Data") == 0);
    CHECK(block == &g_saves);
    return 0;
}

HR __stdcall runner_create_update(void* container, const char*, void** out)
{
    *out = new Update{static_cast<Save*>(container), {}};
    return 0;
}

void __stdcall runner_close_update(void* update)
{
    delete static_cast<Update*>(update);
    ++g_closed_updates;
}

HR __stdcall runner_write_blob(void* update, const char* blob, const std::uint8_t* data,
                               std::size_t size)
{
    static_cast<Update*>(update)->writes[blob] =
        std::string(reinterpret_cast<const char*>(data), size);
    return 0;
}

HR __stdcall runner_submit_async(void* update, void* block)
{
    CHECK(block == &g_saves);
    auto* const u = static_cast<Update*>(update);
    for (const auto& [name, data] : u->writes)
        u->save->blobs[name] = data;
    return 0;
}

void* const g_runner_functions[] = {
    reinterpret_cast<void*>(&runner_close_provider),
    reinterpret_cast<void*>(&runner_create_container),
    reinterpret_cast<void*>(&runner_close_container),
    reinterpret_cast<void*>(&runner_read_blobs),
    reinterpret_cast<void*>(&runner_read_async),
    reinterpret_cast<void*>(&runner_create_update),
    reinterpret_cast<void*>(&runner_close_update),
    reinterpret_cast<void*>(&runner_write_blob),
    reinterpret_cast<void*>(&runner_submit_async),
};
static_assert(std::size(g_runner_functions) == save_blob_title_function_count);

// ---- The title: one page of functions, and the runner's stubs in the next.

int runtime_loads = 0;
void* __stdcall shadow_load(const char*, void*, DWORD)
{
    ++runtime_loads;
    return g_provider;
}

void* __stdcall shadow_proc(void*, const char*)
{
    return nullptr;
}

struct Title {
    std::uint8_t* image = nullptr;
    // One call crosses an aligned 8-byte word, as some of the title's do.
    SaveBlobTitleFunctions rvas{0x400u, 0x500u, 0x604u, 0x700u, 0x805u,
                                0xA00u, 0xB03u, 0xC00u, 0xD00u};
    static constexpr std::uint32_t query_slot_rva = 0x0F00u;

    Title()
    {
        image = static_cast<std::uint8_t*>(
            VirtualAlloc(nullptr, 0x2000u, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE));
        if (image)
            std::memset(image, 0xCC, 0x1000u);
    }

    void write_stock_wrappers() const
    {
        static constexpr std::uint8_t prologue[8] = {
            0x48u, 0x83u, 0xECu, 0x28u, 0x48u, 0x89u, 0x5Cu, 0x24u};
        for (const auto rva : rvas)
            std::memcpy(image + rva, prologue, sizeof(prologue));
        std::memset(image + query_slot_rva, 0, sizeof(void*));
    }

    void set_query_slot(void* fn) const
    {
        auto* const slot = reinterpret_cast<void**>(image + query_slot_rva);
        InterlockedExchangePointer(slot, fn);
    }

    // A bound loader is a trap: probing it instead of the native wrappers
    // would find a runtime that the title never uses. Darner's restored
    // SizeOfImage leaves the same descriptor outside the image.
    void imports(bool truncated) const
    {
        auto& dos = *reinterpret_cast<IMAGE_DOS_HEADER*>(image);
        dos.e_magic = IMAGE_DOS_SIGNATURE;
        dos.e_lfanew = 0x80;
        auto& nt = *reinterpret_cast<IMAGE_NT_HEADERS64*>(image + 0x80u);
        nt.Signature = IMAGE_NT_SIGNATURE;
        nt.OptionalHeader.SizeOfImage = truncated ? 0x1800u : 0x2000u;
        auto& dir = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
        dir.VirtualAddress = 0x1800u;
        dir.Size = 2u * sizeof(IMAGE_IMPORT_DESCRIPTOR);
        auto& desc = *reinterpret_cast<IMAGE_IMPORT_DESCRIPTOR*>(image + 0x1800u);
        desc.OriginalFirstThunk = 0x1900u;
        desc.Name = 0x1A00u;
        desc.FirstThunk = 0x1940u;
        std::memcpy(image + 0x1A00u, "KERNEL32.dll", 13u);
        std::memcpy(image + 0x1A22u, "LoadLibraryExA", 15u);
        std::memcpy(image + 0x1A42u, "GetProcAddress", 15u);
        const std::uint64_t names[] = {0x1A20u, 0x1A40u};
        const std::uintptr_t slots[] = {reinterpret_cast<std::uintptr_t>(&shadow_load),
                                        reinterpret_cast<std::uintptr_t>(&shadow_proc)};
        std::memcpy(image + 0x1900u, names, sizeof(names));
        std::memcpy(image + 0x1940u, slots, sizeof(slots));
    }

    // As the runner does it: the opcode first, over the title's own bytes.
    void begin_to_replace(std::size_t index) const
    {
        *const_cast<volatile std::uint8_t*>(image + rvas[index]) = 0xE9u;
    }

    void aim(std::size_t index, const std::uint8_t* to) const
    {
        std::uint8_t* const at = image + rvas[index];
        const auto displacement = static_cast<std::int32_t>(to - (at + 5u));
        std::memcpy(at + 1u, &displacement, sizeof(displacement));
        FlushInstructionCache(GetCurrentProcess(), image, 0x2000u);
    }

    void replace(std::size_t index) const
    {
        std::uint8_t* const stub = image + 0x1000u + index * 16u;
        const std::uint8_t jump_abs[6] = {0xFFu, 0x25u};
        std::memcpy(stub, jump_abs, sizeof(jump_abs));
        std::memcpy(stub + 6u, &g_runner_functions[index], sizeof(void*));
        begin_to_replace(index);
        aim(index, stub);
    }

    template <typename Fn>
    Fn at(std::size_t index) const
    {
        return reinterpret_cast<Fn>(image + rvas[index]);
    }
};

void load(const Title& title, const char* name)
{
    void* container = nullptr;
    CHECK(title.at<HR(__stdcall*)(void*, const char*, void**)>(1u)(g_provider, name, &container) == 0);
    const char* names[] = {"Save Game Data"};
    CHECK(title.at<HR(__stdcall*)(void*, const char* const*, std::uint32_t, void*)>(4u)(
              container, names, 1u, &g_saves) == 0);
    title.at<void(__stdcall*)(void*)>(2u)(container);
}

void save(const Title& title, const char* name)
{
    void* container = nullptr;
    void* update = nullptr;
    CHECK(title.at<HR(__stdcall*)(void*, const char*, void**)>(1u)(g_provider, name, &container) == 0);
    CHECK(title.at<HR(__stdcall*)(void*, const char*, void**)>(5u)(container, "Story", &update) == 0);
    const std::uint8_t data[] = {1u, 2u, 3u};
    CHECK(title.at<HR(__stdcall*)(void*, const char*, const std::uint8_t*, std::size_t)>(7u)(
              update, "Save Game Data", data, sizeof(data)) == 0);
    CHECK(title.at<HR(__stdcall*)(void*, void*)>(8u)(update, &g_saves) == 0);
    title.at<void(__stdcall*)(void*)>(6u)(update);
    title.at<void(__stdcall*)(void*)>(2u)(container);
}

struct Got {
    std::uint64_t generation = 0u;
    std::string data;
    bool present = false;
    bool known = false;
};

Got get(const char* name)
{
    Got got;
    CHECK(save_blob_current(name, got.generation, got.data, got.present, got.known) ==
          SaveBlobStatus::ok);
    return got;
}

// Waits until the installing thread has begun and ended a look at all the
// functions since the call: the first look that ends may have begun before it.
bool looked_at_everything()
{
    const std::uint64_t enough = save_blob_title_function_polls() + 2u;
    for (int i = 0; i < 3000 && save_blob_title_function_polls() < enough; ++i)
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    return save_blob_title_function_polls() >= enough;
}

void test_over_title_functions(std::string_view mode)
{
    const Title title;
    CHECK(title.image != nullptr);
    if (!title.image)
        return;
    const auto base = static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(title.image));

    void* const runner = GetModuleHandleW(nullptr);
    CHECK(install_save_blob_over_title_functions(base, title.rvas, nullptr, nullptr) != nullptr);
    title.imports(mode == "darner");
    // Check that this fixture really does reach the shadow loader in the
    // absence of any native evidence.
    CHECK(install_save_blob_1021(base, title.rvas, runner, nullptr, nullptr) != nullptr);
    CHECK(runtime_loads == (mode == "darner" ? 0 : 1));
    runtime_loads = 0;
    if (mode == "larpsandwich") {
        // Separately mapped host, with the first wrapper already replaced.
        title.replace(0u);
    }
    void* const service = mode == "larpsandwich" ? nullptr : runner;
    CHECK(install_save_blob_1021(base, title.rvas, runner, service, nullptr) == nullptr);
    CHECK(runtime_loads == 0);
    CHECK(install_save_blob_over_title_functions(base, title.rvas, runner, nullptr) != nullptr);

    // Nothing is touched until the runner has replaced all of them.
    for (std::size_t i = 0; i + 1u < title.rvas.size(); ++i)
        title.replace(i);
    CHECK(looked_at_everything());
    CHECK(!save_blob_installed());
    // The runner stops after the last jump's opcode: what follows is no
    // destination yet, however long it stays the same.
    const std::size_t last = title.rvas.size() - 1u;
    title.begin_to_replace(last);
    CHECK(looked_at_everything());
    CHECK(!save_blob_installed());
    CHECK(title.image[title.rvas[last] + 1u] == 0xCCu);
    // Nor is code that is not the runner's.
    title.aim(last, title.image + 0x900u);
    CHECK(looked_at_everything());
    CHECK(!save_blob_installed());
    title.replace(last);
    for (int i = 0; i < 1000 && !save_blob_installed(); ++i)
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    CHECK(save_blob_installed());
    if (!save_blob_installed())
        return;

    // A script's blob goes into the story save, and comes back from it.
    g_saves["SARC0001"].blobs["Save Game Data"] = "title";
    CHECK(!get("mod").present);
    load(title, "SARC0001");
    Got got = get("mod");
    CHECK(got.known && !got.present);
    CHECK(save_blob_set("mod", got.generation, "hello", 5u) == SaveBlobStatus::ok);
    const auto written_before = save_blob_story_write_count();
    save(title, "SARC0002");
    CHECK(save_blob_story_write_count() == written_before + 1u);
    CHECK(g_saves["SARC0002"].blobs["mod"] == "hello");
    CHECK(g_saves["SARC0002"].blobs["Save Game Data"] == std::string("\1\2\3"));
    load(title, "SARC0001");
    CHECK(!get("mod").present);
    load(title, "SARC0002");
    CHECK(get("mod").data == "hello");

    // The title's own read of one blob gets the runner's answer.
    std::uint8_t buffer[256]{};
    const char* names[] = {"Save Game Data"};
    std::uint32_t count = 1u;
    CHECK(title.at<HR(__stdcall*)(void*, const char* const*, std::uint32_t*, std::size_t,
                                  std::uint8_t*)>(3u)(&g_saves["SARC0002"], names, &count,
                                                      sizeof(buffer), buffer) == 0);
    CHECK(count == 1u && buffer[24] == 1u);

    // A name first asked for after the load is read late, through the runner.
    g_saves["SARC0002"].blobs["late"] = "found";
    CHECK(get("late").data == "found");

    // An empty payload is a payload: it comes back as one.
    got = get("mod");
    CHECK(save_blob_set("mod", got.generation, "", 0u) == SaveBlobStatus::ok);
    save(title, "SARC0003");
    CHECK(g_saves["SARC0003"].blobs.count("mod") == 1u);
    CHECK(g_saves["SARC0003"].blobs["mod"].empty());
    load(title, "SARC0001");
    CHECK(!get("mod").present);
    load(title, "SARC0003");
    got = get("mod");
    CHECK(got.known && got.present && got.data.empty());

    // So is the longest one, which is one byte shorter than the delete marker.
    const std::string longest(save_blob_max_bytes, 'x');
    CHECK(save_blob_set("mod", got.generation, longest.data(), longest.size()) ==
          SaveBlobStatus::ok);
    save(title, "SARC0003");
    load(title, "SARC0001");
    load(title, "SARC0003");
    got = get("mod");
    CHECK(got.known && got.present && got.data == longest);

    // A new game drops the blobs, and a save over the old slot marks them as
    // deleted there. A marked blob reads as none.
    (void)save_blob_state::reset_for_new_game();
    save(title, "SARC0002");
    CHECK(g_saves["SARC0002"].blobs["mod"].size() > save_blob_max_bytes);
    load(title, "SARC0002");
    got = get("mod");
    CHECK(got.known && !got.present);

    // Other containers are left alone.
    save(title, "PROFILE");
    CHECK(g_saves["PROFILE"].blobs.size() == 1u);

    title.at<void(__stdcall*)(void*)>(0u)(g_provider);
    CHECK(g_closed_providers == 1);
    CHECK(g_closed_updates == 5);
    CHECK(g_closed_containers >= 8);
}

// ---- LMB 0.9.1 path: stock 9 save wrappers + title's cached QueryApiImpl slot.

struct LmbRuntime {
    static constexpr std::size_t kSlotCloseProvider = 0x30u / 8u;
    static constexpr std::size_t kSlotCreateContainer = 0x80u / 8u;
    static constexpr std::size_t kSlotCloseContainer = 0x88u / 8u;
    static constexpr std::size_t kSlotReadBlobs = 0xA0u / 8u;
    static constexpr std::size_t kSlotReadAsync = 0xA8u / 8u;
    static constexpr std::size_t kSlotCreateUpdate = 0xB8u / 8u;
    static constexpr std::size_t kSlotCloseUpdate = 0xC0u / 8u;
    static constexpr std::size_t kSlotWriteBlob = 0xC8u / 8u;
    static constexpr std::size_t kSlotDeleteBlob = 0xD0u / 8u;
    static constexpr std::size_t kSlotSubmitAsync = 0xE0u / 8u;

    struct LmbUpdate {
        Save* save = nullptr;
        std::map<std::string, std::string> writes;
        std::map<std::string, bool> deletes;
    };

    void* vtable[32]{};
    void** obj_vtable = vtable;
    std::map<std::string, Save> saves;
    std::atomic<int> query_calls{0};
    int fail_first_queries = 0;
    int delete_calls = 0;
    int close_provider_calls = 0;
};

LmbRuntime* g_lmb = nullptr;

void __stdcall lmb_close_provider(void*, void* provider)
{
    CHECK(provider == g_provider);
    ++g_lmb->close_provider_calls;
}

HR __stdcall lmb_create_container(void*, void* provider, const char* name, void** out)
{
    CHECK(provider == g_provider);
    *out = &g_lmb->saves[name];
    return 0;
}

void __stdcall lmb_close_container(void*, void*) {}

HR __stdcall lmb_read_blobs(void*, void* container, const char* const* names, std::uint32_t* count,
                            std::size_t size, std::uint8_t* out)
{
    auto& blobs = static_cast<Save*>(container)->blobs;
    const auto it = blobs.find(names[0]);
    if (*count != 1u || it == blobs.end())
        return not_found;
    if (size < 24u + it->second.size())
        return static_cast<HR>(0x8007007Au);
    std::memset(out, 0, 24u);
    std::uint8_t* const payload = out + 24u;
    std::memcpy(payload, it->second.data(), it->second.size());
    const auto bytes = static_cast<std::uint32_t>(it->second.size());
    std::memcpy(out + 8u, &bytes, sizeof(bytes));
    std::memcpy(out + 16u, &payload, sizeof(payload));
    return 0;
}

HR __stdcall lmb_read_async(void*, void* container, const char* const* names, std::uint32_t count,
                            void*)
{
    CHECK(container != nullptr && count == 1u && std::strcmp(names[0], "Save Game Data") == 0);
    return 0;
}

HR __stdcall lmb_create_update(void*, void* container, const char*, void** out)
{
    *out = new LmbRuntime::LmbUpdate{static_cast<Save*>(container), {}, {}};
    return 0;
}

void __stdcall lmb_close_update(void*, void* update)
{
    delete static_cast<LmbRuntime::LmbUpdate*>(update);
}

HR __stdcall lmb_write_blob(void*, void* update, const char* blob, const std::uint8_t* data,
                            std::size_t size)
{
    auto* const u = static_cast<LmbRuntime::LmbUpdate*>(update);
    u->deletes.erase(blob);
    u->writes[blob] = std::string(reinterpret_cast<const char*>(data), size);
    return 0;
}

HR __stdcall lmb_delete_blob(void*, void* update, const char* blob)
{
    ++g_lmb->delete_calls;
    auto* const u = static_cast<LmbRuntime::LmbUpdate*>(update);
    u->writes.erase(blob);
    u->deletes[blob] = true;
    return 0;
}

HR __stdcall lmb_submit_async(void*, void* update, void*)
{
    auto* const u = static_cast<LmbRuntime::LmbUpdate*>(update);
    for (const auto& [name, data] : u->writes)
        u->save->blobs[name] = data;
    for (const auto& entry : u->deletes)
        u->save->blobs.erase(entry.first);
    return 0;
}

HR __stdcall lmb_query_api_impl(const GUID*, const GUID*, void** out)
{
    const int n = g_lmb->query_calls.fetch_add(1) + 1;
    if (n <= g_lmb->fail_first_queries)
        return static_cast<HR>(0x80004005u); // E_FAIL while runtime initializes
    *out = &g_lmb->obj_vtable;
    return 0;
}

void init_lmb_runtime(LmbRuntime& rt)
{
    rt.vtable[LmbRuntime::kSlotCloseProvider] = reinterpret_cast<void*>(&lmb_close_provider);
    rt.vtable[LmbRuntime::kSlotCreateContainer] = reinterpret_cast<void*>(&lmb_create_container);
    rt.vtable[LmbRuntime::kSlotCloseContainer] = reinterpret_cast<void*>(&lmb_close_container);
    rt.vtable[LmbRuntime::kSlotReadBlobs] = reinterpret_cast<void*>(&lmb_read_blobs);
    rt.vtable[LmbRuntime::kSlotReadAsync] = reinterpret_cast<void*>(&lmb_read_async);
    rt.vtable[LmbRuntime::kSlotCreateUpdate] = reinterpret_cast<void*>(&lmb_create_update);
    rt.vtable[LmbRuntime::kSlotCloseUpdate] = reinterpret_cast<void*>(&lmb_close_update);
    rt.vtable[LmbRuntime::kSlotWriteBlob] = reinterpret_cast<void*>(&lmb_write_blob);
    rt.vtable[LmbRuntime::kSlotDeleteBlob] = reinterpret_cast<void*>(&lmb_delete_blob);
    rt.vtable[LmbRuntime::kSlotSubmitAsync] = reinterpret_cast<void*>(&lmb_submit_async);
}

void test_lmb091_query_api_impl()
{
    const Title title;
    CHECK(title.image != nullptr);
    if (!title.image)
        return;
    title.write_stock_wrappers();
    title.imports(false);
    const auto base = static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(title.image));

    LmbRuntime rt{};
    init_lmb_runtime(rt);
    rt.fail_first_queries = 1; // verify retry once runtime finishes init
    g_lmb = &rt;

    // Shadow object (simulating system xgameruntime.dll) must stay untouched.
    LmbRuntime shadow{};
    init_lmb_runtime(shadow);

    // Main executable IS the title (larp.exe), no wrapper-patching service DLL.
    runtime_loads = 0;
    CHECK(install_save_blob_1021(base, title.rvas, title.image, nullptr, nullptr,
                                 Title::query_slot_rva) == nullptr);
    CHECK(runtime_loads == 0); // never probes the bound kernel32 trap import

    // Null, non-executable, and stock-title pointers in the slot are ignored.
    CHECK(looked_at_everything());
    CHECK(!save_blob_installed());
    static int non_exec_data = 0;
    title.set_query_slot(&non_exec_data);
    CHECK(looked_at_everything());
    CHECK(!save_blob_installed());
    title.set_query_slot(title.image + title.rvas[0]);
    CHECK(looked_at_everything());
    CHECK(!save_blob_installed());

    // Populate the slot with larp_runtime's QueryApiImpl.
    title.set_query_slot(reinterpret_cast<void*>(&lmb_query_api_impl));
    for (int i = 0; i < 1000 && !save_blob_installed(); ++i)
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    CHECK(save_blob_installed());
    CHECK(rt.query_calls.load() >= 2);
    CHECK(runtime_loads == 0);
    // Title's nine save wrapper bytes stay stock; shadow vtable stays untouched.
    for (const auto rva : title.rvas)
        CHECK(title.image[rva] == 0x48u);
    CHECK(shadow.vtable[LmbRuntime::kSlotReadAsync] == reinterpret_cast<void*>(&lmb_read_async));
    CHECK(rt.vtable[LmbRuntime::kSlotReadAsync] != reinterpret_cast<void*>(&lmb_read_async));
    if (!save_blob_installed()) {
        g_lmb = nullptr;
        return;
    }

    using CloseProviderFn = void(__stdcall*)(void*, void*);
    using CreateContainerFn = HR(__stdcall*)(void*, void*, const char*, void**);
    using CloseFn = void(__stdcall*)(void*, void*);
    using ReadAsyncFn = HR(__stdcall*)(void*, void*, const char* const*, std::uint32_t, void*);
    using CreateUpdateFn = HR(__stdcall*)(void*, void*, const char*, void**);
    using WriteBlobFn = HR(__stdcall*)(void*, void*, const char*, const std::uint8_t*, std::size_t);
    using SubmitAsyncFn = HR(__stdcall*)(void*, void*, void*);

    void* const obj = &rt.obj_vtable;
    auto close_p = reinterpret_cast<CloseProviderFn>(rt.vtable[LmbRuntime::kSlotCloseProvider]);
    auto create_c = reinterpret_cast<CreateContainerFn>(rt.vtable[LmbRuntime::kSlotCreateContainer]);
    auto close_c = reinterpret_cast<CloseFn>(rt.vtable[LmbRuntime::kSlotCloseContainer]);
    auto read_a = reinterpret_cast<ReadAsyncFn>(rt.vtable[LmbRuntime::kSlotReadAsync]);
    auto create_u = reinterpret_cast<CreateUpdateFn>(rt.vtable[LmbRuntime::kSlotCreateUpdate]);
    auto close_u = reinterpret_cast<CloseFn>(rt.vtable[LmbRuntime::kSlotCloseUpdate]);
    auto write_b = reinterpret_cast<WriteBlobFn>(rt.vtable[LmbRuntime::kSlotWriteBlob]);
    auto submit_a = reinterpret_cast<SubmitAsyncFn>(rt.vtable[LmbRuntime::kSlotSubmitAsync]);

    const auto do_load = [&](const char* name) {
        void* c = nullptr;
        CHECK(create_c(obj, g_provider, name, &c) == 0 && c != nullptr);
        const char* names[] = {"Save Game Data"};
        CHECK(read_a(obj, c, names, 1u, nullptr) == 0);
        close_c(obj, c);
    };
    const auto do_save = [&](const char* name) {
        void* c = nullptr;
        void* u = nullptr;
        CHECK(create_c(obj, g_provider, name, &c) == 0 && c != nullptr);
        CHECK(create_u(obj, c, "Story", &u) == 0 && u != nullptr);
        const std::uint8_t data[] = {4u, 5u, 6u};
        CHECK(write_b(obj, u, "Save Game Data", data, sizeof(data)) == 0);
        CHECK(submit_a(obj, u, nullptr) == 0);
        close_u(obj, u);
        close_c(obj, c);
    };

    rt.saves["SARC0001"].blobs["Save Game Data"] = "title";
    CHECK(!get("mod").present);
    do_load("SARC0001");
    Got got = get("mod");
    CHECK(got.known && !got.present);
    CHECK(save_blob_set("mod", got.generation, "lmb-data", 8u) == SaveBlobStatus::ok);
    const auto writes_before = save_blob_story_write_count();
    do_save("SARC0002");
    CHECK(save_blob_story_write_count() == writes_before + 1u);
    CHECK(rt.saves["SARC0002"].blobs["mod"] == "lmb-data");
    do_load("SARC0001");
    CHECK(!get("mod").present);
    do_load("SARC0002");
    CHECK(get("mod").data == "lmb-data");

    // Late read through the wrapped larp_runtime object.
    rt.saves["SARC0002"].blobs["late"] = "late-lmb";
    CHECK(get("late").data == "late-lmb");

    // New game drops blobs and the next save deletes through vtable slot_delete_blob.
    (void)save_blob_state::reset_for_new_game();
    do_save("SARC0002");
    CHECK(rt.delete_calls >= 1);
    CHECK(rt.saves["SARC0002"].blobs.count("mod") == 0u);
    do_load("SARC0002");
    got = get("mod");
    CHECK(got.known && !got.present);

    // Non-story container untouched.
    do_save("PROFILE");
    CHECK(rt.saves["PROFILE"].blobs.size() == 1u);
    close_p(obj, g_provider);
    CHECK(rt.close_provider_calls == 1);
    g_lmb = nullptr;
}

// A runner that patches the nine title wrappers (#508) must never be diverted
// into the QueryApiImpl path even if the title slot is populated.
void test_patched_wrapper_blocks_query_path()
{
    const Title title;
    CHECK(title.image != nullptr);
    if (!title.image)
        return;
    title.write_stock_wrappers();
    title.imports(false);
    const auto base = static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(title.image));

    LmbRuntime rt{};
    init_lmb_runtime(rt);
    g_lmb = &rt;

    // First wrapper starts with a jump AND query slot is already populated.
    title.begin_to_replace(0u);
    title.set_query_slot(reinterpret_cast<void*>(&lmb_query_api_impl));

    void* const runner = GetModuleHandleW(nullptr);
    CHECK(install_save_blob_over_title_functions(base, title.rvas, runner, nullptr,
                                                 Title::query_slot_rva) == nullptr);
    CHECK(looked_at_everything());
    CHECK(!save_blob_installed());
    CHECK(rt.query_calls.load() == 0);

    // Once all nine wrappers jump into `runner`, the #508 path installs cleanly.
    for (std::size_t i = 0; i < title.rvas.size(); ++i)
        title.replace(i);
    for (int i = 0; i < 1000 && !save_blob_installed(); ++i)
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    CHECK(save_blob_installed());
    CHECK(rt.query_calls.load() == 0);
    g_lmb = nullptr;
}

// Native runners are the host EXE. Their E9 lands in that same module (or a
// relay whose FF 25 does). That used to be rejected as "still inside the
// stock image".
#define VISE_SAVE_SITE(n)                                                                          \
    extern "C" __declspec(noinline) int vise_save_site_##n(int v)                                  \
    {                                                                                              \
        volatile int x = v + n;                                                                    \
        x = x * 3 + 1;                                                                             \
        x = x * 5 + n;                                                                             \
        return x;                                                                                  \
    }
VISE_SAVE_SITE(0)
VISE_SAVE_SITE(1)
VISE_SAVE_SITE(2)
VISE_SAVE_SITE(3)
VISE_SAVE_SITE(4)
VISE_SAVE_SITE(5)
VISE_SAVE_SITE(6)
VISE_SAVE_SITE(7)
VISE_SAVE_SITE(8)

void test_native_exe_hooks()
{
    HMODULE exe = GetModuleHandleW(nullptr);
    CHECK(exe != nullptr);
    const auto base = reinterpret_cast<std::uintptr_t>(exe);
    void* const sites[] = {
        reinterpret_cast<void*>(&vise_save_site_0), reinterpret_cast<void*>(&vise_save_site_1),
        reinterpret_cast<void*>(&vise_save_site_2), reinterpret_cast<void*>(&vise_save_site_3),
        reinterpret_cast<void*>(&vise_save_site_4), reinterpret_cast<void*>(&vise_save_site_5),
        reinterpret_cast<void*>(&vise_save_site_6), reinterpret_cast<void*>(&vise_save_site_7),
        reinterpret_cast<void*>(&vise_save_site_8),
    };
    SaveBlobTitleFunctions rvas{};
    for (std::size_t i = 0; i < rvas.size(); ++i) {
        const auto at = reinterpret_cast<std::uintptr_t>(sites[i]);
        CHECK(at > base);
        rvas[i] = static_cast<std::uint32_t>(at - base);
    }

    // One site jumps at a private page, not the runner. The rest are real.
    void* const alien = VirtualAlloc(nullptr, 0x1000u, MEM_RESERVE | MEM_COMMIT, PAGE_EXECUTE_READWRITE);
    CHECK(alien != nullptr);
    std::memset(alien, 0xC3, 0x100u);
    auto aim = [&](std::size_t index, const void* to) {
        auto* const at = static_cast<std::uint8_t*>(sites[index]);
        DWORD old = 0u;
        CHECK(VirtualProtect(at, 16u, PAGE_EXECUTE_READWRITE, &old) != 0);
        const auto displacement = static_cast<std::int32_t>(
            reinterpret_cast<const std::uint8_t*>(to) - (at + 5u));
        at[0] = 0xE9u;
        std::memcpy(at + 1u, &displacement, sizeof(displacement));
        DWORD ignored = 0u;
        CHECK(VirtualProtect(at, 16u, old, &ignored) != 0);
        FlushInstructionCache(GetCurrentProcess(), at, 16u);
    };
    for (std::size_t i = 0; i < rvas.size(); ++i)
        aim(i, i + 1u == rvas.size() ? alien : g_runner_functions[i]);

    CHECK(install_save_blob_over_title_functions(static_cast<std::uint64_t>(base), rvas, exe,
                                                 nullptr) == nullptr);
    CHECK(looked_at_everything());
    CHECK(!save_blob_installed());
    aim(rvas.size() - 1u, g_runner_functions[rvas.size() - 1u]);
    for (int i = 0; i < 1000 && !save_blob_installed(); ++i)
        std::this_thread::sleep_for(std::chrono::milliseconds(10));
    CHECK(save_blob_installed());
    if (alien)
        VirtualFree(alien, 0u, MEM_RELEASE);
}

} // namespace

int main(int argc, char** argv)
{
    const std::string_view mode = argc > 1 ? argv[1] : "darner";
    if (mode == "lmb091")
        test_lmb091_query_api_impl();
    else if (mode == "patched_wrapper_blocks_query")
        test_patched_wrapper_blocks_query_path();
    else if (mode == "native_exe")
        test_native_exe_hooks();
    else
        test_over_title_functions(mode);
    std::printf("[%s] over_title_functions (%.*s)\n", g_failures == 0 ? "PASS" : "FAIL",
                static_cast<int>(mode.size()), mode.data());
    return g_failures == 0 ? 0 : 1;
}
