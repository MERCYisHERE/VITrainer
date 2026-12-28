// A runner that reads the pools itself, end to end: the plugin starts before the game,
// and a stand-in runner module opens a pool, reads its table and its directory, and
// follows them to the textures the way such a runner does.
#include "runtime.hpp"

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <Windows.h>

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

namespace fs = std::filesystem;
using Bytes = std::vector<std::uint8_t>;

int g_failures = 0;

void check(bool ok, const char* what) {
    if (!ok) {
        ++g_failures;
        std::fprintf(stderr, "FAIL runner_files_tests: %s\n", what);
    }
}

template <typename T>
void put(Bytes& bytes, std::size_t at, T value) {
    std::memcpy(bytes.data() + at, &value, sizeof(value));
}

template <typename T>
T get(const Bytes& bytes, std::size_t at) {
    T value{};
    if (at + sizeof(value) <= bytes.size()) {
        std::memcpy(&value, bytes.data() + at, sizeof(value));
    }
    return value;
}

std::uint64_t chunk_word(std::uint64_t file_at, std::uint64_t virtual_at) {
    return (file_at / 256u) | ((virtual_at / 4096u) << 30u);
}

constexpr const char* kPool = "data\\ttdb\\vehicles\\ttdb_vehicles.ttpf";
constexpr std::uint64_t kFileSize = 0x20000u;
constexpr std::uint64_t kVirtualSize = 0x10000u;
constexpr std::uint32_t kTextures = 3u;
constexpr std::uint64_t kSizeWord = 0x0100000000000000ull | kVirtualSize;

// So many words that the longer table reaches into the directory's place at 0x100:
// 16 + 28 * 8 is 240, and three more words and the 16 bytes end at 280.
constexpr std::uint32_t kChunks = 28u;
constexpr std::uint64_t kDirectory = 0x100u;

Bytes stock_pool() {
    Bytes b(static_cast<std::size_t>(kFileSize));
    for (std::size_t i = 0; i < b.size(); ++i) {
        b[i] = static_cast<std::uint8_t>(i * 7u + (i >> 8u));
    }
    std::memcpy(b.data(), "RDS5", 4u);
    put<std::uint32_t>(b, 4u, kChunks);
    put<std::uint64_t>(b, 8u, kSizeWord);
    put<std::uint64_t>(b, 16u, chunk_word(kDirectory, 0u));
    for (std::uint32_t i = 1u; i + 1u < kChunks; ++i) {
        put<std::uint64_t>(b, 16u + i * 8u, chunk_word(0x1000u + (i - 1u) * 0x200u, 0x1000u));
    }
    put<std::uint64_t>(b, 16u + (kChunks - 1u) * 8u, chunk_word(kFileSize, kVirtualSize));
    std::memcpy(b.data() + kDirectory, "ETPF", 4u);
    put<std::uint32_t>(b, kDirectory + 4u, 634u);
    put<std::uint32_t>(b, kDirectory + 8u, kTextures);
    put<std::uint32_t>(b, kDirectory + 12u, 0x100u);
    for (std::uint32_t i = 0u; i < kTextures; ++i) {
        const std::size_t record = kDirectory + 16u + i * 16u;
        std::memset(b.data() + record, 0x22, 16u);
        put<std::uint32_t>(b, record + 8u, 1u + i);  // its first page
        put<std::uint64_t>(b, kDirectory + 16u + kTextures * 16u + i * 8u, 0x1000ull * (i + 1u));
    }
    return b;
}

void write(const fs::path& path, const Bytes& bytes) {
    fs::create_directories(path.parent_path());
    std::ofstream out(path, std::ios::binary);
    out.write(reinterpret_cast<const char*>(bytes.data()), static_cast<std::streamsize>(bytes.size()));
}

