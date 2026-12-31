#include "core/pad_router.hpp"

#include <bit>
#include <utility>

#include "core/pad.hpp"

namespace mt {
namespace {

using namespace pad_routing;

constexpr std::array<std::pair<std::uint32_t, std::uint32_t>, 14> kTitle{{
    {0x0001, button::kMenu}, {0x0002, button::kView}, {0x0004, button::kA},     {0x0008, button::kB},
    {0x0010, button::kX},    {0x0020, button::kY},    {0x0040, button::kUp},    {0x0080, button::kDown},
    {0x0100, button::kLeft}, {0x0200, button::kRight}, {0x0400, button::kLB},   {0x0800, button::kRB},
    {0x1000, button::kLS},   {0x2000, button::kRS},
}};

template <typename F>
void each_bit(std::uint32_t bits, F&& f) {
    for (; bits != 0; bits &= bits - 1) f(static_cast<std::size_t>(std::countr_zero(bits)));
}

// `then` is a time that was noted at all (0 = never) and not longer ago than `span`.
bool lately(std::uint64_t then, std::uint64_t now, std::uint64_t span) {
    return then != 0 && (now <= then || now - then < span);
}

}  // namespace

std::uint32_t title_to_pad(std::uint32_t title_buttons) {
    std::uint32_t out = 0;
    for (const auto& [title, ours] : kTitle) out |= (title_buttons & title) ? ours : 0u;
    return out;
}

std::uint32_t pad_to_title(std::uint32_t buttons) {
    std::uint32_t out = 0;
    for (const auto& [title, ours] : kTitle) out |= (buttons & ours) ? title : 0u;
    return out;
}

void PadRouter::saw(std::uint32_t bits, std::uint64_t now) {
    each_bit(bits, [&](std::size_t i) { sdl_seen_[i] = now; });
}

bool PadRouter::known_to_sdl(std::uint32_t bit, std::uint64_t now) const {
    return (sdl_raw_ & bit) != 0 || lately(sdl_seen_[static_cast<std::size_t>(std::countr_zero(bit))], now, kEchoMs);
}

bool PadRouter::sdl_reading(std::uint32_t raw, std::uint64_t now) {
    raw &= watched_;
    const std::uint32_t pressed = raw & ~sdl_raw_;
    saw(raw | sdl_raw_, now);
    sdl_raw_ = raw;
    if (pressed != 0) way_ = Way::Sdl;
    return way_ == Way::Sdl;
}

void PadRouter::sdl_gave(std::uint32_t out, std::uint64_t now) { saw(out & watched_, now); }

bool PadRouter::sdl_trigger(float rt, std::uint64_t now) {
    if (rt > kPedalSeen) sdl_pedal_ = now;
    const bool used = rt > kPedalUsed;
    if (used && !sdl_pedal_was_) way_ = Way::Sdl;
    sdl_pedal_was_ = used;
    return way_ == Way::Sdl;
}

bool PadRouter::title_reading(std::uint32_t raw, float rt, std::uint64_t now) {
    raw &= watched_;
    const std::uint32_t pressed = raw & ~title_raw_;
    title_raw_ = raw;
    if (way_ == Way::Sdl) {
        bool news = rt > kPedalUsed && !lately(sdl_pedal_, now, kEchoMs);
        each_bit(pressed, [&](std::size_t i) { news = news || !known_to_sdl(1u << i, now); });
        if (news) {
            way_ = Way::Title;
            steady_ = 0;
            steady_since_ = {};
        }
    }
    return way_ == Way::Title;
}

std::uint32_t PadRouter::title_steady(std::uint32_t raw, std::uint64_t now) {
    each_bit((raw & watched_) ^ steady_, [&](std::size_t i) {
        if (lately(steady_since_[i], now, kSettleMs)) return;
        steady_ ^= 1u << i;
        steady_since_[i] = now;
    });
    return steady_;
}

std::uint32_t PadRouter::title_out(std::uint32_t raw, std::uint32_t hidden, std::uint32_t pulse) {
    hidden &= watched_;
    if (way_ == Way::Title) {
        latched_ = 0;
        return (raw & ~hidden) | (pulse & watched_);
    }
    // SDL let go of it a moment before the game's reading does: still held back, unless SDL has
    // it down and it is the game's now.
    latched_ = (latched_ | hidden) & raw & ~(sdl_raw_ & ~hidden);
    return raw & ~latched_;
}

}  // namespace mt
