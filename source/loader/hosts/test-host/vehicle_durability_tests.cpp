// Offline & Windows x64 unit tests for VISE's Vehicle Deformation (Crumple)
// and Crash-Glass / Windscreen-Ejection Protection subsystem.

#include "hook_test_page.hpp"

#include <vise/vehicle_durability.hpp>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

namespace {

using namespace vise::core;

int g_failures = 0;

#undef CHECK
#define CHECK(expr)                                                                        \
    do {                                                                                   \
        if (!(expr)) {                                                                     \
            std::fprintf(stderr, "%s:%d: CHECK failed: %s\n", __FILE__, __LINE__, #expr);  \
            ++g_failures;                                                                  \
        }                                                                                  \
    } while (0)

bool approx(float a, float b, float eps = 1e-5f) noexcept
{
    return std::fabs(a - b) <= eps;
}

bool approx_d(double a, double b, double eps = 1e-5) noexcept
{
    return std::fabs(a - b) <= eps;
}

// ---------------------------------------------------------------------------
// Compile-time cross-check of verified 1.0.2.1 RVAs, prologues, offsets
// ---------------------------------------------------------------------------

static_assert(kCrumpleStepRva == 0x010720B0u);
static_assert(kCrumpleStepPatchLen == 19u);
static_assert(kCrumpleStepPrologue.size() == 64u);
static_assert(kCrumpleStepPrologue[0] == 0x41u && kCrumpleStepPrologue[15] == 0x29u &&
              kCrumpleStepPrologue[63] == 0x66u);

static_assert(kGlassTakeHitRva == 0x00F81230u);
static_assert(kGlassTakeHitPatchLen == 16u);
static_assert(kGlassTakeHitPrologue.size() == 64u);
static_assert(kGlassTakeHitPrologue[0] == 0x41u && kGlassTakeHitPrologue[15] == 0x58u &&
              kGlassTakeHitPrologue[63] == 0xC4u);

static_assert(kGlassMayBeHitRva == 0x00F82720u);
static_assert(kGlassMayBeHitPatchLen == 14u);
static_assert(kGlassMayBeHitPrologue.size() == 64u);
static_assert(kGlassMayBeHitPrologue[0] == 0x41u && kGlassMayBeHitPrologue[13] == 0x02u &&
              kGlassMayBeHitPrologue[63] == 0xC9u);

static_assert(kGlassPieceHitRva == 0x00F81CA0u);
static_assert(kGlassPieceHitPatchLen == 15u);
static_assert(kGlassPieceHitPrologue.size() == 64u);
static_assert(kGlassPieceHitPrologue[0] == 0x56u && kGlassPieceHitPrologue[14] == 0x00u &&
              kGlassPieceHitPrologue[63] == 0x48u);

static_assert(kGlassThrownRva == 0x03854650u);
static_assert(kGlassThrownPatchLen == 15u);
static_assert(kGlassThrownPrologue.size() == 64u);
static_assert(kGlassThrownPrologue[0] == 0x41u && kGlassThrownPrologue[14] == 0x00u &&
              kGlassThrownPrologue[63] == 0xB4u);

static_assert(kGlassHelperStateOfRva == 0x0502B780u &&
              kGlassHelperStateOfPrologue[0] == 0x89u && kGlassHelperStateOfPrologue[15] == 0xE1u);
static_assert(kGlassHelperPiecesOfRva == 0x04E258F0u &&
              kGlassHelperPiecesOfPrologue[0] == 0x56u && kGlassHelperPiecesOfPrologue[15] == 0x02u);
static_assert(kGlassHelperBoneOfRva == 0x0010A630u &&
              kGlassHelperBoneOfPrologue[0] == 0x56u && kGlassHelperBoneOfPrologue[15] == 0x04u);
static_assert(kGlassHelperPiecesForRva == 0x04E25990u &&
              kGlassHelperPiecesForPrologue[0] == 0xB8u && kGlassHelperPiecesForPrologue[15] == 0xF7u);
static_assert(kGlassHelperWindowPieceRva == 0x04EC0F30u &&
              kGlassHelperWindowPiecePrologue[0] == 0x56u && kGlassHelperWindowPiecePrologue[15] == 0x48u);
static_assert(kGlassHelperPieceGoneRva == 0x04ECA4E0u &&
              kGlassHelperPieceGonePrologue[0] == 0x56u && kGlassHelperPieceGonePrologue[15] == 0x74u);

static_assert(kCrumpleMost == 40);
static_assert(kCrumpleFloats == 29);
static_assert(kCrumpleRowStride == 0x80u);
static_assert(kCrumpleBendOffset == 0x0Cu);
static_assert(kCrumpleBendOffset + kCrumpleFloats * sizeof(float) == kCrumpleRowStride);
static_assert(kCrumpleSkipFlags == 0x05u);
static_assert(kWindowBoneWindscreen == 0x51 && kWindowBoneLast == 0x5E);
static_assert(kVehicleBulletproofBit == 15u);

// ---------------------------------------------------------------------------
// Synthetic buffer helpers (all binary access via std::memcpy)
// ---------------------------------------------------------------------------

template <typename T>
void write_pod(uint8_t* dst, T v) noexcept
{
    std::memcpy(dst, &v, sizeof(v));
}

template <typename T>
T read_pod(const uint8_t* src) noexcept
{
    T v{};
    std::memcpy(&v, src, sizeof(v));
    return v;
}

struct SyntheticMetalFixture {
    // Extra 1-byte offset canary so rows can be deliberately misaligned for UBSan.
    std::vector<uint8_t> metal_storage;
    std::vector<uint8_t> rows_storage;
    std::size_t row_align_offset = 0u;
    int row_count = 0;

    SyntheticMetalFixture(int count, std::size_t align_offset = 0u)
        : metal_storage(0x60u + align_offset, 0u),
          rows_storage(static_cast<std::size_t>(std::max(count, 1)) * kCrumpleRowStride + align_offset, 0u),
          row_align_offset(align_offset),
          row_count(count)
    {
        write_pod<int32_t>(metal() + kCrumpleCountOffset, count);
        write_pod<uintptr_t>(metal() + kCrumpleRowsOffset,
                             reinterpret_cast<uintptr_t>(rows()));
    }

    uint8_t* metal() noexcept { return metal_storage.data() + row_align_offset; }
    uint8_t* rows() noexcept { return rows_storage.data() + row_align_offset; }

    uint8_t* row(int idx) noexcept
    {
        return rows() + static_cast<std::size_t>(idx) * kCrumpleRowStride;
    }

    void set_row(int idx, uint8_t flags, float soft, float fill_val) noexcept
    {
        uint8_t* r = row(idx);
        r[kCrumpleRowFlagsOffset] = flags;
        write_pod<float>(r + kCrumpleRowSoftnessOffset, soft);
        for (int f = 0; f < kCrumpleFloats; ++f)
            write_pod<float>(r + kCrumpleBendOffset + static_cast<std::size_t>(f) * sizeof(float),
                             fill_val);
    }

    void set_bend(int idx, int f, float val) noexcept
    {
        write_pod<float>(row(idx) + kCrumpleBendOffset + static_cast<std::size_t>(f) * sizeof(float),
                         val);
    }

    float get_bend(int idx, int f) const noexcept
    {
        const uint8_t* r = rows_storage.data() + row_align_offset +
                           static_cast<std::size_t>(idx) * kCrumpleRowStride;
        return read_pod<float>(r + kCrumpleBendOffset + static_cast<std::size_t>(f) * sizeof(float));
    }
};

struct FakeHit {
    std::array<uint8_t, kGlassHitRecordSize> raw{};

    void set_crash(uint32_t vehicle_number) noexcept
    {
        raw.fill(0u);
        write_pod<uint32_t>(raw.data() + kGlassHitInstigatorOffset, kGlassInstigatorEmpty);
        write_pod<uint32_t>(raw.data() + kGlassHitVehicleNumOffset, vehicle_number);
        write_pod<uint32_t>(raw.data() + kGlassHitWeaponOffset, kGlassCrashWeaponSentinel);
        write_pod<uint32_t>(raw.data() + kGlassHitSecondaryOffset, 0u);
        write_pod<uint32_t>(raw.data() + kGlassHitTertiaryOffset, 0u);
    }

    void set_gunshot(uint32_t instigator, uint32_t vehicle_number, uint32_t weapon = 1u) noexcept
    {
        raw.fill(0u);
        write_pod<uint32_t>(raw.data() + kGlassHitInstigatorOffset, instigator);
        write_pod<uint32_t>(raw.data() + kGlassHitVehicleNumOffset, vehicle_number);
        write_pod<uint32_t>(raw.data() + kGlassHitWeaponOffset, weapon);
        write_pod<uint32_t>(raw.data() + kGlassHitSecondaryOffset, 0u);
        write_pod<uint32_t>(raw.data() + kGlassHitTertiaryOffset, 0u);
    }
};

struct FakeCar {
    std::array<uint8_t, kVehicleMinRecordSize> raw{};

    FakeCar(uint8_t kind = entity_type_vehicle, uint32_t number = 7u) noexcept
    {
        raw[entity_type_offset] = kind;
        write_pod<uint32_t>(raw.data() + kVehicleNumberOffset, number);
    }
};

struct FakeGlassPiece {
    std::array<uint8_t, kGlassPieceMinSize> raw{};

    FakeGlassPiece(uint8_t flags = 0u, uint8_t kind = 0u) noexcept
    {
        raw[kGlassPieceFlagsOffset] = flags;
        raw[kGlassPieceKindOffset] = kind;
    }
};

// ---------------------------------------------------------------------------
// Crumple unit tests (C1 - C9 + pure apply_crumple_step_scaling cases)
// ---------------------------------------------------------------------------

void test_crumple_pure_scaling()
{
    // C1: Reinforced (strength 8.0 -> softness 0.125) keeps half new delta, volume included.
    {
        std::array<CrumpleRowView, 30> rows{};
        for (auto& r : rows) {
            r.soft = 0.125f;
            r.flags = 0u;
            std::fill(std::begin(r.before), std::end(r.before), 1.0f);
            std::fill(std::begin(r.now), std::end(r.now), 1.4f);
        }
        CrumpleStepView view{};
        view.count = 30;
        view.rows = rows.data();
        view.use_builtin_grades = true;

        const CrumpleStepResult res = apply_crumple_step_scaling(view);
        CHECK(res.scaled_rows == 30);
        CHECK(res.skipped_locked == 0);
        CHECK(res.skipped_no_rule == 0);
        CHECK(approx_d(res.wanted, 30.0 * 0.4, 1e-4));
        CHECK(approx_d(res.kept, 30.0 * 0.2, 1e-4));
        for (const auto& r : rows) {
            for (int f = 0; f < kCrumpleFloats; ++f)
                CHECK(approx(r.now[f], 1.2f));
        }
    }

    // C2: Braced (strength 10.0 -> softness 0.1) keeps a quarter.
    {
        CrumpleRowView row{};
        row.soft = 0.1f;
        row.flags = 0u;
        std::fill(std::begin(row.before), std::end(row.before), 1.0f);
        std::fill(std::begin(row.now), std::end(row.now), 3.0f);
        CrumpleStepView view{};
        view.count = 1;
        view.rows = &row;
        view.use_builtin_grades = true;

        const CrumpleStepResult res = apply_crumple_step_scaling(view);
        CHECK(res.scaled_rows == 1);
        for (int f = 0; f < kCrumpleFloats; ++f)
            CHECK(approx(row.now[f], 1.5f));
    }

    // C3: Stock & boundary softness tests (strict '<' for 0.13f and 0.112f).
    {
        std::array<CrumpleRowView, 7> rows{};
        const float softs[7] = {
            0.4f,             // strength 2.5 -> stock (untouched)
            0.5f,             // strength 2.0 -> stock
            0.0f,             // non-positive -> untouched
            -0.1f,            // negative -> untouched
            1.0f / 7.0f,      // ~0.1428 > 0.13 -> untouched
            0.13f,            // exact boundary 0.13 -> untouched (strict <)
            1.0f / 7.7f,      // ~0.12987 < 0.13, >= 0.112 -> reinforced (0.5)
        };
        for (int i = 0; i < 7; ++i) {
            rows[static_cast<std::size_t>(i)].soft = softs[i];
            std::fill(std::begin(rows[static_cast<std::size_t>(i)].before),
                      std::end(rows[static_cast<std::size_t>(i)].before), 1.0f);
            std::fill(std::begin(rows[static_cast<std::size_t>(i)].now),
                      std::end(rows[static_cast<std::size_t>(i)].now), 3.0f);
        }
        CrumpleStepView view{};
        view.count = 7;
        view.rows = rows.data();
        view.use_builtin_grades = true;
        const CrumpleStepResult res = apply_crumple_step_scaling(view);
        CHECK(res.scaled_rows == 1);
        CHECK(res.skipped_no_rule == 6);
        for (int i = 0; i < 6; ++i)
            CHECK(approx(rows[static_cast<std::size_t>(i)].now[1], 3.0f));
        CHECK(approx(rows[6].now[0], 2.0f));
        CHECK(approx(rows[6].now[1], 2.0f));

        // Exact 0.112f boundary must be reinforced (0.5), NOT braced (0.25).
        CrumpleRowView bnd{};
        bnd.soft = 0.112f;
        std::fill(std::begin(bnd.before), std::end(bnd.before), 1.0f);
        std::fill(std::begin(bnd.now), std::end(bnd.now), 3.0f);
        CrumpleStepView bnd_view{};
        bnd_view.count = 1;
        bnd_view.rows = &bnd;
        bnd_view.use_builtin_grades = true;
        const auto bres = apply_crumple_step_scaling(bnd_view);
        CHECK(bres.scaled_rows == 1);
        CHECK(approx(bnd.now[1], 2.0f));
    }

    // C4: Locked/fading flags (0x01, 0x04, 0x05 skipped; 0x02 scaled).
    {
        std::array<CrumpleRowView, 4> rows{};
        const uint8_t flags[4] = {0x01u, 0x04u, 0x05u, 0x02u};
        for (int i = 0; i < 4; ++i) {
            rows[static_cast<std::size_t>(i)].soft = 0.125f;
            rows[static_cast<std::size_t>(i)].flags = flags[i];
            std::fill(std::begin(rows[static_cast<std::size_t>(i)].before),
                      std::end(rows[static_cast<std::size_t>(i)].before), 1.0f);
            std::fill(std::begin(rows[static_cast<std::size_t>(i)].now),
                      std::end(rows[static_cast<std::size_t>(i)].now), 3.0f);
        }
        CrumpleStepView view{};
        view.count = 4;
        view.rows = rows.data();
        view.use_builtin_grades = true;
        const auto res = apply_crumple_step_scaling(view);
        CHECK(res.skipped_locked == 3);
        CHECK(res.scaled_rows == 1);
        CHECK(approx(rows[0].now[1], 3.0f));
        CHECK(approx(rows[1].now[1], 3.0f));
        CHECK(approx(rows[2].now[1], 3.0f));
        CHECK(approx(rows[3].now[1], 2.0f));
    }

    // C5: Pre-crash dents are never healed; negative delta keeps fraction of delta.
    {
        std::array<CrumpleRowView, 3> rows{};
        // No new dent: before 4 -> after 4 stays 4.
        rows[0].soft = 0.1f;
        std::fill(std::begin(rows[0].before), std::end(rows[0].before), 4.0f);
        std::fill(std::begin(rows[0].now), std::end(rows[0].now), 4.0f);
        // Added dent: before 4 -> after 6 becomes 5 (not 3, not 0).
        rows[1].soft = 0.125f;
        std::fill(std::begin(rows[1].before), std::end(rows[1].before), 4.0f);
        std::fill(std::begin(rows[1].now), std::end(rows[1].now), 6.0f);
        // Game reduced bend: before 4 -> after 2 becomes 3.
        rows[2].soft = 0.125f;
        std::fill(std::begin(rows[2].before), std::end(rows[2].before), 4.0f);
        std::fill(std::begin(rows[2].now), std::end(rows[2].now), 2.0f);

        CrumpleStepView view{};
        view.count = 3;
        view.rows = rows.data();
        view.use_builtin_grades = true;
        const auto res = apply_crumple_step_scaling(view);
        CHECK(res.scaled_rows == 3);
        CHECK(approx(rows[0].now[1], 4.0f));
        CHECK(approx(rows[1].now[1], 5.0f));
        CHECK(approx(rows[2].now[1], 3.0f));
    }

    // C6: NaN / Inf / wild counts.
    {
        CrumpleRowView row{};
        row.soft = 0.125f;
        row.before[0] = 1.0f;
        row.now[0] = std::numeric_limits<float>::quiet_NaN();
        row.before[1] = std::numeric_limits<float>::quiet_NaN();
        row.now[1] = 1.0f;
        row.before[2] = 0.0f;
        row.now[2] = std::numeric_limits<float>::infinity();
        row.before[3] = 1.0f;
        row.now[3] = 3.0f;

        CrumpleStepView view{};
        view.count = 1;
        view.rows = &row;
        view.use_builtin_grades = true;
        const auto res = apply_crumple_step_scaling(view);
        CHECK(res.scaled_rows == 1);
        CHECK(res.non_finite_kept == 3);
        CHECK(std::isnan(row.now[0]));
        CHECK(approx(row.now[1], 1.0f));
        CHECK(std::isinf(row.now[2]));
        CHECK(approx(row.now[3], 2.0f));

        // Wild counts and null rows: zero writes.
        CrumpleStepView bad{};
        bad.count = 41;
        bad.rows = &row;
        bad.use_builtin_grades = true;
        CHECK(apply_crumple_step_scaling(bad).scaled_rows == 0);
        bad.count = 0;
        CHECK(apply_crumple_step_scaling(bad).scaled_rows == 0);
        bad.count = -1;
        CHECK(apply_crumple_step_scaling(bad).scaled_rows == 0);
        bad.count = 1;
        bad.rows = nullptr;
        CHECK(apply_crumple_step_scaling(bad).scaled_rows == 0);
    }

    // Overlapping script rules (first match wins) & metal_scale override alone.
    {
        const CrumpleRule rules[2] = {
            {7.5f, 9.0f, 0.5f},
            {7.0f, 12.0f, 0.25f},
        };
        CrumpleRowView row{};
        row.soft = 0.125f; // strength 8.0 matches BOTH, first wins (0.5).
        std::fill(std::begin(row.before), std::end(row.before), 1.0f);
        std::fill(std::begin(row.now), std::end(row.now), 3.0f);
        CrumpleStepView view{};
        view.count = 1;
        view.rows = &row;
        view.rules = rules;
        view.rule_count = 2;
        const auto res = apply_crumple_step_scaling(view);
        CHECK(res.scaled_rows == 1);
        CHECK(approx(row.now[1], 2.0f));

        // metal_scale_set with no rules scales by override alone.
        CrumpleRowView row2{};
        row2.soft = 0.4f; // stock
        std::fill(std::begin(row2.before), std::end(row2.before), 1.0f);
        std::fill(std::begin(row2.now), std::end(row2.now), 5.0f);
        CrumpleStepView view2{};
        view2.count = 1;
        view2.rows = &row2;
        view2.metal_scale = 0.25f;
        view2.metal_scale_set = true;
        const auto res2 = apply_crumple_step_scaling(view2);
        CHECK(res2.scaled_rows == 1);
        CHECK(approx(row2.now[1], 2.0f));
    }

    // Telemetry delta >= 10 ignored in wanted/kept, but float IS still scaled; volume index 0 excluded from telemetry.
    {
        CrumpleRowView row{};
        row.soft = 0.125f;
        row.before[0] = 0.0f;
        row.now[0] = 8.0f;   // volume: scaled to 4.0, excluded from wanted/kept
        row.before[1] = 0.0f;
        row.now[1] = 12.0f;  // delta >= 10: scaled to 6.0, excluded from wanted (12 >= 10), included in kept? 6 < 10!
        row.before[2] = 1.0f;
        row.now[2] = 3.0f;   // delta = 2.0 -> scaled to 2.0 (delta 1.0)
        CrumpleStepView view{};
        view.count = 1;
        view.rows = &row;
        view.use_builtin_grades = true;
        const auto res = apply_crumple_step_scaling(view);
        CHECK(res.scaled_rows == 1);
        CHECK(approx(row.now[0], 4.0f));
        CHECK(approx(row.now[1], 6.0f));
        CHECK(approx(row.now[2], 2.0f));
        CHECK(approx_d(res.wanted, 2.0, 1e-4));
    }
}

void test_crumple_raw_buffer_and_fast_paths()
{
    // C7: Zero-snapshot fast path on all-stock car, plus zero-rules bypass.
    {
        SyntheticMetalFixture fix(30, 0u);
        for (int i = 0; i < 30; ++i)
            fix.set_row(i, 0u, 0.4f, 1.0f);

        struct Ctx {
            SyntheticMetalFixture* fix = nullptr;
            int orig_calls = 0;
            int snapshot_calls = 0;
        } ctx{&fix, 0, 0};

        CrumpleRawStepCallbacks cbs{};
        cbs.original_step = [](uint8_t*, float, void*, void* u) {
            auto* c = static_cast<Ctx*>(u);
            ++c->orig_calls;
            for (int i = 0; i < 30; ++i)
                c->fix->set_bend(i, 1, 3.0f);
        };
        cbs.on_snapshot = [](int, void* u) noexcept {
            ++static_cast<Ctx*>(u)->snapshot_calls;
        };

        const auto out = run_crumple_step_on_buffer(
            fix.metal(), 0.016f, nullptr, nullptr, 0, true, 1.0f, false, cbs, &ctx);
        CHECK(ctx.orig_calls == 1);
        CHECK(ctx.snapshot_calls == 0);
        CHECK(!out.snapshotted);
        CHECK(out.scaling.scaled_rows == 0);
        CHECK(approx(fix.get_bend(0, 1), 3.0f));
        CHECK(approx(fix.get_bend(29, 1), 3.0f));

        // Zero rules active -> immediate fast forward without reading metal at all.
        const auto idle = run_crumple_step_on_buffer(
            nullptr, 0.016f, nullptr, nullptr, 0, false, 1.0f, false, cbs, &ctx);
        CHECK(idle.fast_forwarded);
        CHECK(ctx.orig_calls == 2);
    }

    // C8 + C9: Mixed car on deliberately odd-aligned (offset +1) buffer for UBSan memcpy verification.
    {
        SyntheticMetalFixture fix(30, 1u);
        CHECK((reinterpret_cast<uintptr_t>(fix.rows()) & 1u) != 0u ||
              (reinterpret_cast<uintptr_t>(fix.rows()) % 4u) != 0u);
        // 10 reinforced (row 0 locked with flag 0x01), 5 braced, 15 stock.
        for (int i = 0; i < 10; ++i)
            fix.set_row(i, i == 0 ? 0x01u : 0x00u, 0.125f, 1.0f);
        for (int i = 10; i < 15; ++i)
            fix.set_row(i, 0x00u, 0.1f, 1.0f);
        for (int i = 15; i < 30; ++i)
            fix.set_row(i, 0x00u, 0.4f, 1.0f);

        struct Ctx {
            SyntheticMetalFixture* fix = nullptr;
            int orig_calls = 0;
            int snapshot_calls = 0;
        } ctx{&fix, 0, 0};

        CrumpleRawStepCallbacks cbs{};
        cbs.original_step = [](uint8_t*, float, void*, void* u) {
            auto* c = static_cast<Ctx*>(u);
            ++c->orig_calls;
            for (int i = 0; i < 30; ++i) {
                for (int f = 0; f < kCrumpleFloats; ++f)
                    c->fix->set_bend(i, f, 3.0f);
            }
            // Inject a >=10 delta on row 1, corner 5 (must still be scaled!).
            c->fix->set_bend(1, 5, 13.0f);
        };
        cbs.on_snapshot = [](int, void* u) noexcept {
            ++static_cast<Ctx*>(u)->snapshot_calls;
        };

        // Pass NaN dt to verify dt is NOT a gate!
        const auto out = run_crumple_step_on_buffer(
            fix.metal(), std::numeric_limits<float>::quiet_NaN(), nullptr,
            nullptr, 0, true, 1.0f, false, cbs, &ctx);
        CHECK(ctx.orig_calls == 1);
        CHECK(ctx.snapshot_calls == 1);
        CHECK(out.snapshotted);
        CHECK(out.scaling.scaled_rows == 14);
        CHECK(out.scaling.skipped_locked == 1);
        CHECK(approx(fix.get_bend(0, 1), 3.0f));  // locked reinforced untouched
        CHECK(approx(fix.get_bend(1, 0), 2.0f));  // reinforced volume scaled
        CHECK(approx(fix.get_bend(1, 5), 7.0f));  // >=10 delta still scaled: 1 + 12 * 0.5 = 7
        CHECK(approx(fix.get_bend(9, 1), 2.0f));  // reinforced scaled
        CHECK(approx(fix.get_bend(10, 1), 1.5f)); // braced scaled
        CHECK(approx(fix.get_bend(14, 1), 1.5f)); // braced scaled
        CHECK(approx(fix.get_bend(15, 1), 3.0f)); // stock untouched
        CHECK(approx(fix.get_bend(29, 1), 3.0f)); // stock untouched
    }

    // Re-entrancy: nested call inside original_step forwards without double-scaling.
    {
        SyntheticMetalFixture fix(2, 0u);
        fix.set_row(0, 0u, 0.125f, 1.0f);
        fix.set_row(1, 0u, 0.125f, 1.0f);

        struct NestedCtx {
            SyntheticMetalFixture* fix = nullptr;
            CrumpleRawStepCallbacks* cbs = nullptr;
            int depth = 0;
            int calls = 0;
        } ctx{&fix, nullptr, 0, 0};

        CrumpleRawStepCallbacks cbs{};
        ctx.cbs = &cbs;
        cbs.original_step = [](uint8_t* m, float dt, void* corners, void* u) {
            auto* c = static_cast<NestedCtx*>(u);
            ++c->calls;
            if (c->depth == 0) {
                ++c->depth;
                const auto inner = run_crumple_step_on_buffer(
                    m, dt, corners, nullptr, 0, true, 1.0f, false, *c->cbs, u);
                CHECK(inner.fast_forwarded);
                --c->depth;
            } else {
                c->fix->set_bend(0, 1, 5.0f);
            }
        };

        const auto outer = run_crumple_step_on_buffer(
            fix.metal(), 0.016f, nullptr, nullptr, 0, true, 1.0f, false, cbs, &ctx);
        CHECK(ctx.calls == 2);
        CHECK(outer.scaling.scaled_rows == 2);
        // Scaled ONCE (1 + 4 * 0.5 = 3.0), NOT twice (2.0)!
        CHECK(approx(fix.get_bend(0, 1), 3.0f));
    }

    // Bad counts, null metal, null rows, and read fault all call original and leave rows untouched.
    {
        SyntheticMetalFixture fix(30, 0u);
        fix.set_row(0, 0u, 0.125f, 2.0f);

        int orig_calls = 0;
        CrumpleRawStepCallbacks cbs{};
        cbs.original_step = [](uint8_t*, float, void*, void* u) { ++*static_cast<int*>(u); };

        // Null metal
        auto r = run_crumple_step_on_buffer(nullptr, 0.016f, nullptr, nullptr, 0, true, 1.0f, false, cbs, &orig_calls);
        CHECK(r.rejected && orig_calls == 1);

        // Count 41
        write_pod<int32_t>(fix.metal() + kCrumpleCountOffset, 41);
        r = run_crumple_step_on_buffer(fix.metal(), 0.016f, nullptr, nullptr, 0, true, 1.0f, false, cbs, &orig_calls);
        CHECK(r.rejected && orig_calls == 2);

        // Count 0
        write_pod<int32_t>(fix.metal() + kCrumpleCountOffset, 0);
        r = run_crumple_step_on_buffer(fix.metal(), 0.016f, nullptr, nullptr, 0, true, 1.0f, false, cbs, &orig_calls);
        CHECK(r.rejected && orig_calls == 3);

        // Count 30 with null rows
        write_pod<int32_t>(fix.metal() + kCrumpleCountOffset, 30);
        write_pod<uintptr_t>(fix.metal() + kCrumpleRowsOffset, 0u);
        r = run_crumple_step_on_buffer(fix.metal(), 0.016f, nullptr, nullptr, 0, true, 1.0f, false, cbs, &orig_calls);
        CHECK(r.rejected && orig_calls == 4);

        // Read fault
        cbs.read_bytes = [](const void*, void*, std::size_t, void*) noexcept { return false; };
        r = run_crumple_step_on_buffer(fix.metal(), 0.016f, nullptr, nullptr, 0, true, 1.0f, false, cbs, &orig_calls);
        CHECK(r.faulted && orig_calls == 5);
        CHECK(approx(fix.get_bend(0, 0), 2.0f));
    }
}

// ---------------------------------------------------------------------------
// Crash-glass & windscreen-ejection unit tests (cases 1..25 & G1..G8)
// ---------------------------------------------------------------------------

struct GlassMockEnv {
    GlassRuntimeState* rt = nullptr;
    GlassHooks hooks{};

    bool is_bulletproof = true;
    bool has_ws = true;
    bool is_win = true;
    bool readable_ok = true;
    uint32_t may_orig_ret = 1u;
    uint32_t glass_orig_ret = 0x11u;
    uint32_t thrown_orig_ret = 1u;

    int take_hit_calls = 0;
    int may_calls = 0;
    int glass_calls = 0;
    int thrown_calls = 0;
    int bulletproof_calls = 0;
    int windscreen_calls = 0;
    int is_window_calls = 0;

    uint32_t seen_depth_in_take_hit = 0u;
    uint8_t seen_glass_flags_in_orig = 0u;
    float seen_force = 0.0f;
    float seen_limit = 0.0f;
    uint32_t seen_always = 0u;

    // Optional action inside mock take_hit (e.g., invoke mayBeHit, nested takeHit, or fault).
    void (*on_take_hit)(uint8_t* hit, GlassMockEnv* env) = nullptr;

    GlassMockEnv(GlassRuntimeState* state) : rt(state)
    {
        hooks.take_hit = [](uint8_t* hit, void* u) {
            auto* e = static_cast<GlassMockEnv*>(u);
            ++e->take_hit_calls;
            e->seen_depth_in_take_hit = current_crash_glass_depth();
            if (e->on_take_hit != nullptr)
                e->on_take_hit(hit, e);
        };
        hooks.may_be_hit = [](uint8_t*, int, uint32_t, uint8_t*, void* u) -> uint32_t {
            auto* e = static_cast<GlassMockEnv*>(u);
            ++e->may_calls;
            return e->may_orig_ret;
        };
        hooks.glass_hit = [](uint8_t* piece, const float*, uint32_t, void* u) -> uint32_t {
            auto* e = static_cast<GlassMockEnv*>(u);
            ++e->glass_calls;
            if (piece != nullptr)
                e->seen_glass_flags_in_orig = piece[kGlassPieceFlagsOffset];
            return e->glass_orig_ret;
        };
        hooks.thrown = [](uint8_t*, uint8_t*, void*, float force, float limit, uint32_t always,
                          void* u) -> uint32_t {
            auto* e = static_cast<GlassMockEnv*>(u);
            ++e->thrown_calls;
            e->seen_force = force;
            e->seen_limit = limit;
            e->seen_always = always;
            return e->thrown_orig_ret;
        };
        hooks.bulletproof = [](uint32_t, void* u) -> bool {
            auto* e = static_cast<GlassMockEnv*>(u);
            ++e->bulletproof_calls;
            return e->is_bulletproof;
        };
        hooks.has_windscreen = [](uint32_t, void* u) -> bool {
            auto* e = static_cast<GlassMockEnv*>(u);
            ++e->windscreen_calls;
            return e->has_ws;
        };
        hooks.is_window = [](uint8_t*, int16_t, void* u) -> bool {
            auto* e = static_cast<GlassMockEnv*>(u);
            ++e->is_window_calls;
            return e->is_win;
        };
        hooks.readable = [](const void*, std::size_t, void* u) noexcept -> bool {
            return static_cast<GlassMockEnv*>(u)->readable_ok;
        };
    }
};

void set_glass_policy(GlassRuntimeState& rt,
                      bool global_crash,
                      bool global_eject,
                      std::vector<GlassPolicyOverride> overrides = {})
{
    auto snap = std::make_shared<GlassPolicySnapshot>();
    snap->global_crash_glass = global_crash;
    snap->global_windscreen_eject = global_eject;
    snap->overrides = std::move(overrides);
    for (const auto& o : snap->overrides) {
        if (o.crash_glass_immune.has_value())
            snap->any_crash_override = true;
        if (o.windscreen_eject_immune.has_value())
            snap->any_eject_override = true;
    }
    const bool any = snap->global_crash_glass || snap->global_windscreen_eject ||
                     snap->any_crash_override || snap->any_eject_override;
    rt.policy.store(std::move(snap), std::memory_order_release);
    rt.any_policy_active.store(any, std::memory_order_release);
}

void test_glass_predicates_and_dispatch()
{
    // Bit/predicate checks.
    CHECK(is_vehicle_state_bulletproof(1u << 15u));
    CHECK(!is_vehicle_state_bulletproof(~(1u << 15u)));
    CHECK(is_window_bone_id(0x51));
    CHECK(is_window_bone_id(0x5E));
    CHECK(!is_window_bone_id(0x50));
    CHECK(!is_window_bone_id(0x5F));

    const float flt_max = std::numeric_limits<float>::max();
    const float whole_pos[3] = {flt_max, flt_max, flt_max};
    const float bullet_pos[3] = {1.0f, 2.0f, 3.0f};
    const float mixed_pos[3] = {flt_max, flt_max, 0.0f};
    CHECK(is_whole_window_hit_pos(whole_pos));
    CHECK(!is_whole_window_hit_pos(bullet_pos));
    CHECK(!is_whole_window_hit_pos(mixed_pos));
    CHECK(!is_whole_window_hit_pos(nullptr));

    // Case 1 & G2: Gunshot on bulletproof car, global on -> pass-through, depth 0.
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);
        FakeHit hit;
        hit.set_gunshot(0x10u, 7u, 1u);
        CHECK(!is_crash_glass_hit(hit.raw.data(), hit.raw.size()));

        glass_dispatch_take_hit(rt, env.hooks, &env, hit.raw.data());
        CHECK(env.take_hit_calls == 1);
        CHECK(env.seen_depth_in_take_hit == 0u);
        CHECK(current_crash_glass_depth() == 0u);

        FakeCar car(entity_type_vehicle, 7u);
        CHECK(glass_dispatch_may_be_hit(rt, env.hooks, &env, car.raw.data(), 3, 0u, nullptr) == 1u);
    }

