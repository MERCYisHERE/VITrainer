#include <windows.h>
#include <cstdint>

namespace {
uint32_t version = 0x001e00u;
int registered = 0;
int notifications = 0;
}

extern "C" {
__declspec(dllexport) void scriptRegister(HMODULE, void (*)()) { ++registered; }
__declspec(dllexport) void scriptUnregister(HMODULE) { --registered; }
__declspec(dllexport) void scriptWait(DWORD) {}
__declspec(dllexport) void nativeInit(uint64_t) {}
__declspec(dllexport) void nativePush64(uint64_t) {}
__declspec(dllexport) uint64_t* nativeCall() { return nullptr; }
__declspec(dllexport) uint32_t getHookVersion() { return version; }
__declspec(dllexport) void logLine(const char*) { ++notifications; }

__declspec(dllexport) void setVersion(uint32_t value) { version = value; }
__declspec(dllexport) int registrations() { return registered; }
__declspec(dllexport) int onLoads() { return notifications; }
}
