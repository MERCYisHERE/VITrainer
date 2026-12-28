#include <vise/anim_pose.hpp>

#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <thread>
#include <vector>

namespace {

using vise::AnimPoseManager;
using vise::BoneOverride;
using vise::ChannelRecord;
using vise::PoseBlend;
using vise::PoseMask;
using vise::PoseOverrideDesc;
using vise::PoseQuat;
using vise::PoseStatus;
using vise::PoseVec3;

#define CHECK(...)                                                                 \
    do {                                                                           \
        if (!(__VA_ARGS__)) {                                                      \
            std::fprintf(stderr, "%s:%d: %s\n", __func__, __LINE__, #__VA_ARGS__); \
            return false;                                                          \
        }                                                                          \
    } while (false)

bool near(float a, float b)
{
    return std::fabs(a - b) <= 1.0e-4f;
}

bool quat_near(PoseQuat a, PoseQuat b)
{
    return near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z) && near(a.w, b.w);
}

PoseQuat y_rot(float half_radians)
{
    PoseQuat q;
    q.x = 0.0f;
    q.y = std::sin(half_radians);
    q.z = 0.0f;
    q.w = std::cos(half_radians);
    return q;
}

void write_identity(float* frame, std::size_t floats)
{
    for (std::size_t i = 0; i < floats; i += 4u) {
        frame[i] = 0.0f;
        frame[i + 1u] = 0.0f;
        frame[i + 2u] = 0.0f;
        frame[i + 3u] = 1.0f;
    }
}

PoseOverrideDesc desc_of(std::uint64_t ped, std::uint64_t owner, const BoneOverride* bones, std::size_t count)
{
    PoseOverrideDesc desc;
    desc.ped = ped;
    desc.owner = owner;
    desc.weight = 1.0f;
    desc.blend = PoseBlend::replace;
    desc.mask = PoseMask::full;
    desc.ttl_ms = 0;
    desc.bones = bones;
    desc.bone_count = count;
    return desc;
}

bool test_prologue_match_and_tamper()
{
    CHECK(vise::pose_fk_prologue_matches(vise::kPoseFkPrologue, vise::kPoseFkPrologueSize));
    std::uint8_t longer[20];
    std::memcpy(longer, vise::kPoseFkPrologue, vise::kPoseFkPrologueSize);
    longer[16] = 0x01u;
    longer[17] = 0x00u;
    longer[18] = 0x00u;
    longer[19] = 0x00u;
    CHECK(vise::pose_fk_prologue_matches(longer, sizeof(longer)));

    std::uint8_t tampered[16];
    std::memcpy(tampered, vise::kPoseFkPrologue, sizeof(tampered));
    tampered[15] = static_cast<std::uint8_t>(tampered[15] ^ 0x01u);
    CHECK(!vise::pose_fk_prologue_matches(tampered, sizeof(tampered)));
    tampered[15] = vise::kPoseFkPrologue[15];
    tampered[0] = 0x00u;
    CHECK(!vise::pose_fk_prologue_matches(tampered, sizeof(tampered)));
    CHECK(!vise::pose_fk_prologue_matches(vise::kPoseFkPrologue, vise::kPoseFkPrologueSize - 1u));
    CHECK(!vise::pose_fk_prologue_matches(nullptr, vise::kPoseFkPrologueSize));
    static_assert(vise::kPoseFkRva == 0x04DA5740u);

    // Cooperative entry detour checks: exact stock, E9 (+ optional 90/CC), 6-byte FF 25, 14-byte FF 25.
    CHECK(vise::pose_fk_prologue_matches_or_chained(vise::kPoseFkPrologue, vise::kPoseFkPrologueSize));
    CHECK(!vise::pose_fk_prologue_matches_or_chained(nullptr, vise::kPoseFkPrologueSize));
    CHECK(!vise::pose_fk_prologue_matches_or_chained(vise::kPoseFkPrologue, vise::kPoseFkPrologueSize - 1u));

    std::uint8_t chained[16]{};
    std::memcpy(chained, vise::kPoseFkPrologue, sizeof(chained));
    chained[0] = 0xE9u;
    chained[1] = 0x10u;
    chained[2] = 0x20u;
    chained[3] = 0x30u;
    chained[4] = 0x00u;
    CHECK(vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));
    chained[5] = 0x90u;
    CHECK(vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));
    chained[5] = 0xCCu;
    CHECK(vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));
    chained[15] ^= 0x01u;
    CHECK(!vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));

    std::memcpy(chained, vise::kPoseFkPrologue, sizeof(chained));
    chained[0] = 0xFFu;
    chained[1] = 0x25u;
    chained[2] = 0x44u;
    chained[3] = 0x01u;
    chained[4] = 0x00u;
    chained[5] = 0x00u;
    CHECK(vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));

    std::memcpy(chained, vise::kPoseFkPrologue, sizeof(chained));
    chained[0] = 0xFFu;
    chained[1] = 0x25u;
    chained[2] = chained[3] = chained[4] = chained[5] = 0x00u;
    chained[6] = 0x11u;
    chained[13] = 0x01u;
    CHECK(vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));
    chained[14] ^= 0x01u;
    CHECK(!vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));

    std::memcpy(chained, vise::kPoseFkPrologue, sizeof(chained));
    chained[0] = 0x48u;
    chained[1] = 0xB8u;
    chained[2] = 0x78u;
    chained[9] = 0x01u;
    chained[10] = 0xFFu;
    chained[11] = 0xE0u;
    CHECK(vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));
    chained[12] ^= 0x01u;
    CHECK(!vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));

    std::memcpy(chained, vise::kPoseFkPrologue, sizeof(chained));
    chained[0] = 0xEBu;
    chained[1] = 0x04u;
    CHECK(!vise::pose_fk_prologue_matches_or_chained(chained, sizeof(chained)));
    return true;
}

bool test_quat_canonical_nlerp_slerp()
{
    const PoseQuat neg_identity{0.0f, 0.0f, 0.0f, -2.0f};
    const PoseQuat id = AnimPoseManager::canonicalize(neg_identity);
    CHECK(quat_near(id, PoseQuat{}));

    const PoseQuat unnormalized{0.0f, 2.0f, 0.0f, 0.0f};
    const PoseQuat unit = AnimPoseManager::canonicalize(unnormalized);
    CHECK(quat_near(unit, PoseQuat{0.0f, 1.0f, 0.0f, 0.0f}));

    const PoseQuat zero = AnimPoseManager::canonicalize(PoseQuat{0.0f, 0.0f, 0.0f, 0.0f});
    CHECK(quat_near(zero, PoseQuat{}));

    const float half_90 = 0.78539816339f;
    const PoseQuat q90 = y_rot(half_90);
    CHECK(quat_near(AnimPoseManager::nlerp(PoseQuat{}, q90, 0.0f), PoseQuat{}));
    CHECK(quat_near(AnimPoseManager::nlerp(PoseQuat{}, q90, 1.0f), AnimPoseManager::canonicalize(q90)));
    CHECK(quat_near(AnimPoseManager::slerp(PoseQuat{}, q90, 0.0f), PoseQuat{}));
    CHECK(quat_near(AnimPoseManager::slerp(PoseQuat{}, q90, 1.0f), AnimPoseManager::canonicalize(q90)));

    const PoseQuat q45 = y_rot(half_90 * 0.5f);
    CHECK(quat_near(AnimPoseManager::slerp(PoseQuat{}, q90, 0.5f), AnimPoseManager::canonicalize(q45)));

    const PoseQuat long_way{0.0f, 0.70710678118f, 0.0f, -0.70710678118f};
    const PoseQuat short_half = AnimPoseManager::slerp(PoseQuat{}, long_way, 0.5f);
    CHECK(near(short_half.y, -0.38268343236f));
    CHECK(near(short_half.w, 0.92387953251f));
    CHECK(quat_near(AnimPoseManager::nlerp(PoseQuat{}, PoseQuat{0.0f, 0.0f, 0.0f, -1.0f}, 0.5f), PoseQuat{}));
    return true;
}