    // Case 2: Empty instigator (0x1FFFF), but NOT a crash (weapon != 0xFFFFFFFF or +0xA0/+0xAC != 0).
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);
        FakeHit hit;
        hit.set_crash(7u);
        write_pod<uint32_t>(hit.raw.data() + kGlassHitWeaponOffset, 0u); // non-sentinel weapon
        CHECK(!is_crash_glass_hit(hit.raw.data(), hit.raw.size()));
        glass_dispatch_take_hit(rt, env.hooks, &env, hit.raw.data());
        CHECK(env.seen_depth_in_take_hit == 0u);

        hit.set_crash(7u);
        write_pod<uint32_t>(hit.raw.data() + kGlassHitSecondaryOffset, 1u);
        CHECK(!is_crash_glass_hit(hit.raw.data(), hit.raw.size()));

        hit.set_crash(7u);
        write_pod<uint32_t>(hit.raw.data() + kGlassHitTertiaryOffset, 2u);
        CHECK(!is_crash_glass_hit(hit.raw.data(), hit.raw.size()));

        // Upper bits above 0x1FFFF in +0x70 are masked off, so 0xFFFE0000 | 0x1FFFF is still empty instigator!
        hit.set_crash(7u);
        write_pod<uint32_t>(hit.raw.data() + kGlassHitInstigatorOffset, 0xFFFFFFFFu);
        CHECK(is_crash_glass_hit(hit.raw.data(), hit.raw.size()));
        // 0xFFFF is NOT 0x1FFFF!
        write_pod<uint32_t>(hit.raw.data() + kGlassHitInstigatorOffset, 0x0000FFFFu);
        CHECK(!is_crash_glass_hit(hit.raw.data(), hit.raw.size()));
    }

    // Case 3 & G1: Crash, bulletproof, global on -> depth >= 1, window spared (0), non-window untouched (1).
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);
        FakeCar car(entity_type_vehicle, 7u);
        uint32_t win_ret = 99u;
        uint32_t light_ret = 99u;

        static FakeCar* s_car = nullptr;
        static uint32_t* s_win_ret = nullptr;
        static uint32_t* s_light_ret = nullptr;
        s_car = &car;
        s_win_ret = &win_ret;
        s_light_ret = &light_ret;

        env.on_take_hit = [](uint8_t*, GlassMockEnv* e) {
            e->is_win = true;
            *s_win_ret = glass_dispatch_may_be_hit(*e->rt, e->hooks, e, s_car->raw.data(), 2, 0u, nullptr);
            e->is_win = false;
            *s_light_ret = glass_dispatch_may_be_hit(*e->rt, e->hooks, e, s_car->raw.data(), 5, 0u, nullptr);
        };

        FakeHit hit;
        hit.set_crash(7u);
        glass_dispatch_take_hit(rt, env.hooks, &env, hit.raw.data());
        CHECK(env.seen_depth_in_take_hit == 1u);
        CHECK(current_crash_glass_depth() == 0u);
        CHECK(win_ret == 0u);
        CHECK(light_ret == 1u);
        CHECK(rt.windows_spared.load() == 1u);
    }

    // Case 4 & G3: Crash, plain glass, global on -> depth 0, breaks normally.
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);
        env.is_bulletproof = false;
        FakeHit hit;
        hit.set_crash(7u);
        glass_dispatch_take_hit(rt, env.hooks, &env, hit.raw.data());
        CHECK(env.take_hit_calls == 1);
        CHECK(env.bulletproof_calls == 1);
        CHECK(env.seen_depth_in_take_hit == 0u);
    }

    // Case 5: Crash, bulletproof, global off, no override -> zero helper calls, depth 0.
    {
        GlassRuntimeState rt;
        GlassMockEnv env(&rt);
        FakeHit hit;
        hit.set_crash(7u);
        glass_dispatch_take_hit(rt, env.hooks, &env, hit.raw.data());
        CHECK(env.take_hit_calls == 1);
        CHECK(env.bulletproof_calls == 0);
        CHECK(env.seen_depth_in_take_hit == 0u);
    }

    // Case 6 & 7: Per-vehicle overrides (global off + override true; global on + override false; car A must not spare car B).
    {
        GlassRuntimeState rt;
        GlassPolicyOverride ov7{};
        ov7.guid = {1u, 2u};
        ov7.vehicle_number = 7u;
        ov7.crash_glass_immune = true;
        set_glass_policy(rt, false, false, {ov7});

        GlassMockEnv env(&rt);
        FakeHit hit7, hit8;
        hit7.set_crash(7u);
        hit8.set_crash(8u);

        FakeCar car7(entity_type_vehicle, 7u);
        FakeCar car8(entity_type_vehicle, 8u);
        static FakeCar* s_c7 = nullptr;
        static FakeCar* s_c8 = nullptr;
        static uint32_t s_r7 = 99u;
        static uint32_t s_r8 = 99u;
        s_c7 = &car7;
        s_c8 = &car8;
        env.on_take_hit = [](uint8_t*, GlassMockEnv* e) {
            s_r7 = glass_dispatch_may_be_hit(*e->rt, e->hooks, e, s_c7->raw.data(), 1, 0u, nullptr);
            s_r8 = glass_dispatch_may_be_hit(*e->rt, e->hooks, e, s_c8->raw.data(), 1, 0u, nullptr);
        };
        glass_dispatch_take_hit(rt, env.hooks, &env, hit7.raw.data());
        CHECK(s_r7 == 0u); // car 7 spared
        CHECK(s_r8 == 1u); // car 8 NOT spared even while car 7's crash is on the stack!

        env.on_take_hit = nullptr;
        env.seen_depth_in_take_hit = 99u;
        glass_dispatch_take_hit(rt, env.hooks, &env, hit8.raw.data());
        CHECK(env.seen_depth_in_take_hit == 0u);

        // Global on, car 7 opted out.
        ov7.crash_glass_immune = false;
        set_glass_policy(rt, true, false, {ov7});
        glass_dispatch_take_hit(rt, env.hooks, &env, hit7.raw.data());
        CHECK(env.seen_depth_in_take_hit == 0u);
        glass_dispatch_take_hit(rt, env.hooks, &env, hit8.raw.data());
        CHECK(env.seen_depth_in_take_hit == 1u);
    }

    // Case 8 & 9: mayBeHit preserves exact uint32 when low byte == 0 (0x100 and 0) and when kind != 2.
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);
        FakeCar car(entity_type_vehicle, 7u);
        FakeCar ped(entity_type_ped, 7u);
        {
            CrashGlassDepthScope scope;
            env.may_orig_ret = 0x100u;
            CHECK(glass_dispatch_may_be_hit(rt, env.hooks, &env, car.raw.data(), 1, 0u, nullptr) == 0x100u);
            env.may_orig_ret = 0u;
            CHECK(glass_dispatch_may_be_hit(rt, env.hooks, &env, car.raw.data(), 1, 0u, nullptr) == 0u);
            env.may_orig_ret = 1u;
            CHECK(glass_dispatch_may_be_hit(rt, env.hooks, &env, ped.raw.data(), 1, 0u, nullptr) == 1u);
        }
        CHECK(current_crash_glass_depth() == 0u);
    }

    // Case 10-13 & G5: glassHit mark restore, FLT_MAX sentinel, CLOSING bit, policy off.
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);

        // Case 10: located bullet clears CRASHED before original runs.
        FakeGlassPiece p1(kGlassFlagCrashed, kGlassKindUnbreakable);
        const uint32_t r1 = glass_dispatch_piece_hit(rt, env.hooks, &env, p1.raw.data(), bullet_pos, 0u);
        CHECK(r1 == 0x11u);
        CHECK(env.seen_glass_flags_in_orig == 0u);
        CHECK(p1.raw[kGlassPieceFlagsOffset] == 0u);
        CHECK(rt.marks_restored.load() == 1u);

        // Case 11: whole-window FLT_MAX sentinel keeps CRASHED.
        FakeGlassPiece p2(kGlassFlagCrashed, kGlassKindUnbreakable);
        (void)glass_dispatch_piece_hit(rt, env.hooks, &env, p2.raw.data(), whole_pos, 0u);
        CHECK(p2.raw[kGlassPieceFlagsOffset] == kGlassFlagCrashed);

        // Case 12: CLOSING set -> untouched.
        FakeGlassPiece p3(kGlassFlagCrashed | kGlassFlagClosing, kGlassKindUnbreakable);
        (void)glass_dispatch_piece_hit(rt, env.hooks, &env, p3.raw.data(), bullet_pos, 0u);
        CHECK(p3.raw[kGlassPieceFlagsOffset] == (kGlassFlagCrashed | kGlassFlagClosing));

        // Breakable glass -> untouched.
        FakeGlassPiece p4(kGlassFlagCrashed, 0u);
        (void)glass_dispatch_piece_hit(rt, env.hooks, &env, p4.raw.data(), bullet_pos, 0u);
        CHECK(p4.raw[kGlassPieceFlagsOffset] == kGlassFlagCrashed);

        // Case 13: policy off -> untouched.
        set_glass_policy(rt, false, false);
        FakeGlassPiece p5(kGlassFlagCrashed, kGlassKindUnbreakable);
        (void)glass_dispatch_piece_hit(rt, env.hooks, &env, p5.raw.data(), bullet_pos, 0u);
        CHECK(p5.raw[kGlassPieceFlagsOffset] == kGlassFlagCrashed);
    }

    // Case 14-18 & G4: thrown windscreen ejection.
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, false, true);
        GlassMockEnv env(&rt);
        FakeCar car(entity_type_vehicle, 7u);

        // Case 14: blocked, arguments forwarded verbatim.
        env.thrown_orig_ret = 1u;
        const uint32_t r14 = glass_dispatch_thrown(
            rt, env.hooks, &env, nullptr, car.raw.data(), nullptr, 3.5f, 9.0f, 1u);
        CHECK(r14 == 0u);
        CHECK(env.thrown_calls == 1);
        CHECK(approx(env.seen_force, 3.5f));
        CHECK(approx(env.seen_limit, 9.0f));
        CHECK(env.seen_always == 1u);
        CHECK(rt.ejections_blocked.load() == 1u);

        // Case 15: original low byte 0 (0 and 0x100) -> no bulletproof call, exact return.
        env.bulletproof_calls = 0;
        env.thrown_orig_ret = 0x100u;
        CHECK(glass_dispatch_thrown(rt, env.hooks, &env, nullptr, car.raw.data(), nullptr, 1.0f, 2.0f, 0u) == 0x100u);
        CHECK(env.bulletproof_calls == 0);
        env.thrown_orig_ret = 0u;
        CHECK(glass_dispatch_thrown(rt, env.hooks, &env, nullptr, car.raw.data(), nullptr, 1.0f, 2.0f, 0u) == 0u);
        CHECK(env.bulletproof_calls == 0);

        // Case 16: no windscreen -> allowed.
        env.thrown_orig_ret = 1u;
        env.has_ws = false;
        CHECK(glass_dispatch_thrown(rt, env.hooks, &env, nullptr, car.raw.data(), nullptr, 1.0f, 2.0f, 0u) == 1u);
        CHECK(rt.ejections_allowed.load() == 1u);

        // Case 17: not bulletproof -> allowed, exact 0xFF return.
        env.has_ws = true;
        env.is_bulletproof = false;
        env.thrown_orig_ret = 0xFFu;
        CHECK(glass_dispatch_thrown(rt, env.hooks, &env, nullptr, car.raw.data(), nullptr, 1.0f, 2.0f, 0u) == 0xFFu);

        // Null car / non-car -> allowed without reading offsets.
        env.is_bulletproof = true;
        env.thrown_orig_ret = 1u;
        CHECK(glass_dispatch_thrown(rt, env.hooks, &env, nullptr, nullptr, nullptr, 1.0f, 2.0f, 0u) == 1u);
        FakeCar ped(entity_type_ped, 7u);
        CHECK(glass_dispatch_thrown(rt, env.hooks, &env, nullptr, ped.raw.data(), nullptr, 1.0f, 2.0f, 0u) == 1u);

        // Case 18: global off + override on -> veto; global on + override off -> allow.
        GlassPolicyOverride ov{};
        ov.guid = {5u, 6u};
        ov.vehicle_number = 7u;
        ov.windscreen_eject_immune = true;
        set_glass_policy(rt, false, false, {ov});
        CHECK(glass_dispatch_thrown(rt, env.hooks, &env, nullptr, car.raw.data(), nullptr, 1.0f, 2.0f, 0u) == 0u);

        ov.windscreen_eject_immune = false;
        set_glass_policy(rt, false, true, {ov});
        CHECK(glass_dispatch_thrown(rt, env.hooks, &env, nullptr, car.raw.data(), nullptr, 1.0f, 2.0f, 0u) == 1u);
    }

    // Case 19 & G6: RAII depth unwind on fault (synthetic FaultReport + real SEH/signal fault + C++ throw).
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);
        int fault_cb_calls = 0;
        static int* s_fault_cb = nullptr;
        s_fault_cb = &fault_cb_calls;
        rt.on_fault = [](const char*, const void*, const FaultReport&) noexcept {
            ++*s_fault_cb;
        };

        // Synthetic fault injection via invoke_guarded_fn:
        env.hooks.invoke_guarded_fn = [](GuardedFn fn, void* arg) noexcept -> FaultReport {
            fn(arg);
            FaultReport rep{};
            rep.faulted = true;
            rep.exception_code = 0xC0000005u;
            return rep;
        };
        FakeHit hit;
        hit.set_crash(7u);
        glass_dispatch_take_hit(rt, env.hooks, &env, hit.raw.data());
        CHECK(env.seen_depth_in_take_hit == 1u);
        CHECK(current_crash_glass_depth() == 0u);
        CHECK(rt.faults.load() == 1u);
        CHECK(rt.take_hit_disabled.load());
        CHECK(fault_cb_calls == 1);

        // Subsequent mayBeHit does NOT veto because depth returned to 0.
        FakeCar car(entity_type_vehicle, 7u);
        CHECK(glass_dispatch_may_be_hit(rt, env.hooks, &env, car.raw.data(), 1, 0u, nullptr) == 1u);

        // C++ exception unwind test on CrashGlassDepthScope:
        try {
            CrashGlassDepthScope scope;
            CHECK(current_crash_glass_depth() == 1u);
            throw std::runtime_error("simulated inner throw");
        } catch (const std::runtime_error&) {
        }
        CHECK(current_crash_glass_depth() == 0u);

