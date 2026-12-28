#include <vise/pose_weapon_natives.hpp>
#include <vise/weapon_register.hpp>
#include <vise/weapon_tuning.hpp>

#include <array>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <string_view>
#include <vector>

// Verify exact consistency between weapon_tuning.hpp and existing VISE 1.0.2.1 RE constants.
static_assert(vise::core::kWeaponTuningCatalogRva == vise::core::kWeaponCatalogRva);
static_assert(vise::core::kWeaponTuningDbBaseRva == vise::core::kWeaponDbBaseRva);
static_assert(vise::core::kWeaponTuningCatalogVtableRva == vise::core::kWeaponCatalogVtableRva);
static_assert(vise::core::kWeaponTuningCatalogTypeTag == vise::core::kWeaponCatalogTypeTag);
static_assert(vise::core::kWeaponTuningMaxCatalogRows == vise::core::kWeaponMaxCatalogRows);
static_assert(vise::core::kWeaponTuningEntrySize == vise::core::kWeaponEntrySize);
static_assert(vise::core::kWeaponTuningInfoSpecOffset == vise::core::kWeaponInfoSpecOffset);
static_assert(vise::core::kWeaponTuningInfoAmmoSlotsOffset == vise::core::kWeaponInfoAmmoSlotsOffset);
static_assert(vise::core::kWeaponTuningInfoAmmoSlotCountOffset == vise::core::kWeaponInfoAmmoSlotCountOffset);
static_assert(vise::core::kWeaponTuningSpecWeaponFlagsOffset == vise::core::kWeaponSpecFlags348Offset);