bool test_snapshot_publish_keeps_old_view()
{
    AnimPoseManager poses;
    CHECK(poses.generation() == 0u);
    CHECK(poses.acquire().ped_count() == 0u);
    BoneOverride bone;
    bone.bone = 1u;
    bone.write_rotation = true;
    bone.rotation = PoseQuat{0.0f, 0.0f, 0.0f, 1.0f};
    const PoseOverrideDesc desc = desc_of(9u, 3u, &bone, 1u);
    CHECK(poses.set_override(desc) == PoseStatus::ok);
    const auto first = poses.acquire();
    CHECK(first.generation() == 1u);
    CHECK(first.ped_count() == 1u);
    CHECK(first.contains_ped(9u));
    CHECK(!poses.acquire().contains_ped(4u));

    BoneOverride other = bone;
    other.bone = 2u;
    const PoseOverrideDesc second = desc_of(4u, 3u, &other, 1u);
    CHECK(poses.set_override(second) == PoseStatus::ok);
    CHECK(poses.generation() == 2u);
    CHECK(first.generation() == 1u);
    CHECK(first.ped_count() == 1u);
    CHECK(!first.contains_ped(4u));
    CHECK(poses.acquire().contains_ped(4u));
    CHECK(poses.acquire().contains_ped(9u));

    CHECK(poses.set_override(desc) == PoseStatus::ok);
    CHECK(poses.acquire().ped_count() == 2u);
    CHECK(poses.generation() == 3u);
    return true;
}

bool test_concurrent_publish()
{
    AnimPoseManager poses;
    constexpr int kThreads = 4;
    constexpr int kEach = 32;
    std::vector<std::thread> threads;
    std::atomic<int> failures{0};
    threads.reserve(static_cast<std::size_t>(kThreads));
    for (int t = 0; t < kThreads; ++t) {
        threads.emplace_back([&poses, &failures, t]() {
            for (int i = 0; i < kEach; ++i) {
                BoneOverride bone;
                bone.bone = 1u;
                bone.write_translation = true;
                bone.translation = PoseVec3{1.0f, 0.0f, 0.0f};
                PoseOverrideDesc desc = desc_of(static_cast<std::uint64_t>(t * kEach + i + 1),
                                                static_cast<std::uint64_t>(1000 + t), &bone, 1u);
                if (poses.set_override(desc) != PoseStatus::ok) {
                    failures.fetch_add(1, std::memory_order_relaxed);
                }
            }
        });
    }
    for (std::thread& thread : threads) {
        thread.join();
    }
    CHECK(failures.load(std::memory_order_relaxed) == 0);
    const auto view = poses.acquire();
    CHECK(view.ped_count() == static_cast<std::size_t>(kThreads * kEach));
    CHECK(view.contains_ped(1u));
    CHECK(view.contains_ped(static_cast<std::uint64_t>(kThreads * kEach)));
    return true;
}

bool test_owner_cleanup_and_guards()
{
    AnimPoseManager poses;
    BoneOverride bone;
    bone.bone = 0u;
    bone.write_rotation = true;
    bone.rotation.w = 1.0f;
    CHECK(poses.set_override(desc_of(1u, 10u, &bone, 1u)) == PoseStatus::ok);
    CHECK(poses.set_override(desc_of(2u, 10u, &bone, 1u)) == PoseStatus::ok);
    CHECK(poses.set_override(desc_of(3u, 11u, &bone, 1u)) == PoseStatus::ok);
    CHECK(poses.clear_owner(10u) == 2u);
    CHECK(!poses.acquire().contains_ped(1u));
    CHECK(!poses.acquire().contains_ped(2u));
    CHECK(poses.acquire().contains_ped(3u));
    CHECK(poses.clear_owner(10u) == 0u);
    CHECK(poses.clear_ped(3u) == 1u);
    CHECK(poses.acquire().ped_count() == 0u);
    CHECK(poses.clear_ped(3u) == 0u);

    PoseOverrideDesc bad = desc_of(1u, 10u, &bone, 1u);
    bad.ped = 0u;
    CHECK(poses.set_override(bad) == PoseStatus::invalid_argument);
    bad = desc_of(1u, 10u, &bone, 1u);
    bad.owner = 0u;
    CHECK(poses.set_override(bad) == PoseStatus::invalid_argument);
    bad = desc_of(1u, 10u, &bone, 1u);
    bad.weight = 1.5f;
    CHECK(poses.set_override(bad) == PoseStatus::invalid_argument);
    bad.weight = -0.1f;
    CHECK(poses.set_override(bad) == PoseStatus::invalid_argument);
    bad = desc_of(1u, 10u, nullptr, 1u);
    CHECK(poses.set_override(bad) == PoseStatus::invalid_argument);
    bad = desc_of(1u, 10u, &bone, 0u);
    CHECK(poses.set_override(bad) == PoseStatus::invalid_argument);
    bone.write_rotation = false;
    bad = desc_of(1u, 10u, &bone, 1u);
    CHECK(poses.set_override(bad) == PoseStatus::invalid_argument);
    CHECK(poses.acquire().ped_count() == 0u);
    return true;
}

bool test_ttl_expiry()
{
    AnimPoseManager poses;
    const auto t0 = AnimPoseManager::Clock::time_point{};
    BoneOverride bone;
    bone.bone = 0u;
    bone.write_translation = true;
    bone.translation = PoseVec3{4.0f, 0.0f, 0.0f};
    PoseOverrideDesc desc = desc_of(5u, 8u, &bone, 1u);
    desc.ttl_ms = 10;
    CHECK(poses.set_override(desc, t0) == PoseStatus::ok);

    float frame[8] = {1.0f, 2.0f, 3.0f, 0.0f, 0.0f, 0.0f, 0.0f, 1.0f};
    ChannelRecord record{};
    record.translation = 0u;
    record.rotation = 4u;
    const auto mid = t0 + std::chrono::milliseconds(5);
    CHECK(poses.apply_to_frame(frame, 8u, &record, 1u, 5u, mid));
    CHECK(near(frame[0], 4.0f));

    frame[0] = 1.0f;
    const auto late = t0 + std::chrono::milliseconds(10);
    CHECK(poses.apply_to_frame(frame, 8u, &record, 1u, 5u, late));
    CHECK(near(frame[0], 1.0f));
    CHECK(poses.acquire().contains_ped(5u));
    CHECK(poses.expire(late) == 1u);
    CHECK(!poses.acquire().contains_ped(5u));
    CHECK(poses.expire(late) == 0u);

    desc.ttl_ms = 0;
    CHECK(poses.set_override(desc, t0) == PoseStatus::ok);
    CHECK(poses.expire(late) == 0u);
    CHECK(poses.acquire().contains_ped(5u));
    desc.ttl_ms = -1;
    CHECK(poses.set_override(desc, t0) == PoseStatus::invalid_argument);
    return true;
}

