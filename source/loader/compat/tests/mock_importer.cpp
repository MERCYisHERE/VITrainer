#include <vicehook/main.h>

BOOL WINAPI DllMain(HINSTANCE instance, DWORD reason, LPVOID)
{
    if (reason == DLL_PROCESS_ATTACH)
        scriptRegister(instance, [] {});
    else if (reason == DLL_PROCESS_DETACH)
        scriptUnregister(instance);
    return TRUE;
}

extern "C" __declspec(dllexport) void ViceHookOnLoad()
{
    logLine("loaded");
}
