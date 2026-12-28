#include <vise/mod_package.hpp>
#include <vise/modshop_tables.hpp>
#include <vise/native_registry.hpp>

#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <memory>
#include <string>
#include <string_view>
#include <system_error>
#include <vector>

#ifdef _WIN32
#  ifndef WIN32_LEAN_AND_MEAN
#    define WIN32_LEAN_AND_MEAN
#  endif
#  ifndef NOMINMAX
#    define NOMINMAX
#  endif
#  include <windows.h>
#endif

namespace {

using namespace vise::core;
namespace mp = vise::mod_package;

int g_failures = 0;

void check_impl(bool cond, const char* expr, const char* fn, int line)
{
    if (!cond) {
        std::fprintf(stderr, "FAIL %s:%d: %s\n", fn, line, expr);
        ++g_failures;
    }
}

#define CHECK(expr) check_impl((expr), #expr, __func__, __LINE__)

// Compile-time verification of 1.0.2.1 RVAs and prologue anchor bytes.
static_assert(kPsoFixRva == 0x4E95360u);
static_assert(kPsoCopyRva == 0x1B164C0u);
static_assert(kPsoPatchLen == 16u);
static_assert(kPsoFixPrologue.size() == 64u);
static_assert(kPsoCopyPrologue.size() == 64u);
static_assert(kPsoFixPrologue[0] == 0x41u && kPsoFixPrologue[15] == 0x58u);
static_assert(kPsoFixPrologue[32] == 0x66u && kPsoFixPrologue[63] == 0xC1u);
static_assert(kPsoCopyPrologue[0] == 0x41u && kPsoCopyPrologue[15] == 0xC8u);
static_assert(kPsoCopyPrologue[32] == 0x4Cu && kPsoCopyPrologue[63] == 0x89u);

// Portable bump allocator for lifetime PSO commits (freed when arena destructs,
// so ASan/LSan detect_leaks=1 stays clean).
struct BumpArena {
    std::vector<std::vector<uint8_t>> chunks;
    bool fail_next = false;

    static void* alloc(std::size_t bytes, void* user) noexcept
    {
        auto* self = static_cast<BumpArena*>(user);
        if (self == nullptr || self->fail_next || bytes == 0u)
            return nullptr;
        try {
            // Allocate extra 64 bytes so we can return a 64-byte-aligned slice.
            std::vector<uint8_t> buf(bytes + 64u, 0u);
            auto raw = reinterpret_cast<std::uintptr_t>(buf.data());
            auto aligned = (raw + 63u) & ~static_cast<std::uintptr_t>(63u);
            const std::size_t delta = static_cast<std::size_t>(aligned - raw);
            self->chunks.push_back(std::move(buf));
            return self->chunks.back().data() + delta;
        } catch (...) {
            return nullptr;
        }
    }
};

static uint16_t rd_u16(const uint8_t* p)
{
    uint16_t v = 0u;
    std::memcpy(&v, p, sizeof(v));
    return v;
}

static uint32_t rd_u32(const uint8_t* p)
{
    uint32_t v = 0u;
    std::memcpy(&v, p, sizeof(v));
    return v;
}

static uint64_t rd_u64(const uint8_t* p)
{
    uint64_t v = 0u;
    std::memcpy(&v, p, sizeof(v));
    return v;
}

static void wr_u16(uint8_t* p, uint16_t v)
{
    std::memcpy(p, &v, sizeof(v));
}

static void wr_u32(uint8_t* p, uint32_t v)
{
    std::memcpy(p, &v, sizeof(v));
}

static void wr_u64(uint8_t* p, uint64_t v)
{
    std::memcpy(p, &v, sizeof(v));
}

static PsoMember make_member(uint32_t name, uint32_t offset, uint8_t type,
                             uint16_t element = 0u, uint32_t extra = 0u)
{
    PsoMember m{};
    m.name = name;
    m.offset = offset;
    m.type = type;
    m.element = element;
    m.extra = extra;
    return m;
}

static PsoShape make_shape(uint32_t name, const PsoMember* members, uint16_t count, uint32_t size)
{
    PsoShape s{};
    s.name = name;
    s.members = members;
    s.size = size;
    s.count = count;
    return s;
}

class ScopedTempDir {
public:
    ~ScopedTempDir()
    {
        if (!path_.empty()) {
            std::error_code ec;
            std::filesystem::remove_all(path_, ec);
        }
    }

    bool create(std::string_view prefix)
    {
        std::error_code ec;
        const auto base = std::filesystem::temp_directory_path(ec);
        if (ec)
            return false;
        const auto stamp = static_cast<unsigned long long>(
            std::chrono::steady_clock::now().time_since_epoch().count());
        for (unsigned attempt = 0u; attempt < 64u; ++attempt) {
            const auto p = base / (std::string(prefix) + "-" + std::to_string(stamp) + "-" +
                                   std::to_string(attempt));
            if (std::filesystem::create_directory(p, ec) && !ec) {
                path_ = p;
                return true;
            }
            ec.clear();
        }
        return false;
    }

