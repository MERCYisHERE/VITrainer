// Verifies the Kelvaroq script-hook contract: export name, invalid-info
// rejection, one-shot callback, and passing the hook folder to VISE Core.
#include <windows.h>

#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <string>

namespace {

struct KelvaroqTitleInfo {
    unsigned int struct_size;
    unsigned int version;
    void* image_base;
    unsigned long long image_size;
    const wchar_t* exe_path;
};

using TitleMappedFn = int(__cdecl*)(const KelvaroqTitleInfo*);

int fail(const char* message)
{
    std::fprintf(stderr, "FAIL: %s (error=%lu)\n", message, GetLastError());
    return 1;
}

bool copy_dll(const std::filesystem::path& from, const std::filesystem::path& to)
{
    std::error_code ec;
    std::filesystem::copy_file(from, to, std::filesystem::copy_options::overwrite_existing, ec);
    return !ec;
}

} // namespace

int wmain(int argc, wchar_t** argv)
{
    if (argc != 3) {
        std::fprintf(stderr, "usage: kelvaroq_hook_tests <hook.dll> <fake_core.dll>\n");
        return 2;
    }

    const std::filesystem::path source_hook = std::filesystem::absolute(argv[1]);
    const std::filesystem::path source_core = std::filesystem::absolute(argv[2]);
    const auto temp = source_core.parent_path();
    const auto hook = temp / source_hook.filename();
    const auto mark = temp / L"fake_bootstrap_called.txt";
    std::filesystem::remove(mark);
    if (!copy_dll(source_hook, hook))
        return fail("copy hook beside fake core");

    HMODULE module = LoadLibraryW(hook.c_str());
    if (module == nullptr)
        return fail("LoadLibraryW(hook)");
    const auto callback = reinterpret_cast<TitleMappedFn>(
        reinterpret_cast<void*>(GetProcAddress(module, "kelvaroq_on_title_mapped")));
    if (callback == nullptr)
        return fail("missing kelvaroq_on_title_mapped export");

    KelvaroqTitleInfo info{};
    info.struct_size = 32;
    info.version = 1;
    info.image_base = reinterpret_cast<void*>(static_cast<std::uintptr_t>(0x140000000ull));
    info.image_size = 0x1000;
    info.exe_path = L"C:\\game\\game_scarlett_master.exe";

    if (callback(nullptr) == 0)
        return fail("null info must be refused");

    info.struct_size = 4;
    if (callback(&info) == 0)
        return fail("short info must be refused");
    info.struct_size = sizeof(info);
    info.version = 2;
    if (callback(&info) == 0 || std::filesystem::exists(mark))
        return fail("unsupported info must be refused before bootstrap");
    info.version = 1;
    if (callback(&info) != 0)
        return fail("valid title info must be accepted");

    std::ifstream in(mark, std::ios::binary);
    if (!in)
        return fail("fake core bootstrap was not called");
    std::wstring root;
    wchar_t buffer[1024]{};
    in.read(reinterpret_cast<char*>(buffer), sizeof(buffer) - sizeof(wchar_t));
    root.assign(buffer, static_cast<std::size_t>(in.gcount()) / sizeof(wchar_t));
    std::wstring expected = temp.wstring();
    if (!root.empty() && (root.back() == L'\\' || root.back() == L'/'))
        root.pop_back();
    while (!expected.empty() && (expected.back() == L'\\' || expected.back() == L'/'))
        expected.pop_back();
    if (_wcsicmp(root.c_str(), expected.c_str()) != 0) {
        std::fwprintf(stderr, L"FAIL: bootstrap root mismatch: got '%ls' expected '%ls'\n",
                      root.c_str(), expected.c_str());
        return 1;
    }

    // Callback must be one-shot: a second call is a harmless no-op.
    in.close();
    if (!std::filesystem::remove(mark) || callback(&info) != 0 || std::filesystem::exists(mark))
        return fail("second callback must be a no-op");

    FreeLibrary(module);
    std::printf("kelvaroq hook adapter: ok\n");
    return 0;
}
