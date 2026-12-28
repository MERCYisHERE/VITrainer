#include "runtime.hpp"

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <Windows.h>

#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <string>
#include <thread>
#include <vector>

namespace {

int g_failures = 0;

void check(bool ok, const char* what) {
    if (!ok) {
        ++g_failures;
        std::fprintf(stderr, "FAIL runtime_regression_tests: %s\n", what);
    }
}

void write_u16(std::uint8_t* p, std::uint16_t v) { std::memcpy(p, &v, sizeof(v)); }
void write_u32(std::uint8_t* p, std::uint32_t v) { std::memcpy(p, &v, sizeof(v)); }
void write_u64(std::uint8_t* p, std::uint64_t v) { std::memcpy(p, &v, sizeof(v)); }

std::uint64_t chunk_word(std::uint64_t file_at, std::uint64_t virtual_at) {
    return (file_at / 256u) | ((virtual_at / 4096u) << 30u);
}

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
static_assert(sizeof(DsRequest) == 0x48);

struct DsQueueDesc {
    std::uint64_t source_type;
    std::uint16_t capacity;
    std::int8_t priority;
    const char* name;
    std::uint64_t unknown;
};

constexpr std::uint64_t kMemorySourceFlag = 1ull << 22;

struct FakeDsFile {
    std::wstring path;
};

struct FakeQueue {
    void** vtable;
    int id;
};

struct FakeFactory {
    void** vtable;
};

struct EnqueueRecord {
    int queue_id = 0;
    std::uint64_t options = 0;
    const void* source = nullptr;
    std::uint64_t offset = 0;
    std::uint32_t source_size = 0;
    std::uint32_t dest_size = 0;
    std::vector<std::uint8_t> copied_bytes;
};

std::vector<EnqueueRecord> g_enqueued;
std::atomic<int> g_get_factory_calls{0};
std::atomic<int> g_create_queue_calls{0};
std::atomic<int> g_vise_probe_queues{0};

void* g_factory_vtbl[16]{};
void* g_queue_vtbl_a[8]{};
void* g_queue_vtbl_b[8]{};

FakeFactory g_factory{g_factory_vtbl};
FakeQueue g_queue_a{g_queue_vtbl_a, 1};
FakeQueue g_queue_b{g_queue_vtbl_b, 2};
std::vector<std::unique_ptr<FakeDsFile>> g_opened_files;

void record_enqueue(int queue_id, const DsRequest* req) {
    if (req == nullptr) {
        return;
    }
    EnqueueRecord rec{};
    rec.queue_id = queue_id;
    rec.options = req->options;
    rec.source = req->source;
    rec.offset = req->offset;
    rec.source_size = req->source_size;
    rec.dest_size = req->destination_size;
    if ((req->options & kMemorySourceFlag) != 0u && req->source != nullptr && req->source_size > 0u) {
        const auto* bytes = static_cast<const std::uint8_t*>(req->source);
        rec.copied_bytes.assign(bytes, bytes + req->source_size);
        if (req->destination != nullptr && req->destination_size >= req->source_size) {
            std::memcpy(req->destination, bytes, req->source_size);
        }
    }
    g_enqueued.push_back(std::move(rec));
}

void fake_enqueue_a(void* q, const DsRequest* req) {
    auto* fq = static_cast<FakeQueue*>(q);
    record_enqueue(fq ? fq->id : 1, req);
}

void fake_enqueue_b(void* q, const DsRequest* req) {
    auto* fq = static_cast<FakeQueue*>(q);
    record_enqueue(fq ? fq->id : 2, req);
}

HRESULT fake_open_file(void*, const wchar_t* path, const GUID*, void** out) {
    if (out == nullptr || path == nullptr) {
        return E_INVALIDARG;
    }
    auto f = std::make_unique<FakeDsFile>();
    f->path = path;
    *out = f.get();
    g_opened_files.push_back(std::move(f));
    return S_OK;
}

HRESULT fake_create_queue(void*, const DsQueueDesc* desc, const GUID*, void** out) {
    if (out == nullptr || desc == nullptr) {
        return E_INVALIDARG;
    }
    ++g_create_queue_calls;
    if (desc->name != nullptr && std::strcmp(desc->name, "vise-textures") == 0) {
        ++g_vise_probe_queues;
    }
    // Return distinct queue vtables based on priority so multi-vtable hooking is exercised.
    *out = (desc->priority == 0) ? &g_queue_a : &g_queue_b;
    return S_OK;
}

HRESULT fake_get_factory(const GUID*, void** out) {
    ++g_get_factory_calls;
    if (out == nullptr) {
        return E_INVALIDARG;
    }
    *out = &g_factory;
    return S_OK;
}

struct PoolFixture {
    std::uint64_t file_size = 0x20000u;
    std::uint64_t virtual_size = 0x10000u;
    std::uint32_t chunk_count = 3u;
    std::uint64_t etpf = 0u;
    std::uint64_t stock_chunks[3]{};
};

void write_stock_pool_and_dgtex(const std::filesystem::path& game_root,
                                const std::filesystem::path& runner_root,
                                PoolFixture& fx) {
    namespace fs = std::filesystem;
    const fs::path pool_path = game_root / "data" / "ttdb" / "vehicles" / "ttdb_vehicles.ttpf";
    fs::create_directories(pool_path.parent_path());

    fx.stock_chunks[0] = chunk_word(0x1000u, 0x0000u);
    fx.stock_chunks[1] = chunk_word(0x8000u, 0x8000u);
    fx.stock_chunks[2] = chunk_word(fx.file_size, fx.virtual_size);
    fx.etpf = (24u + static_cast<std::uint64_t>(fx.chunk_count - 1u) * 8u + 255u) / 256u * 256u;

    std::vector<std::uint8_t> pool_bytes(static_cast<std::size_t>(fx.file_size), 0u);
    std::memcpy(pool_bytes.data(), "RDS5", 4);
    write_u32(pool_bytes.data() + 4, fx.chunk_count);
    write_u64(pool_bytes.data() + 8, fx.virtual_size);
    for (std::size_t i = 0; i < 3; ++i) {
        write_u64(pool_bytes.data() + 16u + i * 8u, fx.stock_chunks[i]);
    }
    std::memcpy(pool_bytes.data() + fx.etpf, "ETPF", 4);
    write_u32(pool_bytes.data() + fx.etpf + 4, 634u);
    write_u32(pool_bytes.data() + fx.etpf + 8, 2u);
    write_u32(pool_bytes.data() + fx.etpf + 12, 0x100u);
    std::memset(pool_bytes.data() + fx.etpf + 16, 0x22, 32u);
    write_u32(pool_bytes.data() + fx.etpf + 16 + 8, 0x00100000u);
    write_u32(pool_bytes.data() + fx.etpf + 32 + 8, 0x00110000u);
    write_u64(pool_bytes.data() + fx.etpf + 48, 0x1000ull);
    write_u64(pool_bytes.data() + fx.etpf + 56, 0x2000ull);
    {
        std::ofstream out(pool_path, std::ios::binary);
        out.write(reinterpret_cast<const char*>(pool_bytes.data()),
                  static_cast<std::streamsize>(pool_bytes.size()));
    }

    // Create a valid Replace .dgtex targeting key 0x1000 in data\ttdb\vehicles\ttdb_vehicles.ttpf.
    const std::string rel = "data\\ttdb\\vehicles\\ttdb_vehicles.ttpf";
    std::vector<std::uint8_t> dgtex(512u + 8192u, 0u);
    std::memcpy(dgtex.data(), "DGTX", 4);
    write_u32(dgtex.data() + 4, 2u);
    write_u32(dgtex.data() + 8, 1u);     // Replace
    write_u32(dgtex.data() + 12, 4096u); // align
    write_u64(dgtex.data() + 16, 0x1000ull);
    std::memset(dgtex.data() + 24, 0x22, 16u);
    write_u32(dgtex.data() + 40, 8192u);
    write_u32(dgtex.data() + 44, 2u);
    write_u32(dgtex.data() + 48, 4096u);
    write_u32(dgtex.data() + 52, 4096u);
    write_u16(dgtex.data() + 176, static_cast<std::uint16_t>(rel.size()));
    std::memcpy(dgtex.data() + 178, rel.data(), rel.size());
    std::memset(dgtex.data() + 512, 0xAB, 4096u);
    std::memset(dgtex.data() + 512 + 4096, 0xCD, 4096u);

    const fs::path dgtex_path = runner_root / "mods" / "textures" / "car_logo.dgtex";
    fs::create_directories(dgtex_path.parent_path());
    {
        std::ofstream out(dgtex_path, std::ios::binary);
        out.write(reinterpret_cast<const char*>(dgtex.data()),
                  static_cast<std::streamsize>(dgtex.size()));
    }
}

void write_pool_record(std::uint8_t* rec, void* file_obj, const PoolFixture& fx, std::uint64_t* stock_table) {
    std::memset(rec, 0, 48u);
    write_u64(rec + 0, reinterpret_cast<std::uint64_t>(file_obj));
    write_u64(rec + 8, fx.virtual_size);
    write_u64(rec + 32, reinterpret_cast<std::uint64_t>(stock_table));
    write_u32(rec + 40, fx.chunk_count);
}

int run_readonly_iat_test(const std::filesystem::path& base_root) {
    namespace fs = std::filesystem;
    const fs::path root = base_root / ("ro_" + std::to_string(GetCurrentProcessId()));
    const fs::path runner = root / "runner";
    const fs::path game = root / "game";
    std::error_code ec;
    fs::remove_all(root, ec);

    PoolFixture fx{};
    write_stock_pool_and_dgtex(game, runner, fx);
    SetEnvironmentVariableW(L"VISE_GAME_DIR", game.c_str());

    constexpr std::size_t image_size = 0x0B06D000u;
    constexpr std::size_t import_rva = 0x6793FB8u;
    const std::size_t page_off = import_rva & ~std::size_t{4095};
    HANDLE mapping = CreateFileMappingW(
        INVALID_HANDLE_VALUE, nullptr, PAGE_READWRITE | SEC_RESERVE,
        0, static_cast<DWORD>(image_size), nullptr);
    if (mapping == nullptr) {
        return 1;
    }
    auto* rw_view = static_cast<unsigned char*>(MapViewOfFile(mapping, FILE_MAP_WRITE, 0, 0, 0));
    if (rw_view == nullptr ||
        VirtualAlloc(rw_view + page_off, 4096u, MEM_COMMIT, PAGE_READWRITE) == nullptr) {
        if (rw_view) UnmapViewOfFile(rw_view);
        CloseHandle(mapping);
        return 1;
    }
    *reinterpret_cast<void**>(rw_view + import_rva) = reinterpret_cast<void*>(&fake_get_factory);
    UnmapViewOfFile(rw_view);

    auto* ro_view = static_cast<unsigned char*>(MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0));
    if (ro_view == nullptr) {
        CloseHandle(mapping);
        return 1;
    }
    auto* const iat_slot = reinterpret_cast<void* const*>(ro_view + import_rva);
    const vise_textures::TargetImage target{
        true, reinterpret_cast<std::uintptr_t>(ro_view), image_size, 0x6AF783D4u, "1.0.2.1"};