    const std::filesystem::path& path() const noexcept { return path_; }

private:
    std::filesystem::path path_;
};

static bool write_text(const std::filesystem::path& p, std::string_view content)
{
    std::error_code ec;
    if (!p.parent_path().empty())
        std::filesystem::create_directories(p.parent_path(), ec);
    std::ofstream out(p, std::ios::binary);
    if (!out)
        return false;
    out.write(content.data(), static_cast<std::streamsize>(content.size()));
    return static_cast<bool>(out);
}

static void test_joaat_and_ref_codec()
{
    // Lock modshop_joaat against core joaat across canonical durability/modshop keys.
    const char* keys[] = {
        "durability_tab",
        "durability_tab_bumper_f",
        "durability_tab_bumper_r",
        "durability_tab_sides",
        "durability_tab_windows",
        "durability_tab_tyres",
        "durability_tab_armour",
        "vmod_reinforcement_f_01",
        "reinforcement_f_01",
        "reinforcement_f",
        "vmod_cat_reinforcement_f",
        "vmod_slot_reinforcement_f",
        "durability_bumper_f",
        "durability_bumper_f_desc",
    };
    for (const char* k : keys) {
        CHECK(modshop_joaat(k) == joaat(k));
        std::string upper(k);
        for (char& ch : upper) {
            if (ch >= 'a' && ch <= 'z')
                ch = static_cast<char>(ch - 32);
        }
        CHECK(modshop_joaat(upper) == modshop_joaat(k));
    }

    // Ref codec exact vectors.
    CHECK(pso_ref_encode(0, 0u) == 1ull);
    CHECK(pso_ref_encode(0, 0x10u) == 0x1000001ull);
    CHECK(pso_ref_encode(5, 0xABCu) == ((0xABCull << 20u) | 6ull));

    int b = -1;
    uint64_t off = 0u;
    pso_ref_decode(pso_ref_encode(5, 0xABCu), b, off);
    CHECK(b == 5);
    CHECK(off == 0xABCu);

    CHECK(!pso_is_ref(0ull));
    CHECK(!pso_is_ref(0xFF00000000000000ull)); // top byte ignored
    CHECK(pso_is_ref(1ull));
    CHECK(pso_ref_valid(0xFFFFE, 0xFFFFFFFFFull));
    CHECK(!pso_ref_valid(0xFFFFF, 0u)); // block + 1 overflows 20 bits
    CHECK(!pso_ref_valid(-1, 0u));
    CHECK(!pso_ref_valid(0, 0x1000000000ull)); // offset > 36 bits

    // Plain size table lock.
    for (uint8_t t : {uint8_t{48}, uint8_t{7}, uint8_t{66}, uint8_t{8},
                      uint8_t{79}, uint8_t{12}, uint8_t{22}, uint8_t{23}}) {
        CHECK(pso_plain_size(t) == 8u);
    }
    for (uint8_t t : {uint8_t{49}, uint8_t{51}, uint8_t{52}})
        CHECK(pso_plain_size(t) == 16u);
    CHECK(pso_plain_size(50u) == 12u);
    CHECK(pso_plain_size(53u) == 48u);
    CHECK(pso_plain_size(54u) == 64u);
    for (uint8_t t : {uint8_t{1}, uint8_t{16}, uint8_t{17}, uint8_t{98}})
        CHECK(pso_plain_size(t) == 1u);
    for (uint8_t t : {uint8_t{18}, uint8_t{19}, uint8_t{32}, uint8_t{97}})
        CHECK(pso_plain_size(t) == 2u);
    for (uint8_t t : {uint8_t{20}, uint8_t{21}, uint8_t{33}, uint8_t{74},
                      uint8_t{75}, uint8_t{77}, uint8_t{96}}) {
        CHECK(pso_plain_size(t) == 4u);
    }
    CHECK(pso_plain_size(0u) == 0u);
    CHECK(pso_plain_size(255u) == 0u);
    CHECK(pso_plain_size(82u) == 0u);
}

// T1. Three list types (82, 92, 113) round-trip + T11 unaligned +1 arena canary.
static void test_t1_three_list_types_unaligned()
{
    constexpr uint32_t kRootShape = 0x10000001u;
    constexpr uint32_t kElem113Shape = 0x10000002u;
    constexpr uint32_t kList82 = 0x20000001u;
    constexpr uint32_t kList92 = 0x20000002u;
    constexpr uint32_t kList113 = 0x20000003u;

    const PsoMember root_members[] = {
        make_member(kList82, 0u, 82u, 3u),
        make_member(kList92, 16u, 92u, 3u),
        make_member(kList113, 32u, 113u, 0u), // header at +40 (offset + 8)
        make_member(0x30000001u, 0u, 20u),    // u32 scalar element descriptor
    };
    const PsoMember e113_members[] = {
        make_member(0x30000002u, 0u, 20u),
    };
    const PsoShape shapes[] = {
        make_shape(kRootShape, root_members, 4u, 64u),
        make_shape(kElem113Shape, e113_members, 1u, 4u),
    };

    // Unaligned +1 canary backing buffer.
    std::vector<uint8_t> arena(256u, 0u);
    uint8_t* root_buf = arena.data() + 1u;   // odd address!
    uint8_t* elem82 = arena.data() + 81u;
    uint8_t* elem92 = arena.data() + 101u;
    uint8_t* elem113 = arena.data() + 121u;

    wr_u32(elem82 + 0u, 0x10u);
    wr_u32(elem82 + 4u, 0x30u);
    wr_u32(elem92 + 0u, 0x10u);
    wr_u32(elem92 + 4u, 0x30u);
    wr_u32(elem113 + 0u, 0x10u);
    wr_u32(elem113 + 4u, 0x30u);

    // Type 82 header at +0: ref, u16 count, u16 cap
    wr_u64(root_buf + 0u, pso_ref_encode(1, 0u));
    wr_u16(root_buf + 8u, 2u);
    wr_u16(root_buf + 10u, 2u);
    // Type 92 header at +16: u32 count, u32 cap, ref
    wr_u32(root_buf + 16u, 2u);
    wr_u32(root_buf + 20u, 2u);
    wr_u64(root_buf + 24u, pso_ref_encode(2, 0u));
    // Type 113 header at +40 (offset 32 + 8): ref, u16 count, u16 cap
    wr_u64(root_buf + 40u, pso_ref_encode(3, 0u));
    wr_u16(root_buf + 48u, 2u);
    wr_u16(root_buf + 50u, 2u);

    PsoBlock blocks[] = {
        {kRootShape, 64u, root_buf},
        {0x40000001u, 8u, elem82},
        {0x40000002u, 8u, elem92},
        {kElem113Shape, 8u, elem113},
    };
    PsoTables tbl{};
    tbl.root = pso_ref_encode(0, 0u);
    tbl.shapes = shapes;
    tbl.shape_count = 2u;
    tbl.blocks = blocks;
    tbl.block_count = 4u;

    PsoTableEditor ed(tbl);
    CHECK(!ed.failed());

    PsoListView v82{}, v92{}, v113{};
    CHECK(ed.list_view(kRootShape, 0, 0u, kList82, v82));
    CHECK(v82.count == 2u && v82.stride == 4u && v82.elem_shape == 0u);
    uint8_t vals[8]{};
    CHECK(ed.read_now(v82.elem_block, v82.elem_off, vals, 8u));
    CHECK(rd_u32(vals) == 0x10u && rd_u32(vals + 4u) == 0x30u);

    CHECK(ed.list_view(kRootShape, 0, 0u, kList92, v92));
    CHECK(v92.count == 2u && v92.stride == 4u && v92.elem_shape == 0u);
    CHECK(ed.read_now(v92.elem_block, v92.elem_off, vals, 8u));
    CHECK(rd_u32(vals) == 0x10u && rd_u32(vals + 4u) == 0x30u);

    CHECK(ed.list_view(kRootShape, 0, 0u, kList113, v113));
    CHECK(v113.count == 2u && v113.stride == 4u && v113.elem_shape == kElem113Shape);
    CHECK(ed.read_now(v113.elem_block, v113.elem_off, vals, 8u));
    CHECK(rd_u32(vals) == 0x10u && rd_u32(vals + 4u) == 0x30u);
}

// T2 (clone_row) + T5 (duplicate-key idempotency) + T11 (unaligned arena).
static void test_t2_t5_clone_row_and_idempotency()
{
    constexpr uint32_t kRootShape = 0x10000010u;
    constexpr uint32_t kRowShape = 0x10000011u;
    constexpr uint32_t kRowsList = 0x20000010u;

    const PsoMember root_members[] = {
        make_member(kRowsList, 0u, 82u, 1u),
        make_member(0x30000010u, 0u, 5u, 0u, kRowShape),
    };
    const PsoMember row_members[] = {
        make_member(0x30000011u, 0u, 8u),   // u64 key
        make_member(0x30000012u, 8u, 20u),  // u32 mirror item hash
        make_member(0x30000013u, 12u, 20u), // u32 payload kept intact
    };
    const PsoShape shapes[] = {
        make_shape(kRootShape, root_members, 2u, 16u),
        make_shape(kRowShape, row_members, 3u, 16u),
    };

    std::vector<uint8_t> arena(128u, 0u);
    uint8_t* root_buf = arena.data() + 1u; // odd address
    uint8_t* rows_buf = arena.data() + 33u;

    // Two sorted rows: 0x05000000 and GLASS_ITEM (0x8E14171F).
    wr_u64(rows_buf + 0u, 0x05000000ull);
    wr_u32(rows_buf + 8u, 0x05000000u);
    wr_u32(rows_buf + 12u, 0xAAAAAAAAu);

    wr_u64(rows_buf + 16u, kModShopGlassItem);
    wr_u32(rows_buf + 24u, kModShopGlassItem);
    wr_u32(rows_buf + 28u, 0xDEADBEEFu);

    wr_u64(root_buf + 0u, pso_ref_encode(1, 0u));
    wr_u16(root_buf + 8u, 2u);
    wr_u16(root_buf + 10u, 2u);

    PsoBlock blocks[] = {
        {kRootShape, 16u, root_buf},
        {kRowShape, 32u, rows_buf},
    };
    PsoTables tbl{pso_ref_encode(0, 0u), shapes, 2u, blocks, 2u, nullptr};

    const std::vector<uint8_t> orig_rows_snapshot(rows_buf, rows_buf + 32u);
    BumpArena bump;

    // Clone GLASS_ITEM -> 0x11111111 (sorts between 0x05000000 and 0x8E14171F).
    {
        PsoTableEditor ed(tbl);
        const PsoSwap sw{kModShopGlassItem, 0x11111111u};
        CHECK(ed.clone_row(kRootShape, 0, 0u, kRowsList, kModShopGlassItem, 0x11111111u, &sw, 1));
        CHECK(!ed.failed());
        PsoCommit c{};
        PsoFailure f{};
        CHECK(ed.commit(&BumpArena::alloc, &bump, c, f) == PsoStatus::committed);
        CHECK(tbl.block_count == 3u);
        // Original rows buffer bytes untouched.
        CHECK(std::memcmp(rows_buf, orig_rows_snapshot.data(), 32u) == 0);

        PsoTableEditor inspect(tbl);
        PsoListView lv{};
        CHECK(inspect.list_view(kRootShape, 0, 0u, kRowsList, lv));
        CHECK(lv.count == 3u);
        uint8_t r0[16]{}, r1[16]{}, r2[16]{};
        CHECK(inspect.read_now(lv.elem_block, lv.elem_off + 0u, r0, 16u));
        CHECK(inspect.read_now(lv.elem_block, lv.elem_off + 16u, r1, 16u));
        CHECK(inspect.read_now(lv.elem_block, lv.elem_off + 32u, r2, 16u));
        CHECK(rd_u64(r0) == 0x05000000ull);
        CHECK(rd_u64(r1) == 0x11111111ull);
        CHECK(rd_u32(r1 + 8u) == 0x11111111u);
        CHECK(rd_u32(r1 + 12u) == 0xDEADBEEFu);
        CHECK(rd_u64(r2) == kModShopGlassItem);
        CHECK(rd_u32(r2 + 8u) == kModShopGlassItem);
    }

    // T5: Duplicate-key idempotency — second clone of 0x11111111 returns skipped,
    // leaves blockCount, blocks ptr, and every byte unchanged.
    {
        PsoBlock* const before_blocks = tbl.blocks;
        const uint16_t before_count = tbl.block_count;
        const std::vector<uint8_t> snap_root(root_buf, root_buf + 16u);

        PsoTableEditor ed(tbl);
        const PsoSwap sw{kModShopGlassItem, 0x11111111u};
        CHECK(!ed.clone_row(kRootShape, 0, 0u, kRowsList, kModShopGlassItem, 0x11111111u, &sw, 1));
        CHECK(!ed.failed());
        CHECK(ed.duplicate_skips() == 1u);

        PsoCommit c{};
        PsoFailure f{};
        CHECK(ed.commit(&BumpArena::alloc, &bump, c, f) == PsoStatus::skipped);
        CHECK(std::string_view(f.reason).find("already") != std::string_view::npos);
        CHECK(c.keep == nullptr);
        CHECK(tbl.blocks == before_blocks);
        CHECK(tbl.block_count == before_count);
        CHECK(std::memcmp(root_buf, snap_root.data(), 16u) == 0);
    }
}

// T3 (insert sorted & unsorted) + T4 (append ref encoding & 64-kind cap).
static void test_t3_t4_insert_and_append()
{
    constexpr uint32_t kRootShape = 0x10000020u;
    constexpr uint32_t kSortedList = 0x20000020u;
    constexpr uint32_t kUnsortedList = 0x20000021u;

    const PsoMember root_members[] = {
        make_member(kSortedList, 0u, 82u, 2u),
        make_member(kUnsortedList, 16u, 82u, 2u),
        make_member(0x30000020u, 0u, 20u),
    };
    const PsoShape shapes[] = {make_shape(kRootShape, root_members, 3u, 32u)};

    std::vector<uint8_t> root_buf(32u, 0u);
    std::vector<uint8_t> sorted_buf(12u, 0u);
    std::vector<uint8_t> unsorted_buf(8u, 0u);
    wr_u32(sorted_buf.data() + 0u, 1u);
    wr_u32(sorted_buf.data() + 4u, 3u);
    wr_u32(sorted_buf.data() + 8u, 5u);
    wr_u32(unsorted_buf.data() + 0u, 10u);
    wr_u32(unsorted_buf.data() + 4u, 30u);

    wr_u64(root_buf.data() + 0u, pso_ref_encode(1, 0u));
    wr_u16(root_buf.data() + 8u, 3u);
    wr_u16(root_buf.data() + 10u, 3u);
    wr_u64(root_buf.data() + 16u, pso_ref_encode(2, 0u));
    wr_u16(root_buf.data() + 24u, 2u);
    wr_u16(root_buf.data() + 26u, 2u);

    PsoBlock blocks[] = {
        {kRootShape, 32u, root_buf.data()},
        {0x40000020u, 12u, sorted_buf.data()},
        {0x40000021u, 8u, unsorted_buf.data()},
    };
    PsoTables tbl{pso_ref_encode(0, 0u), shapes, 1u, blocks, 3u, nullptr};
    const auto orig_sorted = sorted_buf;
    BumpArena bump;

    {
        PsoTableEditor ed(tbl);
        CHECK(ed.insert_sorted_u32(kRootShape, 0, 0u, kSortedList, 4u));
        uint8_t v20[4]{}, v40[4]{};
        wr_u32(v20, 20u);
        wr_u32(v40, 40u);
        ed.insert(kRootShape, 0, 0u, kUnsortedList, 1u, v20, 1u);
        ed.insert(kRootShape, 0, 0u, kUnsortedList, 3u, v40, 1u); // index == count appends
        CHECK(!ed.failed());

        PsoCommit c{};
        PsoFailure f{};
        CHECK(ed.commit(&BumpArena::alloc, &bump, c, f) == PsoStatus::committed);
        CHECK(sorted_buf == orig_sorted); // original block untouched

        PsoTableEditor inspect(tbl);
        PsoListView sv{}, uv{};
        CHECK(inspect.list_view(kRootShape, 0, 0u, kSortedList, sv));
        CHECK(sv.count == 4u);
        uint8_t sdata[16]{};
        CHECK(inspect.read_now(sv.elem_block, sv.elem_off, sdata, 16u));
        CHECK(rd_u32(sdata + 0u) == 1u && rd_u32(sdata + 4u) == 3u &&
              rd_u32(sdata + 8u) == 4u && rd_u32(sdata + 12u) == 5u);

        CHECK(inspect.list_view(kRootShape, 0, 0u, kUnsortedList, uv));
        CHECK(uv.count == 4u);
        uint8_t udata[16]{};
        CHECK(inspect.read_now(uv.elem_block, uv.elem_off, udata, 16u));
        CHECK(rd_u32(udata + 0u) == 10u && rd_u32(udata + 4u) == 20u &&
              rd_u32(udata + 8u) == 30u && rd_u32(udata + 12u) == 40u);
    }

    // index > count fails.
    {
        PsoTableEditor ed(tbl);
        uint8_t v[4]{};
        ed.insert(kRootShape, 0, 0u, kUnsortedList, 99u, v, 1u);
        CHECK(ed.failed());
    }

    // T4: Append ref encoding and 64-kind cap.
    {
        PsoTableEditor ed(tbl);
        const uint32_t orig_count = tbl.block_count;
        uint8_t w[4] = {1u, 2u, 3u, 4u};
        const uint64_t r0 = ed.append(0x50000001u, w, 4u);
        CHECK(r0 == pso_ref_encode(static_cast<int>(orig_count), 0u));
        const uint64_t r1 = ed.append(0x50000001u, w, 4u);
        CHECK(r1 == pso_ref_encode(static_cast<int>(orig_count), 4u));
        const uint64_t r2 = ed.append(0x50000002u, w, 4u);
        CHECK(r2 == pso_ref_encode(static_cast<int>(orig_count + 1u), 0u));

        for (uint32_t k = 2u; k < 64u; ++k) {
            (void)ed.append(0x50000001u + k, w, 4u);
            CHECK(!ed.failed());
        }
        // 65th distinct kind must fail.
        (void)ed.append(0x50000100u, w, 4u);
        CHECK(ed.failed());
    }
}

// T6. Malformed and truncated rejection.
static void test_t6_malformed_rejection()
{
    constexpr uint32_t kRootShape = 0x10000030u;
    constexpr uint32_t kListBadElemIdx = 0x20000030u;
    constexpr uint32_t kListBadType = 0x20000031u;
    constexpr uint32_t kListNested = 0x20000032u;
    constexpr uint32_t kListGood = 0x20000033u;
    constexpr uint32_t kListMissingShape = 0x20000034u;

    const PsoMember members[] = {
        make_member(kListBadElemIdx, 0u, 82u, 99u),
        make_member(kListBadType, 16u, 82u, 5u),
        make_member(kListNested, 32u, 82u, 3u),
        make_member(kListGood, 48u, 82u, 6u),
        make_member(kListMissingShape, 64u, 82u, 7u),
        make_member(0x30000030u, 0u, 250u),             // unknown plainSize == 0
        make_member(0x30000031u, 0u, 20u),              // u32
        make_member(0x30000032u, 0u, 5u, 0u, 0x99999u), // missing shape
    };
    const PsoShape shapes[] = {make_shape(kRootShape, members, 8u, 80u)};

    // Truncated tables (null blocks / shapes / non-ref root).
    {
        PsoTables bad1{1u, shapes, 1u, nullptr, 1u, nullptr};
        PsoTableEditor e1(bad1);
        CHECK(e1.failed());

        PsoBlock dummy{kRootShape, 80u, nullptr};
        PsoTables bad2{1u, nullptr, 1u, &dummy, 1u, nullptr};
        PsoTableEditor e2(bad2);
        CHECK(e2.failed());

        std::vector<uint8_t> rb(80u, 0u);
        PsoBlock b3{kRootShape, 80u, rb.data()};
        PsoTables bad3{0u, shapes, 1u, &b3, 1u, nullptr}; // root is not a ref
        PsoTableEditor e3(bad3);
        CHECK(e3.failed());
    }

    std::vector<uint8_t> root_buf(80u, 0u);
    std::vector<uint8_t> elem_buf(8u, 0u);
    // Populate refs for all 5 lists.
    for (int i = 0; i < 5; ++i) {
        wr_u64(root_buf.data() + i * 16u, pso_ref_encode(1, 0u));
        wr_u16(root_buf.data() + i * 16u + 8u, 2u);
        wr_u16(root_buf.data() + i * 16u + 10u, 2u);
    }
    PsoBlock blocks[] = {
        {kRootShape, 80u, root_buf.data()},
        {0x40000030u, 8u, elem_buf.data()},
    };
    PsoTables tbl{pso_ref_encode(0, 0u), shapes, 1u, blocks, 2u, nullptr};

    // Missing member name, element >= count, plainSize==0, nested list, missing struct shape.
    {
        PsoTableEditor ed(tbl);
        PsoListView v{};
        CHECK(!ed.list_view(kRootShape, 0, 0u, 0xDEADBEEFu, v) && ed.failed());
    }
    {
        PsoTableEditor ed(tbl);
        PsoListView v{};
        CHECK(!ed.list_view(kRootShape, 0, 0u, kListBadElemIdx, v) && ed.failed());
    }
    {
        PsoTableEditor ed(tbl);
        PsoListView v{};
        CHECK(!ed.list_view(kRootShape, 0, 0u, kListBadType, v) && ed.failed());
    }
    {
        PsoTableEditor ed(tbl);
        PsoListView v{};
        CHECK(!ed.list_view(kRootShape, 0, 0u, kListNested, v) && ed.failed());
    }
    {
        PsoTableEditor ed(tbl);
        PsoListView v{};
        CHECK(!ed.list_view(kRootShape, 0, 0u, kListMissingShape, v) && ed.failed());
    }

    // Ref pointing at block == blockCount (no grown entry).
    {
        std::vector<uint8_t> rb = root_buf;
        wr_u64(rb.data() + 48u, pso_ref_encode(2, 0u));
        PsoBlock bl[] = {{kRootShape, 80u, rb.data()}, {0x40000030u, 8u, elem_buf.data()}};
        PsoTables t{pso_ref_encode(0, 0u), shapes, 1u, bl, 2u, nullptr};
        PsoTableEditor ed(t);
        PsoListView v{};
        CHECK(!ed.list_view(kRootShape, 0, 0u, kListGood, v) && ed.failed());
    }

    // Type 82 count claiming more bytes than block holds.
    {
        std::vector<uint8_t> rb = root_buf;
        wr_u16(rb.data() + 48u + 8u, 10u); // 40 bytes > 8 bytes
        PsoBlock bl[] = {{kRootShape, 80u, rb.data()}, {0x40000030u, 8u, elem_buf.data()}};
        PsoTables t{pso_ref_encode(0, 0u), shapes, 1u, bl, 2u, nullptr};
        PsoTableEditor ed(t);
        PsoListView v{};
        CHECK(!ed.list_view(kRootShape, 0, 0u, kListGood, v) && ed.failed());
    }

    // Change > 16 bytes into original block rejected.
    {
        PsoTableEditor ed(tbl);
        uint8_t big[20]{};
        ed.change(0, 0u, big, 20u);
        CHECK(ed.failed());
    }

    // blockCount + grown > 65535 rejected.
    {
        std::vector<PsoBlock> many(65535u);
        many[0] = PsoBlock{kRootShape, 80u, root_buf.data()};
        PsoTables t{pso_ref_encode(0, 0u), shapes, 1u, many.data(), 65535u, nullptr};
        PsoTableEditor ed(t);
        uint8_t x[4]{};
        (void)ed.append(0x60000001u, x, 4u);
        CHECK(ed.failed());
    }

    // Type 82 count above 65535 on insert rejected.
    {
        std::vector<uint8_t> big_elems(65535u * 4u, 0u);
        std::vector<uint8_t> rb = root_buf;
        wr_u64(rb.data() + 48u, pso_ref_encode(1, 0u));
        wr_u16(rb.data() + 48u + 8u, 65535u);
        wr_u16(rb.data() + 48u + 10u, 65535u);
        PsoBlock bl[] = {
            {kRootShape, 80u, rb.data()},
            {0x40000030u, static_cast<uint32_t>(big_elems.size()), big_elems.data()},
        };
        PsoTables t{pso_ref_encode(0, 0u), shapes, 1u, bl, 2u, nullptr};
        PsoTableEditor ed(t);
        uint8_t x[4]{};
        ed.insert(kRootShape, 0, 0u, kListGood, 65535u, x, 1u);
        CHECK(ed.failed());
    }
}

// T7. Full rollback on partial failure + commit + put_back (copy & fix paths) + raw game_tables.
static void test_t7_rollback_and_put_back()
{
    constexpr uint32_t kRootShape = 0x10000040u;
    constexpr uint32_t kRowShape = 0x10000041u;
    constexpr uint32_t kListA = 0x20000040u;
    constexpr uint32_t kListB = 0x20000041u;

    const PsoMember root_members[] = {
        make_member(kListA, 0u, 82u, 2u),
        make_member(kListB, 16u, 82u, 2u),
        make_member(0x30000040u, 0u, 5u, 0u, kRowShape),
    };
    const PsoMember row_members[] = {make_member(0x30000041u, 0u, 8u)};
    const PsoShape shapes[] = {
        make_shape(kRootShape, root_members, 3u, 32u),
        make_shape(kRowShape, row_members, 1u, 8u),
    };

    std::vector<uint8_t> root_buf(32u, 0u);
    std::vector<uint8_t> rows_a(8u, 0u);
    std::vector<uint8_t> rows_b(8u, 0u);
    wr_u64(rows_a.data(), 100ull);
    wr_u64(rows_b.data(), 200ull);
    wr_u64(root_buf.data() + 0u, pso_ref_encode(1, 0u));
    wr_u16(root_buf.data() + 8u, 1u);
    wr_u16(root_buf.data() + 10u, 1u);
    wr_u64(root_buf.data() + 16u, pso_ref_encode(2, 0u));
    wr_u16(root_buf.data() + 24u, 1u);
    wr_u16(root_buf.data() + 26u, 1u);

    PsoBlock blocks[] = {
        {kRootShape, 32u, root_buf.data()},
        {kRowShape, 8u, rows_a.data()},
        {kRowShape, 8u, rows_b.data()},
    };

    // Build raw 0x50-byte game Tables header (at odd address +1 to double as T11!).
    std::vector<uint8_t> raw_storage(0x60u, 0u);
    uint8_t* raw_tables = raw_storage.data() + 1u;
    wr_u64(raw_tables + kPsoGameTablesRootOff, pso_ref_encode(0, 0u));
    const void* shapes_ptr = shapes;
    void* blocks_ptr = blocks;
    std::memcpy(raw_tables + kPsoGameTablesShapesOff, &shapes_ptr, sizeof(shapes_ptr));
    std::memcpy(raw_tables + kPsoGameTablesBlocksOff, &blocks_ptr, sizeof(blocks_ptr));
    wr_u16(raw_tables + kPsoGameTablesShapeCntOff, 2u);
    wr_u16(raw_tables + kPsoGameTablesBlockCntOff, 3u);

    PsoTables tbl{};
    CHECK(pso_view_game_table(raw_tables, tbl));
    CHECK(tbl.block_count == 3u && tbl.game_tables == raw_tables);

    const auto orig_root = root_buf;
    const auto orig_a = rows_a;
    const auto orig_b = rows_b;
    BumpArena bump;

    // Partial failure: listA succeeds, listB fails (missing source key 999).
    {
        PsoTableEditor ed(tbl);
        CHECK(ed.clone_row(kRootShape, 0, 0u, kListA, 100ull, 101ull, nullptr, 0));
        CHECK(!ed.clone_row(kRootShape, 0, 0u, kListB, 999ull, 201ull, nullptr, 0));
        CHECK(ed.failed());

        PsoCommit c{};
        PsoFailure f{};
        CHECK(ed.commit(&BumpArena::alloc, &bump, c, f) == PsoStatus::rejected);
        CHECK(c.keep == nullptr);
        CHECK(tbl.blocks == blocks);
        CHECK(tbl.block_count == 3u);
        CHECK(root_buf == orig_root && rows_a == orig_a && rows_b == orig_b);
    }

    // Valid commit followed by copy-path put_back(restore_headers=true).
    {
        PsoTableEditor ed(tbl);
        CHECK(ed.clone_row(kRootShape, 0, 0u, kListA, 100ull, 101ull, nullptr, 0));
        PsoCommit c{};
        PsoFailure f{};
        CHECK(ed.commit(&BumpArena::alloc, &bump, c, f) == PsoStatus::committed);
        CHECK(tbl.block_count == 4u);
        CHECK(rd_u16(raw_tables + kPsoGameTablesBlockCntOff) == 4u);
        CHECK(rd_u16(root_buf.data() + 8u) == 2u);

        c.put_back(true);
        CHECK(tbl.blocks == blocks);
        CHECK(tbl.block_count == 3u);
        CHECK(rd_u16(raw_tables + kPsoGameTablesBlockCntOff) == 3u);
        CHECK(root_buf == orig_root);
    }

    // Fix-path put_back(restore_headers=false) keeps headers and restores blocks.
    {
        PsoTableEditor ed(tbl);
        CHECK(ed.clone_row(kRootShape, 0, 0u, kListA, 100ull, 102ull, nullptr, 0));
        PsoCommit c{};
        PsoFailure f{};
        CHECK(ed.commit(&BumpArena::alloc, &bump, c, f) == PsoStatus::committed);
        CHECK(rd_u16(root_buf.data() + 8u) == 2u);

        c.put_back(false);
        CHECK(tbl.blocks == blocks);
        CHECK(tbl.block_count == 3u);
        CHECK(rd_u16(root_buf.data() + 8u) == 2u); // header edit preserved for in-place fix!

        // put_back when blocks pointer is no longer published is a no-op.
        c.put_back(true);
        CHECK(rd_u16(root_buf.data() + 8u) == 2u);
    }
}

// T8. copy_below depth limit, type 7 ref deep copy, shared blob refusal + type 68 0x80 exception.
static void test_t8_copy_depth_and_shared_blobs()
{
    constexpr uint32_t kRoot = 0x10000050u;
    constexpr uint32_t kCycle = 0x10000051u;
    constexpr uint32_t kChild = 0x10000052u;
    constexpr uint32_t kBlob = 0x10000053u;

    // 1. Recursive embedded struct cycle -> exceeds depth 20 and fails cleanly.
    {
        const PsoMember cycle_m[] = {make_member(0x1111u, 0u, 5u, 0u, kCycle)};
        const PsoShape shapes[] = {make_shape(kCycle, cycle_m, 1u, 8u)};
        std::vector<uint8_t> buf(8u, 0u);
        PsoBlock bl[] = {{kCycle, 8u, buf.data()}};
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 1u, bl, 1u, nullptr};
        PsoTableEditor ed(tbl);
        (void)ed.copy_below(pso_ref_encode(0, 0u));
        CHECK(ed.failed());
    }

