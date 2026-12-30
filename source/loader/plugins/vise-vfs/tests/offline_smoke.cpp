#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <Windows.h>

#include <vise/offline_core.hpp>
#include <vise.hpp>
#include <vise_startup_vfs.h>

#include <cstdio>
#include <cstring>
#include <fstream>
#include <string>
#include <string_view>
#include <vector>

namespace {

struct SmokeLogState {
    int saw_scan = 0;
    int saw_stream_scan = 0;
    int saw_defer = 0;
    int saw_stream_defer = 0;
    int saw_unload = 0;
};

void smoke_log(void* ctx, vise_log_level_t /*level*/, vise_str_view_t message) noexcept {
    auto* st = static_cast<SmokeLogState*>(ctx);
    const std::string_view text = message.data ? vise::view(message) : std::string_view{};
    if (text.find("[vise-vfs] initial scan") != std::string_view::npos) {
        ++st->saw_scan;
    }
    if (text.find("[vise-vfs] initial stream scan") != std::string_view::npos) {
        ++st->saw_stream_scan;
    }
    if (text.find("[vise-vfs] deferring fiDevice hook") != std::string_view::npos ||
        text.find("[vise-vfs] standby: 0 loose overrides") != std::string_view::npos) {
        ++st->saw_defer;
    }
    if (text.find("[vise-vfs] deferring stream hook") != std::string_view::npos ||
        text.find("[vise-vfs] standby: 0 stream assets") != std::string_view::npos) {
        ++st->saw_stream_defer;
    }
    if (text.find("[vise-vfs] unloaded cleanly") != std::string_view::npos) {
        ++st->saw_unload;
    }
    if (!text.empty()) {
        std::fwrite(text.data(), 1, text.size(), stdout);
        std::fputc('\n', stdout);
    }
}

int fail(const char* reason) {
    std::fprintf(stderr, "vise_vfs_offline_smoke FAIL: %s\n", reason);
    return 1;
}

bool verify_pe_hygiene(const char* path, std::string& out_reason) {
    std::ifstream in(path, std::ios::binary | std::ios::ate);
    if (!in) {
        out_reason = "could not open PE file for hygiene inspection";
        return false;
    }
    const auto sz = in.tellg();
    if (sz < static_cast<std::streamoff>(sizeof(IMAGE_DOS_HEADER))) {
        out_reason = "PE file too small";
        return false;
    }
    std::vector<unsigned char> buf(static_cast<size_t>(sz));
    in.seekg(0);
    if (!in.read(reinterpret_cast<char*>(buf.data()), sz)) {
        out_reason = "failed reading PE bytes";
        return false;
    }
    IMAGE_DOS_HEADER dos{};
    std::memcpy(&dos, buf.data(), sizeof(dos));
    if (dos.e_magic != IMAGE_DOS_SIGNATURE || dos.e_lfanew <= 0 ||
        static_cast<size_t>(dos.e_lfanew) + sizeof(IMAGE_NT_HEADERS64) > buf.size()) {
        out_reason = "invalid DOS/NT header";
        return false;
    }
    IMAGE_NT_HEADERS64 nt{};
    std::memcpy(&nt, buf.data() + dos.e_lfanew, sizeof(nt));
    if (nt.Signature != IMAGE_NT_SIGNATURE ||
        nt.OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR64_MAGIC) {
        out_reason = "not a valid PE64 image";
        return false;
    }
    if (nt.OptionalHeader.CheckSum == 0u) {
        out_reason = "PE OptionalHeader CheckSum is 0 (expected /RELEASE checksum)";
        return false;
    }
    constexpr WORD kExpectedChars = IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE |
                                    IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA |
                                    IMAGE_DLLCHARACTERISTICS_NX_COMPAT;
    if ((nt.OptionalHeader.DllCharacteristics & kExpectedChars) != kExpectedChars) {
        out_reason = "missing DYNAMIC_BASE / HIGH_ENTROPY_VA / NX_COMPAT DllCharacteristics";
        return false;
    }
    if (nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE].Size == 0u) {
        out_reason = "missing VS_VERSION_INFO resource directory";
        return false;
    }

