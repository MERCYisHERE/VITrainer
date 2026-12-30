#include "native_file_bridge.hpp"

#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <future>

namespace {
int failures = 0;
void check(bool ok, const char* message) {
    if (!ok) { std::fprintf(stderr, "FAIL: %s\n", message); ++failures; }
}
std::atomic<unsigned> calls{0};
const vise_textures::PoolFileView* view(const wchar_t*) noexcept {
    ++calls;
    return nullptr;
}
void** nt_read_slot() {
    auto* base = reinterpret_cast<unsigned char*>(GetModuleHandleW(L"kernelbase.dll"));
    const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(base);
    const auto* nt = reinterpret_cast<const IMAGE_NT_HEADERS*>(base + dos->e_lfanew);
    const auto rva = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT].VirtualAddress;
    const auto* lib = reinterpret_cast<const IMAGE_IMPORT_DESCRIPTOR*>(base + rva);
    for (; lib->Name; ++lib) {
        if (!lib->OriginalFirstThunk) continue;
        const auto* name = reinterpret_cast<const IMAGE_THUNK_DATA*>(base + lib->OriginalFirstThunk);
        auto* slot = reinterpret_cast<IMAGE_THUNK_DATA*>(base + lib->FirstThunk);
        for (; name->u1.AddressOfData; ++name, ++slot) {
            if (IMAGE_SNAP_BY_ORDINAL(name->u1.Ordinal)) continue;
            const auto* entry = reinterpret_cast<const IMAGE_IMPORT_BY_NAME*>(base + name->u1.AddressOfData);
            if (std::strcmp(reinterpret_cast<const char*>(entry->Name), "NtReadFile") == 0)
                return reinterpret_cast<void**>(&slot->u1.Function);
        }
    }
    return nullptr;
}
}

int main(int argc, char** argv) {
    if (argc != 3) return 1;
    const auto root = std::filesystem::path(argv[2]) / std::to_string(GetCurrentProcessId());
    std::filesystem::create_directories(root);
    const auto pool = root / "test.ttpf";
    { std::ofstream out(pool, std::ios::binary); out << "RDS5test"; }
    const auto runner_path = root / "darner_native.dll";
    std::filesystem::copy_file(std::filesystem::path(argv[1]), runner_path);
    const HMODULE runner = LoadLibraryW(runner_path.c_str());
    if (!runner) return 1;
    using Open = HANDLE (*)(const wchar_t*, DWORD);
    using Read = BOOL (*)(HANDLE, std::uint64_t, void*, DWORD, DWORD*);
    using Close = BOOL (*)(HANDLE);
    const auto open = reinterpret_cast<Open>(GetProcAddress(runner, "runner_open"));
    const auto read = reinterpret_cast<Read>(GetProcAddress(runner, "runner_read"));
    const auto close = reinterpret_cast<Close>(GetProcAddress(runner, "runner_close"));
    if (!open || !read || !close) return 1;
    // Windows' xinput1_4.dll is loaded before the proxy of the same name.
    const HMODULE windows = LoadLibraryExW(L"xinput1_4.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    std::filesystem::copy_file(std::filesystem::path(argv[1]), root / "xinput1_4.dll");
    const HMODULE proxy = LoadLibraryW((root / "xinput1_4.dll").c_str());
    if (!windows || !proxy || windows == proxy) return 1;
    check(vise_textures::find_native_file_bridge(root) != nullptr, "the proxy is found behind Windows' xinput1_4.dll");
    FreeLibrary(proxy);
    FreeLibrary(windows);
    void** slot = nt_read_slot();
    if (!slot) return 1;
    void* original = *slot;
    MEMORY_BASIC_INFORMATION before{}, after{};
    VirtualQuery(slot, &before, sizeof(before));
    std::filesystem::create_directories(root / "plugins");
    std::filesystem::create_directories(root / "mods/textures/nested");
    { std::ofstream out(root / "plugins/vise-textures.asi"); out << "fixture"; }
    vise_textures::prepare_native_file_bridge_for_proxy(runner);
    check(vise_native_file_bridge() == nullptr && *slot == original,
          "empty texture installs do not opt out of the native cache or hook file reads");
    std::filesystem::create_directories(root / "mods" / "textures" / ".disabled");
    { std::ofstream out(root / "mods" / "textures" / ".disabled" / "foo.dgtex"); out << "fixture"; }
    vise_textures::prepare_native_file_bridge_for_proxy(runner);
    check(vise_native_file_bridge() == nullptr && *slot == original,
          ".disabled/foo.dgtex does not trigger has_textures()");
    { std::ofstream out(root / "mods/textures/nested/test.dgtex"); out << "fixture"; }
    vise_textures::prepare_native_file_bridge_for_proxy(runner);
    const auto* bridge = vise_native_file_bridge();
    check(bridge != nullptr, "bridge installed synchronously before runner cache check");
    if (!bridge) return 1;
    check(*slot != original, "Darner sees a changed kernelbase NtReadFile IAT slot");
    VirtualQuery(slot, &after, sizeof(after));
    check(before.Protect == after.Protect, "IAT protection restored");
    check(after.Protect != PAGE_EXECUTE_READWRITE, "no RWX IAT page");
    std::promise<void> entered;
    auto opened = std::async(std::launch::async, [&] {
        entered.set_value();
        return open(pool.c_str(), 0);
    });
    entered.get_future().wait();
    check(opened.wait_for(std::chrono::milliseconds(80)) == std::future_status::timeout,
          "first pool open waits for plugin staging instead of caching a stock header");
    check(bridge->bind(&view, nullptr), "publish callback outside loader lock");
    const HANDLE file = opened.get();
    check(file != INVALID_HANDLE_VALUE && calls == 1u, "held open reaches published view");
    char data[8]{};
    DWORD got = 0;
    check(read(file, 0, data, sizeof(data), &got) && got == sizeof(data) &&
          std::memcmp(data, "RDS5test", sizeof(data)) == 0, "NtReadFile forwarding preserves file reads");
    close(file);
    bridge->remove();
    check(bridge->idle(), "callbacks drained on removal");
    check(bridge->bind(nullptr, nullptr), "empty texture install releases pool opens");
    const HANDLE empty = open(pool.c_str(), 0);
    check(empty != INVALID_HANDLE_VALUE, "empty view passes through");
    close(empty);
    bridge->remove();
    FreeLibrary(runner);
    std::filesystem::remove_all(root);
    return failures ? 1 : 0;
}