    // 2. Type 7 ref is cloned (not aliased).
    {
        const PsoMember root_m[] = {make_member(0x2001u, 0u, 7u)};
        const PsoMember child_m[] = {make_member(0x2002u, 0u, 20u)};
        const PsoShape shapes[] = {
            make_shape(kRoot, root_m, 1u, 8u),
            make_shape(kChild, child_m, 1u, 8u),
        };
        std::vector<uint8_t> rbuf(8u, 0u);
        std::vector<uint8_t> cbuf(8u, 0u);
        wr_u64(rbuf.data(), pso_ref_encode(1, 0u));
        wr_u32(cbuf.data(), 0x12345678u);
        PsoBlock bl[] = {{kRoot, 8u, rbuf.data()}, {kChild, 8u, cbuf.data()}};
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 2u, bl, 2u, nullptr};
        PsoTableEditor ed(tbl);
        const uint64_t cloned_root = ed.copy_below(pso_ref_encode(0, 0u));
        CHECK(!ed.failed());
        int rb = -1;
        uint64_t roff = 0u;
        pso_ref_decode(cloned_root, rb, roff);
        uint8_t cloned_bytes[8]{};
        CHECK(ed.read_now(rb, roff, cloned_bytes, 8u));
        const uint64_t cloned_child_ref = rd_u64(cloned_bytes);
        CHECK(cloned_child_ref != pso_ref_encode(1, 0u)); // cloned, not aliased!
        int cb = -1;
        uint64_t coff = 0u;
        pso_ref_decode(cloned_child_ref, cb, coff);
        uint8_t child_bytes[8]{};
        CHECK(ed.read_now(cb, coff, child_bytes, 8u));
        CHECK(rd_u32(child_bytes) == 0x12345678u);
    }

    // 3. Non-zero shared blobs (12, 66, 90 -> 8B; 68, 115..119 -> 16B) fail,
    //    except type 68 with byte[15] & 0x80 set.
    for (uint8_t t : {uint8_t{12}, uint8_t{66}, uint8_t{90}}) {
        const PsoMember bm[] = {make_member(0x3001u, 0u, t)};
        const PsoShape shapes[] = {make_shape(kBlob, bm, 1u, 16u)};
        std::vector<uint8_t> buf(16u, 0u);
        buf[0] = 1u;
        PsoBlock bl[] = {{kBlob, 16u, buf.data()}};
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 1u, bl, 1u, nullptr};
        PsoTableEditor ed(tbl);
        (void)ed.copy_below(pso_ref_encode(0, 0u));
        CHECK(ed.failed());
    }
    for (uint8_t t : {uint8_t{68}, uint8_t{115}, uint8_t{116}, uint8_t{117}, uint8_t{118}, uint8_t{119}}) {
        const PsoMember bm[] = {make_member(0x3002u, 0u, t)};
        const PsoShape shapes[] = {make_shape(kBlob, bm, 1u, 16u)};
        std::vector<uint8_t> buf(16u, 0u);
        buf[0] = 1u;
        PsoBlock bl[] = {{kBlob, 16u, buf.data()}};
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 1u, bl, 1u, nullptr};
        PsoTableEditor ed(tbl);
        (void)ed.copy_below(pso_ref_encode(0, 0u));
        CHECK(ed.failed());
    }
    // Type 68 with byte[15] & 0x80 set is allowed.
    {
        const PsoMember bm[] = {make_member(0x3003u, 0u, 68u)};
        const PsoShape shapes[] = {make_shape(kBlob, bm, 1u, 16u)};
        std::vector<uint8_t> buf(16u, 0u);
        buf[0] = 0x42u;
        buf[15] = 0x80u;
        PsoBlock bl[] = {{kBlob, 16u, buf.data()}};
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 1u, bl, 1u, nullptr};
        PsoTableEditor ed(tbl);
        (void)ed.copy_below(pso_ref_encode(0, 0u));
        CHECK(!ed.failed());
    }
}