bool test_apply_blend_mask_and_bounds()
{
    AnimPoseManager poses;
    const auto now = AnimPoseManager::Clock::time_point{};
    const PoseQuat q90 = y_rot(0.78539816339f);

    BoneOverride bone;
    bone.bone = 1u;
    bone.write_rotation = true;
    bone.write_translation = true;
    bone.rotation = q90;
    bone.translation = PoseVec3{0.0f, 2.0f, 0.0f};

    PoseOverrideDesc desc = desc_of(7u, 1u, &bone, 1u);
    desc.weight = 0.5f;
    desc.blend = PoseBlend::replace;
    CHECK(poses.set_override(desc, now) == PoseStatus::ok);

    float frame[16];
    write_identity(frame, 16u);
    frame[0] = 1.0f;
    frame[1] = 0.0f;
    frame[2] = 0.0f;
    frame[3] = 0.0f;
    frame[4] = 0.0f;
    frame[5] = 0.0f;
    frame[6] = 0.0f;
    frame[7] = 1.0f;

    ChannelRecord records[3] = {};
    records[1].translation = 0x8000u;
    records[1].rotation = 4u;

    CHECK(poses.apply_to_frame(frame, 16u, records, 3u, 7u, now));
    CHECK(near(frame[0], 0.5f));
    CHECK(near(frame[1], 1.0f));
    CHECK(near(frame[2], 0.0f));
    const PoseQuat expect = AnimPoseManager::slerp(PoseQuat{}, q90, 0.5f);
    CHECK(quat_near(PoseQuat{frame[4], frame[5], frame[6], frame[7]}, expect));

    desc.blend = PoseBlend::additive;
    desc.weight = 0.5f;
    bone.translation = PoseVec3{0.0f, 2.0f, 0.0f};
    desc = desc_of(7u, 1u, &bone, 1u);
    desc.blend = PoseBlend::additive;
    desc.weight = 0.5f;
    CHECK(poses.set_override(desc, now) == PoseStatus::ok);
    write_identity(frame, 16u);
    frame[0] = 1.0f;
    frame[1] = 0.0f;
    frame[2] = 0.0f;
    CHECK(poses.apply_to_frame(frame, 16u, records, 3u, 7u, now));
    CHECK(near(frame[0], 1.0f));
    CHECK(near(frame[1], 1.0f));
    CHECK(quat_near(PoseQuat{frame[4], frame[5], frame[6], frame[7]}, expect));

    BoneOverride masked[2] = {};
    masked[0].bone = 2u;
    masked[0].write_translation = true;
    masked[0].translation = PoseVec3{9.0f, 0.0f, 0.0f};
    masked[1].bone = 10u;
    masked[1].write_translation = true;
    masked[1].translation = PoseVec3{8.0f, 0.0f, 0.0f};
    PoseOverrideDesc upper = desc_of(7u, 1u, masked, 2u);
    upper.mask = PoseMask::upper_body;
    upper.weight = 1.0f;
    CHECK(poses.set_override(upper, now) == PoseStatus::ok);

    float wide[64];
    write_identity(wide, 64u);
    ChannelRecord wide_records[12] = {};
    for (std::uint16_t i = 0; i < 12u; ++i) {
        wide_records[i].translation = static_cast<std::uint16_t>(i * 4u);
        wide_records[i].rotation = static_cast<std::uint16_t>(i * 4u);
    }
    CHECK(poses.apply_to_frame(wide, 64u, wide_records, 12u, 7u, now));
    CHECK(near(wide[8], 0.0f));
    CHECK(near(wide[40], 8.0f));

    BoneOverride oob;
    oob.bone = 0u;
    oob.write_translation = true;
    oob.translation = PoseVec3{3.0f, 0.0f, 0.0f};
    PoseOverrideDesc oob_desc = desc_of(7u, 1u, &oob, 1u);
    CHECK(poses.set_override(oob_desc, now) == PoseStatus::ok);
    ChannelRecord oob_record{};
    oob_record.translation = 100u;
    oob_record.rotation = 4u;
    float untouched[16];
    write_identity(untouched, 16u);
    const float saved = untouched[0];
    CHECK(!poses.apply_to_frame(untouched, 16u, &oob_record, 1u, 7u, now));
    CHECK(near(untouched[0], saved));
    CHECK(!poses.apply_to_frame(nullptr, 16u, &oob_record, 1u, 7u, now));
    CHECK(!poses.apply_to_frame(untouched, 16u, nullptr, 3u, 7u, now));
    CHECK(!poses.apply_to_frame(untouched, 16u, records, 3u, 0u, now));
    CHECK(poses.apply_to_frame(nullptr, 0u, nullptr, 0u, 7u, now));
    CHECK(poses.apply_to_frame(untouched, 16u, records, 3u, 99u, now));
    CHECK(near(untouched[0], saved));
    return true;
}

void fill_sentinel(float* slot)
{
    const std::uint32_t bits[4] = {0xFFFFFFFFu, 0xFFFFFFFFu, 0xFFFFFFFFu, 0xFFFFFFFFu};
    std::memcpy(slot, bits, sizeof(bits));
}

bool slot_is_sentinel(const float* slot)
{
    std::uint32_t bits[4]{};
    std::memcpy(bits, slot, sizeof(bits));
    return bits[0] == 0xFFFFFFFFu && bits[1] == 0xFFFFFFFFu && bits[2] == 0xFFFFFFFFu &&
           bits[3] == 0xFFFFFFFFu;
}