#if defined(_WIN32) && defined(_MSC_VER)
        // Real hardware AV caught by invoke_guarded inside glass_dispatch_take_hit:
        GlassRuntimeState rt_av;
        set_glass_policy(rt_av, true, false);
        GlassMockEnv env_av(&rt_av);
        env_av.on_take_hit = [](uint8_t*, GlassMockEnv*) {
            RaiseException(EXCEPTION_ACCESS_VIOLATION, 0u, 0u, nullptr);
        };
        glass_dispatch_take_hit(rt_av, env_av.hooks, &env_av, hit.raw.data());
        CHECK(env_av.seen_depth_in_take_hit == 1u);
        CHECK(current_crash_glass_depth() == 0u);
        CHECK(rt_av.faults.load() == 1u);
        CHECK(rt_av.take_hit_disabled.load());
#endif
    }

    // Case 20: Nested takeHit preserves outer depth until outer returns.
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);
        static int s_nested_step = 0;
        static uint32_t s_depth_after_inner = 99u;
        s_nested_step = 0;
        s_depth_after_inner = 99u;

        env.on_take_hit = [](uint8_t* hit, GlassMockEnv* e) {
            if (s_nested_step == 0) {
                s_nested_step = 1;
                CHECK(current_crash_glass_depth() == 1u);
                glass_dispatch_take_hit(*e->rt, e->hooks, e, hit);
                s_depth_after_inner = current_crash_glass_depth();
            } else {
                CHECK(current_crash_glass_depth() == 2u);
            }
        };
        FakeHit hit;
        hit.set_crash(7u);
        glass_dispatch_take_hit(rt, env.hooks, &env, hit.raw.data());
        CHECK(s_depth_after_inner == 1u);
        CHECK(current_crash_glass_depth() == 0u);
    }

    // Case 21 & 22: Unreadable hit -> pass-through, no bulletproof call; bulletproof returns false on fault -> pass-through.
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);
        env.readable_ok = false;
        FakeHit hit;
        hit.set_crash(7u);
        glass_dispatch_take_hit(rt, env.hooks, &env, hit.raw.data());
        CHECK(env.take_hit_calls == 1);
        CHECK(env.bulletproof_calls == 0);
        CHECK(env.seen_depth_in_take_hit == 0u);

        // Guarded read_bytes callback failure prevents raw derefs on all 4 glass dispatchers.
        env.readable_ok = true;
        int read_calls = 0;
        static int* s_read_calls = nullptr;
        s_read_calls = &read_calls;
        env.hooks.read_bytes = [](const void*, void*, std::size_t, void*) noexcept -> bool {
            ++*s_read_calls;
            return false;
        };
        env.take_hit_calls = 0;
        env.bulletproof_calls = 0;
        glass_dispatch_take_hit(rt, env.hooks, &env, hit.raw.data());
        CHECK(env.take_hit_calls == 1 && env.bulletproof_calls == 0 && read_calls == 1);

        FakeCar car(entity_type_vehicle, 7u);
        {
            CrashGlassDepthScope scope;
            CHECK(glass_dispatch_may_be_hit(rt, env.hooks, &env, car.raw.data(), 1, 0u, nullptr) == 1u);
            CHECK(read_calls == 2);
        }

        FakeGlassPiece p(kGlassFlagCrashed, kGlassKindUnbreakable);
        (void)glass_dispatch_piece_hit(rt, env.hooks, &env, p.raw.data(), bullet_pos, 0u);
        CHECK(p.raw[kGlassPieceFlagsOffset] == kGlassFlagCrashed);
        CHECK(read_calls == 3);

        set_glass_policy(rt, true, true);
        CHECK(glass_dispatch_thrown(rt, env.hooks, &env, nullptr, car.raw.data(), nullptr, 1.0f, 2.0f, 0u) == 1u);
        CHECK(read_calls == 4);
    }

    // G8: GetLastError preservation on Windows around may_be_hit.
