#include <doctest/doctest.h>

#include "core/clutch_kick.hpp"

using namespace mt;

namespace {
constexpr float kIdle = 80.0f, kTop = 700.0f;  // about 760 and 6,700 rpm

KickReading reading(bool clutch, float engine, float throttle, float speed, std::int32_t gear = 3) {
    return {clutch, engine, kIdle, kTop, throttle, speed, gear, false};
}
}  // namespace

TEST_CASE("the extra torque follows the flywheel energy above the revs the engine must drop to") {
    CHECK(kick_extra(kTop, 0.5f * kTop, kTop, 1.0f) == doctest::Approx(0.75f * clutch_kick::kEnergyToTorque));
    CHECK(kick_extra(kTop, 0.98f * kTop, kTop, 1.0f) == 0.0f);   // nothing spare
    CHECK(kick_extra(kTop, 0.0f, kTop, 1.0f) == doctest::Approx(clutch_kick::kEnergyToTorque));
    CHECK(kick_extra(kTop, 0.5f * kTop, kTop, 2.0f) == doctest::Approx(2.0f * 0.75f * clutch_kick::kEnergyToTorque));
    CHECK(kick_extra(kTop, 0.5f * kTop, kTop, 0.0f) == 0.0f);    // off
    CHECK(kick_extra(3.0f * kTop, 0.0f, kTop, 1.0f) <= clutch_kick::kMaxExtra);
}

TEST_CASE("the burst fades and is over in under a second") {
    CHECK(kick_scale(1.2f, 0) == doctest::Approx(2.2f));
    CHECK(kick_scale(1.2f, 220) == doctest::Approx(1.0f + 1.2f * 0.3679f).epsilon(0.01));
    CHECK(kick_scale(1.2f, clutch_kick::kLengthMs) == 1.0f);
    CHECK(kick_scale(0.0f, 10) == 1.0f);
}

TEST_CASE("a sharp release at high revs with the throttle held kicks") {
    ClutchKick k;
    std::uint64_t t = 0;
    // Driving in 3rd at 20 m/s: 350 rad/s, the ratio is learnt (17.5 rad/s per m/s).
    for (int i = 0; i < 200; ++i, t += 8) k.update(reading(false, 350.0f, 0.8f, 20.0f), t, 1.0f);
    // Clutch in, the engine revs to the limiter.
    for (int i = 0; i < 25; ++i, t += 8) CHECK_FALSE(k.update(reading(true, 350.0f + 14.0f * static_cast<float>(i), 1.0f, 19.5f), t, 1.0f));
    // Let go with the throttle held: a kick from ~686 rad/s down to ~341.
    CHECK(k.update(reading(false, 360.0f, 1.0f, 19.5f), t, 1.0f));
    CHECK(k.scale(t) > 2.0f);
    CHECK(k.scale(t + 300) < k.scale(t + 50));
    CHECK(k.scale(t + clutch_kick::kLengthMs) == 1.0f);
}

TEST_CASE("no kick without the throttle, from a bounce, or without spare revs; lifting ends it") {
    ClutchKick k;
    std::uint64_t t = 0;
    for (int i = 0; i < 200; ++i, t += 8) k.update(reading(false, 350.0f, 0.8f, 20.0f), t, 1.0f);
    // Throttle off at the release.
    for (int i = 0; i < 25; ++i, t += 8) k.update(reading(true, 650.0f, 1.0f, 20.0f), t, 1.0f);
    CHECK_FALSE(k.update(reading(false, 360.0f, 0.0f, 20.0f), t, 1.0f));
    // A bounce of the button (under 40 ms).
    t += 100;
    k.update(reading(true, 650.0f, 1.0f, 20.0f), t, 1.0f);
    CHECK_FALSE(k.update(reading(false, 360.0f, 1.0f, 20.0f), t + 16, 1.0f));
    // No spare revs: the engine didn't rise above the road speed's revs.
    t += 1000;
    for (int i = 0; i < 25; ++i, t += 8) k.update(reading(true, 352.0f, 1.0f, 20.0f), t, 1.0f);
    CHECK_FALSE(k.update(reading(false, 352.0f, 1.0f, 20.0f), t, 1.0f));
    // A real kick, then lifting off kills it.
    t += 1000;
    for (int i = 0; i < 25; ++i, t += 8) k.update(reading(true, 680.0f, 1.0f, 20.0f), t, 1.0f);
    REQUIRE(k.update(reading(false, 360.0f, 1.0f, 20.0f), t, 1.0f));
    k.update(reading(false, 360.0f, 0.0f, 20.0f), t + 50, 1.0f);
    CHECK(k.scale(t + 60) == 1.0f);
    // Strength 0 (off): never.
    t += 1000;
    for (int i = 0; i < 25; ++i, t += 8) k.update(reading(true, 680.0f, 1.0f, 20.0f), t, 0.0f);
    CHECK_FALSE(k.update(reading(false, 360.0f, 1.0f, 20.0f), t, 0.0f));
}

TEST_CASE("from a standstill (unknown ratio) the drop is to idle: a clutch dump spins the tyres") {
    ClutchKick k;
    std::uint64_t t = 0;
    for (int i = 0; i < 30; ++i, t += 8) k.update(reading(true, 500.0f, 1.0f, 0.0f, 1), t, 1.0f);
    CHECK(k.update(reading(false, 120.0f, 1.0f, 0.0f, 1), t, 1.0f));
    CHECK(k.extra() > 0.5f);
}

TEST_CASE("letting the clutch go at too few revs bogs the engine down, for a moment") {
    KickReading r{};
    r.idle = 80.0f, r.top = 700.0f, r.engine = 120.0f, r.throttle = 0.8f, r.gear = 1;
    CHECK(bogs(r));
    CHECK_FALSE(bogs([&] { auto q = r; q.engine = 500.0f; return q; }()));     // revved up: a launch
    CHECK_FALSE(bogs([&] { auto q = r; q.road_speed = 9.0f; return q; }()));   // rolling
    CHECK_FALSE(bogs([&] { auto q = r; q.throttle = 0.0f; return q; }()));     // no gas
    CHECK(bog_scale(0) == doctest::Approx(clutch_kick::kBogTorque));
    CHECK(bog_scale(clutch_kick::kBogMs) == 1.0f);
    ClutchKick k;
    r.clutch = true;
    k.update(r, 1000, 1.0f);
    CHECK_FALSE(k.bogged());
    r.clutch = false;
    CHECK_FALSE(k.update(r, 1200, 1.0f));
    CHECK(k.bogged());
    k.update(r, 1216, 1.0f);
    CHECK_FALSE(k.bogged());
}
