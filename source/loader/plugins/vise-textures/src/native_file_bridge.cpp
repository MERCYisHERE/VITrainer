#include "native_file_bridge.hpp"

#include <atomic>
#include <cstring>
#include <string>
#include <winternl.h>

namespace vise_textures {
namespace {
using NtRead = NTSTATUS (NTAPI*)(HANDLE, HANDLE, PIO_APC_ROUTINE, PVOID,
                                PIO_STATUS_BLOCK, PVOID, ULONG, PLARGE_INTEGER, PULONG);
std::atomic<NtRead> g_read{nullptr};
std::atomic<runner_files::ViewOf> g_view{nullptr};
std::atomic<bool> g_bound{false};
std::atomic<bool> g_active{false};
std::atomic<bool> g_missed{false};
HMODULE g_runner = nullptr;

NTSTATUS NTAPI read_file(HANDLE file, HANDLE event, PIO_APC_ROUTINE apc, PVOID context,
                        PIO_STATUS_BLOCK status, PVOID buffer, ULONG length,
                        PLARGE_INTEGER offset, PULONG key) noexcept {
    return g_read.load(std::memory_order_acquire)(file, event, apc, context, status,
                                                buffer, length, offset, key);
}

// No function prologue is touched. Darner explicitly tests this IAT pointer,
// rather than bytes at ntdll!NtReadFile, before enabling its unpacked cache.
bool opt_in() noexcept {
    const HMODULE module = GetModuleHandleW(L"kernelbase.dll");
    if (!module) return false;
    auto* base = reinterpret_cast<unsigned char*>(module);
    const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(base);
    if (dos->e_magic != IMAGE_DOS_SIGNATURE) return false;
    const auto* nt = reinterpret_cast<const IMAGE_NT_HEADERS*>(base + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE) return false;
    const auto rva = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT].VirtualAddress;
    if (!rva) return false;
    const auto* lib = reinterpret_cast<const IMAGE_IMPORT_DESCRIPTOR*>(base + rva);
    for (; lib->Name; ++lib) {
        if (_stricmp(reinterpret_cast<const char*>(base + lib->Name), "ntdll.dll") != 0 ||
            !lib->OriginalFirstThunk) continue;
        const auto* name = reinterpret_cast<const IMAGE_THUNK_DATA*>(base + lib->OriginalFirstThunk);
        auto* slot = reinterpret_cast<IMAGE_THUNK_DATA*>(base + lib->FirstThunk);
        for (; name->u1.AddressOfData; ++name, ++slot) {
            if (IMAGE_SNAP_BY_ORDINAL(name->u1.Ordinal)) continue;
            const auto* entry = reinterpret_cast<const IMAGE_IMPORT_BY_NAME*>(base + name->u1.AddressOfData);
            if (std::strcmp(reinterpret_cast<const char*>(entry->Name), "NtReadFile") != 0) continue;
            auto** pointer = reinterpret_cast<void**>(&slot->u1.Function);
            HMODULE pinned = nullptr;
            if (!GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_PIN,
                                   reinterpret_cast<LPCWSTR>(&read_file), &pinned)) return false;
            g_read.store(reinterpret_cast<NtRead>(*pointer), std::memory_order_release);
            DWORD old = 0;
            if (!VirtualProtect(pointer, sizeof(*pointer), PAGE_READWRITE, &old)) return false;
            void* const expected = reinterpret_cast<void*>(g_read.load(std::memory_order_acquire));
            const bool replaced = InterlockedCompareExchangePointer(
                pointer, reinterpret_cast<void*>(&read_file), expected) == expected;
            DWORD ignored = 0;
            const bool restored = VirtualProtect(pointer, sizeof(*pointer), old, &ignored) != 0;
            // The forwarding target must remain mapped for the rest of the process,
            // including if a later mod chains through it or the plugin is reloaded.
            return replaced && restored;
        }
    }
    return false;
}