Bytes dgtex(std::uint32_t action, std::uint64_t key, std::uint8_t first, std::uint8_t second) {
    Bytes b(512u + 8192u);
    std::memcpy(b.data(), "DGTX", 4u);
    put<std::uint32_t>(b, 4u, 2u);
    put<std::uint32_t>(b, 8u, action);
    put<std::uint32_t>(b, 12u, 4096u);
    put<std::uint64_t>(b, 16u, key);
    std::memset(b.data() + 24u, 0x22, 16u);
    put<std::uint32_t>(b, 40u, 8192u);
    put<std::uint32_t>(b, 44u, 2u);
    put<std::uint32_t>(b, 48u, 4096u);
    put<std::uint32_t>(b, 52u, 4096u);
    put<std::uint16_t>(b, 176u, static_cast<std::uint16_t>(std::strlen(kPool)));
    std::memcpy(b.data() + 178u, kPool, std::strlen(kPool));
    std::memset(b.data() + 512u, first, 4096u);
    std::memset(b.data() + 512u + 4096u, second, 4096u);
    return b;
}

struct Runner {
    HANDLE (*open)(const wchar_t*, DWORD) = nullptr;
    BOOL (*read)(HANDLE, std::uint64_t, void*, DWORD, DWORD*) = nullptr;
    BOOL (*close)(HANDLE) = nullptr;
    std::uint64_t (*position)(HANDLE) = nullptr;
    void (*other_mod)(BOOL) = nullptr;
    void* (*set_import)(int, void*) = nullptr;  // nullptr: a function that asks Windows itself

    bool load(const char* path) {
        const HMODULE module = LoadLibraryA(path);
        if (module == nullptr) {
            return false;
        }
        const auto bind = [module](auto& function, const char* name) {
            const FARPROC proc = GetProcAddress(module, name);
            std::memcpy(&function, &proc, sizeof(function));
            return function != nullptr;
        };
        return bind(open, "runner_open") && bind(read, "runner_read") && bind(close, "runner_close") &&
               bind(position, "runner_position") && bind(other_mod, "runner_other_mod") &&
               bind(set_import, "runner_set_import");
    }

    Bytes bytes(HANDLE file, std::uint64_t at, std::size_t count) const {
        Bytes out(count, 0xEEu);
        DWORD got = 0u;
        if (!read(file, at, out.data(), static_cast<DWORD>(count), &got)) {
            got = 0u;
        }
        out.resize(got);
        return out;
    }
};

Bytes part(const Bytes& of, std::size_t at, std::size_t count) {
    return Bytes(of.begin() + static_cast<std::ptrdiff_t>(at), of.begin() + static_cast<std::ptrdiff_t>(at + count));
}

// The file place of a virtual one, by the table alone.
std::uint64_t place_of(const std::vector<std::uint64_t>& table, std::uint64_t virtual_at) {
    for (std::size_t i = table.size() - 1u; i-- > 0u;) {
        const std::uint64_t first = ((table[i] >> 30u) & 0x3FFFFFu) * 4096u;
        if (first <= virtual_at) {
            return (table[i] & 0x3FFFFFFu) * 256u + (virtual_at - first);
        }
    }
    return 0u;
}

std::string logged() {
    std::string all;
    std::vector<std::string> lines;
    for (int i = 0; i < 50; ++i) {
        lines.clear();
        vise_textures::drain_logs(lines);
        for (const std::string& line : lines) {
            all += line + "\n";
        }
    }
    return all;
}