#if defined(_WIN32)
    {
        GlassRuntimeState rt;
        set_glass_policy(rt, true, false);
        GlassMockEnv env(&rt);
        env.hooks.is_window = [](uint8_t*, int16_t, void*) -> bool {
            SetLastError(ERROR_ACCESS_DENIED);
            return true;
        };
        FakeCar car(entity_type_vehicle, 7u);
        CrashGlassDepthScope scope;
        SetLastError(12345u);
        const uint32_t res = glass_dispatch_may_be_hit(rt, env.hooks, &env, car.raw.data(), 1, 0u, nullptr);
        CHECK(res == 0u);
        CHECK(GetLastError() == 12345u);
    }
#endif
}

// ---------------------------------------------------------------------------
// Case 23: Portable cooperative E9 / FF 25 chain planner
// ---------------------------------------------------------------------------

void test_glass_chain_planner()
{
    struct FakeMem {
        std::uintptr_t base = 0x0000000140000000ull;
        std::array<uint8_t, 256> site_bytes{};
        std::uintptr_t successor_addr = 0x0000000140001000ull;
        std::array<uint8_t, 16> successor_bytes{0xC3u};
        std::uintptr_t ext_slot_addr = 0x0000000140000200ull;
        std::array<uint8_t, 8> ext_slot_bytes{};
    } mem{};

    const HookCodeReader reader = [](std::uintptr_t addr, std::span<uint8_t> out, void* u) noexcept -> bool {
        const auto* m = static_cast<const FakeMem*>(u);
        if (addr >= m->base && addr + out.size() <= m->base + m->site_bytes.size()) {
            std::memcpy(out.data(), m->site_bytes.data() + (addr - m->base), out.size());
            return true;
        }
        if (addr >= m->successor_addr && addr + out.size() <= m->successor_addr + m->successor_bytes.size()) {
            std::memcpy(out.data(), m->successor_bytes.data() + (addr - m->successor_addr), out.size());
            return true;
        }
        if (addr == m->ext_slot_addr && out.size() == 8u) {
            std::memcpy(out.data(), m->ext_slot_bytes.data(), 8u);
            return true;
        }
        return false;
    };

    const std::uintptr_t detour = 0x0000000150000000ull;

    // 1. Stock prologue -> stock mode, full patch_len.
    std::memcpy(mem.site_bytes.data(), kGlassTakeHitPrologue.data(), kGlassTakeHitPrologue.size());
    auto plan = plan_glass_hook_site(mem.base, detour, kGlassTakeHitPrologue,
                                     kGlassTakeHitPatchLen, reader, &mem);
    CHECK(plan.mode == GlassChainMode::stock);
    CHECK(plan.patch_len == kGlassTakeHitPatchLen);

    // 2. Foreign 5-byte E9 rel32 -> cave_rel32, patch_len == 5 (never clobbers [5, 16)).
    mem.site_bytes[0] = 0xE9u;
    const int32_t disp = static_cast<int32_t>(mem.successor_addr - (mem.base + 5u));
    write_pod<int32_t>(mem.site_bytes.data() + 1u, disp);
    plan = plan_glass_hook_site(mem.base, detour, kGlassTakeHitPrologue,
                                kGlassTakeHitPatchLen, reader, &mem);
    CHECK(plan.mode == GlassChainMode::cave_rel32);
    CHECK(plan.patch_len == 5u);
    CHECK(plan.steal_len == 5u);
    CHECK(plan.successor == mem.successor_addr);

    // 3. Successor equal to our own detour -> refuse (idempotence / no loop).
    plan = plan_glass_hook_site(mem.base, mem.successor_addr, kGlassTakeHitPrologue,
                                kGlassTakeHitPatchLen, reader, &mem);
    CHECK(plan.mode == GlassChainMode::refuse);

    // 4. Foreign 14-byte FF 25 [rip+0] <qword> with stock tail -> replace_abs14.
    std::memcpy(mem.site_bytes.data(), kGlassTakeHitPrologue.data(), kGlassTakeHitPrologue.size());
    mem.site_bytes[0] = 0xFFu;
    mem.site_bytes[1] = 0x25u;
    write_pod<int32_t>(mem.site_bytes.data() + 2u, 0);
    write_pod<uint64_t>(mem.site_bytes.data() + 6u, static_cast<uint64_t>(mem.successor_addr));
    plan = plan_glass_hook_site(mem.base, detour, kGlassTakeHitPrologue,
                                kGlassTakeHitPatchLen, reader, &mem);
    CHECK(plan.mode == GlassChainMode::replace_abs14);
    CHECK(plan.patch_len == 14u);
    CHECK(plan.successor == mem.successor_addr);

    // 5. Foreign 6-byte FF 25 [rip+disp32] to external slot -> cave_indirect6.
    std::memcpy(mem.site_bytes.data(), kGlassTakeHitPrologue.data(), kGlassTakeHitPrologue.size());
    mem.site_bytes[0] = 0xFFu;
    mem.site_bytes[1] = 0x25u;
    const int32_t ext_disp = static_cast<int32_t>(mem.ext_slot_addr - (mem.base + 6u));
    write_pod<int32_t>(mem.site_bytes.data() + 2u, ext_disp);
    write_pod<uint64_t>(mem.ext_slot_bytes.data(), static_cast<uint64_t>(mem.successor_addr));
    plan = plan_glass_hook_site(mem.base, detour, kGlassTakeHitPrologue,
                                kGlassTakeHitPatchLen, reader, &mem);
    CHECK(plan.mode == GlassChainMode::cave_indirect6);
    CHECK(plan.patch_len == 6u);
    CHECK(plan.successor == mem.successor_addr);

    // 6. Unknown opcode -> refuse.
    mem.site_bytes[0] = 0xEBu; // short jmp
    plan = plan_glass_hook_site(mem.base, detour, kGlassTakeHitPrologue,
                                kGlassTakeHitPatchLen, reader, &mem);
    CHECK(plan.mode == GlassChainMode::refuse);
}