    vise_textures::start(runner, target, /*before_game=*/true);
    check(*iat_slot == reinterpret_cast<void*>(&fake_get_factory),
          "read-only IAT slot remains untouched");

    // Fallback direct factory probe must hook OpenFile + CreateQueue + Queue Enqueue without
    // patching the read-only IAT slot.
    const auto deadline = std::chrono::steady_clock::now() + std::chrono::seconds(5);
    while (std::chrono::steady_clock::now() < deadline &&
           g_factory_vtbl[4] == reinterpret_cast<void*>(&fake_open_file)) {
        std::this_thread::sleep_for(std::chrono::milliseconds(20));
    }
    check(g_factory_vtbl[4] != reinterpret_cast<void*>(&fake_open_file),
          "read-only IAT fallback hooked factory OpenFile");
    check(g_factory_vtbl[10] != reinterpret_cast<void*>(&fake_create_queue),
          "read-only IAT fallback hooked factory CreateQueue");
    check(g_queue_vtbl_a[3] != reinterpret_cast<void*>(&fake_enqueue_a),
          "read-only IAT fallback hooked queue Enqueue");

    vise_textures::stop();
    check(g_factory_vtbl[4] == reinterpret_cast<void*>(&fake_open_file),
          "read-only IAT fallback restored OpenFile on stop");
    check(g_factory_vtbl[10] == reinterpret_cast<void*>(&fake_create_queue),
          "read-only IAT fallback restored CreateQueue on stop");
    check(g_queue_vtbl_a[3] == reinterpret_cast<void*>(&fake_enqueue_a),
          "read-only IAT fallback restored Queue A Enqueue on stop");