bool test_apply_scale()
{
    AnimPoseManager poses;
    const auto now = AnimPoseManager::Clock::time_point{};

    BoneOverride bone;
    bone.bone = 0u;
    bone.write_scale = true;
    bone.scale = PoseVec3{1.5f, 2.0f, 0.5f};
    PoseOverrideDesc desc = desc_of(4u, 2u, &bone, 1u);
    CHECK(poses.set_override(desc, now) == PoseStatus::ok);

    float frame[16];
    write_identity(frame, 16u);
    frame[8] = 1.0f;
    frame[9] = 2.0f;
    frame[10] = 3.0f;
    frame[11] = 6.0f;
    ChannelRecord record{};
    record.translation = 0u;
    record.rotation = 4u;
    record.scale = 8u;
    CHECK(poses.apply_to_frame(frame, 16u, &record, 1u, 4u, now));
    CHECK(near(frame[8], 1.5f));
    CHECK(near(frame[9], 2.0f));
    CHECK(near(frame[10], 0.5f));
    CHECK(near(frame[11], 6.0f));
    CHECK(near(frame[0], 0.0f));
    CHECK(near(frame[3], 1.0f));
    CHECK(near(frame[7], 1.0f));

    bone.scale = PoseVec3{3.0f, 5.0f, 9.0f};
    desc = desc_of(4u, 2u, &bone, 1u);
    desc.weight = 0.5f;
    CHECK(poses.set_override(desc, now) == PoseStatus::ok);
    write_identity(frame, 16u);
    frame[8] = 1.0f;
    frame[9] = 1.0f;
    frame[10] = 1.0f;
    frame[11] = 0.125f;
    CHECK(poses.apply_to_frame(frame, 16u, &record, 1u, 4u, now));
    CHECK(near(frame[8], 2.0f));
    CHECK(near(frame[9], 3.0f));
    CHECK(near(frame[10], 5.0f));
    CHECK(near(frame[11], 0.125f));

    bone.scale = PoseVec3{1.0f, -2.0f, 0.5f};
    desc = desc_of(4u, 2u, &bone, 1u);
    desc.blend = PoseBlend::additive;
    desc.weight = 0.5f;
    CHECK(poses.set_override(desc, now) == PoseStatus::ok);
    write_identity(frame, 16u);
    frame[8] = 2.0f;
    frame[9] = 4.0f;
    frame[10] = 6.0f;
    frame[11] = -2.0f;
    CHECK(poses.apply_to_frame(frame, 16u, &record, 1u, 4u, now));
    CHECK(near(frame[8], 2.5f));
    CHECK(near(frame[9], 3.0f));
    CHECK(near(frame[10], 6.25f));
    CHECK(near(frame[11], -2.0f));

    bone.write_translation = true;
    bone.translation = PoseVec3{9.0f, 0.0f, 0.0f};
    bone.scale = PoseVec3{2.0f, 2.0f, 2.0f};
    desc = desc_of(4u, 2u, &bone, 1u);
    desc.weight = 1.0f;
    CHECK(poses.set_override(desc, now) == PoseStatus::ok);
    write_identity(frame, 16u);
    frame[0] = 1.0f;
    frame[1] = 1.0f;
    frame[2] = 1.0f;
    frame[3] = 3.0f;
    fill_sentinel(frame + 8);
    CHECK(poses.apply_to_frame(frame, 16u, &record, 1u, 4u, now, true));
    CHECK(near(frame[0], 9.0f));
    CHECK(near(frame[3], 3.0f));
    CHECK(slot_is_sentinel(frame + 8));

    bone.write_translation = false;
    bone.write_rotation = true;
    bone.rotation = y_rot(0.78539816339f);
    bone.write_scale = true;
    bone.scale = PoseVec3{4.0f, 0.0f, 0.0f};
    desc = desc_of(4u, 2u, &bone, 1u);
    CHECK(poses.set_override(desc, now) == PoseStatus::ok);
    write_identity(frame, 16u);
    const float saved_rot = frame[4];
    record.scale = 100u;
    CHECK(!poses.apply_to_frame(frame, 16u, &record, 1u, 4u, now));
    CHECK(near(frame[4], saved_rot));
    CHECK(near(frame[8], 0.0f));
    CHECK(near(frame[11], 1.0f));
    record.scale = 8u;

    const auto generation = poses.generation();
    bone.write_rotation = false;
    bone.scale = PoseVec3{std::numeric_limits<float>::quiet_NaN(), 1.0f, 1.0f};
    desc = desc_of(4u, 2u, &bone, 1u);
    CHECK(poses.set_override(desc, now) == PoseStatus::invalid_argument);
    bone.scale = PoseVec3{1.0f, std::numeric_limits<float>::infinity(), 1.0f};
    CHECK(poses.set_override(desc, now) == PoseStatus::invalid_argument);
    bone.scale = PoseVec3{1.0f, 1.0f, -std::numeric_limits<float>::infinity()};
    CHECK(poses.set_override(desc, now) == PoseStatus::invalid_argument);
    CHECK(poses.generation() == generation);

    const PoseQuat q90 = y_rot(0.78539816339f);
    bone.write_rotation = true;
    bone.write_translation = true;
    bone.write_scale = true;
    bone.rotation = q90;
    bone.translation = PoseVec3{2.0f, 0.0f, 0.0f};
    bone.scale = PoseVec3{2.0f, 3.0f, 4.0f};
    desc = desc_of(4u, 2u, &bone, 1u);
    desc.weight = 1.0f;
    desc.blend = PoseBlend::replace;
    CHECK(poses.set_override(desc, now) == PoseStatus::ok);
    write_identity(frame, 16u);
    frame[3] = 9.0f;
    frame[11] = 4.0f;
    CHECK(poses.apply_to_frame(frame, 16u, &record, 1u, 4u, now));
    CHECK(near(frame[0], 2.0f));
    CHECK(near(frame[3], 9.0f));
    CHECK(quat_near(PoseQuat{frame[4], frame[5], frame[6], frame[7]}, AnimPoseManager::canonicalize(q90)));
    CHECK(near(frame[8], 2.0f));
    CHECK(near(frame[9], 3.0f));
    CHECK(near(frame[10], 4.0f));
    CHECK(near(frame[11], 4.0f));

    BoneOverride masked[2] = {};
    masked[0].bone = 2u;
    masked[0].write_scale = true;
    masked[0].scale = PoseVec3{9.0f, 9.0f, 9.0f};
    masked[1].bone = 10u;
    masked[1].write_scale = true;
    masked[1].scale = PoseVec3{8.0f, 1.0f, 0.5f};
    PoseOverrideDesc upper = desc_of(4u, 2u, masked, 2u);
    upper.mask = PoseMask::upper_body;
    CHECK(poses.set_override(upper, now) == PoseStatus::ok);
    float wide[64];
    write_identity(wide, 64u);
    wide[11] = 0.25f;
    wide[43] = 0.75f;
    ChannelRecord wide_records[12] = {};
    for (std::uint16_t i = 0; i < 12u; ++i) {
        wide_records[i].translation = static_cast<std::uint16_t>(i * 4u);
        wide_records[i].rotation = static_cast<std::uint16_t>(i * 4u);
        wide_records[i].scale = static_cast<std::uint16_t>(i * 4u);
    }
    CHECK(poses.apply_to_frame(wide, 64u, wide_records, 12u, 4u, now));
    CHECK(near(wide[8], 0.0f));
    CHECK(near(wide[9], 0.0f));
    CHECK(near(wide[10], 0.0f));
    CHECK(near(wide[11], 0.25f));
    CHECK(near(wide[40], 8.0f));
    CHECK(near(wide[41], 1.0f));
    CHECK(near(wide[42], 0.5f));
    CHECK(near(wide[43], 0.75f));
    return true;
}