// ---------------------------------------------------------------------------
// Manager policy, owner refcounting, stale handle / GUID reuse (cases 24-25),
// and C-ABI v1 bridge tests
// ---------------------------------------------------------------------------

void test_manager_and_c_abi_bridge()
{
    VehicleDurabilityManager mgr;

    // Offline: is_available() is false, toggles default off.
    CHECK(!mgr.is_available());
    CHECK(!mgr.builtin_crumple_enabled());
    CHECK(mgr.hooks_mask() == 0u);

    // C-ABI size-safe copy & version/size checks.
    vise_vehicle_durability_api_v1 api{};
    CHECK(mgr.copy_api(&api, static_cast<uint32_t>(sizeof(api))) == 1);
    CHECK(api.size == sizeof(vise_vehicle_durability_api_v1));
    CHECK(api.version == VISE_VEHICLE_DURABILITY_API_VERSION);
    CHECK(api.ctx == &mgr);
    CHECK(api.is_available(api.ctx) == 0);

    // Short buffer copy is rejected if smaller than header, clamped if partial.
    CHECK(mgr.copy_api(&api, 8u) == 0);
    vise_vehicle_durability_api_v1 partial{};
    const uint32_t partial_sz = static_cast<uint32_t>(offsetof(vise_vehicle_durability_api_v1, stats));
    CHECK(mgr.copy_api(&partial, partial_sz) == 1);
    CHECK(partial.size == partial_sz);
    CHECK(partial.stats == nullptr);

    // Owner-scoped crumple rules.
    vise_crumple_rule_v1 r1{};
    r1.size = sizeof(r1);
    r1.min_strength = 7.5f;
    r1.max_strength = 9.0f;
    r1.dent_scale = 0.5f;
    std::snprintf(r1.id, sizeof(r1.id), "%s", "reinforced_band");

    CHECK(api.add_crumple_rule(api.ctx, 100u, &r1) == VISE_OK);
    // Same owner replacing same id succeeds.
    r1.dent_scale = 0.4f;
    CHECK(api.add_crumple_rule(api.ctx, 100u, &r1) == VISE_OK);
    // Different owner with same id -> VISE_ERR_ALREADY_REGISTERED.
    CHECK(api.add_crumple_rule(api.ctx, 200u, &r1) == VISE_ERR_ALREADY_REGISTERED);

    // Invalid rules rejected.
    vise_crumple_rule_v1 bad = r1;
    bad.dent_scale = -0.1f;
    CHECK(api.add_crumple_rule(api.ctx, 100u, &bad) == VISE_ERR_INVALID_ARG);
    bad.dent_scale = 1.5f;
    CHECK(api.add_crumple_rule(api.ctx, 100u, &bad) == VISE_ERR_INVALID_ARG);
    bad.dent_scale = std::numeric_limits<float>::quiet_NaN();
    CHECK(api.add_crumple_rule(api.ctx, 100u, &bad) == VISE_ERR_INVALID_ARG);
    bad = r1;
    bad.min_strength = 9.0f;
    bad.max_strength = 8.0f;
    CHECK(api.add_crumple_rule(api.ctx, 100u, &bad) == VISE_ERR_INVALID_ARG);
    bad = r1;
    bad.id[0] = '\0';
    CHECK(api.add_crumple_rule(api.ctx, 100u, &bad) == VISE_ERR_INVALID_ARG);

    // Declarative owner 0 rule survives clearing owner 100.
    vise_crumple_rule_v1 r0 = r1;
    std::snprintf(r0.id, sizeof(r0.id), "%s", "modshop:reinforced:hood_plate");
    r0.min_strength = 9.0f;
    r0.max_strength = 0.0f;
    r0.dent_scale = 0.25f;
    CHECK(api.add_crumple_rule(api.ctx, 0u, &r0) == VISE_OK);

    CHECK(api.clear_owner_rules(api.ctx, 100u) == 1u);
    vise_durability_stats_v1 st{};
    st.size = sizeof(st);
    CHECK(api.stats(api.ctx, &st) == VISE_OK);
    CHECK(st.rules == 1u);

    // Per-vehicle dent scale returns VISE_ERR_NOT_SUPPORTED (never guesses C01+0x3C0).
    CHECK(api.set_vehicle_dent_scale(api.ctx, 100u, 1u, 2u, 0.5f) == VISE_ERR_NOT_SUPPORTED);

    // Owner-refcounted glass & windscreen toggles.
    CHECK(api.set_glass_crash_safe(api.ctx, 10u, 1) == VISE_OK);
    CHECK(api.set_glass_crash_safe(api.ctx, 10u, 1) == VISE_OK); // idempotent
    CHECK(api.set_glass_crash_safe(api.ctx, 20u, 1) == VISE_OK);
    CHECK(api.set_windscreen_eject_safe(api.ctx, 10u, 1) == VISE_OK);
    CHECK(api.stats(api.ctx, &st) == VISE_OK);
    CHECK(st.glass_safe_owners == 2u);
    CHECK(st.windscreen_safe_owners == 1u);
    CHECK(mgr.glass_state().any_policy_active.load());

    // Dropping owner 10 keeps glass safe active for owner 20, turns off windscreen eject.
    mgr.release_owner(10u);
    CHECK(api.stats(api.ctx, &st) == VISE_OK);
    CHECK(st.glass_safe_owners == 1u);
    CHECK(st.windscreen_safe_owners == 0u);
    CHECK(mgr.glass_state().policy.load()->global_crash_glass);
    CHECK(!mgr.glass_state().policy.load()->global_windscreen_eject);

    CHECK(api.set_glass_crash_safe(api.ctx, 20u, 0) == VISE_OK);
    CHECK(api.stats(api.ctx, &st) == VISE_OK);
    CHECK(st.glass_safe_owners == 0u);
    CHECK(!mgr.glass_state().any_policy_active.load());

    // Cases 24 & 25: Stale handle and GUID reuse pruning.
    struct FakeResolverEnv {
        FakeCar car_p{entity_type_vehicle, 7u};
        FakeCar car_q{entity_type_vehicle, 9u};
        int mode = 0; // 0 -> car_p, 1 -> null (stale), 2 -> car_q (reused)
    } res_env{};

    VehicleResolverCallbacks resolver{};
    resolver.user = &res_env;
    resolver.resolve_vehicle_guid = [](const EntityPoolHandle*, void* u) -> uintptr_t {
        auto* e = static_cast<FakeResolverEnv*>(u);
        if (e->mode == 0)
            return reinterpret_cast<uintptr_t>(e->car_p.raw.data());
        if (e->mode == 2)
            return reinterpret_cast<uintptr_t>(e->car_q.raw.data());
        return 0u;
    };
    resolver.read_bytes = [](uintptr_t addr, void* dst, std::size_t size, void*) noexcept -> bool {
        std::memcpy(dst, reinterpret_cast<const void*>(addr), size);
        return true;
    };
    mgr.set_vehicle_resolver(resolver);

    // Zero GUID rejected.
    CHECK(!mgr.set_crash_glass_immune(EntityPoolHandle{0u, 0u}, true));

    // Register override for GUID {1,2} -> car_p (number 7).
    const EntityPoolHandle guid{1u, 2u};
    CHECK(mgr.set_crash_glass_immune(guid, true));
    CHECK(mgr.glass_state().policy.load()->wants_crash_glass(0u, 7u));

    // Case 24: Resolver returns null -> prune drops stale row; number 7 is pass-through.
    res_env.mode = 1;
    mgr.prune_stale_vehicle_overrides();
    CHECK(!mgr.glass_state().policy.load()->wants_crash_glass(0u, 7u));

    // Case 25: Register again at P (7), then resolver returns Q (9) -> prune drops stale P/7!
    res_env.mode = 0;
    CHECK(mgr.set_crash_glass_immune(guid, true));
    CHECK(mgr.glass_state().policy.load()->wants_crash_glass(0u, 7u));
    res_env.mode = 2;
    mgr.prune_stale_vehicle_overrides();
    CHECK(!mgr.glass_state().policy.load()->wants_crash_glass(0u, 7u));

    // Attached-unverified refusal: when attached to an unverified image, enabling
    // glass/windscreen protection MUST fail with VISE_ERR_UNAVAILABLE / false without
    // recording owner state (no silent no-op!).
    {
        VehicleDurabilityManager attached_mgr;
        attached_mgr.set_vehicle_resolver(resolver);
        res_env.mode = 0;

        std::array<uint8_t, 64> dummy_image{};
        std::string attach_err;
        CHECK(!attached_mgr.attach_game_image(
            reinterpret_cast<uintptr_t>(dummy_image.data()), dummy_image.size(),
            nullptr, &attach_err));
        CHECK(!attached_mgr.is_available());

        std::string err;
        CHECK(attached_mgr.set_glass_crash_safe(42u, true, &err) == VISE_ERR_UNAVAILABLE);
        CHECK(!err.empty());
        CHECK(attached_mgr.set_windscreen_eject_safe(42u, true, &err) == VISE_ERR_UNAVAILABLE);
        CHECK(!err.empty());
        CHECK(!attached_mgr.set_crash_glass_immune(guid, true));
        CHECK(!attached_mgr.set_windscreen_eject_immune(guid, true));
        CHECK(!attached_mgr.set_builtin_crumple_enabled(true, &err));

        vise_durability_stats_v1 ast{};
        ast.size = sizeof(ast);
        CHECK(attached_mgr.get_stats(ast) == VISE_OK);
        CHECK(ast.glass_safe_owners == 0u);
        CHECK(ast.windscreen_safe_owners == 0u);
        CHECK(ast.hooks_mask == 0u);
        CHECK(!attached_mgr.glass_state().any_policy_active.load());
    }
}