// T9 & T10. Valid and hostile JSON .modshop.json tests.
static void test_t9_t10_json_parser()
{
    // T9: valid compact version 1 fixture with unknown extra keys ignored.
    const std::string_view valid_t9 = R"({
      "version": 1,
      "shop": "car",
      "tab": "Durability",
      "unknown_extra": {"ignored": true},
      "parts": [
        {"id": "reinforcement_f", "grade": "reinforced", "strength": 8.0, "price": 15000, "share": 0.5, "extra_field": 123},
        {"id": "reinforcement_f", "grade": "braced", "strength": 10.0, "price": 30000, "share": 0.25},
        {"id": "windows", "grade": "bulletproof", "price": 25000}
      ]
    })";
    ModShopMod mod{};
    std::string err;
    CHECK(parse_modshop_json(valid_t9, mod, err));
    CHECK(mod.tab_label == "Durability");
    CHECK(mod.shop == kModShopCarShop);
    CHECK(mod.parts.size() == 3u);
    CHECK(mod.parts[0].price == 15000u && mod.parts[0].has_strength &&
          std::fabs(mod.parts[0].strength - 8.0f) < 1e-5f &&
          std::fabs(mod.parts[0].share - 0.5f) < 1e-5f);
    CHECK(mod.parts[1].price == 30000u && mod.parts[1].has_strength &&
          std::fabs(mod.parts[1].strength - 10.0f) < 1e-5f &&
          std::fabs(mod.parts[1].share - 0.25f) < 1e-5f);
    CHECK(mod.parts[2].price == 25000u && !mod.parts[2].has_strength);

    // Also test schema "vise.modshop.v1" with metals, tabs, labels, models.
    const std::string_view valid_v1 = R"({
      "schema": "vise.modshop.v1",
      "id": "reinforced_parts",
      "load_order": 10,
      "shop": "car_shop",
      "tab": { "id": "durability_tab", "parent": "bodywork", "label": "Durability" },
      "labels": [ { "id": "durability_bumper_f", "text": "Reinforced Front Bumper" } ],
      "parts": [
        {
          "item": "vmod_reinforcement_f_01",
          "part": "reinforcement_f_01",
          "slot": "reinforcement_f",
          "list": "durability_tab_bumper_f",
          "category": "vmod_cat_reinforcement_f",
          "fits": "vmod_slot_reinforcement_f",
          "name": "durability_bumper_f",
          "about": "durability_bumper_f_desc",
          "price": 15000,
          "metals": [
            { "id": "0x7D3A51D0", "place": "front", "strength": 8.0, "share": 0.33 }
          ]
        }
      ],
      "models": ["0xeebae6ad3830e800"]
    })";
    ModShopMod v1{};
    CHECK(parse_modshop_json(valid_v1, v1, err));
    CHECK(v1.id == "reinforced_parts" && v1.load_order == 10);
    CHECK(v1.boxes.size() == 1u && v1.boxes[0].id == 0x7D3A51D0u && v1.boxes[0].place == 1u);
    CHECK(v1.models.size() == 1u && v1.models[0] == 0xeebae6ad3830e800ull);
    CHECK(v1.labels.size() == 1u);

    // T10: Malicious and invalid inputs must all fail cleanly.
    const std::vector<std::string> bad_cases = {
        "",
        "null",
        "[]",
        "{",
        std::string("\xEF\xBB\xBF") + std::string(valid_t9), // UTF-8 BOM rejected
        R"({"version": 2, "parts": [{"id": "a"}]})",
        R"({"version": 1})",
        R"({"version": 1, "parts": {}})",
        R"({"version": 1, "parts": []})",
        R"({"version": 1, "parts": [{"id": "a", "grade": "g"}, {"id": "a", "grade": "g"}]})",
        R"({"version": 1, "parts": [{"id": "a", "strength": 0}]})",
        R"({"version": 1, "parts": [{"id": "a", "strength": -1}]})",
        R"({"version": 1, "parts": [{"id": "a", "strength": 10.1}]})",
        R"({"version": 1, "parts": [{"id": "a", "strength": "8.0"}]})",
        R"({"version": 1, "parts": [{"id": "a", "strength": NaN}]})",
        R"({"version": 1, "parts": [{"id": "a", "strength": Infinity}]})",
        R"({"version": 1, "parts": [{"id": "a", "strength": 1e999}]})",
        R"({"version": 1, "parts": [{"id": "a", "share": 0}]})",
        R"({"version": 1, "parts": [{"id": "a", "share": 1.5}]})",
        R"({"version": 1, "parts": [{"id": "a", "price": -1}]})",
        R"({"version": 1, "parts": [{"id": "a", "price": 12.5}]})",
        R"({"version": 1, "parts": [{"id": "a", "price": 100000001}]})",
        R"({"version": 1, "a":{"b":{"c":{"d":{"e":{"f":{"g":{"h":{"i":1}}}}}}}}}, "parts":[{"id":"x"}]})",
        R"({"version": 1, "__proto__": {}, "parts": [{"id": "a"}]})",
        R"({"version": 1, "version": 1, "parts": [{"id": "a"}]})",
        std::string("{\"version\":1,\"a\0b\":1,\"parts\":[{\"id\":\"a\"}]}", 42),
        R"({"version": 1, "a\u0000b": 1, "parts": [{"id": "a"}]})",
        // UTF-8 overlong encoding of '/' (0xC0 0xAF)
        std::string("{\"version\":1,\"tab\":\"\xC0\xAF\",\"parts\":[{\"id\":\"a\"}]}"),
    };
    for (const auto& bad : bad_cases) {
        ModShopMod out{};
        std::string e;
        CHECK(!parse_modshop_json(bad, out, e));
        CHECK(out.parts.empty());
    }

    // > 64 parts rejected.
    {
        std::string many = R"({"version":1,"parts":[)";
        for (int i = 0; i < 65; ++i) {
            if (i > 0)
                many += ',';
            many += "{\"id\":\"p" + std::to_string(i) + "\"}";
        }
        many += "]}";
        ModShopMod out{};
        CHECK(!parse_modshop_json(many, out, err));
    }

    // Over 64 KiB cap rejected immediately.
    {
        std::string huge(70000u, 'a');
        ModShopMod out{};
        CHECK(!parse_modshop_json(huge, out, err));
    }

    // Path validation rejects .., absolute paths, and non-.modshop.json extensions.
    CHECK(validate_modshop_relative_path("modshop/armor.modshop.json"));
    CHECK(!validate_modshop_relative_path("../escape.modshop.json"));
    CHECK(!validate_modshop_relative_path("/abs/armor.modshop.json"));
    CHECK(!validate_modshop_relative_path("C:/armor.modshop.json"));
    CHECK(!validate_modshop_relative_path("modshop/armor.json"));
}