    UnmapViewOfFile(ro_view);
    CloseHandle(mapping);
    fs::remove_all(root, ec);

    if (g_failures != 0) {
        std::fprintf(stderr, "vise_textures_readonly_iat_tests: %d failure(s)\n", g_failures);
        return 1;
    }
    std::puts("vise_textures_readonly_iat_tests PASS");
    return 0;
}

}  // namespace

int main(int argc, char** argv) {
    namespace fs = std::filesystem;
    if (argc < 2 || argc > 3) {
        return 1;
    }

    g_factory_vtbl[4] = reinterpret_cast<void*>(&fake_open_file);
    g_factory_vtbl[10] = reinterpret_cast<void*>(&fake_create_queue);
    g_queue_vtbl_a[3] = reinterpret_cast<void*>(&fake_enqueue_a);
    g_queue_vtbl_b[3] = reinterpret_cast<void*>(&fake_enqueue_b);

    if (argc == 3 && std::strcmp(argv[2], "--readonly-iat") == 0) {
        return run_readonly_iat_test(fs::path(argv[1]));
    }

    const fs::path root = fs::path(argv[1]) / std::to_string(GetCurrentProcessId());
    const fs::path runner = root / "runner";
    const fs::path game = root / "game";
    std::error_code ec;
    fs::remove_all(root, ec);

    PoolFixture fx{};
    write_stock_pool_and_dgtex(game, runner, fx);
    SetEnvironmentVariableW(L"VISE_GAME_DIR", game.c_str());

    constexpr std::size_t image_size = 0x0B06D000u;
    constexpr std::size_t import_rva = 0x6793FB8u;
    auto* image = static_cast<unsigned char*>(VirtualAlloc(nullptr, image_size, MEM_RESERVE, PAGE_NOACCESS));
    if (!image || !VirtualAlloc(image + (import_rva & ~std::size_t{4095}), 4096u, MEM_COMMIT, PAGE_READWRITE)) {
        return 1;
    }
    auto** const iat_slot = reinterpret_cast<void**>(image + import_rva);
    *iat_slot = reinterpret_cast<void*>(&fake_get_factory);

    const vise_textures::TargetImage target{
        true, reinterpret_cast<std::uintptr_t>(image), image_size, 0x6AF783D4u, "1.0.2.1"};

    // 1. Early start arms IAT hook immediately without blocking on full staging.
    const auto t_start = std::chrono::steady_clock::now();
    vise_textures::start(runner, target, /*before_game=*/true);
    const auto start_ms =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now() - t_start).count();
    check(start_ms < 2000, "early start returns promptly without blocking core_dll");
    check(*iat_slot != reinterpret_cast<void*>(&fake_get_factory),
          "early start synchronously armed DStorageGetFactory IAT hook");

    // Second start(before_game=false) from vise_plugin_init keeps the active early session.
    vise_textures::start(runner, target, /*before_game=*/false);

    // 2. Game makes its first DStorageGetFactory call through the IAT slot.
    using GetFactoryFn = HRESULT (*)(const GUID*, void**);
    void* factory_out = nullptr;
    const HRESULT hr_fac = reinterpret_cast<GetFactoryFn>(*iat_slot)(nullptr, &factory_out);
    check(SUCCEEDED(hr_fac) && factory_out == &g_factory, "first DStorageGetFactory returns real factory");
    check(*iat_slot == reinterpret_cast<void*>(&fake_get_factory),
          "IAT slot restored only after factory vtable hooks are installed");
    check(g_get_factory_calls.load() == 1, "no redundant DStorageGetFactory call made");
    check(g_vise_probe_queues.load() == 0, "early start creates zero dummy vise-textures queues");
    check(g_factory_vtbl[4] != reinterpret_cast<void*>(&fake_open_file), "factory OpenFile hooked");
    check(g_factory_vtbl[10] != reinterpret_cast<void*>(&fake_create_queue), "factory CreateQueue hooked");

    // 3. Game creates TWO queues with distinct vtables; both must have EnqueueRequest hooked.
    using CreateQueueFn = HRESULT (*)(void*, const DsQueueDesc*, const GUID*, void**);
    using OpenFileFn = HRESULT (*)(void*, const wchar_t*, const GUID*, void**);
    using EnqueueFn = void (*)(void*, const DsRequest*);

    void* q_a_ptr = nullptr;
    void* q_b_ptr = nullptr;
    const DsQueueDesc desc_a{0, 64, 0, "game_q_a", 1};
    const DsQueueDesc desc_b{0, 64, 1, "game_q_b", 1};
    auto create_q = reinterpret_cast<CreateQueueFn>(g_factory_vtbl[10]);
    check(SUCCEEDED(create_q(factory_out, &desc_a, nullptr, &q_a_ptr)) && q_a_ptr == &g_queue_a,
          "Queue A created");
    check(SUCCEEDED(create_q(factory_out, &desc_b, nullptr, &q_b_ptr)) && q_b_ptr == &g_queue_b,
          "Queue B created");
    check(g_queue_vtbl_a[3] != reinterpret_cast<void*>(&fake_enqueue_a), "Queue A Enqueue hooked");
    check(g_queue_vtbl_b[3] != reinterpret_cast<void*>(&fake_enqueue_b), "Queue B Enqueue hooked");

    // 4. Game opens the same .ttpf pool TWICE plus a mixed-case \Pack\ copy.
    auto open_file = reinterpret_cast<OpenFileFn>(g_factory_vtbl[4]);
    void* file_1 = nullptr;
    void* file_2 = nullptr;
    void* file_pack = nullptr;
    const std::wstring pool_wpath = (game / "data" / "ttdb" / "vehicles" / "ttdb_vehicles.ttpf").wstring();
    const std::wstring pack_wpath = (game / "Pack" / "data" / "ttdb" / "vehicles" / "ttdb_vehicles.ttpf").wstring();
    check(SUCCEEDED(open_file(factory_out, pool_wpath.c_str(), nullptr, &file_1)) && file_1 != nullptr,
          "first open of ttdb_vehicles.ttpf succeeds");
    check(SUCCEEDED(open_file(factory_out, pool_wpath.c_str(), nullptr, &file_2)) && file_2 != nullptr,
          "second open of ttdb_vehicles.ttpf succeeds");
    check(SUCCEEDED(open_file(factory_out, pack_wpath.c_str(), nullptr, &file_pack)) && file_pack != nullptr,
          "mixed-case Pack open succeeds");

    // 5. Place two game pool records in private RW memory, with record 2 STRADDLING a 1 MiB boundary!
    constexpr std::size_t kPoolMemBytes = 2u * (1u << 20);
    auto* pool_mem = static_cast<std::uint8_t*>(
        VirtualAlloc(nullptr, kPoolMemBytes, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE));
    check(pool_mem != nullptr, "allocated private pool-record test region");
    if (pool_mem != nullptr) {
        std::uint8_t* const rec1 = pool_mem + 0x200u;
        std::uint8_t* const rec2 = pool_mem + (1u << 20) - 24u;  // straddles 1 MiB scan window boundary!
        write_pool_record(rec1, file_1, fx, fx.stock_chunks);
        write_pool_record(rec2, file_2, fx, fx.stock_chunks);

        // Enqueue ETPF + past-EOF pixel reads on file_1 (Queue A) AND file_2 (Queue B), plus pack file!
        auto enq_a = reinterpret_cast<EnqueueFn>(g_queue_vtbl_a[3]);
        auto enq_b = reinterpret_cast<EnqueueFn>(g_queue_vtbl_b[3]);

        std::uint8_t etpf_buf[16]{};
        std::uint8_t pix_buf_1[4096]{};
        std::uint8_t pix_buf_2[4096]{};

        DsRequest r_etpf_1{};
        r_etpf_1.destination = etpf_buf;
        r_etpf_1.destination_size = 16u;
        r_etpf_1.source = file_1;
        r_etpf_1.offset = fx.etpf;
        r_etpf_1.source_size = 16u;
        enq_a(q_a_ptr, &r_etpf_1);

        DsRequest r_pix_1{};
        r_pix_1.destination = pix_buf_1;
        r_pix_1.destination_size = 4096u;
        r_pix_1.source = file_1;
        r_pix_1.offset = fx.file_size;  // past stock EOF!
        r_pix_1.source_size = 4096u;
        enq_a(q_a_ptr, &r_pix_1);

        DsRequest r_etpf_2 = r_etpf_1;
        r_etpf_2.source = file_2;
        enq_b(q_b_ptr, &r_etpf_2);

        DsRequest r_pix_2 = r_pix_1;
        r_pix_2.destination = pix_buf_2;
        r_pix_2.source = file_2;
        r_pix_2.offset = fx.file_size + 4096u;  // second 4 KiB piece past stock EOF!
        enq_b(q_b_ptr, &r_pix_2);

        // Mixed-case \Pack\ file must NOT be hijacked by the non-pack pool plan.
        DsRequest r_pack = r_etpf_1;
        r_pack.source = file_pack;
        enq_a(q_a_ptr, &r_pack);

        // Verify BOTH pool records (including the 1 MiB boundary straddler!) had their chunk tables swapped!
        std::uint32_t new_count_1 = 0u;
        std::uint32_t new_count_2 = 0u;
        std::memcpy(&new_count_1, rec1 + 40, 4u);
        std::memcpy(&new_count_2, rec2 + 40, 4u);
        check(new_count_1 == 5u, "pool record 1 chunk table swapped to 5 words");
        check(new_count_2 == 5u, "boundary-straddling pool record 2 chunk table swapped to 5 words");

        // Verify zero past-EOF file-source reads ever reached DirectStorage, and both handles got exact bytes!
        int past_eof_file_reads = 0;
        int pack_passthroughs = 0;
        for (const EnqueueRecord& rec : g_enqueued) {
            if ((rec.options & kMemorySourceFlag) == 0u && rec.offset >= fx.file_size) {
                ++past_eof_file_reads;
            }
            if ((rec.options & kMemorySourceFlag) == 0u && rec.source == file_pack) {
                ++pack_passthroughs;
            }
        }
        check(past_eof_file_reads == 0, "zero past-EOF file reads leaked to real DirectStorage across both handles/queues");
        check(pack_passthroughs == 1, "mixed-case Pack open passed through untouched");
        check(pix_buf_1[0] == 0xAB && pix_buf_1[4095] == 0xAB, "handle 1 on Queue A received replacement piece 0");
        check(pix_buf_2[0] == 0xCD && pix_buf_2[4095] == 0xCD, "handle 2 on Queue B received replacement piece 1");

        VirtualFree(pool_mem, 0, MEM_RELEASE);
    }

    // 6. Shutdown restores ALL vtable hooks and IAT slot cleanly.
    vise_textures::stop();
    check(*iat_slot == reinterpret_cast<void*>(&fake_get_factory), "IAT restored on stop");
    check(g_factory_vtbl[4] == reinterpret_cast<void*>(&fake_open_file), "OpenFile restored on stop");
    check(g_factory_vtbl[10] == reinterpret_cast<void*>(&fake_create_queue), "CreateQueue restored on stop");
    check(g_queue_vtbl_a[3] == reinterpret_cast<void*>(&fake_enqueue_a), "Queue A Enqueue restored on stop");
    check(g_queue_vtbl_b[3] == reinterpret_cast<void*>(&fake_enqueue_b), "Queue B Enqueue restored on stop");

    VirtualFree(image, 0, MEM_RELEASE);
    fs::remove_all(root, ec);

    if (g_failures != 0) {
        std::fprintf(stderr, "vise_textures_runtime_regression_tests: %d failure(s)\n", g_failures);
        return 1;
    }
    std::puts("vise_textures_runtime_regression_tests PASS");
    return 0;
}
