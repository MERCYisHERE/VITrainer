#include <doctest/doctest.h>

#include "core/pad.hpp"
#include "core/pad_router.hpp"
#include "core/shift_input.hpp"

using namespace mt;
using namespace mt::button;
using Way = PadRouter::Way;

namespace {

constexpr std::uint32_t kWatched = kB | kX | kLB | kDown | kRB | kRS;
constexpr ShiftKeys kKeys{kB, kX, kLB, kDown, kB, false};

// The plugin's input side in small: the router, one ShiftInput, and what each way's reader gets.
struct Rig {
    PadRouter router{kWatched};
    ShiftInput shift{kKeys};
    ShiftContext ctx{true, true, true, true};
    std::uint32_t hidden = 0, pulse = 0;
    int shifts = 0, toggles = 0;
    bool clutch = false;

    std::uint32_t drive(std::uint32_t raw, std::uint64_t now) {
        const ShiftOutput o = shift.update(raw, now, ctx);
        shifts += o.shift;
        toggles += o.toggled;
        if (o.toggled) ctx.manual = !ctx.manual;
        clutch = o.clutch;
        hidden = raw & ~o.buttons;
        pulse = o.buttons & ~raw;
        return o.buttons;
    }
    std::uint32_t sdl(std::uint32_t raw, std::uint64_t now) {
        const std::uint32_t out = router.sdl_reading(raw, now) ? drive(raw, now) : raw & ~hidden;
        router.sdl_gave(out, now);
        return out;
    }
    std::uint32_t title(std::uint32_t raw, std::uint64_t now, float rt = 0.0f) {
        if (router.title_reading(raw, rt, now)) drive(router.title_steady(raw, now), now);
        return router.title_out(raw, hidden, pulse);
    }
};

}  // namespace

TEST_CASE("GameInput buttons map both ways") {
    CHECK(title_to_pad(0x0008) == kB);
    CHECK(title_to_pad(0x0010 | 0x0400) == (kX | kLB));
    CHECK(title_to_pad(0x3000) == (kLS | kRS));
    for (std::uint32_t bit = 1; bit <= 0x2000; bit <<= 1) CHECK(pad_to_title(title_to_pad(bit)) == bit);
    CHECK(title_to_pad(0x4000) == 0u);
}

TEST_CASE("a pad only the game reads shifts, clutches and hides its buttons") {
    Rig r;
    CHECK(r.title(0, 1000) == 0u);
    CHECK(r.title(kLB, 1016) == 0u);  // the clutch, never the game's
    CHECK(r.router.way() == Way::Title);
    CHECK(r.clutch);
    CHECK(r.title(kLB | kB | kA, 1032) == kA);  // up, at the press; other buttons pass
    CHECK(r.shifts == 1);
    CHECK(r.title(kLB, 1060) == 0u);
    CHECK(r.title(kLB | kX, 1080) == 0u);
    CHECK(r.shifts == 0);
    CHECK(r.title(0, 1100) == 0u);
    CHECK_FALSE(r.clutch);
    // Without the clutch: a tap shifts when let go, a hold is the game's.
    CHECK(r.title(kB, 1200) == 0u);
    CHECK(r.title(0, 1300) == 0u);
    CHECK(r.shifts == 1);
    CHECK(r.title(kB, 1400) == 0u);
    CHECK(r.title(kB, 1560) == 0u);
    CHECK(r.title(kB, 1700) == kB);
    CHECK(r.title(0, 1720) == 0u);
    CHECK(r.shifts == 1);
}

TEST_CASE("the first press of all counts, whatever SDL's idle pad says") {
    Rig r;
    for (std::uint64_t t = 1000; t < 1200; ++t) r.sdl(0, t);
    CHECK(r.title(kB, 1200) == 0u);
    r.sdl(0, 1201);
    CHECK(r.title(0, 1260) == 0u);
    CHECK(r.shifts == 1);
}