bool test_frame_span_ignores_wild_channel_index()
{
    CHECK(vise::pose_fk_frame_span(nullptr, 1u, 64u) == 0u);
    CHECK(vise::pose_fk_frame_span(nullptr, 0u, 64u) == 0u);

    ChannelRecord packed{};
    packed.translation = 0u;
    packed.rotation = 4u;
    packed.scale = 8u;
    CHECK(vise::pose_fk_frame_span(&packed, 1u, 64u) == 12u);
    CHECK(vise::pose_fk_frame_span(&packed, 1u, 3u) == 0u);

    ChannelRecord shared = packed;
    shared.translation = static_cast<std::uint16_t>(0x8000u);
    shared.rotation = static_cast<std::uint16_t>(0x8000u | 4u);
    shared.scale = static_cast<std::uint16_t>(0x8000u | 8u);
    CHECK(vise::pose_fk_frame_span(&shared, 1u, 64u) == 0u);

    // Low 15 bits of 0x7FFF sit far past one bone's 16-float budget. That index
    // must not become the writable span, even when the pages beyond it are mapped.
    ChannelRecord wild{};
    wild.rotation = static_cast<std::uint16_t>(0x7FFFu);
    wild.translation = static_cast<std::uint16_t>(0x8000u);
    wild.scale = static_cast<std::uint16_t>(0x8000u);
    CHECK(vise::pose_fk_frame_span(&wild, 1u, vise::kPoseMaxFrameFloats) == 0u);

    ChannelRecord mixed = wild;
    mixed.translation = 0u;
    CHECK(vise::pose_fk_frame_span(&mixed, 1u, 64u) == 4u);
    return true;
}

struct PoseProbe {
    int calls = 0;
    std::uint64_t seen_lo[4]{};
    std::uint64_t seen_hi[4]{};
    void* ped_a = nullptr;
    void* ped_b = nullptr;
    void* state_a = nullptr;
    void* state_b = nullptr;
    bool allow_raw = false;
    std::uint64_t raw_ped = 0;
    const std::uint32_t* hashes = nullptr;
    std::size_t hash_bytes = 0;
};

PoseProbe g_pose_probe{};
alignas(16) unsigned char g_pose_state_a[0x200];
alignas(16) unsigned char g_pose_state_b[0x200];
alignas(16) unsigned char g_pose_group[0x80];
std::uint32_t g_pose_hashes[4]{};

bool probe_covers(const void* block, std::size_t block_size, std::uintptr_t address, std::size_t size) noexcept
{
    if (block == nullptr || size == 0u) {
        return false;
    }
    const auto begin = reinterpret_cast<std::uintptr_t>(block);
    if (address < begin) {
        return false;
    }
    const std::size_t offset = static_cast<std::size_t>(address - begin);
    return offset <= block_size && size <= block_size - offset;
}

bool probe_readable(std::uintptr_t address, std::size_t size) noexcept
{
    if (g_pose_probe.allow_raw && address == static_cast<std::uintptr_t>(g_pose_probe.raw_ped) && size <= 0x100u) {
        return true;
    }
    if (probe_covers(g_pose_state_a, sizeof g_pose_state_a, address, size) ||
        probe_covers(g_pose_state_b, sizeof g_pose_state_b, address, size) ||
        probe_covers(g_pose_group, sizeof g_pose_group, address, size)) {
        return true;
    }
    return g_pose_probe.hashes != nullptr &&
           probe_covers(g_pose_probe.hashes, g_pose_probe.hash_bytes, address, size);
}

void* probe_from_handle(const std::uint64_t* handle)
{
    if (g_pose_probe.calls < 4) {
        g_pose_probe.seen_lo[g_pose_probe.calls] = handle[0];
        g_pose_probe.seen_hi[g_pose_probe.calls] = handle[1];
    }
    ++g_pose_probe.calls;
    constexpr std::uint64_t kLo = 0x1111222233334444ull;
    if (handle[0] == kLo && handle[1] == 0xAAAABBBBCCCCDDDDull) {
        return g_pose_probe.ped_a;
    }
    if (handle[0] == kLo && handle[1] == 0x11110000EEEEull) {
        return g_pose_probe.ped_b;
    }
    return nullptr;
}

void* probe_skeleton(void* ped)
{
    if (ped == g_pose_probe.ped_a) {
        return g_pose_probe.state_a;
    }
    if (ped == g_pose_probe.ped_b) {
        return g_pose_probe.state_b;
    }
    if (g_pose_probe.allow_raw &&
        ped == reinterpret_cast<void*>(static_cast<std::uintptr_t>(g_pose_probe.raw_ped))) {
        return g_pose_probe.state_a;
    }
    return nullptr;
}

bool test_resolve_pose_ped_keeps_both_handle_halves()
{
    std::memset(g_pose_state_a, 0, sizeof g_pose_state_a);
    std::memset(g_pose_state_b, 0, sizeof g_pose_state_b);
    g_pose_probe = PoseProbe{};
    g_pose_probe.ped_a = reinterpret_cast<void*>(static_cast<std::uintptr_t>(0x220000000ull));
    g_pose_probe.ped_b = reinterpret_cast<void*>(static_cast<std::uintptr_t>(0x220000100ull));
    g_pose_probe.state_a = g_pose_state_a;
    g_pose_probe.state_b = g_pose_state_b;

    vise::PoseResolveFns fns;
    fns.ped_from_handle = &probe_from_handle;
    fns.ped_skeleton_of = &probe_skeleton;
    fns.readable = &probe_readable;

    constexpr std::uint64_t kLo = 0x1111222233334444ull;
    constexpr std::uint64_t kHiA = 0xAAAABBBBCCCCDDDDull;
    constexpr std::uint64_t kHiB = 0x11110000EEEEull;
    const vise::PoseResolveResult first = vise::resolve_pose_ped(kLo, kHiA, fns);
    const vise::PoseResolveResult second = vise::resolve_pose_ped(kLo, kHiB, fns);
    CHECK(g_pose_probe.calls == 2);
    CHECK(g_pose_probe.seen_lo[0] == kLo && g_pose_probe.seen_hi[0] == kHiA);
    CHECK(g_pose_probe.seen_lo[1] == kLo && g_pose_probe.seen_hi[1] == kHiB);
    CHECK(g_pose_probe.seen_hi[0] != g_pose_probe.seen_hi[1]);
    CHECK(first.ped == g_pose_probe.ped_a && first.state == g_pose_state_a);
    CHECK(second.ped == g_pose_probe.ped_b && second.state == g_pose_state_b);

    g_pose_probe.allow_raw = true;
    g_pose_probe.raw_ped = 0x140001000ull;
    const vise::PoseResolveResult blocked = vise::resolve_pose_ped(g_pose_probe.raw_ped, 0x99ull, fns);
    CHECK(g_pose_probe.calls == 3);
    CHECK(g_pose_probe.seen_lo[2] == g_pose_probe.raw_ped);
    CHECK(g_pose_probe.seen_hi[2] == 0x99ull);
    CHECK(blocked.ped == nullptr);
    CHECK(blocked.state == nullptr);

    const vise::PoseResolveResult raw = vise::resolve_pose_ped(g_pose_probe.raw_ped, 0u, fns);
    CHECK(raw.ped == reinterpret_cast<void*>(static_cast<std::uintptr_t>(g_pose_probe.raw_ped)));
    CHECK(raw.state == g_pose_state_a);
    return true;
}

