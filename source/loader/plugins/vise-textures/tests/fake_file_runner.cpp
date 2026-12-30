// The file calls of a runner that reads the texture pools itself. They go through this
// module's own imports, as the runner's do.
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <Windows.h>

#include <cstdint>

// This module's import slots.
extern "C" {
extern void* __imp_CreateFileW;
extern void* __imp_ReadFile;
extern void* __imp_CloseHandle;
}

namespace {

// Another mod that puts itself in front of these calls and calls on to what was there.
decltype(&CreateFileW) g_next_create = nullptr;
decltype(&ReadFile) g_next_read = nullptr;
decltype(&CloseHandle) g_next_close = nullptr;

HANDLE WINAPI other_create(LPCWSTR path, DWORD access, DWORD share, LPSECURITY_ATTRIBUTES security, DWORD disposition,
                           DWORD flags, HANDLE like) {
    return g_next_create(path, access, share, security, disposition, flags, like);
}
BOOL WINAPI other_read(HANDLE file, LPVOID out, DWORD bytes, LPDWORD done, LPOVERLAPPED place) {
    return g_next_read(file, out, bytes, done, place);
}
BOOL WINAPI other_close(HANDLE object) {
    return g_next_close(object);
}

// A third one, which asks Windows itself.
HANDLE WINAPI direct_create(LPCWSTR path, DWORD access, DWORD share, LPSECURITY_ATTRIBUTES security, DWORD disposition,
                            DWORD flags, HANDLE like) {
    static const auto create = reinterpret_cast<decltype(&CreateFileW)>(
        reinterpret_cast<void*>(GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "CreateFileW")));
    return create(path, access, share, security, disposition, flags, like);
}
BOOL WINAPI direct_read(HANDLE file, LPVOID out, DWORD bytes, LPDWORD done, LPOVERLAPPED place) {
    static const auto read = reinterpret_cast<decltype(&ReadFile)>(
        reinterpret_cast<void*>(GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "ReadFile")));
    return read(file, out, bytes, done, place);
}
BOOL WINAPI direct_close(HANDLE object) {
    static const auto close = reinterpret_cast<decltype(&CloseHandle)>(
        reinterpret_cast<void*>(GetProcAddress(GetModuleHandleW(L"kernel32.dll"), "CloseHandle")));
    return close(object);
}

void* swap_slot(void** slot, void* function) {
    DWORD protection = 0u;
    VirtualProtect(slot, sizeof(*slot), PAGE_READWRITE, &protection);
    void* const before = InterlockedExchangePointer(slot, function);
    VirtualProtect(slot, sizeof(*slot), protection, &protection);
    return before;
}

}  // namespace

// Import 0 is CreateFileW, 1 ReadFile and 2 CloseHandle.
extern "C" __declspec(dllexport) void* runner_set_import(int which, void* function) {
    void** const slots[] = {&__imp_CreateFileW, &__imp_ReadFile, &__imp_CloseHandle};
    void* const direct[] = {reinterpret_cast<void*>(&direct_create), reinterpret_cast<void*>(&direct_read),
                            reinterpret_cast<void*>(&direct_close)};
    return swap_slot(slots[which], function != nullptr ? function : direct[which]);
}

extern "C" __declspec(dllexport) void runner_other_mod(BOOL in) {
    if (in) {
        g_next_create = reinterpret_cast<decltype(g_next_create)>(
            swap_slot(&__imp_CreateFileW, reinterpret_cast<void*>(&other_create)));
        g_next_read =
            reinterpret_cast<decltype(g_next_read)>(swap_slot(&__imp_ReadFile, reinterpret_cast<void*>(&other_read)));
        g_next_close = reinterpret_cast<decltype(g_next_close)>(
            swap_slot(&__imp_CloseHandle, reinterpret_cast<void*>(&other_close)));
    } else {
        swap_slot(&__imp_CreateFileW, reinterpret_cast<void*>(g_next_create));
        swap_slot(&__imp_ReadFile, reinterpret_cast<void*>(g_next_read));
        swap_slot(&__imp_CloseHandle, reinterpret_cast<void*>(g_next_close));
    }
}