// ModPackage "modshop" field parsing + ModShopRegistry end-to-end (PSO apply, live set_price, C-ABI).
static void test_mod_package_and_registry_e2e()
{
    ScopedTempDir tmp;
    CHECK(tmp.create("vise-modshop-test"));

    const auto pkgs = tmp.path() / "packages";
    const auto pkg_a = pkgs / "pkg_a";
    CHECK(write_text(pkg_a / "vise.mod.json", R"({
        "schema": "vise.mod.v1",
        "id": "pkg_a",
        "load_order": 5,
        "modshop": ["modshop/reinforced.modshop.json"]
    })"));
    CHECK(write_text(pkg_a / "modshop" / "reinforced.modshop.json", R"({
        "schema": "vise.modshop.v1",
        "id": "pkg_a_parts",
        "parts": [
            {
                "id": "front_bumper",
                "item": "0x22220001",
                "part": "0x33330001",
                "slot": "0x44440001",
                "price": 15000,
                "strength": 8.0
            }
        ]
    })"));

    // Package with missing modshop file must fail with ManifestIssue::invalid_modshop.
    const auto pkg_bad = pkgs / "pkg_bad";
    CHECK(write_text(pkg_bad / "vise.mod.json", R"({
        "schema": "vise.mod.v1",
        "id": "pkg_bad",
        "modshop": ["modshop/missing.modshop.json"]
    })"));
    const auto bad_res = mp::load_package_manifest(pkg_bad);
    CHECK(!bad_res.valid);
    CHECK(bad_res.issue == mp::ManifestIssue::invalid_modshop);

    // Manifest-level checks on invalid "modshop" fields.
    CHECK(mp::parse_manifest(R"({"schema":"vise.mod.v1","id":"ok","modshop":[]})").valid);
    CHECK(mp::parse_manifest(R"({"schema":"vise.mod.v1","id":"ok","modshop":"bad"})").issue ==
          mp::ManifestIssue::invalid_field_type);
    CHECK(mp::parse_manifest(R"({"schema":"vise.mod.v1","id":"ok","modshop":["../a.modshop.json"]})")
              .issue == mp::ManifestIssue::invalid_modshop);
    CHECK(mp::parse_manifest(
              R"({"schema":"vise.mod.v1","id":"ok","modshop":["a.modshop.json","a.modshop.json"]})")
              .issue == mp::ManifestIssue::invalid_modshop);

    // Loose mod in mods/modshop/ + duplicate id (skipped) + malformed file (logged).
    CHECK(write_text(tmp.path() / "mods" / "modshop" / "loose.modshop.json", R"({
        "schema": "vise.modshop.v1",
        "id": "loose_mod",
        "parts": [{"id": "rear_bumper", "item": "0x22220002", "part": "0x33330002", "price": 20000}]
    })"));
    CHECK(write_text(tmp.path() / "mods" / "modshop" / "dup.modshop.json", R"({
        "schema": "vise.modshop.v1",
        "id": "pkg_a_parts",
        "parts": [{"id": "dup", "item": "0x22220099", "price": 1000}]
    })"));
    CHECK(write_text(tmp.path() / "mods" / "modshop" / "broken.modshop.json", "{broken"));

    ModShopRegistry reg;
    const auto scan = reg.scan_and_load(tmp.path(), pkgs);
    CHECK(scan.loaded_mods == 2u);
    CHECK(scan.skipped_duplicates == 1u);
    CHECK(scan.issues.size() == 1u);

    // Synthetic prices PSO table (root kind kPsoRootPrices, 4 price lists, cash shape 0x005E3366).
    constexpr uint32_t kPriceRowShape = 0x55550001u;
    const PsoMember root_m[] = {
        make_member(kModShopPriceLists[0], 0u, 82u, 4u),
        make_member(kModShopPriceLists[1], 16u, 82u, 4u),
        make_member(kModShopPriceLists[2], 32u, 82u, 4u),
        make_member(kModShopPriceLists[3], 48u, 82u, 4u),
        make_member(0x55550002u, 0u, 5u, 0u, kPriceRowShape),
    };
    const PsoMember row_m[] = {
        make_member(0x55550003u, 0u, 8u),
        make_member(0x55550004u, 8u, 5u, 0u, kModShopCashShape),
    };
    const PsoMember cash_m[] = {
        make_member(0x55550005u, 0u, 20u),
        make_member(kModShopCashAmountMember, 4u, 20u),
    };
    const PsoShape shapes[] = {
        make_shape(kPsoRootPrices, root_m, 5u, 64u),
        make_shape(kPriceRowShape, row_m, 2u, 16u),
        make_shape(kModShopCashShape, cash_m, 2u, 8u),
    };

    std::vector<uint8_t> root_buf(64u, 0u);
    std::array<std::vector<uint8_t>, 4> list_bufs;
    for (std::size_t i = 0u; i < 4u; ++i) {
        list_bufs[i].assign(16u, 0u);
        wr_u64(list_bufs[i].data() + 0u, kModShopGlassItem);
        wr_u32(list_bufs[i].data() + 8u, kModShopCashCurrency);
        wr_u32(list_bufs[i].data() + 12u, kModShopGlassStockPrice); // 2500
        wr_u64(root_buf.data() + i * 16u, pso_ref_encode(static_cast<int>(i + 1u), 0u));
        wr_u16(root_buf.data() + i * 16u + 8u, 1u);
        wr_u16(root_buf.data() + i * 16u + 10u, 1u);
    }

    PsoBlock blocks[] = {
        {kPsoRootPrices, 64u, root_buf.data()},
        {kPriceRowShape, 16u, list_bufs[0].data()},
        {kPriceRowShape, 16u, list_bufs[1].data()},
        {kPriceRowShape, 16u, list_bufs[2].data()},
        {kPriceRowShape, 16u, list_bufs[3].data()},
    };
    PsoTables tbl{pso_ref_encode(0, 0u), shapes, 3u, blocks, 5u, nullptr};

    uint32_t rk = 0u;
    CHECK(reg.has_work(tbl, &rk) && rk == kPsoRootPrices);

    BumpArena bump;
    auto commits = reg.apply(tbl, rk, &BumpArena::alloc, &bump, true);
    CHECK(commits.size() == 2u);

    // Check live runtime set_price / get_price on the in-place committed price sites.
    uint32_t p = 0u;
    CHECK(reg.get_price(0x22220001u, p) && p == 15000u);
    CHECK(reg.set_price(0x22220001u, 18500u));
    CHECK(reg.get_price(0x22220001u, p) && p == 18500u);
    CHECK(reg.has_part(0x33330001u));

    // Verify put_back in reverse order (in_place -> restore_headers=false).
    for (auto it = commits.rbegin(); it != commits.rend(); ++it)
        it->put_back(false);
    CHECK(tbl.blocks == blocks && tbl.block_count == 5u);

    // Verify C-ABI vise_modshop_api_v1 surface.
    const vise_modshop_api_v1* api = reg.api();
    CHECK(api != nullptr && api->size == sizeof(vise_modshop_api_v1));
    CHECK(api->version == VISE_MODSHOP_API_VERSION);
    CHECK(api->is_available(api->ctx) == 0); // offline

    char st_buf[32]{};
    CHECK(api->status(api->ctx, st_buf, sizeof(st_buf)) == VISE_OK);
    CHECK(std::string_view(st_buf) == "offline");

    vise_modshop_part_status_v1 list[8]{};
    for (auto& e : list)
        e.size = static_cast<uint32_t>(sizeof(e));
    uint32_t count = 0u;
    CHECK(api->list_registered(api->ctx, list, 8u, &count) == VISE_OK);
    CHECK(count == 2u);

    vise_modshop_part_status_v1 one{};
    one.size = static_cast<uint32_t>(sizeof(one));
    CHECK(api->get_part_status(api->ctx, "front_bumper", &one) == VISE_OK);
    CHECK(one.installed == 1 && one.price == 18500u && one.is_runtime == 0);

    vise_modshop_part_status_v1 missing{};
    missing.size = static_cast<uint32_t>(sizeof(missing));
    CHECK(api->get_part_status(api->ctx, "does_not_exist", &missing) == VISE_ERR_NOT_FOUND);
    CHECK(missing.installed == 0 && std::string_view(missing.reason) == "missing");

    // Runtime owner registration + clear_owner preserves owner 0 declarative rows.
    vise_modshop_part_register_v1 rt{};
    rt.size = static_cast<uint32_t>(sizeof(rt));
    rt.item_hash = 0x99990001u;
    rt.part_hash = 0x99990002u;
    rt.id = "runtime_part";
    rt.price = 500u;
    rt.has_price = 1;
    CHECK(api->register_part(api->ctx, 42ull, &rt) == VISE_OK);
    CHECK(api->register_part(api->ctx, 99ull, &rt) == VISE_ERR_ALREADY_REGISTERED);
    CHECK(api->clear_owner(api->ctx, 42ull) == 1u);
    CHECK(api->list_registered(api->ctx, list, 8u, &count) == VISE_OK && count == 2u);

    vise_modshop_stats_v1 stats{};
    stats.size = static_cast<uint32_t>(sizeof(stats));
    CHECK(api->stats(api->ctx, &stats) == VISE_OK);
    CHECK(stats.mods_queued == 2u && stats.files_edited == 2u);
    CHECK((stats.edited_mask & VISE_MODSHOP_EDIT_BIT_PRICES) != 0u);
    CHECK(api->has_part(api->ctx, 0x33330001u) == 1);
    uint32_t api_price = 0u;
    CHECK(api->get_price(api->ctx, 0x22220001u, &api_price) == 1 && api_price == 18500u);

    // Prologue matcher positive + negative checks.
    CHECK(modshop_prologue_matches(kPsoFixPrologue.data(), kPsoFixPrologue.size(), kPsoFixPrologue));
    CHECK(modshop_prologue_matches(kPsoCopyPrologue.data(), kPsoCopyPrologue.size(), kPsoCopyPrologue));
    CHECK(!modshop_prologue_matches(kPsoFixPrologue.data(), kPsoFixPrologue.size(), kPsoCopyPrologue));
    CHECK(!modshop_prologue_matches(kPsoFixPrologue.data(), 32u, kPsoFixPrologue));

    // Profile gate rejects wrong timestamp / image size without installing hooks.
    std::string hook_err;
    CHECK(!reg.install_hooks(nullptr, kPsoModShopImageSize, kPsoModShopCoffTimestamp, &hook_err));
    CHECK(!reg.hooks_installed());
    uint8_t dummy_img[64]{};
    CHECK(!reg.install_hooks(dummy_img, kPsoModShopImageSize, 0x12345678u, &hook_err));
    CHECK(!reg.install_hooks(dummy_img, 0x1000u, kPsoModShopCoffTimestamp, &hook_err));
}