bool test_bone_directory_and_out_of_range_apply()
{
    CHECK(vise::pose_bone_index_for_hash(nullptr, 1u, 1u) == -1);
    const std::uint32_t sample[3] = {0x10u, 0x20u, 0x30u};
    CHECK(vise::pose_bone_index_for_hash(sample, 3u, 0x20u) == 1);
    CHECK(vise::pose_bone_index_for_hash(sample, 3u, 0x99u) == -1);

    std::memset(g_pose_state_a, 0, sizeof g_pose_state_a);
    std::memset(g_pose_group, 0, sizeof g_pose_group);
    g_pose_probe = PoseProbe{};
    CHECK(vise::pose_skeleton_bone_count(g_pose_state_a, &probe_readable) == 0u);
    CHECK(vise::pose_bone_index_from_state(g_pose_state_a, &probe_readable, 0x20u) == -1);

    const std::uint32_t group_count = 1u;
    std::memcpy(g_pose_state_a + 0x14u, &group_count, sizeof group_count);
    const auto group_ptr = reinterpret_cast<std::uintptr_t>(g_pose_group);
    std::memcpy(g_pose_state_a + 0x18u, &group_ptr, sizeof group_ptr);
    const std::uint16_t group_bones = 3u;
    std::memcpy(g_pose_group + 0x6Cu, &group_bones, sizeof group_bones);
    CHECK(vise::pose_skeleton_bone_count(g_pose_state_a, &probe_readable) == 3u);

    g_pose_hashes[0] = 0x111u;
    g_pose_hashes[1] = 0x222u;
    g_pose_hashes[2] = 0x333u;
    g_pose_probe.hashes = g_pose_hashes;
    g_pose_probe.hash_bytes = sizeof g_pose_hashes;
    const std::uint32_t magic = vise::kPoseBoneDirectoryMagic;
    const std::uint32_t directory_count = 3u;
    const auto hash_ptr = static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(g_pose_hashes));
    std::memcpy(g_pose_state_a + vise::kPoseBoneDirectoryOffset, &magic, sizeof magic);
    std::memcpy(g_pose_state_a + vise::kPoseBoneDirectoryOffset + 4u, &directory_count, sizeof directory_count);
    std::memcpy(g_pose_state_a + vise::kPoseBoneDirectoryOffset + 8u, &hash_ptr, sizeof hash_ptr);
    CHECK(vise::pose_bone_index_from_state(g_pose_state_a, &probe_readable, 0x222u) == 1);
    CHECK(vise::pose_bone_index_from_state(g_pose_state_a, &probe_readable, 0x999u) == -1);

    const std::uint32_t mismatched = 2u;
    std::memcpy(g_pose_state_a + vise::kPoseBoneDirectoryOffset + 4u, &mismatched, sizeof mismatched);
    CHECK(vise::pose_bone_index_from_state(g_pose_state_a, &probe_readable, 0x222u) == -1);

    AnimPoseManager poses;
    BoneOverride past{};
    past.bone = 5u;
    past.write_translation = true;
    past.translation = PoseVec3{9.0f, 8.0f, 7.0f};
    const auto now = AnimPoseManager::Clock::now();
    CHECK(poses.set_override(desc_of(4u, 2u, &past, 1u), now) == PoseStatus::ok);
    float frame[16];
    write_identity(frame, 16u);
    ChannelRecord records[3] = {};
    records[0].translation = 0u;
    records[0].rotation = 4u;
    records[0].scale = 8u;
    CHECK(!poses.apply_to_frame(frame, 16u, records, 3u, 4u, now));
    for (std::size_t i = 0u; i < 16u; i += 4u) {
        CHECK(near(frame[i], 0.0f));
        CHECK(near(frame[i + 1u], 0.0f));
        CHECK(near(frame[i + 2u], 0.0f));
        CHECK(near(frame[i + 3u], 1.0f));
    }

    BoneOverride kept[2] = {};
    kept[0].bone = 1u;
    kept[0].write_translation = true;
    kept[0].translation = PoseVec3{3.0f, 0.0f, 0.0f};
    kept[1].bone = 2u;
    kept[1].write_translation = true;
    kept[1].translation = PoseVec3{4.0f, 0.0f, 0.0f};
    CHECK(poses.set_override(desc_of(9u, 1u, kept, 2u), now) == PoseStatus::ok);
    CHECK(poses.clear_bone(9u, 1u) == 1u);
    float wide[16];
    write_identity(wide, 16u);
    ChannelRecord wide_records[3] = {};
    wide_records[1].translation = 0u;
    wide_records[2].translation = 4u;
    CHECK(poses.apply_to_frame(wide, 16u, wide_records, 3u, 9u, now));
    CHECK(near(wide[0], 0.0f));
    CHECK(near(wide[4], 4.0f));
    CHECK(poses.clear_bone(9u, 2u) == 1u);
    CHECK(poses.acquire().ped_count() == 1u);
    CHECK(poses.clear_bone(9u, 2u) == 0u);
    return true;
}

struct BatchProbe {
    int ped_from_handle_calls = 0;
    int resolve_calls = 0;
    int publish_calls = 0;
    int existing_calls = 0;
    std::uint64_t seen_lo = 0;
    std::uint64_t seen_hi = 0;
    std::uint64_t seen_state = 0;
    std::uint32_t bone_count = 48;
    void* state = nullptr;
    std::vector<BoneOverride> stored;
    AnimPoseManager* manager = nullptr;
    std::uint64_t owner = 11;
    std::vector<BoneOverride> published;
};

void ped_from_handle(BatchProbe& probe)
{
    ++probe.ped_from_handle_calls;
}

vise::PoseResolveResult batch_resolve(std::uint64_t lo, std::uint64_t hi, void* user)
{
    auto& probe = *static_cast<BatchProbe*>(user);
    ++probe.resolve_calls;
    probe.seen_lo = lo;
    probe.seen_hi = hi;
    ped_from_handle(probe);
    vise::PoseResolveResult result;
    result.ped = probe.state;
    result.state = probe.state;
    result.bone_count = probe.bone_count;
    return result;
}

void batch_existing(std::uint64_t state_addr, const BoneOverride** out_bones, std::size_t* out_count, void* user)
{
    auto& probe = *static_cast<BatchProbe*>(user);
    ++probe.existing_calls;
    probe.seen_state = state_addr;
    if (probe.stored.empty()) {
        *out_bones = nullptr;
        *out_count = 0u;
        return;
    }
    *out_bones = probe.stored.data();
    *out_count = probe.stored.size();
}

PoseStatus batch_publish(std::uint64_t state_addr, float weight, PoseBlend blend, std::int64_t ttl_ms,
                         const BoneOverride* bones, std::size_t bone_count, void* user)
{
    auto& probe = *static_cast<BatchProbe*>(user);
    ++probe.publish_calls;
    probe.seen_state = state_addr;
    probe.published.assign(bones, bones + bone_count);
    PoseOverrideDesc desc;
    desc.ped = state_addr;
    desc.owner = probe.owner;
    desc.weight = weight;
    desc.blend = blend;
    desc.mask = PoseMask::full;
    desc.ttl_ms = ttl_ms;
    desc.bones = bones;
    desc.bone_count = bone_count;
    const PoseStatus status = probe.manager->set_override(desc);
    if (status == PoseStatus::ok) {
        probe.stored = probe.published;
    }
    return status;
}