    const size_t sec_off = static_cast<size_t>(dos.e_lfanew) + offsetof(IMAGE_NT_HEADERS64, OptionalHeader) +
                           nt.FileHeader.SizeOfOptionalHeader;
    const size_t sec_count = nt.FileHeader.NumberOfSections;
    if (sec_off + sec_count * sizeof(IMAGE_SECTION_HEADER) > buf.size()) {
        out_reason = "section table truncated";
        return false;
    }
    std::vector<IMAGE_SECTION_HEADER> secs(sec_count);
    std::memcpy(secs.data(), buf.data() + sec_off, sec_count * sizeof(IMAGE_SECTION_HEADER));
    for (const auto& s : secs) {
        constexpr DWORD kRwx = IMAGE_SCN_MEM_WRITE | IMAGE_SCN_MEM_EXECUTE;
        if ((s.Characteristics & kRwx) == kRwx) {
            out_reason = "found simultaneous RWX PE section";
            return false;
        }
    }
    auto rva_to_off = [&](DWORD rva, size_t& out) -> bool {
        for (const auto& s : secs) {
            const DWORD span = s.Misc.VirtualSize > s.SizeOfRawData ? s.Misc.VirtualSize : s.SizeOfRawData;
            if (rva >= s.VirtualAddress && rva < s.VirtualAddress + span) {
                const size_t off = static_cast<size_t>(s.PointerToRawData) + (rva - s.VirtualAddress);
                if (off < buf.size()) {
                    out = off;
                    return true;
                }
            }
        }
        return false;
    };

    // Inspect import table: KERNEL32.dll (and Windows 8+ core synch API-set emitted by newer
    // MSVC static STL for WaitOnAddress/WakeByAddressAll) only, and no ReadProcessMemory.
    const auto& imp_dir = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    if (imp_dir.VirtualAddress != 0u && imp_dir.Size != 0u) {
        size_t imp_off = 0u;
        if (!rva_to_off(imp_dir.VirtualAddress, imp_off)) {
            out_reason = "could not resolve import directory RVA";
            return false;
        }
        for (; imp_off + sizeof(IMAGE_IMPORT_DESCRIPTOR) <= buf.size();
             imp_off += sizeof(IMAGE_IMPORT_DESCRIPTOR)) {
            IMAGE_IMPORT_DESCRIPTOR desc{};
            std::memcpy(&desc, buf.data() + imp_off, sizeof(desc));
            if (desc.Name == 0u && desc.OriginalFirstThunk == 0u && desc.FirstThunk == 0u) {
                break;
            }
            size_t dll_off = 0u;
            if (!rva_to_off(desc.Name, dll_off)) {
                out_reason = "could not resolve imported DLL name";
                return false;
            }
            std::string dll_name(reinterpret_cast<const char*>(buf.data() + dll_off));
            if (_stricmp(dll_name.c_str(), "KERNEL32.dll") != 0 &&
                _stricmp(dll_name.c_str(), "api-ms-win-core-synch-l1-2-0.dll") != 0) {
                out_reason = "unexpected non-KERNEL32 static import: " + dll_name;
                return false;
            }
            const DWORD thunk_rva = desc.OriginalFirstThunk ? desc.OriginalFirstThunk : desc.FirstThunk;
            size_t thunk_off = 0u;
            if (!rva_to_off(thunk_rva, thunk_off)) {
                out_reason = "could not resolve import thunk table";
                return false;
            }
            for (; thunk_off + sizeof(uint64_t) <= buf.size(); thunk_off += sizeof(uint64_t)) {
                uint64_t entry = 0u;
                std::memcpy(&entry, buf.data() + thunk_off, sizeof(entry));
                if (entry == 0u) {
                    break;
                }
                if ((entry & IMAGE_ORDINAL_FLAG64) != 0u) {
                    continue;
                }
                size_t name_off = 0u;
                if (rva_to_off(static_cast<DWORD>(entry & 0x7FFFFFFFull), name_off) &&
                    name_off + 2u < buf.size()) {
                    const char* fn_name = reinterpret_cast<const char*>(buf.data() + name_off + 2u);
                    if (std::string_view(fn_name) == "ReadProcessMemory") {
                        out_reason = "vise-vfs.asi must not import ReadProcessMemory (#480)";
                        return false;
                    }
                }
            }
        }
    }

