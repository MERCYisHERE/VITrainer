#include <vise/game_input_pad.hpp>

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <vector>

namespace {

int g_failures = 0;

#ifdef _WIN32

void check(bool cond, const char* expr, int line)
{
    if (!cond) {
        std::fprintf(stderr, "FAIL game_input_pad_tests line %d: %s\n", line, expr);
        ++g_failures;
    }
}

#define CHECK(expr) check((expr), #expr, __LINE__)

void dummy_target_a() {}
void dummy_target_b() {}

struct SyntheticPe {
    std::vector<uint8_t> buf;
    uint32_t cursor = 0x400u;

    SyntheticPe() : buf(0x4000u, 0u)
    {
        IMAGE_DOS_HEADER dos{};
        dos.e_magic = IMAGE_DOS_SIGNATURE;
        dos.e_lfanew = 0x80;
        std::memcpy(buf.data(), &dos, sizeof(dos));

        IMAGE_NT_HEADERS64 nt{};
        nt.Signature = IMAGE_NT_SIGNATURE;
        nt.OptionalHeader.Magic = IMAGE_NT_OPTIONAL_HDR64_MAGIC;
        nt.OptionalHeader.SizeOfImage = static_cast<DWORD>(buf.size());
        std::memcpy(buf.data() + 0x80, &nt, sizeof(nt));
    }

    uint32_t push_bytes(const void* data, size_t len)
    {
        const uint32_t rva = cursor;
        std::memcpy(buf.data() + rva, data, len);
        cursor = static_cast<uint32_t>((cursor + len + 7u) & ~7u);
        return rva;
    }

    uint32_t push_str(const char* s)
    {
        return push_bytes(s, std::strlen(s) + 1u);
    }

    uint32_t push_import_by_name(uint16_t hint, const char* name)
    {
        std::vector<uint8_t> raw(2u + std::strlen(name) + 1u, 0u);
        std::memcpy(raw.data(), &hint, 2u);
        std::memcpy(raw.data() + 2u, name, std::strlen(name) + 1u);
        return push_bytes(raw.data(), raw.size());
    }

    void set_import_dir(uint32_t rva, uint32_t size)
    {
        IMAGE_NT_HEADERS64 nt{};
        std::memcpy(&nt, buf.data() + 0x80, sizeof(nt));
        nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT].VirtualAddress = rva;
        nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT].Size = size;
        std::memcpy(buf.data() + 0x80, &nt, sizeof(nt));
    }

    uint64_t base() const noexcept
    {
        return static_cast<uint64_t>(reinterpret_cast<uintptr_t>(buf.data()));
    }
};

IMAGE_IMPORT_DESCRIPTOR make_desc(SyntheticPe& pe, const char* dll_name,
                                  const std::vector<uint64_t>& orig_thunks,
                                  const std::vector<uint64_t>& iat_thunks)
{
    std::vector<IMAGE_THUNK_DATA64> names(orig_thunks.size() + 1u);
    std::vector<IMAGE_THUNK_DATA64> slots(iat_thunks.size() + 1u);
    for (size_t i = 0; i < orig_thunks.size(); ++i) {
        names[i].u1.AddressOfData = orig_thunks[i];
        slots[i].u1.Function = iat_thunks[i];
    }
    IMAGE_IMPORT_DESCRIPTOR desc{};
    desc.Name = pe.push_str(dll_name);
    desc.OriginalFirstThunk = pe.push_bytes(names.data(), names.size() * sizeof(IMAGE_THUNK_DATA64));
    desc.FirstThunk = pe.push_bytes(slots.data(), slots.size() * sizeof(IMAGE_THUNK_DATA64));
    return desc;
}

void test_larp_hal_by_name_and_priority()
{
    const uint64_t fn_a = static_cast<uint64_t>(reinterpret_cast<uintptr_t>(&dummy_target_a));
    const uint64_t fn_b = static_cast<uint64_t>(reinterpret_cast<uintptr_t>(&dummy_target_b));

    // 1. Multiple larp_hal.dll descriptors: first has ordinal 1 (must be ignored for larp_hal)
    //    and another symbol; second has GameInputCreate by name with 2-byte Hint.
    {
        SyntheticPe pe;
        const uint32_t other_name = pe.push_import_by_name(0x0042u, "DStorageGetFactory");
        const uint32_t gi_name = pe.push_import_by_name(0x0000u, "GameInputCreate");
        std::vector<IMAGE_IMPORT_DESCRIPTOR> descs;
        descs.push_back(make_desc(pe, "larp_hal.dll",
                                  {IMAGE_ORDINAL_FLAG64 | 1ull, other_name}, {fn_a, fn_a}));
        descs.push_back(make_desc(pe, "larp_hal.dll", {gi_name}, {fn_b}));
        descs.emplace_back();
        const uint32_t dir_rva = pe.push_bytes(descs.data(), descs.size() * sizeof(IMAGE_IMPORT_DESCRIPTOR));
        pe.set_import_dir(dir_rva, static_cast<uint32_t>(descs.size() * sizeof(IMAGE_IMPORT_DESCRIPTOR)));

        void* const found = vise::core::game_input_detail::find_game_input_create(pe.base());
        CHECK(found == reinterpret_cast<void*>(&dummy_target_b));
    }

    // 2. GameInput.dll wins over an earlier larp_hal.dll descriptor.
    {
        SyntheticPe pe;
        const uint32_t gi_name = pe.push_import_by_name(0x0007u, "GameInputCreate");
        std::vector<IMAGE_IMPORT_DESCRIPTOR> descs;
        descs.push_back(make_desc(pe, "larp_hal.dll", {gi_name}, {fn_a}));
        descs.push_back(make_desc(pe, "GameInput.dll", {IMAGE_ORDINAL_FLAG64 | 1ull}, {fn_b}));
        descs.emplace_back();
        const uint32_t dir_rva = pe.push_bytes(descs.data(), descs.size() * sizeof(IMAGE_IMPORT_DESCRIPTOR));
        pe.set_import_dir(dir_rva, static_cast<uint32_t>(descs.size() * sizeof(IMAGE_IMPORT_DESCRIPTOR)));

        void* const found = vise::core::game_input_detail::find_game_input_create(pe.base());
        CHECK(found == reinterpret_cast<void*>(&dummy_target_b));
    }

    // 3. Reverse walk (larp-loader moves import directory to empty terminator).
    {
        SyntheticPe pe;
        const uint32_t gi_name = pe.push_import_by_name(0x0001u, "GameInputCreate");
        std::vector<IMAGE_IMPORT_DESCRIPTOR> descs;
        descs.push_back(make_desc(pe, "larp_hal.dll", {gi_name}, {fn_b}));
        descs.emplace_back();
        const uint32_t dir_rva = pe.push_bytes(descs.data(), descs.size() * sizeof(IMAGE_IMPORT_DESCRIPTOR));
        const uint32_t term_rva = dir_rva + static_cast<uint32_t>(sizeof(IMAGE_IMPORT_DESCRIPTOR));
        pe.set_import_dir(term_rva, sizeof(IMAGE_IMPORT_DESCRIPTOR));

        void* const found = vise::core::game_input_detail::find_game_input_create(pe.base());
        CHECK(found == reinterpret_cast<void*>(&dummy_target_b));
    }
}

#endif

}  // namespace

int main()
{
#ifdef _WIN32
    test_larp_hal_by_name_and_priority();
#endif
    if (g_failures != 0) {
        std::fprintf(stderr, "vise_game_input_pad_tests: %d failure(s)\n", g_failures);
        return 1;
    }
    std::puts("vise_game_input_pad_tests PASS");
    return 0;
}