void reset_batch_counts(BatchProbe& probe)
{
    probe.ped_from_handle_calls = 0;
    probe.resolve_calls = 0;
    probe.publish_calls = 0;
    probe.existing_calls = 0;
}

vise_anim_pose_override_v1 batch_row(std::uint32_t bone, std::uint32_t flags)
{
    vise_anim_pose_override_v1 row{};
    row.size = static_cast<std::uint32_t>(sizeof(row));
    row.bone = bone;
    row.flags = flags;
    row.weight = 1.0f;
    row.rot_w = 1.0f;
    row.scale_x = 1.0f;
    row.scale_y = 1.0f;
    row.scale_z = 1.0f;
    return row;
}

int count_published(const std::vector<BoneOverride>& bones, std::uint32_t index, BoneOverride* out)
{
    int hits = 0;
    for (const BoneOverride& bone : bones) {
        if (bone.bone != index) {
            continue;
        }
        ++hits;
        if (out != nullptr) {
            *out = bone;
        }
    }
    return hits;
}

vise::PoseBatchPrep commit_batch(BatchProbe& probe, const vise_anim_pose_override_v1* rows, std::uint32_t count,
                                 std::uint64_t lo = 17u, std::uint64_t hi = 34u)
{
    return vise::commit_pose_override_batch(lo, hi, rows, count, &batch_resolve, &probe, &batch_existing, &probe,
                                            &batch_publish, &probe);
}