    // Inspect CodeView debug directory (if present): PDB path must not leak a host drive path.
    const auto& dbg_dir = nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_DEBUG];
    if (dbg_dir.VirtualAddress != 0u && dbg_dir.Size >= sizeof(IMAGE_DEBUG_DIRECTORY)) {
        size_t dbg_off = 0u;
        if (rva_to_off(dbg_dir.VirtualAddress, dbg_off)) {
            const size_t count = dbg_dir.Size / sizeof(IMAGE_DEBUG_DIRECTORY);
            for (size_t i = 0u; i < count && dbg_off + (i + 1u) * sizeof(IMAGE_DEBUG_DIRECTORY) <= buf.size(); ++i) {
                IMAGE_DEBUG_DIRECTORY d{};
                std::memcpy(&d, buf.data() + dbg_off + i * sizeof(IMAGE_DEBUG_DIRECTORY), sizeof(d));
                if (d.Type == IMAGE_DEBUG_TYPE_CODEVIEW && d.SizeOfData > 24u &&
                    static_cast<size_t>(d.PointerToRawData) + d.SizeOfData <= buf.size()) {
                    const unsigned char* cv = buf.data() + d.PointerToRawData;
                    if (std::memcmp(cv, "RSDS", 4u) == 0) {
                        const std::string_view pdb(reinterpret_cast<const char*>(cv + 24u),
                                                   strnlen(reinterpret_cast<const char*>(cv + 24u), d.SizeOfData - 24u));
                        if (pdb.find(':') != std::string_view::npos || pdb.find('\\') != std::string_view::npos) {
                            out_reason = "CodeView PDB path leaks local path: " + std::string(pdb);
                            return false;
                        }
                    }
                }
            }
        }
    }
    return true;
}

} // namespace

int main(int argc, char** argv) {
    if (argc < 2 || argv[1] == nullptr || argv[1][0] == '\0') {
        return fail("missing path to vise-vfs.asi");
    }

    std::string hygiene_err;
    if (!verify_pe_hygiene(argv[1], hygiene_err)) {
        return fail(hygiene_err.c_str());
    }

    HMODULE mod = LoadLibraryA(argv[1]);
    if (mod == nullptr) {
        return fail("LoadLibraryA failed for vise-vfs.asi");
    }

    auto entry = reinterpret_cast<vise_plugin_entry_fn>(
        GetProcAddress(mod, "vise_plugin_init"));
    auto shutdown = reinterpret_cast<vise_plugin_shutdown_fn>(
        GetProcAddress(mod, "vise_plugin_shutdown"));
    if (entry == nullptr || shutdown == nullptr) {
        FreeLibrary(mod);
        return fail("missing vise_plugin_init or vise_plugin_shutdown export");
    }

    auto ready = reinterpret_cast<vise_vfs_filesystem_ready_fn>(
        GetProcAddress(mod, "vise_vfs_on_filesystem_ready_v1"));
    auto query = reinterpret_cast<vise_vfs_startup_query_fn>(
        GetProcAddress(mod, VISE_VFS_STARTUP_QUERY_V1));
    if (vise_vfs_discover_startup_v1(nullptr) != nullptr ||
        vise_vfs_discover_startup_v1(query) != ready) {
        FreeLibrary(mod);
        return fail("startup ABI discovery or legacy compatibility");
    }
    if (ready == nullptr || ready() != VISE_VFS_NO_RUNTIME) {
        FreeLibrary(mod);
        return fail("early notification before plugin startup");
    }

    SmokeLogState logs{};
    {
        vise::offline::Core core(&smoke_log, &logs, false);
        vise::offline::Core::Plugin session(core);

        if (session.start(entry, shutdown) != VISE_OK) {
            FreeLibrary(mod);
            return fail("plugin start returned non-OK status");
        }
        if (session.info() == nullptr || vise::view(session.info()->name) != "vise-vfs") {
            session.stop();
            FreeLibrary(mod);
            return fail("unexpected plugin metadata name");
        }

        const auto result = ready();
        if ((result != VISE_VFS_NO_OVERRIDES && result != VISE_VFS_UNAVAILABLE) ||
            ready() != result) {
            session.stop();
            FreeLibrary(mod);
            return fail("unexpected offline filesystem ready result");
        }

        for (int i = 0; i < 65; ++i) {
            if (core.dispatch(1.0 / 60.0) != VISE_OK) {
                session.stop();
                FreeLibrary(mod);
                return fail("core.dispatch failed during offline tick");
            }
            if (session.faulted()) {
                session.stop();
                FreeLibrary(mod);
                return fail("plugin faulted during offline tick");
            }
        }

        session.stop();
        if (ready() != VISE_VFS_NO_RUNTIME) {
            FreeLibrary(mod);
            return fail("notification after shutdown");
        }
    }

    FreeLibrary(mod);

    if (logs.saw_scan != 1) {
        return fail("expected initial scan log");
    }
    if (logs.saw_stream_scan != 1) {
        return fail("expected initial stream scan log");
    }
    if (logs.saw_defer != 1) {
        return fail("expected deferred hook log in offline host");
    }
    if (logs.saw_stream_defer != 1) {
        return fail("expected deferred stream hook log in offline host");
    }
    if (logs.saw_unload != 1) {
        return fail("expected clean shutdown log");
    }

    std::puts("vise_vfs_offline_smoke PASS");
    return 0;
}