// ---------------------------------------------------------------------------
// Windows x64 live cooperative chaining test (stock, E9 cave, FF 25 abs14)
// ---------------------------------------------------------------------------

#if VISE_TEST_WIN64
std::atomic<void*> g_chain_tramp{nullptr};
int g_our_detour_calls = 0;
int g_foreign_detour_calls = 0;

uint32_t our_chain_detour(uint32_t x)
{
    ++g_our_detour_calls;
    void* const raw = g_chain_tramp.load(std::memory_order_acquire);
    auto fn = hook_test::void_to_fn_ptr<uint32_t (*)(uint32_t)>(raw);
    return fn(x) + 100u;
}

uint32_t foreign_chain_detour(uint32_t x)
{
    ++g_foreign_detour_calls;
    return x + 10u;
}

void test_windows_live_glass_chaining()
{
    using Fn = uint32_t (*)(uint32_t);

    // 1. Stock install + uninstall_keep_trampoline.
    {
        hook_test::CodePage page;
        CHECK(page.allocate());
        if (!page.bytes)
            return;

        // 16-byte safe prologue: 16 NOPs, then `lea eax, [rcx+1]; ret`.
        std::array<uint8_t, 24> stock_code{};
        stock_code.fill(0x90u);
        stock_code[16] = 0x8Du; // lea eax, [rcx+1]
        stock_code[17] = 0x41u;
        stock_code[18] = 0x01u;
        stock_code[19] = 0xC3u; // ret
        std::memcpy(page.bytes, stock_code.data(), stock_code.size());
        CHECK(page.protect(0u, hook_test::CodePage::size, PAGE_EXECUTE_READ));

        auto target_fn = hook_test::void_to_fn_ptr<Fn>(page.bytes);
        CHECK(target_fn(5u) == 6u);

        g_chain_tramp.store(nullptr, std::memory_order_release);
        g_our_detour_calls = 0;
        GlassChainedHook hook;
        std::string err;
        CHECK(hook.install(page.bytes, hook_test::fn_ptr_to_void(&our_chain_detour),
                           std::span(stock_code).first(20u), 16u, 0u, 0u, &err, &g_chain_tramp));
        CHECK(hook.installed());
        CHECK(hook.mode() == GlassChainMode::stock);
        CHECK(target_fn(5u) == 106u);
        CHECK(g_our_detour_calls == 1);

        CHECK(hook.uninstall_keep_trampoline());
        CHECK(!hook.installed());
        CHECK(target_fn(5u) == 6u);
    }

    // 2. Foreign 5-byte E9 chaining: bytes [5, 16) MUST remain untouched and foreign detour runs!
    {
        hook_test::CodePage page;
        CHECK(page.allocate());
        if (!page.bytes)
            return;

        std::array<uint8_t, 24> stock_sig{};
        stock_sig.fill(0x90u);
        stock_sig[16] = 0xC3u;

        // Put a foreign stub at page + 0x200 jumping to foreign_chain_detour.
        uint8_t* const foreign_stub = page.bytes + 0x200u;
        foreign_stub[0] = 0xFFu;
        foreign_stub[1] = 0x25u;
        write_pod<int32_t>(foreign_stub + 2u, 0);
        write_pod<uint64_t>(foreign_stub + 6u,
                            reinterpret_cast<uint64_t>(hook_test::fn_ptr_to_void(&foreign_chain_detour)));

        // Write a 5-byte E9 at page + 0 pointing to foreign_stub, plus sentinel bytes [5..15] = 0x5A.
        std::array<uint8_t, 24> initial{};
        initial.fill(0x5Au);
        initial[0] = 0xE9u;
        write_pod<int32_t>(initial.data() + 1u, 0x200 - 5);
        std::memcpy(page.bytes, initial.data(), initial.size());
        CHECK(page.protect(0u, hook_test::CodePage::size, PAGE_EXECUTE_READ));

        auto target_fn = hook_test::void_to_fn_ptr<Fn>(page.bytes);
        g_our_detour_calls = 0;
        g_foreign_detour_calls = 0;
        g_chain_tramp.store(nullptr, std::memory_order_release);
        CHECK(target_fn(5u) == 15u);
        CHECK(g_foreign_detour_calls == 1);

        GlassChainedHook hook;
        std::string err;
        CHECK(hook.install(page.bytes, hook_test::fn_ptr_to_void(&our_chain_detour),
                           std::span(stock_sig).first(20u), 16u, 0u, 0u, &err, &g_chain_tramp));
        CHECK(hook.installed());
        CHECK(hook.mode() == GlassChainMode::cave_rel32);
        // Bytes [5, 16) MUST still be 0x5A (never smashed by a 14-byte jump!).
        for (std::size_t i = 5u; i < 16u; ++i)
            CHECK(page.bytes[i] == 0x5Au);

        CHECK(target_fn(5u) == 115u);
        CHECK(g_our_detour_calls == 1);
        CHECK(g_foreign_detour_calls == 2);

        // Uninstall restores the foreign E9 jump cleanly!
        CHECK(hook.uninstall_keep_trampoline());
        CHECK(std::memcmp(page.bytes, initial.data(), 16u) == 0);
        CHECK(target_fn(5u) == 15u);
        CHECK(g_foreign_detour_calls == 3);
    }

    // 3. Foreign 14-byte FF 25 [rip+0] <qword> chaining: replaces 14 bytes, restores on uninstall.
    {
        hook_test::CodePage page;
        CHECK(page.allocate());
        if (!page.bytes)
            return;

        std::array<uint8_t, 24> stock_sig{};
        stock_sig.fill(0x90u);
        stock_sig[16] = 0xC3u;

        std::array<uint8_t, 24> initial = stock_sig;
        initial[0] = 0xFFu;
        initial[1] = 0x25u;
        write_pod<int32_t>(initial.data() + 2u, 0);
        write_pod<uint64_t>(initial.data() + 6u,
                            reinterpret_cast<uint64_t>(hook_test::fn_ptr_to_void(&foreign_chain_detour)));
        std::memcpy(page.bytes, initial.data(), initial.size());
        CHECK(page.protect(0u, hook_test::CodePage::size, PAGE_EXECUTE_READ));

        auto target_fn = hook_test::void_to_fn_ptr<Fn>(page.bytes);
        g_our_detour_calls = 0;
        g_foreign_detour_calls = 0;
        g_chain_tramp.store(nullptr, std::memory_order_release);

        GlassChainedHook hook;
        std::string err;
        CHECK(hook.install(page.bytes, hook_test::fn_ptr_to_void(&our_chain_detour),
                           std::span(stock_sig).first(20u), 16u, 0u, 0u, &err, &g_chain_tramp));
        CHECK(hook.installed());
        CHECK(hook.mode() == GlassChainMode::replace_abs14);
        CHECK(target_fn(5u) == 115u);
        CHECK(g_our_detour_calls == 1);
        CHECK(g_foreign_detour_calls == 1);

        CHECK(hook.uninstall_keep_trampoline());
        CHECK(std::memcmp(page.bytes, initial.data(), 16u) == 0);
        CHECK(target_fn(5u) == 15u);
    }

    // 4. Foreign 6-byte FF 25 [rip+disp32] external slot chaining: bytes [6, 16) untouched.
    {
        hook_test::CodePage page;
        CHECK(page.allocate());
        if (!page.bytes)
            return;

        std::array<uint8_t, 24> stock_sig{};
        stock_sig.fill(0x90u);
        stock_sig[16] = 0xC3u;

        uint8_t* const ext_slot = page.bytes + 0x200u;
        write_pod<uint64_t>(ext_slot,
                            reinterpret_cast<uint64_t>(hook_test::fn_ptr_to_void(&foreign_chain_detour)));

        std::array<uint8_t, 24> initial{};
        initial.fill(0xA5u);
        initial[0] = 0xFFu;
        initial[1] = 0x25u;
        write_pod<int32_t>(initial.data() + 2u, 0x200 - 6);
        std::memcpy(page.bytes, initial.data(), initial.size());
        CHECK(page.protect(0u, hook_test::CodePage::size, PAGE_EXECUTE_READ));

        auto target_fn = hook_test::void_to_fn_ptr<Fn>(page.bytes);
        g_our_detour_calls = 0;
        g_foreign_detour_calls = 0;
        g_chain_tramp.store(nullptr, std::memory_order_release);
        CHECK(target_fn(5u) == 15u);

        GlassChainedHook hook;
        std::string err;
        CHECK(hook.install(page.bytes, hook_test::fn_ptr_to_void(&our_chain_detour),
                           std::span(stock_sig).first(20u), 16u, 0u, 0u, &err, &g_chain_tramp));
        CHECK(hook.installed());
        CHECK(hook.mode() == GlassChainMode::cave_indirect6);
        for (std::size_t i = 6u; i < 16u; ++i)
            CHECK(page.bytes[i] == 0xA5u);

        CHECK(target_fn(5u) == 115u);
        CHECK(g_our_detour_calls == 1);
        CHECK(g_foreign_detour_calls == 2);

        CHECK(hook.uninstall_keep_trampoline());
        CHECK(std::memcmp(page.bytes, initial.data(), 16u) == 0);
        CHECK(target_fn(5u) == 15u);
    }
}
#endif // VISE_TEST_WIN64

} // namespace

int main()
{
    test_crumple_pure_scaling();
    test_crumple_raw_buffer_and_fast_paths();
    test_glass_predicates_and_dispatch();
    test_glass_chain_planner();
    test_manager_and_c_abi_bridge();
#if VISE_TEST_WIN64
    test_windows_live_glass_chaining();
#endif

    std::printf("[%s] vehicle_durability (%d failures)\n",
                g_failures == 0 ? "PASS" : "FAIL", g_failures);
    return g_failures == 0 ? 0 : 1;
}