void test_pool(const Runner& runner, const fs::path& pool, const Bytes& stock) {
    // With "\.\" in it, in other letters, and with other separators.
    std::wstring path = pool.wstring();
    path.replace(path.rfind(L"\\ttdb_"), 1u, L"/.\\");
    path.replace(path.rfind(L"ttpf"), 4u, L"TTPF");
    const HANDLE file = runner.open(path.c_str(), 0u);
    check(file != INVALID_HANDLE_VALUE, "the pool opens");

    // The first page, as a runner looks at any file, then the whole table.
    check(runner.bytes(file, 0u, 4096u).size() == 4096u, "the first page is whole");
    const Bytes head = runner.bytes(file, 0u, 16u);
    const auto words = get<std::uint32_t>(head, 4u);
    check(std::memcmp(head.data(), "RDS5", 4u) == 0 && words == kChunks + 4u, "the table is longer");
    check(get<std::uint64_t>(head, 8u) == ((kSizeWord & 0xFF00000000000000ull) | (kVirtualSize + 2u * 8192u)),
          "the size grows and the byte above it stays");
    const Bytes start = runner.bytes(file, 0u, 16u + words * 8u + 16u);
    check(part(start, start.size() - 16u, 16u) == part(stock, 16u + kChunks * 8u, 16u),
          "the 16 bytes behind the table are the stock ones");
    std::vector<std::uint64_t> table(words);
    std::memcpy(table.data(), start.data() + 16u, table.size() * 8u);
    check(place_of(table, 0u) == kDirectory, "the directory has not moved");

    // The directory, whose place the longer table reaches into.
    check(runner.bytes(file, kDirectory, 16u) == part(stock, kDirectory, 16u), "the directory's head is the stock one");
    const Bytes records = runner.bytes(file, kDirectory + 16u, kTextures * 16u);
    check(runner.bytes(file, kDirectory + 16u + kTextures * 16u, kTextures * 8u) ==
              part(stock, kDirectory + 16u + kTextures * 16u, kTextures * 8u),
          "the keys are the stock ones");
    check(part(records, 16u, 16u) == part(stock, kDirectory + 32u, 16u), "an unchanged texture keeps its record");

    // The new data, found through the record and the table.
    const std::uint8_t fill[2][2] = {{0xA1u, 0xA2u}, {0xC1u, 0xC2u}};
    const std::uint32_t replaced[2] = {0u, 2u};
    for (std::size_t i = 0; i < 2u; ++i) {
        const std::uint64_t va = (get<std::uint32_t>(records, replaced[i] * 16u + 8u) & 0x1FFFFFu) * 4096ull;
        check(va >= kVirtualSize, "a replaced texture stands behind the stock ones");
        const std::uint64_t at = place_of(table, va);
        check(runner.bytes(file, at, 4096u) == Bytes(4096u, fill[i][0]), "its first piece");
        check(runner.bytes(file, at + 4096u, 4096u) == Bytes(4096u, fill[i][1]), "its second piece");
        const Bytes across = runner.bytes(file, at + 4090u, 12u);
        check(across.size() == 12u && across[5] == fill[i][0] && across[6] == fill[i][1], "a read across both");
    }

    // Stock data on either side of the end, and the end of it all.
    check(runner.bytes(file, 0x3000u, 512u) == part(stock, 0x3000u, 512u), "stock textures are untouched");
    const Bytes end = runner.bytes(file, kFileSize - 100u, 200u);
    check(end.size() == 200u && part(end, 0u, 100u) == part(stock, kFileSize - 100u, 100u) &&
              part(end, 100u, 100u) == Bytes(100u, 0xA1u),
          "a read across the stock end has both");
    check(runner.bytes(file, kFileSize + 2u * 8192u - 10u, 100u).size() == 10u, "a read is cut at the new end");
    check(runner.bytes(file, kFileSize + 2u * 8192u, 16u).empty(), "nothing is behind the new end");
    std::uint8_t byte = 0u;
    DWORD got = 77u;
    check(!runner.read(file, kFileSize + 2u * 8192u, &byte, 1u, &got) && GetLastError() == ERROR_HANDLE_EOF &&
              got == 0u,
          "a read behind the new end fails with no bytes");

    // The handle's position follows, whichever part a read had.
    for (const std::uint64_t at : {std::uint64_t{0u}, kFileSize - 100u, kFileSize + 100u}) {
        check(runner.bytes(file, at, 200u).size() == 200u && runner.position(file) == at + 200u,
              "the position is behind the bytes read");
    }
    check(runner.close(file) != FALSE, "the pool closes");
}

void test_other_files(const Runner& runner, const fs::path& game, const Bytes& stock) {
    // The pack's pool of the same name is another one.
    const fs::path pack = game / "pack" / "data" / "ttdb" / "vehicles" / "ttdb_vehicles.ttpf";
    write(pack, stock);
    const fs::path other = game / "data" / "ttdb" / "vehicles" / "other.ttpf";
    write(other, stock);
    for (const fs::path& path : {pack, other}) {
        const HANDLE file = runner.open(path.c_str(), 0u);
        check(runner.bytes(file, 0u, 4096u) == part(stock, 0u, 4096u), "another file is as it is");
        check(runner.bytes(file, kFileSize - 4u, 100u).size() == 4u, "and ends where it ends");
        runner.close(file);
    }
}

}  // namespace