extern "C" __declspec(dllexport) HANDLE runner_open(const wchar_t* path, DWORD flags) {
    return CreateFileW(path, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr,
                       OPEN_EXISTING, flags, nullptr);
}

extern "C" __declspec(dllexport) BOOL runner_read(HANDLE file, std::uint64_t at, void* out, DWORD bytes,
                                                  DWORD* got) {
    OVERLAPPED place{};
    place.Offset = static_cast<DWORD>(at);
    place.OffsetHigh = static_cast<DWORD>(at >> 32u);
    return ReadFile(file, out, bytes, got, &place);
}

// For a file opened with FILE_FLAG_OVERLAPPED: waits at an event, as Tequila's native version does.
extern "C" __declspec(dllexport) BOOL runner_read_overlapped(HANDLE file, std::uint64_t at, void* out, DWORD bytes,
                                                             DWORD* got) {
    OVERLAPPED place{};
    place.Offset = static_cast<DWORD>(at);
    place.OffsetHigh = static_cast<DWORD>(at >> 32u);
    place.hEvent = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    BOOL ok = ReadFile(file, out, bytes, nullptr, &place);
    if (ok || GetLastError() == ERROR_IO_PENDING) {
        const bool in_time = WaitForSingleObject(place.hEvent, 5000u) == WAIT_OBJECT_0;
        if (!in_time) {
            CancelIoEx(file, &place);  // Windows writes to `place` and `out` until the read has ended
        }
        ok = GetOverlappedResult(file, &place, got, in_time ? FALSE : TRUE);
        if (!in_time) {
            ok = FALSE;
            SetLastError(WAIT_TIMEOUT);
        }
    }
    const DWORD error = GetLastError();
    CloseHandle(place.hEvent);
    SetLastError(error);
    return ok;
}

// Manual-reset event, already signaled, as a reused OVERLAPPED is.
extern "C" __declspec(dllexport) BOOL runner_read_overlapped_signaled(HANDLE file, std::uint64_t at, void* out,
                                                                       DWORD bytes, DWORD* got) {
    OVERLAPPED place{};
    place.Offset = static_cast<DWORD>(at);
    place.OffsetHigh = static_cast<DWORD>(at >> 32u);
    place.hEvent = CreateEventW(nullptr, TRUE, TRUE, nullptr);
    BOOL ok = ReadFile(file, out, bytes, nullptr, &place);
    if (ok || GetLastError() == ERROR_IO_PENDING) {
        const bool in_time = WaitForSingleObject(place.hEvent, 5000u) == WAIT_OBJECT_0;
        if (!in_time) {
            CancelIoEx(file, &place);
        }
        ok = GetOverlappedResult(file, &place, got, in_time ? FALSE : TRUE);
        if (!in_time) {
            ok = FALSE;
            SetLastError(WAIT_TIMEOUT);
        }
    }
    const DWORD error = GetLastError();
    CloseHandle(place.hEvent);
    SetLastError(error);
    return ok;
}

// The handle's own position, which a read with a place moves too.
extern "C" __declspec(dllexport) std::uint64_t runner_position(HANDLE file) {
    LARGE_INTEGER none{};
    LARGE_INTEGER position{};
    return SetFilePointerEx(file, none, &position, FILE_CURRENT) ? static_cast<std::uint64_t>(position.QuadPart) : ~0ull;
}

extern "C" __declspec(dllexport) BOOL runner_close(HANDLE file) {
    return CloseHandle(file);
}

// For a copy that stands in for VISE's proxy.
extern "C" __declspec(dllexport) const void* vise_native_file_bridge() noexcept {
    static const int bridge = 0;
    return &bridge;
}