// Synthetic tests for unlocks, items, shop (tab + offer beside anchor), parts (metal/slot/part),
// cars (KIT model filter), and multi-mod rollback isolation.
static void test_modshop_all_builders_and_isolation()
{
    BumpArena bump;

    // 1. Unlocks builder (root 0x9D64044E -> embedded 0x36A33199 -> list 0xD7010B19).
    {
        constexpr uint32_t kUnlockRow = 0x60000001u;
        const PsoMember root_m[] = {
            make_member(kModShopMemberSkipName, 0u, 20u),
            make_member(0x60000010u, 8u, 5u, 0u, kModShopUnlockOwner),
        };
        const PsoMember owner_m[] = {
            make_member(kModShopUnlockList, 0u, 82u, 1u),
            make_member(0x60000011u, 0u, 5u, 0u, kUnlockRow),
        };
        const PsoMember row_m[] = {make_member(0x60000012u, 0u, 8u)};
        const PsoShape shapes[] = {
            make_shape(kPsoRootUnlocks, root_m, 2u, 24u),
            make_shape(kModShopUnlockOwner, owner_m, 2u, 16u),
            make_shape(kUnlockRow, row_m, 1u, 8u),
        };
        std::vector<uint8_t> root_buf(24u, 0u);
        std::vector<uint8_t> rows_buf(8u, 0u);
        wr_u64(rows_buf.data(), kModShopGlassItem);
        wr_u64(root_buf.data() + 8u, pso_ref_encode(1, 0u));
        wr_u16(root_buf.data() + 16u, 1u);
        wr_u16(root_buf.data() + 18u, 1u);

        PsoBlock blocks[] = {
            {kPsoRootUnlocks, 24u, root_buf.data()},
            {kUnlockRow, 8u, rows_buf.data()},
        };
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 3u, blocks, 2u, nullptr};

        ModShopRegistry reg;
        ModShopMod m{};
        m.id = "unlock_mod";
        ModShopPart p{};
        p.id = "p1";
        p.item = 0x12340001u;
        m.parts.push_back(p);
        std::string err;
        CHECK(reg.add(std::move(m), err));
        auto commits = reg.apply(tbl, kPsoRootUnlocks, &BumpArena::alloc, &bump, false);
        CHECK(commits.size() == 1u);
        CHECK(rd_u16(root_buf.data() + 16u) == 2u);
        commits[0].put_back(true);
        CHECK(rd_u16(root_buf.data() + 16u) == 1u);
    }

    // 2. Parts + Cars combined single transaction on vehicle table (root 0xD25FFB01).
    {
        constexpr uint32_t kModelHash = 0xAABBCCDDu;
        const PsoMember root_m[] = {
            make_member(kModShopEverythingList, 0u, 82u, 1u),
            make_member(0x70000001u, 0u, 7u),
        };
        const PsoMember part_m[] = {
            make_member(kModShopRecordIdMember, 0u, 20u),
            make_member(kModShopPartSlotMember, 4u, 20u),
            make_member(kModShopSoldAsMember, 8u, 20u),
            make_member(kModShopSoldInMember, 16u, 8u),
            make_member(kModShopFeatureListMember, 24u, 82u, 5u),
            make_member(0x70000002u, 0u, 20u),
        };
        const PsoMember slot_m[] = {make_member(kModShopRecordIdMember, 0u, 20u)};
        const PsoMember metal_m[] = {
            make_member(kModShopRecordIdMember, 0u, 20u),
            make_member(kModShopMetalPlaceMember, 4u, 16u),
            make_member(kModShopMetalShareMember, 8u, 33u),
            make_member(kModShopMetalStrengthMember, 12u, 33u),
            make_member(kModShopBoxLowMember, 16u, 49u),
            make_member(kModShopBoxHighMember, 32u, 49u),
        };
        const PsoMember kit_m[] = {
            make_member(kModShopKitModelMember, 0u, 8u),
            make_member(kModShopKitPartsList, 8u, 82u, 3u),
            make_member(kModShopKitSlotsList, 24u, 82u, 3u),
            make_member(0x70000003u, 0u, 20u),
        };
        const PsoShape shapes[] = {
            make_shape(kPsoRootVehicle, root_m, 2u, 16u),
            make_shape(kModShopPartKind, part_m, 6u, 40u),
            make_shape(kModShopSlotKind, slot_m, 1u, 8u),
            make_shape(kModShopMetalKind, metal_m, 6u, 48u),
            make_shape(kModShopKitKind, kit_m, 4u, 40u),
        };

        std::vector<uint8_t> root_buf(16u, 0u);
        std::vector<uint8_t> ev_refs(8u, 0u);
        std::vector<uint8_t> parts_buf(80u, 0u); // [0]: BULL_PART, [1]: TYRE_PART (stock)
        std::vector<uint8_t> feat_buf(4u, 0u);
        std::vector<uint8_t> slots_buf(8u, 0u);
        std::vector<uint8_t> metals_buf(48u, 0u);
        std::vector<uint8_t> kit_buf(40u, 0u);
        std::vector<uint8_t> kit_parts(4u, 0u);
        std::vector<uint8_t> kit_slots(4u, 0u);

        wr_u64(ev_refs.data(), pso_ref_encode(2, 0u));
        wr_u64(root_buf.data(), pso_ref_encode(1, 0u));
        wr_u16(root_buf.data() + 8u, 1u);
        wr_u16(root_buf.data() + 10u, 1u);

        // BULL_PART at offset 0
        wr_u32(parts_buf.data() + 0u, kModShopBullPart);
        wr_u32(parts_buf.data() + 4u, kModShopBullSlot);
        wr_u64(parts_buf.data() + 24u, pso_ref_encode(3, 0u));
        wr_u16(parts_buf.data() + 32u, 1u);
        wr_u16(parts_buf.data() + 34u, 1u);
        wr_u32(feat_buf.data(), kModShopMetalPattern);

        // TYRE stock part at offset 40 (SOLD_IN=0, SOLD_AS=0)
        wr_u32(parts_buf.data() + 40u, kModShopTyrePart);
        wr_u32(parts_buf.data() + 44u, kModShopTyreSlot);

        // BULL_SLOT + METAL_PATTERN
        wr_u32(slots_buf.data(), kModShopBullSlot);
        wr_u32(metals_buf.data(), kModShopMetalPattern);

        // KIT for kModelHash
        wr_u64(kit_buf.data() + 0u, kModelHash);
        wr_u64(kit_buf.data() + 8u, pso_ref_encode(7, 0u));
        wr_u16(kit_buf.data() + 16u, 1u);
        wr_u16(kit_buf.data() + 18u, 1u);
        wr_u64(kit_buf.data() + 24u, pso_ref_encode(8, 0u));
        wr_u16(kit_buf.data() + 32u, 1u);
        wr_u16(kit_buf.data() + 34u, 1u);
        wr_u32(kit_parts.data(), kModShopBullPart);
        wr_u32(kit_slots.data(), kModShopBullSlot);

        PsoBlock blocks[] = {
            {kPsoRootVehicle, 16u, root_buf.data()},
            {0x70000010u, 8u, ev_refs.data()},
            {kModShopPartKind, 80u, parts_buf.data()},
            {0x70000011u, 4u, feat_buf.data()},
            {kModShopSlotKind, 8u, slots_buf.data()},
            {kModShopMetalKind, 48u, metals_buf.data()},
            {kModShopKitKind, 40u, kit_buf.data()},
            {0x70000012u, 4u, kit_parts.data()},
            {0x70000013u, 4u, kit_slots.data()},
        };
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 5u, blocks, 9u, nullptr};

        ModShopRegistry reg;
        // Default min_vehicle_blocks (100) ignores small vehicle tables.
        uint32_t rk = 0u;
        ModShopMod bad_mod{};
        bad_mod.id = "bad_mod";
        bad_mod.load_order = 1;
        bad_mod.models.push_back(0xDEADBEEFull); // no kit matches -> rolls back!
        ModShopPart bp{};
        bp.id = "bp";
        bp.item = 0x88880001u;
        bp.part = 0x88880002u;
        bp.slot = 0x88880003u;
        bad_mod.parts.push_back(bp);

        ModShopMod good_mod{};
        good_mod.id = "good_mod";
        good_mod.load_order = 2;
        good_mod.models.push_back(kModelHash);
        ModShopPart gp1{};
        gp1.id = "reinforced_front";
        gp1.item = 0x77770001u;
        gp1.part = 0x77770002u;
        gp1.slot = 0x77770003u;
        good_mod.parts.push_back(gp1);
        ModShopPart gp2{};
        gp2.id = "stock_tyres";
        gp2.item = 0x77770004u;
        gp2.part = kModShopTyrePart;
        gp2.slot = kModShopTyreSlot;
        gp2.stock_part = true;
        good_mod.parts.push_back(gp2);
        ModShopMetalBox box{};
        box.id = 0x7D3A51D0u;
        box.part = 0x77770002u;
        box.place = 0u;
        box.strength = 8.0f;
        box.share = 0.33f;
        box.low[0] = -3.0f;
        box.low[1] = -1.0f;
        box.low[2] = -2.0f;
        box.high[0] = -0.5f;
        box.high[1] = 1.0f;
        box.high[2] = 3.0f;
        good_mod.boxes.push_back(box);

        std::string err;
        CHECK(reg.add(std::move(bad_mod), err));
        CHECK(reg.add(std::move(good_mod), err));
        CHECK(!reg.has_work(tbl, &rk)); // block_count 9 < 100

        reg.set_min_vehicle_block_count(1u);
        CHECK(reg.has_work(tbl, &rk) && rk == kPsoRootVehicle);

        // bad_mod fails on zero-kit match and rolls back; good_mod still commits cleanly!
        auto commits = reg.apply(tbl, kPsoRootVehicle, &BumpArena::alloc, &bump, true);
        CHECK(commits.size() == 1u);
        const auto stats = reg.get_stats();
        CHECK(stats.files_rejected == 1u && stats.files_edited == 1u);
        CHECK((stats.edited_mask & (VISE_MODSHOP_EDIT_BIT_PARTS | VISE_MODSHOP_EDIT_BIT_CARS)) ==
              (VISE_MODSHOP_EDIT_BIT_PARTS | VISE_MODSHOP_EDIT_BIT_CARS));

        // Verify stock tyre part got SOLD_IN = 0x800 and SOLD_AS = 0x77770004.
        CHECK(rd_u32(parts_buf.data() + 48u) == 0x77770004u);
        CHECK(rd_u64(parts_buf.data() + 56u) == kModShopSoldInBit);

        // Verify 0xB411FA7E now has 1 existing + 3 new refs (metal, slot, part in order).
        CHECK(rd_u16(root_buf.data() + 8u) == 4u);
        PsoTableEditor inspect(tbl);
        PsoListView ev{};
        CHECK(inspect.list_view(kPsoRootVehicle, 0, 0u, kModShopEverythingList, ev));
        uint8_t refs_bytes[32]{};
        CHECK(inspect.read_now(ev.elem_block, ev.elem_off, refs_bytes, 32u));
        int b1 = -1, b2 = -1, b3 = -1;
        uint64_t o1 = 0u, o2 = 0u, o3 = 0u;
        pso_ref_decode(rd_u64(refs_bytes + 8u), b1, o1);
        pso_ref_decode(rd_u64(refs_bytes + 16u), b2, o2);
        pso_ref_decode(rd_u64(refs_bytes + 24u), b3, o3);
        CHECK(inspect.block_kind(b1) == kModShopMetalKind);
        CHECK(inspect.block_kind(b2) == kModShopSlotKind);
        CHECK(inspect.block_kind(b3) == kModShopPartKind);

        // Verify KIT got both parts appended (1 stock + 2 new = 3) and both slots (1 + 2 = 3).
        CHECK(rd_u16(kit_buf.data() + 16u) == 3u);
        CHECK(rd_u16(kit_buf.data() + 32u) == 3u);

        commits[0].put_back(true);
        CHECK(tbl.blocks == blocks && tbl.block_count == 9u);
        CHECK(rd_u64(parts_buf.data() + 56u) == 0u);
    }

    // 3. Shop builder: full 0xA0FDCBA2 -> 0x3CCEB8F5 -> 0xBB56EFE1 tab creation + offers
    //    (with leading 0x100 base member on both 0xA0FDCBA2 and 0xBE8EEB8D!).
    {
        const PsoMember menu_root_m[] = {
            make_member(kModShopMemberSkipName, 0u, 20u), // base member skipped by first_field
            make_member(0x80000010u, 8u, 20u),            // first_field = CAR_SHOP
            make_member(kModShopPagesList, 16u, 82u, 3u),
            make_member(kModShopMemberSkipName, 0u, 7u),  // list element descriptor (name 0x100)
        };
        const PsoMember page_m[] = {
            make_member(0x80000012u, 0u, 20u),            // page hash at +0
            make_member(0x80000013u, 4u, 20u),            // slot/meta u32 at +4
            make_member(kModShopPagesList, 8u, 82u, 3u),  // child refs
            make_member(kModShopMemberSkipName, 0u, 7u),  // list element descriptor (name 0x100)
        };
        const PsoMember offers_m[] = {
            make_member(kModShopMemberSkipName, 0u, 20u), // base member skipped by first_field
            make_member(0x80000001u, 8u, 20u),            // first_field = CAR_SHOP at +8!
            make_member(kModShopOffersList, 16u, 82u, 3u),
            make_member(kModShopMemberSkipName, 0u, 8u),  // 8-byte {group, list} pair descriptor
        };
        const PsoMember root_m[] = {make_member(0x80000003u, 0u, 20u)};
        const PsoShape shapes[] = {
            make_shape(kPsoRootShop, root_m, 1u, 8u),
            make_shape(kModShopMenuRootShape, menu_root_m, 4u, 32u),
            make_shape(kModShopPageShape, page_m, 4u, 24u),
            make_shape(kModShopOffersShape, offers_m, 4u, 32u),
        };

        // 6 PAGE records inside block 2 (stride 24):
        //   [0]: root page 0x3CCEB8F5 -> children: [bodywork]
        //   [1]: bodywork  0xBB56EFE1 -> children: [bull_parent, glass_parent]
        //   [2]: bull_par  0xC7C5551F -> children: [bull_list]
        //   [3]: bull_list 0x017D9A0A (slot = BULL_SLOT at +4)
        //   [4]: glass_par 0x264BBAB3 -> children: [glass_list]
        //   [5]: glass_lst 0x40710D59
        std::vector<uint8_t> root_buf(8u, 0u);
        std::vector<uint8_t> menu_root_buf(32u, 0u);
        std::vector<uint8_t> pages_buf(6u * 24u, 0u);
        std::vector<uint8_t> mr_refs(8u, 0u);
        std::vector<uint8_t> p0_refs(8u, 0u);
        std::vector<uint8_t> body_refs(16u, 0u);
        std::vector<uint8_t> bull_refs(8u, 0u);
        std::vector<uint8_t> glass_refs(8u, 0u);
        std::vector<uint8_t> offers_rec(32u, 0u);
        std::vector<uint8_t> pairs(16u, 0u);

        // menu_root (block 1): +0 = 0x100 dummy, +8 = CAR_SHOP, +16 = PAGES -> block 3
        wr_u32(menu_root_buf.data() + 0u, 0xDEADBEEFu);
        wr_u32(menu_root_buf.data() + 8u, kModShopCarShop);
        wr_u64(menu_root_buf.data() + 16u, pso_ref_encode(3, 0u));
        wr_u16(menu_root_buf.data() + 24u, 1u);
        wr_u16(menu_root_buf.data() + 26u, 1u);
        wr_u64(mr_refs.data(), pso_ref_encode(2, 0u * 24u));

        // Page 0: 0x3CCEB8F5 -> block 4 -> page 1 (Bodywork)
        wr_u32(pages_buf.data() + 0u * 24u, kModShopRootPage);
        wr_u64(pages_buf.data() + 0u * 24u + 8u, pso_ref_encode(4, 0u));
        wr_u16(pages_buf.data() + 0u * 24u + 16u, 1u);
        wr_u16(pages_buf.data() + 0u * 24u + 18u, 1u);
        wr_u64(p0_refs.data(), pso_ref_encode(2, 1u * 24u));

        // Page 1: Bodywork -> block 5 -> [page 2 (bull_par), page 4 (glass_par)]
        wr_u32(pages_buf.data() + 1u * 24u, kModShopBodyworkPage);
        wr_u64(pages_buf.data() + 1u * 24u + 8u, pso_ref_encode(5, 0u));
        wr_u16(pages_buf.data() + 1u * 24u + 16u, 2u);
        wr_u16(pages_buf.data() + 1u * 24u + 18u, 2u);
        wr_u64(body_refs.data() + 0u, pso_ref_encode(2, 2u * 24u));
        wr_u64(body_refs.data() + 8u, pso_ref_encode(2, 4u * 24u));

        // Page 2: bull_par -> block 6 -> [page 3 (bull_list)]
        wr_u32(pages_buf.data() + 2u * 24u, kModShopBullParentPage);
        wr_u64(pages_buf.data() + 2u * 24u + 8u, pso_ref_encode(6, 0u));
        wr_u16(pages_buf.data() + 2u * 24u + 16u, 1u);
        wr_u16(pages_buf.data() + 2u * 24u + 18u, 1u);
        wr_u64(bull_refs.data(), pso_ref_encode(2, 3u * 24u));

        // Page 3: bull_list
        wr_u32(pages_buf.data() + 3u * 24u, kModShopBullList);
        wr_u32(pages_buf.data() + 3u * 24u + 4u, kModShopBullSlot);

        // Page 4: glass_par -> block 7 -> [page 5 (glass_list)]
        wr_u32(pages_buf.data() + 4u * 24u, kModShopGlassParentPage);
        wr_u64(pages_buf.data() + 4u * 24u + 8u, pso_ref_encode(7, 0u));
        wr_u16(pages_buf.data() + 4u * 24u + 16u, 1u);
        wr_u16(pages_buf.data() + 4u * 24u + 18u, 1u);
        wr_u64(glass_refs.data(), pso_ref_encode(2, 5u * 24u));

        // Page 5: glass_list
        wr_u32(pages_buf.data() + 5u * 24u, kModShopGlassList);

        // offers_rec (block 8): +0 = 0x100 dummy, +8 = CAR_SHOP, +16 = offers list -> block 9
        wr_u32(offers_rec.data() + 0u, 0xCAFEBABEu);
        wr_u32(offers_rec.data() + 8u, kModShopCarShop);
        wr_u64(offers_rec.data() + 16u, pso_ref_encode(9, 0u));
        wr_u16(offers_rec.data() + 24u, 2u);
        wr_u16(offers_rec.data() + 26u, 2u);
        wr_u32(pairs.data() + 0u, kModShopBesideBumperGroup);
        wr_u32(pairs.data() + 4u, kModShopBullList);
        wr_u32(pairs.data() + 8u, kModShopBesideBumperGroup);
        wr_u32(pairs.data() + 12u, kModShopRearList);

        PsoBlock blocks[] = {
            {kPsoRootShop, 8u, root_buf.data()},
            {kModShopMenuRootShape, 32u, menu_root_buf.data()},
            {kModShopPageShape, static_cast<uint32_t>(pages_buf.size()), pages_buf.data()},
            {0x80000020u, 8u, mr_refs.data()},
            {0x80000021u, 8u, p0_refs.data()},
            {0x80000022u, 16u, body_refs.data()},
            {0x80000023u, 8u, bull_refs.data()},
            {0x80000024u, 8u, glass_refs.data()},
            {kModShopOffersShape, 32u, offers_rec.data()},
            {0x80000010u, 16u, pairs.data()},
        };
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 4u, blocks, 10u, nullptr};

        // Missing offer anchor fails cleanly.
        {
            ModShopRegistry reg;
            ModShopMod m{};
            m.id = "missing_anchor";
            m.tab = modshop_joaat("durability_tab");
            ModShopPart p{};
            p.id = "p1";
            p.item = 0x11u;
            p.list = 0x99990001u;
            p.offer_group = kModShopBesideGlassGroup;
            p.offer_anchor = kModShopGlassList; // not present in pairs!
            p.offer_after = 1u;
            m.parts.push_back(p);
            std::string err;
            CHECK(reg.add(std::move(m), err));
            auto c = reg.apply(tbl, kPsoRootShop, &BumpArena::alloc, &bump, false);
            CHECK(c.empty());
            CHECK(rd_u16(offers_rec.data() + 24u) == 2u);
            CHECK(rd_u16(pages_buf.data() + 1u * 24u + 16u) == 2u);
        }

        // Full tab creation + present anchor (BULL_LIST, after=1) succeeds!
        {
            ModShopRegistry reg;
            ModShopMod m{};
            m.id = "good_tab_and_anchor";
            m.tab = modshop_joaat("durability_tab");
            ModShopPart p1{};
            p1.id = "p1";
            p1.item = 0x12u;
            p1.slot = 0x44440012u;
            p1.list = 0x99990002u;
            p1.offer_group = kModShopBesideBumperGroup;
            p1.offer_anchor = kModShopBullList;
            p1.offer_after = 1u;
            m.parts.push_back(p1);
            ModShopPart p2{};
            p2.id = "p2_win";
            p2.item = 0x13u;
            p2.list = 0x99990003u;
            p2.clone_from_glass_list = true;
            m.parts.push_back(p2);
            std::string err;
            CHECK(reg.add(std::move(m), err));
            auto c = reg.apply(tbl, kPsoRootShop, &BumpArena::alloc, &bump, false);
            CHECK(c.size() == 1u);
            // Bodywork now has 3 children (bull_par, glass_par, durability_tab)!
            CHECK(rd_u16(pages_buf.data() + 1u * 24u + 16u) == 3u);
            // Offers now has 3 pairs with 0x99990002 inserted between BULL_LIST and REAR_LIST.
            CHECK(rd_u16(offers_rec.data() + 24u) == 3u);

            PsoTableEditor inspect(tbl);
            PsoListView bpv{};
            CHECK(inspect.list_view(kModShopPageShape, 2, 1u * 24u, kModShopPagesList, bpv));
            CHECK(bpv.count == 3u);
            uint8_t tab_ref_b[8]{};
            CHECK(inspect.read_now(bpv.elem_block, bpv.elem_off + 16u, tab_ref_b, 8u));
            int tb = -1;
            uint64_t toff = 0u;
            pso_ref_decode(rd_u64(tab_ref_b), tb, toff);
            uint8_t tab_id_b[4]{};
            CHECK(inspect.read_now(tb, toff, tab_id_b, 4u));
            CHECK(rd_u32(tab_id_b) == modshop_joaat("durability_tab"));

            PsoListView tab_children{};
            CHECK(inspect.list_view(kModShopPageShape, tb, toff, kModShopPagesList, tab_children));
            CHECK(tab_children.count == 2u);

            PsoListView ov{};
            CHECK(inspect.list_view(kModShopOffersShape, 8, 0u, kModShopOffersList, ov));
            uint8_t out_pairs[24]{};
            CHECK(inspect.read_now(ov.elem_block, ov.elem_off, out_pairs, 24u));
            CHECK(rd_u32(out_pairs + 4u) == kModShopBullList);
            CHECK(rd_u32(out_pairs + 12u) == 0x99990002u);
            CHECK(rd_u32(out_pairs + 20u) == kModShopRearList);

            if (!c.empty())
                c[0].put_back(true);
            CHECK(rd_u16(offers_rec.data() + 24u) == 2u);
            CHECK(rd_u16(pages_buf.data() + 1u * 24u + 16u) == 2u);
        }
    }

    // 4. Unlocks inside list-element block (not directly embedded on root) + Items zero-init
    //    category row & single GLASS_CATEGORY GOES insert + prices missing-2500 fail + copy_inside
    //    member-first ordering (chained swaps don't double-swap embedded struct; shared blob caught
    //    before swaps).
    {
        // 4a. Unlocks inside a list-element block (block 1 has shape kListElem containing 0x36A33199).
        constexpr uint32_t kListElem = 0x61000001u;
        constexpr uint32_t kUnlockRow = 0x61000002u;
        const PsoMember root_m[] = {
            make_member(0x61000010u, 0u, 82u, 1u),
            make_member(0x61000011u, 0u, 5u, 0u, kListElem),
        };
        const PsoMember elem_m[] = {
            make_member(0x61000012u, 0u, 20u),
            make_member(0x61000013u, 8u, 5u, 0u, kModShopUnlockOwner),
        };
        const PsoMember owner_m[] = {
            make_member(kModShopUnlockList, 0u, 82u, 1u),
            make_member(0x61000014u, 0u, 5u, 0u, kUnlockRow),
        };
        const PsoMember row_m[] = {make_member(0x61000015u, 0u, 8u)};
        const PsoShape shapes[] = {
            make_shape(kPsoRootUnlocks, root_m, 2u, 16u),
            make_shape(kListElem, elem_m, 2u, 24u),
            make_shape(kModShopUnlockOwner, owner_m, 2u, 16u),
            make_shape(kUnlockRow, row_m, 1u, 8u),
        };
        std::vector<uint8_t> rbuf(16u, 0u), ebuf(24u, 0u), ubuf(8u, 0u);
        wr_u64(rbuf.data(), pso_ref_encode(1, 0u));
        wr_u16(rbuf.data() + 8u, 1u);
        wr_u16(rbuf.data() + 10u, 1u);
        wr_u64(ebuf.data() + 8u, pso_ref_encode(2, 0u));
        wr_u16(ebuf.data() + 16u, 1u);
        wr_u16(ebuf.data() + 18u, 1u);
        wr_u64(ubuf.data(), kModShopGlassItem);
        PsoBlock blocks[] = {
            {kPsoRootUnlocks, 16u, rbuf.data()},
            {kListElem, 24u, ebuf.data()},
            {kUnlockRow, 8u, ubuf.data()},
        };
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 4u, blocks, 3u, nullptr};

        ModShopRegistry reg;
        ModShopMod m{};
        m.id = "unlock_in_list";
        ModShopPart p{};
        p.id = "p1";
        p.item = 0x61610001u;
        m.parts.push_back(p);
        std::string err;
        CHECK(reg.add(std::move(m), err));
        auto c = reg.apply(tbl, kPsoRootUnlocks, &BumpArena::alloc, &bump, false);
        CHECK(c.size() == 1u);
        CHECK(rd_u16(ebuf.data() + 16u) == 2u);
        c[0].put_back(true);
        CHECK(rd_u16(ebuf.data() + 16u) == 1u);
    }

    // 4b. copy_inside member-first ordering: chained swaps {A->B, B->C} must NOT double-swap
    //     embedded type 5 struct, and non-zero shared blob must fail even if swap.from matches it.
    {
        constexpr uint32_t kOuter = 0x62000001u;
        constexpr uint32_t kInner = 0x62000002u;
        constexpr uint32_t kA = 0x11112222u;
        constexpr uint32_t kB = 0x33334444u;
        constexpr uint32_t kC = 0x55556666u;
        const PsoMember outer_m[] = {
            make_member(0x62000010u, 0u, 20u),
            make_member(0x62000011u, 4u, 5u, 0u, kInner),
        };
        const PsoMember inner_m[] = {make_member(0x62000012u, 0u, 20u)};
        const PsoShape shapes[] = {
            make_shape(kOuter, outer_m, 2u, 8u),
            make_shape(kInner, inner_m, 1u, 4u),
        };
        std::vector<uint8_t> obuf(8u, 0u);
        wr_u32(obuf.data() + 0u, kA);
        wr_u32(obuf.data() + 4u, kA);
        PsoBlock blocks[] = {{kOuter, 8u, obuf.data()}};
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 2u, blocks, 1u, nullptr};

        PsoTableEditor ed(tbl);
        const PsoSwap swaps[2] = {{kA, kB}, {kB, kC}};
        PsoEditRules rules{};
        rules.swaps = swaps;
        rules.swap_count = 2;
        const uint64_t cloned = ed.copy_below(pso_ref_encode(0, 0u), &rules, 0);
        CHECK(!ed.failed());
        int cb = -1;
        uint64_t coff = 0u;
        pso_ref_decode(cloned, cb, coff);
        uint8_t out_b[8]{};
        CHECK(ed.read_now(cb, coff, out_b, 8u));
        CHECK(rd_u32(out_b + 0u) == kB);
        CHECK(rd_u32(out_b + 4u) == kB); // NOT kC (no double-swap)!

        // Shared blob non-zero word matching swap.from -> 0 must still fail!
        constexpr uint32_t kSharedShape = 0x62000003u;
        const PsoMember sm[] = {make_member(0x62000013u, 0u, 12u)};
        const PsoShape sshapes[] = {make_shape(kSharedShape, sm, 1u, 8u)};
        std::vector<uint8_t> sbuf(8u, 0u);
        wr_u32(sbuf.data(), kA);
        PsoBlock sblocks[] = {{kSharedShape, 8u, sbuf.data()}};
        PsoTables stbl{pso_ref_encode(0, 0u), sshapes, 1u, sblocks, 1u, nullptr};
        PsoTableEditor sed(stbl);
        const PsoSwap zswap{kA, 0u};
        PsoEditRules srules{&zswap, 1, nullptr, nullptr};
        (void)sed.copy_below(pso_ref_encode(0, 0u), &srules, 0);
        CHECK(sed.failed());
    }

    // 4c. build_prices: passes when only kModShopPriceLists[1] (0x11F28028) has stock 2500
    //     while the other 3 lists have 0 (real 1.0.2.1 catalog_price_sp layout), and fails
    //     when all 4 lists have 0 (no stock 2500 rewritten).
    {
        constexpr uint32_t kPriceRow = 0x63000001u;
        const PsoMember rm[] = {
            make_member(kModShopPriceLists[0], 0u, 82u, 4u),
            make_member(kModShopPriceLists[1], 16u, 82u, 4u),
            make_member(kModShopPriceLists[2], 32u, 82u, 4u),
            make_member(kModShopPriceLists[3], 48u, 82u, 4u),
            make_member(kModShopMemberSkipName, 0u, 5u, 0u, kPriceRow),
        };
        const PsoMember rowm[] = {
            make_member(0x63000003u, 0u, 8u),
            make_member(0x63000004u, 8u, 5u, 0u, kModShopCashShape),
        };
        const PsoMember cm[] = {
            make_member(0x63000005u, 0u, 20u),
            make_member(kModShopCashAmountMember, 4u, 20u),
        };
        const PsoShape shapes[] = {
            make_shape(kPsoRootPrices, rm, 5u, 64u),
            make_shape(kPriceRow, rowm, 2u, 16u),
            make_shape(kModShopCashShape, cm, 2u, 8u),
        };
        std::vector<uint8_t> rbuf(64u, 0u);
        std::array<std::vector<uint8_t>, 4> lbufs;
        for (std::size_t i = 0u; i < 4u; ++i) {
            lbufs[i].assign(16u, 0u);
            wr_u64(lbufs[i].data(), kModShopGlassItem);
            wr_u32(lbufs[i].data() + 8u, kModShopCashCurrency);
            wr_u32(lbufs[i].data() + 12u, 0u); // all 4 lists have 0 -> must fail
            wr_u64(rbuf.data() + i * 16u, pso_ref_encode(static_cast<int>(i + 1u), 0u));
            wr_u16(rbuf.data() + i * 16u + 8u, 1u);
            wr_u16(rbuf.data() + i * 16u + 10u, 1u);
        }
        PsoBlock blocks[] = {
            {kPsoRootPrices, 64u, rbuf.data()},
            {kPriceRow, 16u, lbufs[0].data()},
            {kPriceRow, 16u, lbufs[1].data()},
            {kPriceRow, 16u, lbufs[2].data()},
            {kPriceRow, 16u, lbufs[3].data()},
        };
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 3u, blocks, 5u, nullptr};

        // Case A: all 4 lists have amount 0 -> rejected.
        {
            ModShopRegistry reg;
            ModShopMod m{};
            m.id = "price_all_zero";
            ModShopPart p{};
            p.id = "p1";
            p.item = 0x63630001u;
            p.price = 15000u;
            p.has_price = true;
            m.parts.push_back(p);
            std::string err;
            CHECK(reg.add(std::move(m), err));
            auto c = reg.apply(tbl, kPsoRootPrices, &BumpArena::alloc, &bump, false);
            CHECK(c.empty());
            CHECK(reg.get_stats().files_rejected == 1u);
        }

        // Case B: only kModShopPriceLists[1] (0x11F28028) has 2500, others have 0 -> passes!
        wr_u32(lbufs[1].data() + 12u, kModShopGlassStockPrice);
        {
            ModShopRegistry reg;
            ModShopMod m{};
            m.id = "price_list1_only";
            ModShopPart p{};
            p.id = "p1";
            p.item = 0x63630002u;
            p.price = 17500u;
            p.has_price = true;
            m.parts.push_back(p);
            std::string err;
            CHECK(reg.add(std::move(m), err));
            auto c = reg.apply(tbl, kPsoRootPrices, &BumpArena::alloc, &bump, true);
            CHECK(c.size() == 1u);
            uint32_t live_p = 0u;
            CHECK(reg.get_price(0x63630002u, live_p) && live_p == 17500u);
            if (!c.empty())
                c[0].put_back(true);
        }
    }

    // 4d. build_items zero-initializes new KINDS category row (no aliased sibling fields)
    //     and inserts windows fits into GLASS_CATEGORY GOES once across multiple cars.
    {
        constexpr uint32_t kItemRow = 0x64000001u;
        constexpr uint32_t kHasRow = 0x64000002u;
        constexpr uint32_t kCarCat1 = 0x64000101u;
        constexpr uint32_t kCarCat2 = 0x64000102u;
        constexpr uint32_t kNewCat = 0x64000200u;
        constexpr uint32_t kWinFits = 0x64000300u;
        constexpr uint32_t kBumperFits = 0x64000301u;

        const PsoMember root_m[] = {
            make_member(0x64000010u, 0u, 5u, 0u, kModShopItemContainer),
            make_member(kModShopKindsList, 16u, 82u, 2u),
            make_member(0x64000011u, 0u, 5u, 0u, kModShopKindShape),
        };
        const PsoMember cont_m[] = {
            make_member(kModShopItemRows, 0u, 82u, 1u),
            make_member(0x64000012u, 0u, 5u, 0u, kItemRow),
        };
        const PsoMember irow_m[] = {make_member(0x64000013u, 0u, 8u)};
        const PsoMember kind_m[] = {
            make_member(0x64000014u, 0u, 8u),              // u64 id at +0
            make_member(kModShopGoesList, 8u, 82u, 4u),    // GOES u32 list at +8
            make_member(kModShopHasList, 24u, 82u, 5u),    // HAS 12B row list at +24
            make_member(0x64000015u, 40u, 20u),            // extra non-zero field on GLASS_CATEGORY
            make_member(0x64000016u, 0u, 20u),             // u32 element
            make_member(0x64000017u, 0u, 5u, 0u, kHasRow), // HAS row element
        };
        const PsoMember has_m[] = {make_member(0x64000018u, 0u, 20u)};
        const PsoShape shapes[] = {
            make_shape(kPsoRootItems, root_m, 3u, 32u),
            make_shape(kModShopItemContainer, cont_m, 2u, 16u),
            make_shape(kItemRow, irow_m, 1u, 8u),
            make_shape(kModShopKindShape, kind_m, 6u, 48u),
            make_shape(kHasRow, has_m, 1u, 12u),
        };

        std::vector<uint8_t> rbuf(32u, 0u);
        std::vector<uint8_t> irows(8u, 0u);
        std::vector<uint8_t> kinds(3u * 48u, 0u); // sorted by u64 id: kCarCat1, kCarCat2, GLASS_CATEGORY
        std::vector<uint8_t> glass_goes(4u, 0u);
        std::vector<uint8_t> car1_has(12u, 0u);
        std::vector<uint8_t> car2_has(12u, 0u);

        wr_u64(irows.data(), kModShopGlassItem);
        wr_u64(rbuf.data() + 0u, pso_ref_encode(1, 0u));
        wr_u16(rbuf.data() + 8u, 1u);
        wr_u16(rbuf.data() + 10u, 1u);
        wr_u64(rbuf.data() + 16u, pso_ref_encode(2, 0u));
        wr_u16(rbuf.data() + 24u, 3u);
        wr_u16(rbuf.data() + 26u, 3u);

        // [0]: kCarCat1
        wr_u64(kinds.data() + 0u * 48u, kCarCat1);
        wr_u64(kinds.data() + 0u * 48u + 24u, pso_ref_encode(4, 0u));
        wr_u16(kinds.data() + 0u * 48u + 32u, 1u);
        wr_u16(kinds.data() + 0u * 48u + 34u, 1u);
        wr_u32(car1_has.data(), 0x10000001u);

        // [1]: kCarCat2
        wr_u64(kinds.data() + 1u * 48u, kCarCat2);
        wr_u64(kinds.data() + 1u * 48u + 24u, pso_ref_encode(5, 0u));
        wr_u16(kinds.data() + 1u * 48u + 32u, 1u);
        wr_u16(kinds.data() + 1u * 48u + 34u, 1u);
        wr_u32(car2_has.data(), 0x10000001u);

        // [2]: GLASS_CATEGORY (0x91C55B9E > kCarCat2) with non-zero canary at +40
        wr_u64(kinds.data() + 2u * 48u, kModShopGlassCategory);
        wr_u64(kinds.data() + 2u * 48u + 8u, pso_ref_encode(3, 0u));
        wr_u16(kinds.data() + 2u * 48u + 16u, 1u);
        wr_u16(kinds.data() + 2u * 48u + 18u, 1u);
        wr_u32(kinds.data() + 2u * 48u + 40u, 0xCAFEBABEu); // must NOT copy to new category!
        wr_u32(glass_goes.data(), 0x10000002u);

        PsoBlock blocks[] = {
            {kPsoRootItems, 32u, rbuf.data()},
            {kItemRow, 8u, irows.data()},
            {kModShopKindShape, static_cast<uint32_t>(kinds.size()), kinds.data()},
            {0x64000020u, 4u, glass_goes.data()},
            {kHasRow, 12u, car1_has.data()},
            {kHasRow, 12u, car2_has.data()},
        };
        PsoTables tbl{pso_ref_encode(0, 0u), shapes, 5u, blocks, 6u, nullptr};

        ModShopRegistry reg;
        ModShopMod m{};
        m.id = "items_mod";
        m.categories_without_glass = {kCarCat1, kCarCat2};
        ModShopPart p1{};
        p1.id = "bumper";
        p1.item = 0x64640001u;
        p1.part = 0x64640002u;
        p1.category = kNewCat;
        p1.fits = kBumperFits;
        m.parts.push_back(p1);
        ModShopPart p2{};
        p2.id = "windows";
        p2.item = kModShopGlassItem;
        p2.part = kModShopGlassPart;
        p2.fits = kWinFits;
        m.parts.push_back(p2);
        std::string err;
        CHECK(reg.add(std::move(m), err));

        auto c = reg.apply(tbl, kPsoRootItems, &BumpArena::alloc, &bump, false);
        CHECK(c.size() == 1u);
        CHECK(rd_u16(rbuf.data() + 24u) == 4u); // 3 existing + 1 new category

        // Verify new category row has 0 at offset +40 (not 0xCAFEBABE from GLASS_CATEGORY).
        PsoTableEditor inspect(tbl);
        uint32_t new_cat_idx = 0u;
        CHECK(inspect.find_key(kPsoRootItems, 0, 0u, kModShopKindsList, kNewCat, &new_cat_idx));
        PsoListView kv{};
        CHECK(inspect.list_view(kPsoRootItems, 0, 0u, kModShopKindsList, kv));
        uint8_t new_cat_row[48]{};
        CHECK(inspect.read_now(kv.elem_block,
                               kv.elem_off + static_cast<uint64_t>(new_cat_idx) * 48u,
                               new_cat_row, 48u));
        CHECK(rd_u32(new_cat_row + 40u) == 0u);

        // Verify GLASS_CATEGORY's GOES list got kWinFits inserted cleanly (count == 2).
        CHECK(rd_u16(kinds.data() + 2u * 48u + 16u) == 2u);
        // Verify both car categories got both fits (1 + 2 = 3).
        CHECK(rd_u16(kinds.data() + 0u * 48u + 32u) == 3u);
        CHECK(rd_u16(kinds.data() + 1u * 48u + 32u) == 3u);
        c[0].put_back(true);
    }