TEST_CASE("automatic: a tap is given to the game after all") {
    Rig r;
    r.ctx.manual = false;
    CHECK(r.title(kB, 1000) == 0u);
    CHECK(r.title(0, 1050) == kB);
    CHECK(r.title(0, 1080) == kB);
    CHECK(r.title(0, 1120) == 0u);
    CHECK(r.shifts == 0);
    // Both together switch.
    r.title(kB, 2000);
    CHECK(r.title(kB | kX, 2030) == 0u);
    CHECK(r.toggles == 1);
}

TEST_CASE("larp runners: what SDL lets through is read again by the game and counts once") {
    // SDL every ms; the game reads its answer 30 ms late, every 16 ms.
    Rig r;
    r.ctx.manual = false;  // the tap goes back to the game as a pulse: the echo that must not loop
    std::uint32_t given[4000]{};
    int pressed_ms = 0, game_pressed = 0;
    for (std::uint64_t t = 0; t < 4000; ++t) {
        const bool tap = (t >= 500 && t < 580) || (t >= 1500 && t < 1590);
        const bool hold = t >= 2500 && t < 3200;
        given[t] = r.sdl(tap || hold ? kB : 0u, t + 1000);
        pressed_ms += given[t] != 0;
        if (t >= 30 && t % 16 == 0) {
            const std::uint32_t game = r.title(given[t - 30], t + 1000);
            CHECK(game == given[t - 30]);  // nothing is taken a second time
            game_pressed += game != 0;
        }
        REQUIRE(r.router.way() == Way::Sdl);
    }
    CHECK(pressed_ms > 600);
    CHECK(game_pressed > 30);
    CHECK(r.shifts == 0);
    CHECK(r.toggles == 0);
}

TEST_CASE("larp runners, manual: one tap is one shift, though the game reads the pad past SDL") {
    // The runner feeds the game from the pad itself as well (a DualSense's own path): the game
    // must not see what is held back, and each press counts once, whichever way is first.
    for (const std::uint64_t lead : {0u, 7u}) {
        Rig r;
        int seen = 0;
        for (std::uint64_t t = 0; t < 6000; ++t) {
            const auto down = [&](std::uint64_t at) { return at >= 500 && (at - 500) % 500 < 80; };
            r.sdl(down(t) ? kB : 0u, t + 1000);
            if (t % 8 == 0) seen += r.title(down(t + lead) || (t >= 10 && down(t - 10) && lead == 0) ? kB : 0u, t + 1000) != 0;
        }
        CHECK(r.shifts == 11);
        CHECK(seen == 0);
    }
}

TEST_CASE("the pad in hand drives: from one way to the other and back") {
    Rig r;
    r.sdl(kB, 1000);
    r.sdl(0, 1050);
    CHECK(r.shifts == 1);
    CHECK(r.title(kX, 3000) == 0u);  // the PlayStation pad picked up
    CHECK(r.router.way() == Way::Title);
    r.title(0, 3050);
    CHECK(r.shifts == 0);
    for (std::uint64_t t = 3051; t < 3100; ++t) r.sdl(0, t);  // the other one lies on the table
    CHECK(r.router.way() == Way::Title);
    r.sdl(kB, 5000);
    CHECK(r.router.way() == Way::Sdl);
    r.sdl(0, 5050);
    CHECK(r.shifts == 1);
}

TEST_CASE("the trigger alone finds the way") {
    PadRouter r(kWatched);
    CHECK_FALSE(r.title_reading(0, 0.05f, 1000));
    CHECK(r.title_reading(0, 0.9f, 1016));
    // On a larp runner it is SDL's trigger the game reads.
    PadRouter s(kWatched);
    CHECK(s.sdl_trigger(0.9f, 1000));
    CHECK_FALSE(s.title_reading(0, 0.9f, 1030));
    CHECK(s.sdl_trigger(0.0f, 1040));
    CHECK_FALSE(s.title_reading(0, 0.9f, 1070));
}

TEST_CASE("a reading taken earlier and handed in late is no press of its own") {
    Rig r;
    r.title(kB, 1000);
    r.title(0, 1080);
    CHECK(r.shifts == 1);
    r.title(kB, 1081);  // another reader's, from just before
    r.title(0, 1082);
    r.title(0, 1200);
    CHECK(r.shifts == 1);
}