bool test_batch_resolves_ped_once()
{
    alignas(16) static char state_bytes[16] = {};
    const auto state_addr = static_cast<std::uint64_t>(reinterpret_cast<std::uintptr_t>(state_bytes));
    AnimPoseManager poses;
    BatchProbe probe;
    probe.manager = &poses;
    probe.state = state_bytes;
    probe.bone_count = 48u;

    vise_anim_pose_override_v1 one = batch_row(0u, VISE_ANIM_POSE_WRITE_ROTATION);
    CHECK(commit_batch(probe, &one, 0u) == vise::PoseBatchPrep::invalid_argument);
    CHECK(commit_batch(probe, nullptr, 1u) == vise::PoseBatchPrep::invalid_argument);
    CHECK(commit_batch(probe, &one, 1u, 0u, 0u) == vise::PoseBatchPrep::invalid_argument);
    CHECK(commit_batch(probe, &one, 4097u) == vise::PoseBatchPrep::invalid_argument);
    one.flags = VISE_ANIM_POSE_WRITE_ROTATION | (1u << 7u);
    CHECK(commit_batch(probe, &one, 1u) == vise::PoseBatchPrep::invalid_argument);
    one = batch_row(0u, VISE_ANIM_POSE_ADDITIVE);
    CHECK(commit_batch(probe, &one, 1u) == vise::PoseBatchPrep::invalid_argument);
    one = batch_row(0u, VISE_ANIM_POSE_WRITE_ROTATION);
    one.weight = 1.5f;
    CHECK(commit_batch(probe, &one, 1u) == vise::PoseBatchPrep::invalid_argument);
    one.weight = 1.0f;
    one.ttl_ms = -1;
    CHECK(commit_batch(probe, &one, 1u) == vise::PoseBatchPrep::invalid_argument);
    vise_anim_pose_override_v1 mixed[2] = {batch_row(0u, VISE_ANIM_POSE_WRITE_ROTATION),
                                           batch_row(1u, VISE_ANIM_POSE_WRITE_ROTATION)};
    mixed[1].weight = 0.5f;
    CHECK(commit_batch(probe, mixed, 2u) == vise::PoseBatchPrep::invalid_argument);
    mixed[1].weight = 1.0f;
    mixed[1].flags |= VISE_ANIM_POSE_ADDITIVE;
    CHECK(commit_batch(probe, mixed, 2u) == vise::PoseBatchPrep::invalid_argument);
    mixed[1].flags = VISE_ANIM_POSE_WRITE_ROTATION;
    mixed[1].ttl_ms = 20;
    CHECK(commit_batch(probe, mixed, 2u) == vise::PoseBatchPrep::invalid_argument);
    one = batch_row(0u, VISE_ANIM_POSE_WRITE_ROTATION);
    one.rot_x = std::numeric_limits<float>::quiet_NaN();
    CHECK(commit_batch(probe, &one, 1u) == vise::PoseBatchPrep::invalid_argument);
    CHECK(probe.ped_from_handle_calls == 0);
    CHECK(probe.resolve_calls == 0);
    CHECK(probe.publish_calls == 0);
    CHECK(poses.generation() == 0u);

    probe.state = nullptr;
    one = batch_row(0u, VISE_ANIM_POSE_WRITE_TRANSLATION);
    one.pos_x = 6.0f;
    CHECK(commit_batch(probe, &one, 1u) == vise::PoseBatchPrep::not_found);
    CHECK(probe.ped_from_handle_calls == 1);
    CHECK(probe.publish_calls == 0);
    CHECK(poses.generation() == 0u);
    probe.state = state_bytes;
    reset_batch_counts(probe);

    one = batch_row(0u, VISE_ANIM_POSE_WRITE_TRANSLATION);
    one.pos_x = 6.0f;
    CHECK(commit_batch(probe, &one, 1u) == vise::PoseBatchPrep::ok);
    CHECK(probe.ped_from_handle_calls == 1);
    CHECK(probe.resolve_calls == 1);
    CHECK(probe.publish_calls == 1);
    CHECK(probe.seen_lo == 17u && probe.seen_hi == 34u);
    CHECK(poses.generation() == 1u);
    CHECK(probe.published.size() == 1u);
    CHECK(probe.published[0].bone == 0u);
    CHECK(near(probe.published[0].translation.x, 6.0f));
    float frame[16];
    write_identity(frame, 16u);
    ChannelRecord records[8] = {};
    records[0].translation = 0u;
    const auto now = AnimPoseManager::Clock::now();
    CHECK(poses.apply_to_frame(frame, 16u, records, 8u, state_addr, now));
    CHECK(near(frame[0], 6.0f));

    AnimPoseManager ten_poses;
    BatchProbe ten;
    ten.manager = &ten_poses;
    ten.state = state_bytes;
    ten.bone_count = 48u;
    vise_anim_pose_override_v1 rows[10];
    for (std::uint32_t i = 0u; i < 9u; ++i) {
        rows[i] = batch_row(i, VISE_ANIM_POSE_WRITE_TRANSLATION);
        rows[i].pos_x = static_cast<float>(i);
    }
    rows[9] = batch_row(3u, VISE_ANIM_POSE_WRITE_TRANSLATION);
    rows[9].pos_x = 30.0f;
    CHECK(commit_batch(ten, rows, 10u) == vise::PoseBatchPrep::ok);
    CHECK(ten.ped_from_handle_calls == 1);
    CHECK(ten.resolve_calls == 1);
    CHECK(ten.publish_calls == 1);
    CHECK(ten_poses.generation() == 1u);
    CHECK(ten.published.size() == 9u);
    BoneOverride found{};
    CHECK(count_published(ten.published, 3u, &found) == 1);
    CHECK(near(found.translation.x, 30.0f));
    CHECK(count_published(ten.published, 0u, &found) == 1);
    CHECK(near(found.translation.x, 0.0f));
    CHECK(count_published(ten.published, 8u, &found) == 1);

    AnimPoseManager wide_poses;
    BatchProbe wide;
    wide.manager = &wide_poses;
    wide.state = state_bytes;
    wide.bone_count = 48u;
    vise_anim_pose_override_v1 wide_rows[32];
    for (std::uint32_t i = 0u; i < 32u; ++i) {
        wide_rows[i] = batch_row(i, VISE_ANIM_POSE_WRITE_SCALE);
        wide_rows[i].scale_x = 1.0f + static_cast<float>(i);
        wide_rows[i].scale_y = 1.0f;
        wide_rows[i].scale_z = 1.0f;
    }
    CHECK(commit_batch(wide, wide_rows, 32u) == vise::PoseBatchPrep::ok);
    CHECK(wide.ped_from_handle_calls == 1);
    CHECK(wide.publish_calls == 1);
    CHECK(wide_poses.generation() == 1u);
    CHECK(wide.published.size() == 32u);
    for (std::uint32_t i = 0u; i < 32u; ++i) {
        CHECK(count_published(wide.published, i, &found) == 1);
        CHECK(found.write_scale);
        CHECK(near(found.scale.x, 1.0f + static_cast<float>(i)));
    }

    AnimPoseManager merge_poses;
    BatchProbe merge;
    merge.manager = &merge_poses;
    merge.state = state_bytes;
    merge.bone_count = 48u;
    vise_anim_pose_override_v1 kept[2] = {batch_row(1u, VISE_ANIM_POSE_WRITE_TRANSLATION),
                                          batch_row(2u, VISE_ANIM_POSE_WRITE_TRANSLATION)};
    kept[0].pos_x = 4.0f;
    kept[1].pos_x = 9.0f;
    CHECK(commit_batch(merge, kept, 2u) == vise::PoseBatchPrep::ok);
    CHECK(merge.ped_from_handle_calls == 1);
    CHECK(merge.publish_calls == 1);
    reset_batch_counts(merge);
    vise_anim_pose_override_v1 update = batch_row(2u, VISE_ANIM_POSE_WRITE_TRANSLATION);
    update.pos_x = 1.0f;
    CHECK(commit_batch(merge, &update, 1u) == vise::PoseBatchPrep::ok);
    CHECK(merge.ped_from_handle_calls == 1);
    CHECK(merge.publish_calls == 1);
    CHECK(merge.existing_calls == 1);
    CHECK(merge_poses.generation() == 2u);
    CHECK(merge.published.size() == 2u);
    CHECK(count_published(merge.published, 1u, &found) == 1);
    CHECK(near(found.translation.x, 4.0f));
    CHECK(count_published(merge.published, 2u, &found) == 1);
    CHECK(near(found.translation.x, 1.0f));
    const auto generation = merge_poses.generation();
    const std::vector<BoneOverride> before_fail = merge.published;
    reset_batch_counts(merge);
    merge.bone_count = 8u;
    vise_anim_pose_override_v1 bad[5];
    for (std::uint32_t i = 0u; i < 4u; ++i) {
        bad[i] = batch_row(i, VISE_ANIM_POSE_WRITE_TRANSLATION);
        bad[i].pos_x = 99.0f;
    }
    bad[4] = batch_row(80u, VISE_ANIM_POSE_WRITE_TRANSLATION);
    bad[4].pos_x = 99.0f;
    CHECK(commit_batch(merge, bad, 5u) == vise::PoseBatchPrep::not_found);
    CHECK(merge.ped_from_handle_calls == 1);
    CHECK(merge.resolve_calls == 1);
    CHECK(merge.publish_calls == 0);
    CHECK(merge.existing_calls == 0);
    CHECK(merge_poses.generation() == generation);
    CHECK(merge.stored.size() == before_fail.size());
    CHECK(count_published(merge.stored, 1u, &found) == 1);
    CHECK(near(found.translation.x, 4.0f));
    write_identity(frame, 16u);
    records[1].translation = 4u;
    records[2].translation = 8u;
    CHECK(merge_poses.apply_to_frame(frame, 16u, records, 8u, state_addr, now));
    CHECK(near(frame[4], 4.0f));
    CHECK(near(frame[8], 1.0f));

    vise_anim_pose_override_v1 dup[2] = {batch_row(4u, VISE_ANIM_POSE_WRITE_SCALE),
                                         batch_row(4u, VISE_ANIM_POSE_WRITE_SCALE)};
    dup[0].scale_x = dup[0].scale_y = dup[0].scale_z = 1.0f;
    dup[1].scale_x = dup[1].scale_y = dup[1].scale_z = 3.0f;
    AnimPoseManager dup_poses;
    BatchProbe dup_probe;
    dup_probe.manager = &dup_poses;
    dup_probe.state = state_bytes;
    dup_probe.bone_count = 48u;
    CHECK(commit_batch(dup_probe, dup, 2u) == vise::PoseBatchPrep::ok);
    CHECK(dup_probe.ped_from_handle_calls == 1);
    CHECK(dup_probe.publish_calls == 1);
    CHECK(dup_probe.published.size() == 1u);
    CHECK(dup_probe.published[0].bone == 4u);
    CHECK(near(dup_probe.published[0].scale.x, 3.0f));
    CHECK(near(dup_probe.published[0].scale.y, 3.0f));
    CHECK(near(dup_probe.published[0].scale.z, 3.0f));
    return true;
}

} // namespace

int main()
{
    struct Test {
        const char* name;
        bool (*fn)();
    };
    const Test tests[] = {
        {"prologue_match_and_tamper", test_prologue_match_and_tamper},
        {"quat_canonical_nlerp_slerp", test_quat_canonical_nlerp_slerp},
        {"snapshot_publish_keeps_old_view", test_snapshot_publish_keeps_old_view},
        {"concurrent_publish", test_concurrent_publish},
        {"owner_cleanup_and_guards", test_owner_cleanup_and_guards},
        {"ttl_expiry", test_ttl_expiry},
        {"apply_blend_mask_and_bounds", test_apply_blend_mask_and_bounds},
        {"apply_scale", test_apply_scale},
        {"frame_span_ignores_wild_channel_index", test_frame_span_ignores_wild_channel_index},
        {"resolve_pose_ped_keeps_both_handle_halves", test_resolve_pose_ped_keeps_both_handle_halves},
        {"bone_directory_and_out_of_range_apply", test_bone_directory_and_out_of_range_apply},
        {"batch_resolves_ped_once", test_batch_resolves_ped_once},
    };
    int failed = 0;
    for (const Test& test : tests) {
        const bool ok = test.fn();
        std::printf("%s: %s\n", test.name, ok ? "ok" : "FAILED");
        if (!ok) {
            ++failed;
        }
    }
    return failed == 0 ? 0 : 1;
}
