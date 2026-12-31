#include "plugin/pad_shift.hpp"

#include <windows.h>

#include <atomic>

#include "core/pad.hpp"
#include "core/pad_router.hpp"
#include "core/shift_input.hpp"
#include "plugin/plugin_state.hpp"

namespace mt::plugin {
namespace {

// LB + RB + Right Stick click switches the mod off and on. The click that completes it is
// kept from the game until it is let go (the shoulders pass as always).
constexpr std::uint32_t kToggleCombo = button::kLB | button::kRB | button::kRS;

// Set before the hooks are enabled, constant after.
std::uint32_t g_watched = 0;  // shift up | shift down | clutch | hands-off | gauge toggle
bool g_pad_shifts = false;    // input = gamepad: the pad shifts and has the clutch

// Under g_busy. SDL's callers never wait for it: another reader (VISE's Luau pad reader) arriving
// at the same moment gets the last answer. The game's own reading comes once a frame and waits
// the moment it takes.
std::atomic_flag g_busy = ATOMIC_FLAG_INIT;
ShiftInput g_shift{ShiftKeys{}};
PadRouter g_router;
bool g_combo_was = false;
bool g_combo_hides_rs = false;
std::atomic<std::uint32_t> g_hidden{0};  // watched buttons held back from the game now (written under g_busy)
std::uint32_t g_pulse = 0;   // watched buttons given to it although they are up

std::atomic<std::uint32_t> g_raw{0};  // watched buttons as SDL reports them
std::atomic<std::uint32_t> g_out{0};  // watched buttons as SDL's callers last got them
std::atomic<bool> g_title_drives{false};

constexpr auto kRelaxed = std::memory_order_relaxed;

bool try_lock() { return !g_busy.test_and_set(std::memory_order_acquire); }
bool lock() {
    for (int i = 0; i < 3000; ++i) {
        if (try_lock()) return true;
        // Whoever holds it was put aside in the middle of it: let them go on.
        if (i < 2000) YieldProcessor();
        else SwitchToThread();
    }
    return false;
}
void unlock() {
    g_title_drives.store(g_router.way() == PadRouter::Way::Title, kRelaxed);
    g_busy.clear(std::memory_order_release);
}

// Runs the buttons through ShiftInput and does what it says. Returns what the game may get.
std::uint32_t drive(std::uint32_t raw, std::uint64_t now) {
    SharedState& s = shared();
    const bool combo = (raw & kToggleCombo) == kToggleCombo;
    if (combo && !g_combo_was && !s.menu_blocked.load(kRelaxed)) {
        s.toggle_active(now);
        g_combo_hides_rs = true;
    }
    g_combo_was = combo;
    if (g_combo_hides_rs && (raw & button::kRS) == 0) g_combo_hides_rs = false;
    const bool blocked = s.input_blocked();
    const bool driving = !blocked && s.driving(now);
    const ShiftContext ctx{driving, !blocked && is_in_car(s.vehicle(), driving), !blocked && s.manual.load(kRelaxed),
                           !blocked && s.gauge_ready.load(kRelaxed)};
    const ShiftOutput o = g_shift.update(raw, now, ctx);
    if (o.toggled) s.toggle();
    if (o.gauge_toggled) s.gauge_on.store(!s.gauge_on.load(kRelaxed), kRelaxed);
    s.gauge_prompt.store(o.gauge_prompt, kRelaxed);
    if (o.shift != 0) s.pending.fetch_add(o.shift, kRelaxed);
    if (g_pad_shifts) s.clutch.store(o.clutch, kRelaxed);
    std::uint32_t out = o.buttons;
    if (g_combo_hides_rs) out &= ~button::kRS;
    g_hidden.store(raw & ~out, kRelaxed);
    g_pulse = out & ~raw;
    return out;
}

}  // namespace

void pad_shift_configure() {
    // input = keyboard: the keys shift and show/hide the gauge (input_keyboard);
    // every pad button is the game's. Hands-off is only watched so the game's
    // hold-DOWN view still shows the gauge prompt (its glyph is the pad's
    // gauge_toggle button, not the key: known, see docs/open-questions.md).
    const Config& c = config();
    g_pad_shifts = c.input == InputMode::Gamepad;
    const std::uint32_t up = g_pad_shifts ? c.shift_up : 0, down = g_pad_shifts ? c.shift_down : 0;
    const std::uint32_t clutch = g_pad_shifts ? c.clutch : 0;
    const std::uint32_t gauge = g_pad_shifts ? c.gauge_toggle : 0;
    const bool gauge_elsewhere = !g_pad_shifts && c.keys.gauge != 0;
    g_shift = ShiftInput(ShiftKeys{up, down, clutch, c.hands_off, gauge, gauge_elsewhere});
    g_watched = up | down | clutch | c.hands_off | gauge | kToggleCombo;
    g_router = PadRouter(g_watched);
}

std::uint32_t pad_watched() { return g_watched; }

// The runner's SDL thread, ~10,000 calls a second: no waiting, no logging.
bool pad_from_sdl(std::uint32_t bit, bool down) {
    const std::uint32_t raw = down ? (g_raw.fetch_or(bit, kRelaxed) | bit) : (g_raw.fetch_and(~bit, kRelaxed) & ~bit);
    std::uint32_t out = g_out.load(kRelaxed);
    if (try_lock()) {
        const std::uint64_t now = now_ms();
        out = g_router.sdl_reading(raw, now) ? drive(raw, now) : raw & ~g_hidden.load(kRelaxed);
        g_router.sdl_gave(out, now);
        g_out.store(out, kRelaxed);
        unlock();
    }
    return down && (out & bit) != 0;
}

void pad_trigger_from_sdl(float rt) {
    if (!try_lock()) return;
    if (g_router.sdl_trigger(rt, now_ms())) shared().rt.store(rt);
    unlock();
}

std::uint32_t pad_from_title(std::uint32_t buttons, float rt) {
    if (!lock()) return buttons & ~g_hidden.load(kRelaxed);
    const std::uint64_t now = now_ms();
    if (g_router.title_reading(buttons, rt, now)) {
        drive(g_router.title_steady(buttons, now), now);
        shared().rt.store(rt);
    }
    const std::uint32_t out = g_router.title_out(buttons, g_hidden.load(kRelaxed), g_pulse);
    unlock();
    return out;
}

void pad_title_gone() {
    if (!g_title_drives.load(kRelaxed) || !lock()) return;
    if (g_router.way() == PadRouter::Way::Title) {
        const std::uint64_t now = now_ms();
        g_router.title_reading(0, 0.0f, now);
        drive(g_router.title_steady(0, now), now);
        shared().rt.store(0.0f);
    }
    unlock();
}

bool pad_title_drives() { return g_title_drives.load(kRelaxed); }

}  // namespace mt::plugin