namespace {

int g_failures = 0;

void fail_check(const char* expr, int line)
{
    std::fprintf(stderr, "FAIL (%s:%d): %s\n", __FILE__, line, expr);
    ++g_failures;
}

#define CHECK(expr)                      \
    do {                                 \
        if (!(expr))                     \
            fail_check(#expr, __LINE__); \
    } while (false)

[[nodiscard]] bool near_f32(float a, float b, float eps = 1e-5f) noexcept
{
    return std::fabs(a - b) <= eps;
}

template <typename T>
void write_at(uint8_t* base, std::size_t offset, T value) noexcept
{
    std::memcpy(base + offset, &value, sizeof(T));
}

template <typename T>
[[nodiscard]] T read_at(const uint8_t* base, std::size_t offset) noexcept
{
    T out{};
    std::memcpy(&out, base + offset, sizeof(T));
    return out;
}

constexpr uint32_t kHashRifle = 0x11223344u;
constexpr uint32_t kHashShotgun = 0x55667788u;
constexpr uint32_t kHashMelee = 0x99AABBCCu;
constexpr uint32_t kHashInvalidRow = 0xDEAD0001u;
constexpr uint32_t kHashUnknown = 0xCAFEBABEu;
constexpr uintptr_t kFakeVtable = 0x1463EA430ull;

struct SyntheticWeaponFixture {
    alignas(16) std::array<uint8_t, 0x1000> db_arena{};
    alignas(16) std::array<uint8_t, 0x80> catalog_header{};
    alignas(16) std::array<uint32_t, 8> offsets{};

    // Rifle sub-structs (uses inline spec range/force blocks).
    alignas(16) std::array<uint8_t, 0x180> rifle_info{};
    alignas(16) std::array<uint8_t, 0x460> rifle_spec{};
    alignas(16) std::array<uint8_t, 0x100> rifle_acc{};
    alignas(16) std::array<uint8_t, 0x40> rifle_clip_container{};
    alignas(16) std::array<uint8_t, 0x40> rifle_clip_entry{};
    alignas(16) std::array<uintptr_t, 2> rifle_ammo_slots{};
    alignas(16) std::array<uint8_t, 0x80> rifle_ammo_slot0{};
    alignas(16) std::array<uint8_t, 0x140> rifle_ammo_spec{};
    alignas(16) std::array<uint8_t, 0x40> rifle_ballistics{};
    alignas(16) std::array<uint8_t, 0x80> rifle_ballistics_spec{};

    // Shotgun sub-structs (uses ammo_spec->+0xE8 & +0x100 override blocks).
    alignas(16) std::array<uint8_t, 0x180> shotgun_info{};
    alignas(16) std::array<uint8_t, 0x460> shotgun_spec{};
    alignas(16) std::array<uint8_t, 0x100> shotgun_acc{};
    alignas(16) std::array<uintptr_t, 2> shotgun_ammo_slots{};
    alignas(16) std::array<uint8_t, 0x80> shotgun_ammo_slot0{};
    alignas(16) std::array<uint8_t, 0x140> shotgun_ammo_spec{};
    alignas(16) std::array<uint8_t, 0x80> shotgun_override_range_blk{};
    alignas(16) std::array<uint8_t, 0x80> shotgun_override_force_blk{};

    // Melee weapon (missing optional accuracy, clip, ammo sub-structs).
    alignas(16) std::array<uint8_t, 0x180> melee_info{};
    alignas(16) std::array<uint8_t, 0x460> melee_spec{};

    uintptr_t catalog_ptr = 0u;
    uintptr_t db_base_ptr = 0u;

    SyntheticWeaponFixture()
    {
        using namespace vise::core;

        // Wire rifle sub-structs.
        write_at<uintptr_t>(rifle_info.data(), kWeaponTuningInfoSpecOffset,
                            reinterpret_cast<uintptr_t>(rifle_spec.data()));
        write_at<uint32_t>(rifle_info.data(), kWeaponTuningInfoHashOffset, kHashRifle);
        write_at<float>(rifle_info.data(), kWeaponTuningInfoFallOffRangeScaleOffset, 1.25f);
        write_at<uintptr_t>(rifle_info.data(), kWeaponTuningInfoAccuracyOffset,
                            reinterpret_cast<uintptr_t>(rifle_acc.data()));
        write_at<uintptr_t>(rifle_info.data(), kWeaponTuningInfoClipContainerOffset,
                            reinterpret_cast<uintptr_t>(rifle_clip_container.data()));
        write_at<uintptr_t>(rifle_info.data(), kWeaponTuningInfoAmmoSlotsOffset,
                            reinterpret_cast<uintptr_t>(rifle_ammo_slots.data()));
        write_at<uint16_t>(rifle_info.data(), kWeaponTuningInfoAmmoSlotCountOffset, 1u);

        write_at<uintptr_t>(rifle_clip_container.data(), kWeaponTuningClipContainerEntriesOffset,
                            reinterpret_cast<uintptr_t>(rifle_clip_entry.data()));
        write_at<uint16_t>(rifle_clip_container.data(), kWeaponTuningClipContainerCountOffset, 1u);
        write_at<int32_t>(rifle_clip_entry.data(), kWeaponTuningClipEntrySizeOffset, 30);

        rifle_ammo_slots[0] = reinterpret_cast<uintptr_t>(rifle_ammo_slot0.data());
        write_at<uintptr_t>(rifle_ammo_slot0.data(), kWeaponTuningAmmoSlotSpecOffset,
                            reinterpret_cast<uintptr_t>(rifle_ammo_spec.data()));
        write_at<uintptr_t>(rifle_ammo_slot0.data(), kWeaponTuningAmmoSlotBallisticsOffset,
                            reinterpret_cast<uintptr_t>(rifle_ballistics.data()));
        write_at<uintptr_t>(rifle_ballistics.data(), kWeaponTuningBallisticsSpecPtrOffset,
                            reinterpret_cast<uintptr_t>(rifle_ballistics_spec.data()));

        // Stock rifle values across all 33 verified fields.
        write_at<float>(rifle_ammo_spec.data(), kWeaponTuningAmmoSpecDamageOffset, 32.0f);
        write_at<uint32_t>(rifle_ammo_spec.data(), kWeaponTuningAmmoSpecFireTypeOffset, 2u);
        write_at<float>(rifle_ammo_spec.data(), kWeaponTuningAmmoSpecForceModifierOffset, 1.0f);
        write_at<uintptr_t>(rifle_ammo_spec.data(), kWeaponTuningAmmoSpecRangeBlockOverrideOffset, 0u);
        write_at<uintptr_t>(rifle_ammo_spec.data(), kWeaponTuningAmmoSpecForceBlockOverrideOffset, 0u);

        write_at<float>(rifle_ballistics_spec.data(), kWeaponTuningBallisticsForceModifierOffset, 1.1f);
        write_at<uint32_t>(rifle_ballistics_spec.data(), kWeaponTuningBallisticsMaxPenetrationsOffset, 1u);
        write_at<uint32_t>(rifle_ballistics_spec.data(), kWeaponTuningBallisticsBulletsInBatchOffset, 1u);

        write_at<float>(rifle_spec.data(), kWeaponTuningSpecBatchSpreadOffset, 0.25f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecTimeBetweenShotsOffset, 0.11f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecCooldownTimeOffset, 0.20f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecVehicleImpactForceOffset, 180.0f);
        write_at<uint32_t>(rifle_spec.data(), kWeaponTuningSpecWeaponFlagsOffset, 0x00000410u);

        // Inline RangeBlock (spec + 0x194)
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecRangeBlockBaseOffset + kWeaponTuningRangeLockOnOffset, 65.0f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecRangeBlockBaseOffset + kWeaponTuningRangeLockOnInVehicleOffset, 80.0f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecRangeBlockBaseOffset + kWeaponTuningRangeWeaponOffset, 120.0f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecRangeBlockBaseOffset + kWeaponTuningRangeVehicleWeaponOffset, 150.0f);

        // Inline ForceBlock (spec + 0xD0)
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecForceBlockBaseOffset + kWeaponTuningForceBaseOffset, 95.0f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecForceBlockBaseOffset + kWeaponTuningForceFallOffRangeStartOffset, 20.0f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecForceBlockBaseOffset + kWeaponTuningForceFallOffRangeEndOffset, 100.0f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecForceBlockBaseOffset + kWeaponTuningForceFallOffMinOffset, 0.35f);
        write_at<float>(rifle_spec.data(), kWeaponTuningSpecForceBlockBaseOffset + kWeaponTuningForceMaxStrengthMultOffset, 2.5f);

        // AccuracyInfo (info->+0x68)
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracySpreadOffset, 1.5f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyRunAndGunOffset, 1.75f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyRecoilMinOffset, 0.1f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyRecoilMaxOffset, 2.4f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyRecoilErrorTimeOffset, 0.85f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyRecoilRecoveryRateOffset, 1.4f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyHeadshotAiOffset, 0.5f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyHeadshotPlayerOffset, 0.65f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyFallOffStartOffset, 15.0f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyFallOffEndOffset, 90.0f);
        write_at<float>(rifle_acc.data(), kWeaponTuningAccuracyFallOffMinOffset, 0.4f);