const PoolFileView* view_of(const wchar_t* path) noexcept {
    // Never wait in DllMain. This is called later by the native file reader.
    // A disabled/missing plugin cannot hang startup indefinitely.
    const ULONGLONG since = GetTickCount64();
    while (!g_bound.load(std::memory_order_acquire)) {
        if (GetTickCount64() - since >= 30000u) {
            g_missed.store(true, std::memory_order_release);
            return nullptr;
        }
        Sleep(1);
    }
    const auto view = g_view.load(std::memory_order_acquire);
    return view ? view(path) : nullptr;
}

bool bind(runner_files::ViewOf view, runner_files::Log log) noexcept {
    try {
        if (g_missed.load(std::memory_order_acquire)) return false;
        if (!runner_files::install(g_runner, &view_of, log).empty()) return false;
        g_view.store(view, std::memory_order_release);
        g_bound.store(true, std::memory_order_release);
        return true;
    } catch (...) { return false; }
}

void remove() noexcept {
    g_view.store(nullptr, std::memory_order_release);
    g_bound.store(true, std::memory_order_release);
    runner_files::remove();
}
const NativeFileBridge g_api{&bind, &remove, &runner_files::idle};

bool has_textures(const std::wstring& directory, unsigned depth = 0) {
    if (depth > 32u) return false;
    WIN32_FIND_DATAW entry{};
    const HANDLE search = FindFirstFileW((directory + L"\\*").c_str(), &entry);
    if (search == INVALID_HANDLE_VALUE) return false;
    struct CloseSearch {
        HANDLE handle;
        ~CloseSearch() { FindClose(handle); }
    } close{search};
    do {
        if (entry.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) continue;
        const std::wstring name(entry.cFileName);
        if (entry.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) {
            // `.disabled`, `.hidden`, and any other dot directory is inactive, same as the texture scan.
            if (name.empty() || name.front() == L'.') continue;
            if (has_textures(directory + L"\\" + name, depth + 1u)) return true;
        } else if (name.size() >= 6u && _wcsicmp(name.c_str() + name.size() - 6u, L".dgtex") == 0) {
            return true;
        }
    } while (FindNextFileW(search, &entry));
    return false;
}
}

void prepare_native_file_bridge(HMODULE runner) noexcept {
    if (!runner || g_active.load(std::memory_order_acquire)) return;
    try {
        g_runner = runner;
        if (!runner_files::install(runner, &view_of, nullptr).empty()) return;
        if (!opt_in()) {
            runner_files::remove();
            return;
        }
        g_active.store(true, std::memory_order_release);
    } catch (...) {}
}

void prepare_native_file_bridge_for_proxy(HMODULE proxy) noexcept {
    // Only opt in when texture delivery is installed. Do no staging or waiting
    // under loader lock; the runner's first pool open meets the bridge instead.
    try {
        HMODULE runner = GetModuleHandleW(L"darner_native.dll");
        if (!runner) runner = GetModuleHandleW(L"suspect_native.dll");
        if (!runner) return;
        wchar_t path[32768]{};
        const DWORD size = GetModuleFileNameW(proxy, path, static_cast<DWORD>(std::size(path)));
        if (!size || size >= std::size(path)) return;
        std::wstring root(path, size);
        const auto slash = root.find_last_of(L"\\/");
        if (slash == std::wstring::npos) return;
        root.resize(slash + 1u);
        const auto directory = GetFileAttributesW((root + L"mods\\textures").c_str());
        const auto plugin = GetFileAttributesW((root + L"plugins\\vise-textures.asi").c_str());
        if (directory == INVALID_FILE_ATTRIBUTES || !(directory & FILE_ATTRIBUTE_DIRECTORY) ||
            plugin == INVALID_FILE_ATTRIBUTES ||
            (plugin & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT)) ||
            !has_textures(root + L"mods\\textures")) return;
        prepare_native_file_bridge(runner);
    } catch (...) {}
}
}

extern "C" const vise_textures::NativeFileBridge* vise_native_file_bridge() noexcept {
    return vise_textures::g_active.load(std::memory_order_acquire) ? &vise_textures::g_api : nullptr;
}
