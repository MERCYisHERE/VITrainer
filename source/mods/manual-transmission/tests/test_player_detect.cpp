#include <doctest/doctest.h>

#include <tuple>

#include "core/player_detect.hpp"

using namespace mt;

namespace {
constexpr auto kNeeded = PlayerDetect::kNeeded;
}

// ---- Manual-6: the_player_is_the_car_following_a_partly_pressed_trigger -----

TEST_CASE("the player is the car following a partly pressed trigger") {
    PlayerDetect f;
    bool player = false;
    for (std::uint32_t i = 0; i < kNeeded; ++i) {
        const float t = 0.3f + static_cast<float>(i) * 0.01f;
        // Smoothed: a little behind the trigger (seen 0.953 for 0.941, 0.773 for 0.796).
        player = f.observe(0x1000, t - 0.03f, t, false, i);
        CHECK_MESSAGE(!f.observe(0x2000, 1.0f, t, false, i), "an AI car at full throttle");
    }
    CHECK(player);
    // The throttle stops following: no longer.
    for (std::uint64_t i = 0; i < 20; ++i) player = f.observe(0x1000, 0.9f, 0.4f, false, 200 + i);
    CHECK_FALSE(player);
}

// ---- Manual-6: floored_and_released_find_the_player_and_a_red_light_keeps_it

TEST_CASE("floored and released find the player, and a red light keeps it") {
    PlayerDetect f;
    const std::uint64_t me = 0x1000, parked = 0x2000, ai = 0x3000;
    std::uint64_t t = 0;
    auto tick = [&](float rt, float mine, float theirs) {
        ++t;
        const bool a = f.observe(me, mine, rt, false, t);
        const bool b = f.observe(parked, 0.0f, rt, false, t);
        const bool c = f.observe(ai, theirs, rt, false, t);
        return std::tuple{a, b, c};
    };
    // Floored, AI also on the gas: the parked car drops out; nobody is sure yet.
    for (int i = 0; i < 10; ++i) tick(1.0f, 1.0f, 1.0f);
    // Released, AI keeps going: it drops out too.
    for (int i = 0; i < 30; ++i) tick(0.0f, 0.0f, 1.0f);
    CHECK(tick(0.0f, 0.0f, 1.0f) == std::tuple{true, false, false});
    // A red light: everyone at rest, for a long time. Still the player.
    for (int i = 0; i < 200; ++i) tick(0.0f, 0.0f, 0.0f);
    CHECK(tick(1.0f, 1.0f, 0.0f) == std::tuple{true, false, false});
}

// ---- Manual-6: a_shift_or_the_limiter_shutting_the_throttle_keeps_the_player

TEST_CASE("a shift or the limiter shutting the throttle keeps the player") {
    PlayerDetect f;
    for (std::uint64_t i = 0; i < kNeeded; ++i) f.observe(0x1000, 0.5f, 0.5f, false, i);
    // Floored, but the game holds the throttle shut while it shifts: no loss.
    for (std::uint64_t i = 0; i < 50; ++i) CHECK(f.observe(0x1000, 0.0f, 1.0f, true, 100 + i));
    // An AI car at full throttle all along never takes over.
    for (std::uint64_t i = 0; i < 200; ++i) {
        CHECK_FALSE(f.observe(0x2000, 1.0f, 1.0f, false, 200 + i));
        CHECK(f.observe(0x1000, 1.0f, 1.0f, false, 200 + i));
    }
}

// ---- More -----------------------------------------------------------------

TEST_CASE("a gearbox not updated for two seconds is forgotten, the player too") {
    PlayerDetect f;
    for (std::uint64_t i = 0; i < kNeeded; ++i) f.observe(0x1000, 0.5f, 0.5f, false, i);
    REQUIRE(f.player() == 0x1000);
    // Another gearbox updates 2 s later; the player's has gone quiet (it got out, the car despawned).
    f.observe(0x2000, 0.0f, 0.0f, false, kNeeded + PlayerDetect::kForgetMs);
    CHECK(f.player() == 0);
}

TEST_CASE("more gearboxes than slots: the oldest strangers make room, the player stays") {
    PlayerDetect f;
    for (std::uint64_t i = 0; i < kNeeded; ++i) f.observe(0x1000, 0.5f, 0.5f, false, i);
    REQUIRE(f.player() == 0x1000);
    std::uint64_t t = 100;
    for (std::uint64_t g = 1; g <= PlayerDetect::kCapacity * 2; ++g) {
        f.observe(0x10000 + g * 0x100, 0.0f, 0.5f, false, t++);
        f.observe(0x1000, 0.5f, 0.5f, false, t);
    }
    CHECK(f.player() == 0x1000);
}