        // Wire shotgun with non-null ammo range/force override blocks!
        write_at<uintptr_t>(shotgun_info.data(), kWeaponTuningInfoSpecOffset,
                            reinterpret_cast<uintptr_t>(shotgun_spec.data()));
        write_at<uint32_t>(shotgun_info.data(), kWeaponTuningInfoHashOffset, kHashShotgun);
        write_at<uintptr_t>(shotgun_info.data(), kWeaponTuningInfoAccuracyOffset,
                            reinterpret_cast<uintptr_t>(shotgun_acc.data()));
        write_at<uintptr_t>(shotgun_info.data(), kWeaponTuningInfoAmmoSlotsOffset,
                            reinterpret_cast<uintptr_t>(shotgun_ammo_slots.data()));
        write_at<uint16_t>(shotgun_info.data(), kWeaponTuningInfoAmmoSlotCountOffset, 1u);

        shotgun_ammo_slots[0] = reinterpret_cast<uintptr_t>(shotgun_ammo_slot0.data());
        write_at<uintptr_t>(shotgun_ammo_slot0.data(), kWeaponTuningAmmoSlotSpecOffset,
                            reinterpret_cast<uintptr_t>(shotgun_ammo_spec.data()));
        write_at<float>(shotgun_ammo_spec.data(), kWeaponTuningAmmoSpecDamageOffset, 18.0f);
        write_at<uintptr_t>(shotgun_ammo_spec.data(), kWeaponTuningAmmoSpecRangeBlockOverrideOffset,
                            reinterpret_cast<uintptr_t>(shotgun_override_range_blk.data()));
        write_at<uintptr_t>(shotgun_ammo_spec.data(), kWeaponTuningAmmoSpecForceBlockOverrideOffset,
                            reinterpret_cast<uintptr_t>(shotgun_override_force_blk.data()));

        // Put distinct values on inline spec vs ammo override blocks to prove override block wins.
        write_at<float>(shotgun_spec.data(), kWeaponTuningSpecRangeBlockBaseOffset + kWeaponTuningRangeWeaponOffset, 999.0f);
        write_at<float>(shotgun_override_range_blk.data(), kWeaponTuningRangeWeaponOffset, 42.0f);
        write_at<float>(shotgun_spec.data(), kWeaponTuningSpecForceBlockBaseOffset + kWeaponTuningForceBaseOffset, 888.0f);
        write_at<float>(shotgun_override_force_blk.data(), kWeaponTuningForceBaseOffset, 250.0f);

        // Wire melee weapon with missing optional sub-structs.
        write_at<uintptr_t>(melee_info.data(), kWeaponTuningInfoSpecOffset,
                            reinterpret_cast<uintptr_t>(melee_spec.data()));
        write_at<uint32_t>(melee_info.data(), kWeaponTuningInfoHashOffset, kHashMelee);
        write_at<float>(melee_spec.data(), kWeaponTuningSpecTimeBetweenShotsOffset, 0.55f);

        // Populate catalog entries inside db_arena (non-zero offsets).
        auto write_entry = [&](uint32_t rel_off, uint8_t valid, uint32_t key, uintptr_t info_ptr) {
            uint8_t* e = db_arena.data() + rel_off;
            write_at<uint8_t>(e, kWeaponTuningEntryValidOffset, valid);
            write_at<uint32_t>(e, kWeaponTuningEntryKeyOffset, key);
            write_at<uintptr_t>(e, kWeaponTuningEntryInfoPtrOffset, info_ptr);
        };

        write_entry(0x100u, 1u, kHashRifle, reinterpret_cast<uintptr_t>(rifle_info.data()));
        write_entry(0x200u, 1u, kHashShotgun, reinterpret_cast<uintptr_t>(shotgun_info.data()));
        write_entry(0x300u, 1u, kHashMelee, reinterpret_cast<uintptr_t>(melee_info.data()));
        write_entry(0x400u, 0u, kHashInvalidRow, reinterpret_cast<uintptr_t>(melee_info.data()));

        offsets[0] = 0x100u;
        offsets[1] = 0u; // Null offset entry skipped safely.
        offsets[2] = 0x200u;
        offsets[3] = 0x400u; // valid == 0 entry skipped safely.
        offsets[4] = 0x300u;

        // Populate catalog header.
        write_at<uintptr_t>(catalog_header.data(), kWeaponTuningCatalogVtableOffset, kFakeVtable);
        write_at<uint32_t>(catalog_header.data(), kWeaponTuningCatalogTagOffset, kWeaponTuningCatalogTypeTag);
        write_at<uint32_t>(catalog_header.data(), kWeaponTuningCatalogCapacityOffset, 8u);
        write_at<uint32_t>(catalog_header.data(), kWeaponTuningCatalogCountOffset, 5u);
        write_at<uintptr_t>(catalog_header.data(), kWeaponTuningCatalogOffsetsPtrOffset,
                            reinterpret_cast<uintptr_t>(offsets.data()));
        write_at<uint8_t>(catalog_header.data(), kWeaponTuningCatalogSortedOffset, 0u);
        write_at<uint8_t>(catalog_header.data(), kWeaponTuningCatalogDirtyOffset, 0u);