#if defined(_WIN32) && (defined(_M_X64) || defined(__x86_64__))
    // 5. Verify InlineHook::install accepts the exact 16-byte slices of kPsoCopyPrologue
    //    and kPsoFixPrologue on live RX stubs (regression for expected_prologue.size() == patch_len).
    {
        auto* page = static_cast<uint8_t*>(
            VirtualAlloc(nullptr, 4096u, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE));
        CHECK(page != nullptr);
        if (page != nullptr) {
            uint8_t* copy_stub = page + 0u;
            uint8_t* fix_stub = page + 256u;
            std::memcpy(copy_stub, kPsoCopyPrologue.data(), kPsoCopyPrologue.size());
            std::memcpy(fix_stub, kPsoFixPrologue.data(), kPsoFixPrologue.size());

            auto dummy_detour = +[]() noexcept {};
            InlineHook copy_h{};
            InlineHook fix_h{};
            std::atomic<void*> copy_tramp{nullptr};
            std::atomic<void*> fix_tramp{nullptr};
            std::string herr;

            CHECK(copy_h.install(copy_stub, reinterpret_cast<void*>(dummy_detour),
                                 std::span<const uint8_t>(kPsoCopyPrologue).first(kPsoPatchLen),
                                 kPsoPatchLen, &herr, &copy_tramp));
            CHECK(fix_h.install(fix_stub, reinterpret_cast<void*>(dummy_detour),
                                std::span<const uint8_t>(kPsoFixPrologue).first(kPsoPatchLen),
                                kPsoPatchLen, &herr, &fix_tramp));
            CHECK(copy_tramp.load() != nullptr && fix_tramp.load() != nullptr);
            CHECK(fix_h.uninstall());
            CHECK(copy_h.uninstall());
            CHECK(std::memcmp(copy_stub, kPsoCopyPrologue.data(), kPsoCopyPrologue.size()) == 0);
            CHECK(std::memcmp(fix_stub, kPsoFixPrologue.data(), kPsoFixPrologue.size()) == 0);
            (void)VirtualFree(page, 0u, MEM_RELEASE);
        }
    }
#endif
}

} // namespace

int main()
{
    test_joaat_and_ref_codec();
    test_t1_three_list_types_unaligned();
    test_t2_t5_clone_row_and_idempotency();
    test_t3_t4_insert_and_append();
    test_t6_malformed_rejection();
    test_t7_rollback_and_put_back();
    test_t8_copy_depth_and_shared_blobs();
    test_t9_t10_json_parser();
    test_mod_package_and_registry_e2e();
    test_modshop_all_builders_and_isolation();

    if (g_failures != 0) {
        std::fprintf(stderr, "modshop_tables_tests: %d failure(s)\n", g_failures);
        return 1;
    }
    std::printf("modshop_tables_tests: ok\n");
    return 0;
}