int main(int argc, char** argv) {
    if (argc != 3) {
        return 1;
    }
    const fs::path root = fs::absolute(fs::path(argv[1]) / std::to_string(GetCurrentProcessId()));
    const fs::path base = root / "runner" / "bin";
    const fs::path game = root / "game";
    const fs::path pool = game / "data" / "ttdb" / "vehicles" / "ttdb_vehicles.ttpf";
    std::error_code ec;
    fs::remove_all(root, ec);
    const Bytes stock = stock_pool();
    write(pool, stock);
    write(base / "mods" / "textures" / "a.dgtex", dgtex(1u, 0x1000u, 0xA1u, 0xA2u));
    write(base / "mods" / "textures" / "b.dgtex", dgtex(2u, 0x9000u, 0xB1u, 0xB2u));  // adds one
    write(base / "mods" / "textures" / "c.dgtex", dgtex(1u, 0x3000u, 0xC1u, 0xC2u));
    SetEnvironmentVariableW(L"VISE_GAME_DIR", game.c_str());

    Runner runner;
    if (!runner.load(argv[2])) {
        std::fprintf(stderr, "cannot load the stand-in runner\n");
        return 1;
    }
    // Reserved only: a runner like this has no DirectStorage to look at, and nothing may.
    constexpr std::size_t image_size = 0x0B06D000u;
    void* const image = VirtualAlloc(nullptr, image_size, MEM_RESERVE, PAGE_NOACCESS);
    if (image == nullptr) {
        return 1;
    }
    const vise_textures::TargetImage target{true, reinterpret_cast<std::uintptr_t>(image), image_size, 0x6AF783D4u,
                                            "1.0.2.1"};

    // Before the game, and once more as a plugin that VISE loads later.
    for (const bool early : {true, false}) {
        vise_textures::start(base, target, early);
        if (early) {
            vise_textures::start(base, target, false);  // the plugin's own, which keeps the early one
        }
        test_pool(runner, pool, stock);
        test_pool(runner, pool, stock);  // most likely with the same handle
        test_other_files(runner, game, stock);
        vise_textures::tick();
        vise_textures::stop();
        const std::string log = logged();
        check(log.find("this runner reads the texture pools itself") != std::string::npos, "the log says which way");
        check(log.find("1 file(s) add a texture") != std::string::npos, "the log says that adding does not work");
        check(log.find("it sees 2 replaced texture(s)") != std::string::npos, "the log names the pool");
        check(log.find("DirectStorage hook not active") == std::string::npos, "DirectStorage is left alone");

        const HANDLE file = runner.open(pool.c_str(), 0u);
        check(runner.bytes(file, 0u, 4096u) == part(stock, 0u, 4096u), "after stop() the runner sees the stock file");
        runner.close(file);
    }

    // Another mod comes in front, stays there over a restart, and goes after the next stop:
    // that leaves the plugin's own functions in the slots.
    const auto stock_seen = [&] {
        const HANDLE file = runner.open(pool.c_str(), 0u);
        check(runner.bytes(file, 0u, 4096u) == part(stock, 0u, 4096u), "stopped, with another mod about");
        runner.close(file);
    };
    vise_textures::start(base, target, false);
    runner.other_mod(TRUE);
    test_pool(runner, pool, stock);
    vise_textures::stop();
    stock_seen();
    vise_textures::start(base, target, false);
    test_pool(runner, pool, stock);
    vise_textures::stop();
    (void)logged();
    // A third mod in its place, which does not lead here: no claim that textures are replaced,
    // however often the plugin starts.
    for (const int which : {0, 1, 2}) {
        void* const others = runner.set_import(which, nullptr);
        for (int i = 0; i < 2; ++i) {
            vise_textures::start(base, target, false);
            stock_seen();
            vise_textures::stop();
            check(logged().find("this runner reads the texture pools itself") == std::string::npos,
                  "an unknown hook is not taken for one that leads here");
        }
        runner.set_import(which, others);
    }
    runner.other_mod(FALSE);
    stock_seen();
    for (int i = 0; i < 2; ++i) {
        vise_textures::start(base, target, false);
        test_pool(runner, pool, stock);
        vise_textures::stop();
        stock_seen();
    }

    VirtualFree(image, 0u, MEM_RELEASE);
    fs::remove_all(root, ec);
    if (g_failures == 0) {
        std::puts("runner_files_tests passed");
    }
    return g_failures == 0 ? 0 : 1;
}