        catalog_ptr = reinterpret_cast<uintptr_t>(catalog_header.data());
        db_base_ptr = reinterpret_cast<uintptr_t>(db_arena.data());
    }
};

void test_c_abi_and_descriptor_table()
{
    using namespace vise::core;

    WeaponTuningManager mgr;
    const vise_weapon_tuning_api_v1* api = mgr.api();
    CHECK(api != nullptr);
    CHECK(api->size == sizeof(vise_weapon_tuning_api_v1));
    CHECK(api->version == VISE_WEAPON_TUNING_API_VERSION);
    CHECK(api->ctx == &mgr);
    CHECK(api->is_available(api->ctx) == 0);

    // copy_api size-safety contract.
    CHECK(mgr.copy_api(nullptr, sizeof(vise_weapon_tuning_api_v1)) == 0);
    std::array<uint8_t, 8> tiny{};
    CHECK(mgr.copy_api(tiny.data(), static_cast<uint32_t>(tiny.size())) == 0);

    std::array<uint8_t, 24> partial{};
    CHECK(mgr.copy_api(partial.data(), static_cast<uint32_t>(partial.size())) == 1);
    uint32_t partial_written = 0u;
    std::memcpy(&partial_written, partial.data(), sizeof(partial_written));
    CHECK(partial_written == 24u);

    vise_weapon_tuning_api_v1 copied{};
    CHECK(mgr.copy_api(&copied, sizeof(copied)) == 1);
    CHECK(copied.size == sizeof(vise_weapon_tuning_api_v1));
    CHECK(copied.version == VISE_WEAPON_TUNING_API_VERSION);
    CHECK(copied.ctx == &mgr);

    std::array<uint8_t, sizeof(vise_weapon_tuning_api_v1) + 48u> oversized{};
    CHECK(mgr.copy_api(oversized.data(), static_cast<uint32_t>(oversized.size())) == 1);
    uint32_t oversized_written = 0u;
    std::memcpy(&oversized_written, oversized.data(), sizeof(oversized_written));
    CHECK(oversized_written == sizeof(vise_weapon_tuning_api_v1));

    // Descriptor table queries.
    uint32_t count = 0u;
    CHECK(copied.list_fields(copied.ctx, nullptr, 0u, &count) == VISE_OK);
    CHECK(count == VISE_WEAPON_FIELD_COUNT);
    CHECK(copied.list_fields(copied.ctx, nullptr, 1u, &count) == VISE_ERR_INVALID_ARG);
    CHECK(copied.list_fields(copied.ctx, nullptr, 0u, nullptr) == VISE_ERR_INVALID_ARG);

    std::vector<vise_weapon_tuning_field_desc_v1> descs(count);
    // Reject undersized desc element.
    descs[0].size = 4u;
    CHECK(copied.list_fields(copied.ctx, descs.data(), count, &count) == VISE_ERR_INVALID_ARG);

    for (auto& d : descs)
        d.size = sizeof(vise_weapon_tuning_field_desc_v1);
    uint32_t out_count = 0u;
    CHECK(copied.list_fields(copied.ctx, descs.data(), count, &out_count) == VISE_OK);
    CHECK(out_count == VISE_WEAPON_FIELD_COUNT);

    for (uint32_t i = 0u; i < out_count; ++i) {
        CHECK(descs[i].field_id == i + 1u);
        CHECK(descs[i].name[0] != '\0');
        CHECK(descs[i].min_value <= descs[i].max_value);
        vise_weapon_tuning_field_desc_v1 found{};
        found.size = sizeof(found);
        CHECK(copied.find_field(copied.ctx, descs[i].name, &found) == VISE_OK);
        CHECK(found.field_id == descs[i].field_id);
        CHECK(found.byte_offset == descs[i].byte_offset);
    }

    // Case-insensitive and alias lookups.
    vise_weapon_tuning_field_desc_v1 alias_desc{};
    alias_desc.size = sizeof(alias_desc);
    CHECK(copied.find_field(copied.ctx, "DAMAGE", &alias_desc) == VISE_OK);
    CHECK(alias_desc.field_id == VISE_WEAPON_FIELD_DAMAGE);
    CHECK(copied.find_field(copied.ctx, "range", &alias_desc) == VISE_OK);
    CHECK(alias_desc.field_id == VISE_WEAPON_FIELD_WEAPON_RANGE);
    CHECK(copied.find_field(copied.ctx, "pellets", &alias_desc) == VISE_OK);
    CHECK(alias_desc.field_id == VISE_WEAPON_FIELD_BULLETS_IN_BATCH);
    CHECK(copied.find_field(copied.ctx, "penetration", &alias_desc) == VISE_OK);
    CHECK(alias_desc.field_id == VISE_WEAPON_FIELD_MAX_PENETRATIONS);
    CHECK(copied.find_field(copied.ctx, "fire_delay", &alias_desc) == VISE_OK);
    CHECK(alias_desc.field_id == VISE_WEAPON_FIELD_TIME_BETWEEN_SHOTS);
    CHECK(copied.find_field(copied.ctx, "nonexistent_field", &alias_desc) == VISE_ERR_NOT_FOUND);
    CHECK(copied.find_field(copied.ctx, "", &alias_desc) == VISE_ERR_INVALID_ARG);
    CHECK(copied.find_field(copied.ctx, nullptr, &alias_desc) == VISE_ERR_INVALID_ARG);
}