TEST_CASE("the throttle may be cut while shifting or at the limiter") {
    GearboxView b;
    b.engaged = 2;
    b.wanted = 2;
    const EngineReading cruising{0.5f, 78.54f, 628.3f, 300.0f};
    CHECK_FALSE(throttle_may_be_cut(b, cruising));
    b.wanted = 3;
    CHECK(throttle_may_be_cut(b, cruising));
    b.wanted = 2;
    CHECK(throttle_may_be_cut(b, {0.0f, 78.54f, 628.3f, 600.0f}));
}

// ---- Seated (the game says the player sits in a vehicle) ---------------------

namespace {
constexpr auto kYes = PlayerDetect::Seat::Yes;
constexpr auto kNo = PlayerDetect::Seat::No;
}  // namespace

TEST_CASE("seated: the player's car stays the player while its throttle disagrees (traction control, a drift)") {
    PlayerDetect f;
    std::uint64_t t = 0;
    for (std::uint32_t i = 0; i < kNeeded; ++i, ++t) {
        f.observe(0x1000, 0.5f, 0.5f, false, t, kYes);
        f.observe(0x2000, 1.0f, 0.5f, false, t, kYes);
    }
    REQUIRE(f.player() == 0x1000);
    // Floored, but the game eases the throttle for a long stretch; an AI car floors it alongside.
    for (int i = 0; i < 400; ++i, ++t) {
        CHECK(f.observe(0x1000, 0.4f, 1.0f, false, t, kYes));
        CHECK_FALSE(f.observe(0x3000, 1.0f, 1.0f, false, t, kYes));
        CHECK_FALSE(f.observe(0x2000, 0.0f, 0.0f, false, t, kYes));
    }
    CHECK(f.player() == 0x1000);
}

TEST_CASE("seated: a parked car agreeing with a released trigger is never picked") {
    PlayerDetect f;
    for (std::uint64_t t = 0; t < 400; ++t) {
        CHECK_FALSE(f.observe(0x2000, 0.0f, 0.0f, false, t, kYes));
        CHECK_FALSE(f.observe(0x1000, 0.0f, 0.0f, false, t, kYes));
    }
    // The trigger is pressed: the car that follows it is the player, the parked one isn't.
    bool mine = false;
    for (std::uint64_t t = 400; t < 420; ++t) {
        mine = f.observe(0x1000, 0.6f, 0.6f, false, t, kYes);
        CHECK_FALSE(f.observe(0x2000, 0.0f, 0.6f, false, t, kYes));
    }
    CHECK(mine);
}

TEST_CASE("seated: a car that follows a partly pressed trigger takes over from one that doesn't") {
    PlayerDetect f;
    std::uint64_t t = 0;
    for (std::uint32_t i = 0; i < kNeeded; ++i, ++t) f.observe(0x1000, 0.5f, 0.5f, false, t, kYes);
    REQUIRE(f.player() == 0x1000);
    // Warped into another car without getting out: the old one sits at rest.
    for (std::uint32_t i = 0; i < 30; ++i, ++t) {
        const float rt = 0.3f + 0.01f * static_cast<float>(i);
        f.observe(0x1000, 0.0f, rt, false, t, kYes);
        f.observe(0x4000, rt, rt, false, t, kYes);
    }
    CHECK(f.player() == 0x4000);
}

TEST_CASE("getting out forgets the car") {
    PlayerDetect f;
    std::uint64_t t = 0;
    for (std::uint32_t i = 0; i < kNeeded; ++i, ++t) f.observe(0x1000, 0.5f, 0.5f, false, t, kYes);
    REQUIRE(f.player() == 0x1000);
    CHECK_FALSE(f.observe(0x1000, 0.0f, 0.0f, false, t++, kNo));
    CHECK(f.player() == 0);
    // Back in: found again only once the trigger is pressed.
    for (int i = 0; i < 100; ++i, ++t) CHECK_FALSE(f.observe(0x1000, 0.0f, 0.0f, false, t, kYes));
    bool mine = false;
    for (int i = 0; i < 10; ++i, ++t) mine = f.observe(0x1000, 0.5f, 0.5f, false, t, kYes);
    CHECK(mine);
}