void test_catalog_lookup_and_all_33_fields()
{
    using namespace vise::core;

    SyntheticWeaponFixture fx;
    WeaponTuningManager mgr;
    CHECK(mgr.attach_synthetic_catalog(
              reinterpret_cast<uintptr_t>(&fx.catalog_ptr),
              reinterpret_cast<uintptr_t>(&fx.db_base_ptr),
              kFakeVtable) == VISE_OK);
    CHECK(mgr.is_available());

    // list_weapons skips null offset and valid == 0 row.
    uint32_t total_weapons = 0u;
    CHECK(mgr.list_weapons(nullptr, 0u, &total_weapons) == VISE_OK);
    CHECK(total_weapons == 3u);
    std::array<uint32_t, 4> hashes{};
    uint32_t got = 0u;
    CHECK(mgr.list_weapons(hashes.data(), static_cast<uint32_t>(hashes.size()), &got) == VISE_OK);
    CHECK(got == 3u);
    CHECK(hashes[0] == kHashRifle);
    CHECK(hashes[1] == kHashShotgun);
    CHECK(hashes[2] == kHashMelee);

    // Snapshot pristine rifle memory before mutating all 33 fields.
    const auto orig_info = fx.rifle_info;
    const auto orig_spec = fx.rifle_spec;
    const auto orig_acc = fx.rifle_acc;
    const auto orig_clip = fx.rifle_clip_entry;
    const auto orig_ammo_spec = fx.rifle_ammo_spec;
    const auto orig_ballistics_spec = fx.rifle_ballistics_spec;

    // Exercise reading, overriding, checking original, and restoring EVERY field in the table.
    std::size_t desc_count = 0u;
    const auto* table = weapon_tuning_field_table(desc_count);
    CHECK(desc_count == VISE_WEAPON_FIELD_COUNT);

    for (std::size_t i = 0u; i < desc_count; ++i) {
        const auto& desc = table[i];
        vise_weapon_tuning_value_v1 before{};
        before.size = sizeof(before);
        CHECK(mgr.get_field(kHashRifle, desc.id, &before) == VISE_OK);
        CHECK(before.scalar_type == static_cast<uint32_t>(desc.scalar_type));

        // Choose a valid distinct replacement value inside [min_value, max_value].
        vise_weapon_tuning_value_v1 target{};
        if (desc.scalar_type == VISE_WEAPON_TUNING_SCALAR_F32) {
            const float mid = static_cast<float>((desc.min_value + desc.max_value) * 0.5);
            const float chosen = near_f32(before.f32_value, mid)
                                     ? static_cast<float>(desc.min_value)
                                     : mid;
            target = make_weapon_tuning_f32(chosen);
        } else if (desc.scalar_type == VISE_WEAPON_TUNING_SCALAR_U32) {
            const uint32_t chosen = (before.u32_value == 3u) ? 2u : 3u;
            target = make_weapon_tuning_u32(chosen);
        } else {
            const int32_t chosen = (before.i32_value == 45) ? 60 : 45;
            target = make_weapon_tuning_i32(chosen);
        }

        CHECK(mgr.set_field(100u, kHashRifle, desc.id, target) == VISE_OK);

        vise_weapon_tuning_value_v1 after{};
        after.size = sizeof(after);
        CHECK(mgr.get_field(kHashRifle, desc.id, &after) == VISE_OK);

        vise_weapon_tuning_value_v1 original{};
        original.size = sizeof(original);
        CHECK(mgr.get_original_field(kHashRifle, desc.id, &original) == VISE_OK);

        if (desc.scalar_type == VISE_WEAPON_TUNING_SCALAR_F32) {
            CHECK(near_f32(after.f32_value, target.f32_value));
            CHECK(near_f32(original.f32_value, before.f32_value));
        } else if (desc.scalar_type == VISE_WEAPON_TUNING_SCALAR_U32) {
            CHECK(after.u32_value == target.u32_value);
            CHECK(original.u32_value == before.u32_value);
        } else {
            CHECK(after.i32_value == target.i32_value);
            CHECK(original.i32_value == before.i32_value);
        }
    }

    // Verify reset_all restores EVERY byte of all 6 rifle sub-structs bit-for-bit!
    CHECK(mgr.reset_all() == VISE_WEAPON_FIELD_COUNT);
    CHECK(fx.rifle_info == orig_info);
    CHECK(fx.rifle_spec == orig_spec);
    CHECK(fx.rifle_acc == orig_acc);
    CHECK(fx.rifle_clip_entry == orig_clip);
    CHECK(fx.rifle_ammo_spec == orig_ammo_spec);
    CHECK(fx.rifle_ballistics_spec == orig_ballistics_spec);

    // Verify shotgun ammo_spec->+0xE8 (RangeBlock) and +0x100 (ForceBlock) override resolution!
    vise_weapon_tuning_value_v1 sg_range{};
    sg_range.size = sizeof(sg_range);
    CHECK(mgr.get_field(kHashShotgun, VISE_WEAPON_FIELD_WEAPON_RANGE, &sg_range) == VISE_OK);
    CHECK(near_f32(sg_range.f32_value, 42.0f)); // override block, not 999.0f on inline spec!

    vise_weapon_tuning_value_v1 sg_force{};
    sg_force.size = sizeof(sg_force);
    CHECK(mgr.get_field(kHashShotgun, VISE_WEAPON_FIELD_FORCE, &sg_force) == VISE_OK);
    CHECK(near_f32(sg_force.f32_value, 250.0f)); // override block, not 888.0f on inline spec!

    CHECK(mgr.set_field(100u, kHashShotgun, VISE_WEAPON_FIELD_WEAPON_RANGE,
                        make_weapon_tuning_f32(75.0f)) == VISE_OK);
    CHECK(near_f32(read_at<float>(fx.shotgun_override_range_blk.data(), kWeaponTuningRangeWeaponOffset), 75.0f));
    CHECK(near_f32(read_at<float>(fx.shotgun_spec.data(), kWeaponTuningSpecRangeBlockBaseOffset + kWeaponTuningRangeWeaponOffset), 999.0f));

    // Verify melee weapon handles present spec fields and cleanly refuses missing sub-structs.
    vise_weapon_tuning_value_v1 melee_tbs{};
    melee_tbs.size = sizeof(melee_tbs);
    CHECK(mgr.get_field(kHashMelee, VISE_WEAPON_FIELD_TIME_BETWEEN_SHOTS, &melee_tbs) == VISE_OK);
    CHECK(near_f32(melee_tbs.f32_value, 0.55f));
    CHECK(mgr.get_field(kHashMelee, VISE_WEAPON_FIELD_DAMAGE, &melee_tbs) == VISE_ERR_NOT_SUPPORTED);
    CHECK(mgr.get_field(kHashMelee, VISE_WEAPON_FIELD_CLIP_SIZE, &melee_tbs) == VISE_ERR_NOT_SUPPORTED);
    CHECK(mgr.get_field(kHashMelee, VISE_WEAPON_FIELD_ACCURACY_SPREAD, &melee_tbs) == VISE_ERR_NOT_SUPPORTED);
    CHECK(mgr.get_field(kHashMelee, VISE_WEAPON_FIELD_BULLETS_IN_BATCH, &melee_tbs) == VISE_ERR_NOT_SUPPORTED);

    // Invalid row & unknown weapon hash refusal.
    CHECK(mgr.get_field(kHashInvalidRow, VISE_WEAPON_FIELD_TIME_BETWEEN_SHOTS, &melee_tbs) == VISE_ERR_NOT_FOUND);
    CHECK(mgr.get_field(kHashUnknown, VISE_WEAPON_FIELD_DAMAGE, &melee_tbs) == VISE_ERR_NOT_FOUND);
}

void test_multi_owner_stacking_and_rollback()
{
    using namespace vise::core;

    SyntheticWeaponFixture fx;
    WeaponTuningManager mgr;
    CHECK(mgr.attach_synthetic_catalog(
              reinterpret_cast<uintptr_t>(&fx.catalog_ptr),
              reinterpret_cast<uintptr_t>(&fx.db_base_ptr),
              kFakeVtable) == VISE_OK);

    const vise_weapon_tuning_api_v1* api = mgr.api();

    auto read_dmg = [&]() -> float {
        vise_weapon_tuning_value_v1 v{};
        v.size = sizeof(v);
        CHECK(api->get_field(api->ctx, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, &v) == VISE_OK);
        return v.f32_value;
    };
    auto read_orig_dmg = [&]() -> float {
        vise_weapon_tuning_value_v1 v{};
        v.size = sizeof(v);
        CHECK(api->get_original_field(api->ctx, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, &v) == VISE_OK);
        return v.f32_value;
    };

    CHECK(near_f32(read_dmg(), 32.0f));
    CHECK(near_f32(read_orig_dmg(), 32.0f));

    // Owner 10 -> 55, Owner 20 -> 88, Owner 30 -> 120.
    const auto v55 = make_weapon_tuning_f32(55.0f);
    const auto v88 = make_weapon_tuning_f32(88.0f);
    const auto v120 = make_weapon_tuning_f32(120.0f);
    const auto v66 = make_weapon_tuning_f32(66.0f);
    const auto v77 = make_weapon_tuning_f32(77.0f);
    const auto clip99 = make_weapon_tuning_i32(99);

    CHECK(api->set_field(api->ctx, 10u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, &v55, VISE_WEAPON_TUNING_SET_STRICT) == VISE_OK);
    CHECK(api->set_field(api->ctx, 20u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, &v88, VISE_WEAPON_TUNING_SET_STRICT) == VISE_OK);
    CHECK(api->set_field(api->ctx, 30u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, &v120, VISE_WEAPON_TUNING_SET_STRICT) == VISE_OK);
    CHECK(api->set_field(api->ctx, 10u, kHashRifle, VISE_WEAPON_FIELD_CLIP_SIZE, &clip99, VISE_WEAPON_TUNING_SET_STRICT) == VISE_OK);

    CHECK(near_f32(read_dmg(), 120.0f));
    CHECK(near_f32(read_orig_dmg(), 32.0f));

    vise_weapon_tuning_stats_v1 st{};
    st.size = sizeof(st);
    CHECK(api->stats(api->ctx, &st) == VISE_OK);
    CHECK(st.available == 1);
    CHECK(st.active_overrides == 4u);
    CHECK(st.tracked_slots == 2u);
    CHECK(st.active_owners == 3u);

    // Out-of-order reset of non-top owner 20 leaves top owner 30 untouched in memory.
    CHECK(api->reset_field(api->ctx, 20u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE) == VISE_OK);
    CHECK(api->reset_field(api->ctx, 20u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE) == VISE_ERR_NOT_FOUND);
    CHECK(near_f32(read_dmg(), 120.0f));

    // Resetting top owner 30 restores owner 10's 55.0f!
    CHECK(api->reset_field(api->ctx, 30u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE) == VISE_OK);
    CHECK(near_f32(read_dmg(), 55.0f));

    // Last-writer-wins promotion: owner 20 sets 77, then owner 10 updates to 66.
    CHECK(api->set_field(api->ctx, 20u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, &v77, VISE_WEAPON_TUNING_SET_STRICT) == VISE_OK);
    CHECK(near_f32(read_dmg(), 77.0f));
    CHECK(api->set_field(api->ctx, 10u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, &v66, VISE_WEAPON_TUNING_SET_STRICT) == VISE_OK);
    CHECK(near_f32(read_dmg(), 66.0f));

    // clear_owner(10) removes BOTH damage and clip_size overrides for owner 10:
    //   - damage restores to owner 20's stacked 77.0f
    //   - clip_size restores to pristine stock 30
    CHECK(api->clear_owner(api->ctx, 10u) == 2u);
    CHECK(near_f32(read_dmg(), 77.0f));
    CHECK(read_at<int32_t>(fx.rifle_clip_entry.data(), kWeaponTuningClipEntrySizeOffset) == 30);

    // clear_owner(20) restores pristine stock 32.0f and empties ledger.
    CHECK(api->clear_owner(api->ctx, 20u) == 1u);
    CHECK(near_f32(read_dmg(), 32.0f));
    CHECK(api->clear_owner(api->ctx, 0u) == 0u);

    st.size = sizeof(st);
    CHECK(api->stats(api->ctx, &st) == VISE_OK);
    CHECK(st.active_overrides == 0u);
    CHECK(st.tracked_slots == 0u);
    CHECK(st.active_owners == 0u);

    // Verify destructor automatically restores active overrides on scope exit.
    {
        WeaponTuningManager scoped_mgr;
        CHECK(scoped_mgr.attach_synthetic_catalog(
                  reinterpret_cast<uintptr_t>(&fx.catalog_ptr),
                  reinterpret_cast<uintptr_t>(&fx.db_base_ptr),
                  kFakeVtable) == VISE_OK);
        CHECK(scoped_mgr.set_field(99u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE,
                                   make_weapon_tuning_f32(500.0f)) == VISE_OK);
        CHECK(near_f32(read_at<float>(fx.rifle_ammo_spec.data(), kWeaponTuningAmmoSpecDamageOffset), 500.0f));
    }
    CHECK(near_f32(read_at<float>(fx.rifle_ammo_spec.data(), kWeaponTuningAmmoSpecDamageOffset), 32.0f));
}

void test_validation_clamping_corruption_and_faults()
{
    using namespace vise::core;

    SyntheticWeaponFixture fx;
    WeaponTuningManager mgr;
    CHECK(mgr.attach_synthetic_catalog(
              reinterpret_cast<uintptr_t>(&fx.catalog_ptr),
              reinterpret_cast<uintptr_t>(&fx.db_base_ptr),
              kFakeVtable) == VISE_OK);

    // Reject invalid owner, invalid hash, invalid field id, mismatched scalar type, bad flags.
    CHECK(mgr.set_field(0u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(50.0f)) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, 0u, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(50.0f)) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_INVALID, make_weapon_tuning_f32(50.0f)) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, static_cast<vise_weapon_tuning_field_id_t>(999), make_weapon_tuning_f32(50.0f)) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_u32(50u)) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(50.0f), 0x80u) == VISE_ERR_INVALID_ARG);

    // Reject NaN / +Inf / -Inf in BOTH strict and clamp modes.
    const float nan_v = std::numeric_limits<float>::quiet_NaN();
    const float inf_v = std::numeric_limits<float>::infinity();
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(nan_v), VISE_WEAPON_TUNING_SET_STRICT) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(nan_v), VISE_WEAPON_TUNING_SET_CLAMP) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(inf_v), VISE_WEAPON_TUNING_SET_CLAMP) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(-inf_v), VISE_WEAPON_TUNING_SET_CLAMP) == VISE_ERR_INVALID_ARG);

    // Out-of-range rejection in STRICT mode vs clamping in CLAMP mode across f32, u32, i32.
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(-10.0f), VISE_WEAPON_TUNING_SET_STRICT) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(250000.0f), VISE_WEAPON_TUNING_SET_STRICT) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_BULLETS_IN_BATCH, make_weapon_tuning_u32(0u), VISE_WEAPON_TUNING_SET_STRICT) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_BULLETS_IN_BATCH, make_weapon_tuning_u32(128u), VISE_WEAPON_TUNING_SET_STRICT) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_CLIP_SIZE, make_weapon_tuning_i32(-5), VISE_WEAPON_TUNING_SET_STRICT) == VISE_ERR_INVALID_ARG);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_FIRE_TYPE, make_weapon_tuning_u32(9u), VISE_WEAPON_TUNING_SET_STRICT) == VISE_ERR_INVALID_ARG);

    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(250000.0f), VISE_WEAPON_TUNING_SET_CLAMP) == VISE_OK);
    CHECK(near_f32(read_at<float>(fx.rifle_ammo_spec.data(), kWeaponTuningAmmoSpecDamageOffset), 100000.0f));
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_BULLETS_IN_BATCH, make_weapon_tuning_u32(0u), VISE_WEAPON_TUNING_SET_CLAMP) == VISE_OK);
    CHECK(read_at<uint32_t>(fx.rifle_ballistics_spec.data(), kWeaponTuningBallisticsBulletsInBatchOffset) == 1u);
    CHECK(mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_CLIP_SIZE, make_weapon_tuning_i32(-5), VISE_WEAPON_TUNING_SET_CLAMP) == VISE_OK);
    CHECK(read_at<int32_t>(fx.rifle_clip_entry.data(), kWeaponTuningClipEntrySizeOffset) == 0);
    CHECK(mgr.reset_all() == 3u);

    // Corrupted catalog guards: bad vtable, bad tag, count > capacity, capacity > 4096.
    write_at<uintptr_t>(fx.catalog_header.data(), kWeaponTuningCatalogVtableOffset, kFakeVtable + 0x10u);
    CHECK(!mgr.is_available());
    vise_weapon_tuning_value_v1 out{};
    out.size = sizeof(out);
    CHECK(mgr.get_field(kHashRifle, VISE_WEAPON_FIELD_DAMAGE, &out) == VISE_ERR_UNAVAILABLE);
    write_at<uintptr_t>(fx.catalog_header.data(), kWeaponTuningCatalogVtableOffset, kFakeVtable);
    CHECK(mgr.is_available());

    write_at<uint32_t>(fx.catalog_header.data(), kWeaponTuningCatalogTagOffset, 0xBAD0F00Du);
    CHECK(!mgr.is_available());
    write_at<uint32_t>(fx.catalog_header.data(), kWeaponTuningCatalogTagOffset, kWeaponTuningCatalogTypeTag);
    CHECK(mgr.is_available());

    write_at<uint32_t>(fx.catalog_header.data(), kWeaponTuningCatalogCountOffset, 99u);
    CHECK(!mgr.is_available());
    write_at<uint32_t>(fx.catalog_header.data(), kWeaponTuningCatalogCountOffset, 5u);

    write_at<uint32_t>(fx.catalog_header.data(), kWeaponTuningCatalogCapacityOffset, kWeaponTuningMaxCatalogRows + 1u);
    CHECK(!mgr.is_available());
    write_at<uint32_t>(fx.catalog_header.data(), kWeaponTuningCatalogCapacityOffset, 8u);
    CHECK(mgr.is_available());

    // Fault-injection via custom MemoryOps: write failure never mutates ledger and increments faults.
    struct FaultInjectCtx {
        bool fail_writes = false;
    } inject_ctx{};

    WeaponTuningMemoryOps ops{};
    ops.user = &inject_ctx;
    ops.read = &default_weapon_tuning_read;
    ops.write = [](void* user, uintptr_t addr, const void* src, std::size_t size) noexcept -> bool {
        auto* ctx = static_cast<FaultInjectCtx*>(user);
        if (ctx && ctx->fail_writes)
            return false;
        return default_weapon_tuning_write(nullptr, addr, src, size);
    };

    WeaponTuningManager fault_mgr;
    CHECK(fault_mgr.attach_synthetic_catalog(
              reinterpret_cast<uintptr_t>(&fx.catalog_ptr),
              reinterpret_cast<uintptr_t>(&fx.db_base_ptr),
              kFakeVtable,
              ops) == VISE_OK);

    inject_ctx.fail_writes = true;
    CHECK(fault_mgr.set_field(1u, kHashRifle, VISE_WEAPON_FIELD_DAMAGE, make_weapon_tuning_f32(99.0f)) == VISE_ERR_UNAVAILABLE);
    vise_weapon_tuning_stats_v1 fst{};
    fst.size = sizeof(fst);
    CHECK(fault_mgr.get_stats(&fst) == VISE_OK);
    CHECK(fst.faults >= 1u);
    CHECK(fst.tracked_slots == 0u);
    CHECK(fst.active_overrides == 0u);

    // Live image-gate validation.
    WeaponTuningManager img_mgr;
    CHECK(img_mgr.attach_game_image(0x1000u, kWeaponTuningExpectedImageSize) == VISE_ERR_INVALID_ARG);
    CHECK(img_mgr.attach_game_image(0x140000000ull, 0x1000u) == VISE_ERR_ABI_MISMATCH);
    CHECK(img_mgr.attach_game_image(0x140000000ull, kWeaponTuningExpectedImageSize, 0x12345678u) == VISE_ERR_ABI_MISMATCH);
    CHECK(img_mgr.attach_game_image(0x140000000ull, kWeaponTuningExpectedImageSize, kWeaponTuningExpectedTimestamp) == VISE_OK);
}

} // namespace

int main()
{
    test_c_abi_and_descriptor_table();
    test_catalog_lookup_and_all_33_fields();
    test_multi_owner_stacking_and_rollback();
    test_validation_clamping_corruption_and_faults();

    if (g_failures != 0) {
        std::fprintf(stderr, "weapon_tuning_tests: %d failure(s)\n", g_failures);
        return 1;
    }
    std::printf("weapon_tuning_tests: ALL PASSED\n");
    return 0;
}
