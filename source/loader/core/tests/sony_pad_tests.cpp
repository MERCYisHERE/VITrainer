#include <vise/sony_pad.hpp>

#include <array>
#include <cstdint>
#include <cstdio>
#include <span>
#include <vector>

namespace {

using namespace vise::core;

int g_failures = 0;

#define CHECK(expr)                                                              \
    do {                                                                         \
        if (!(expr)) {                                                           \
            ++g_failures;                                                        \
            std::fprintf(stderr, "FAIL %s:%d: %s\n", __FILE__, __LINE__, #expr); \
        }                                                                        \
    } while (0)

constexpr SonyPadDevice sense_usb{SonyPadModel::dualsense, true, false};
constexpr SonyPadDevice sense_bt{SonyPadModel::dualsense, false, false};
constexpr SonyPadDevice shock_usb{SonyPadModel::dualshock4, true, false};
constexpr SonyPadDevice shock_bt{SonyPadModel::dualshock4, false, false};
constexpr SonyPadDevice shock_dongle{SonyPadModel::dualshock4, true, true};

// Sticks left-up and right-down as far as they go, L2 at 200, R2 at 7; right-up on
// the D-pad with cross; L1, options and R3; the PS button and the touchpad.
struct Controls {
    std::array<std::uint8_t, 4> sticks{0x00u, 0x00u, 0xFFu, 0xFFu};
    std::array<std::uint8_t, 2> triggers{200u, 7u};
    std::array<std::uint8_t, 3> buttons{0x21u, 0xA1u, 0x03u};
};

std::vector<std::uint8_t> report(std::size_t bytes, std::uint8_t id, std::size_t sticks,
                                 std::size_t triggers, std::size_t buttons)
{
    const Controls controls{};
    std::vector<std::uint8_t> out(bytes, 0u);
    out[0] = id;
    for (std::size_t i = 0u; i < controls.sticks.size(); ++i)
        out[sticks + i] = controls.sticks[i];
    for (std::size_t i = 0u; i < controls.triggers.size(); ++i)
        out[triggers + i] = controls.triggers[i];
    for (std::size_t i = 0u; i < controls.buttons.size(); ++i)
        out[buttons + i] = controls.buttons[i];
    return out;
}

void check_controls(const SonyPadDevice& device, const std::vector<std::uint8_t>& bytes)
{
    SonyPadState pad{};
    CHECK(parse_sony_report(device, bytes, pad));
    CHECK(pad.connected && pad.model == device.model);
    CHECK(pad.buttons == (0x0001u | 0x0008u | 0x1000u | 0x0100u | 0x0010u | 0x0080u |
                          sony_pad_guide | sony_pad_touchpad));
    CHECK(pad.left_trigger == 200u && pad.right_trigger == 7u);
    CHECK(pad.left_x == -32768 && pad.left_y == 32767);
    CHECK(pad.right_x == 32767 && pad.right_y == -32768);
}

void test_layouts()
{
    check_controls(sense_usb, report(64u, 0x01u, 1u, 5u, 8u));
    check_controls(sense_bt, report(78u, 0x31u, 2u, 6u, 9u));
    check_controls(sense_bt, report(10u, 0x01u, 1u, 8u, 5u));
    check_controls(shock_usb, report(64u, 0x01u, 1u, 8u, 5u));
    check_controls(shock_bt, report(78u, 0x11u, 3u, 10u, 7u));
    check_controls(shock_bt, report(10u, 0x01u, 1u, 8u, 5u));
}

void test_buttons()
{
    constexpr std::array<std::uint32_t, 16> hat = {0x1u, 0x9u, 0x8u, 0xAu, 0x2u, 0x6u, 0x4u, 0x5u};
    for (std::size_t i = 0u; i < hat.size(); ++i) {
        auto bytes = report(64u, 0x01u, 1u, 5u, 8u);
        bytes[8] = static_cast<std::uint8_t>(i);
        bytes[9] = bytes[10] = 0u;
        SonyPadState pad{};
        CHECK(parse_sony_report(sense_usb, bytes, pad));
        CHECK(pad.buttons == hat[i]);
    }
    struct Press {
        std::size_t at;
        std::uint8_t bit;
        std::uint32_t button;
    };
    constexpr std::array<Press, 15> presses = {{
        {8u, 0x10u, 0x4000u}, {8u, 0x20u, 0x1000u}, {8u, 0x40u, 0x2000u}, {8u, 0x80u, 0x8000u},
        {9u, 0x01u, 0x0100u}, {9u, 0x02u, 0x0200u}, {9u, 0x04u, 0u},      {9u, 0x08u, 0u},
        {9u, 0x10u, 0x0020u}, {9u, 0x20u, 0x0010u}, {9u, 0x40u, 0x0040u}, {9u, 0x80u, 0x0080u},
        {10u, 0x01u, sony_pad_guide}, {10u, 0x02u, sony_pad_touchpad}, {10u, 0x04u, 0u},
    }};
    for (const Press& press : presses) {
        auto bytes = report(64u, 0x01u, 1u, 5u, 8u);
        bytes[8] = 0x08u; // nothing on the D-pad
        bytes[9] = bytes[10] = 0u;
        bytes[press.at] = static_cast<std::uint8_t>(bytes[press.at] | press.bit);
        SonyPadState pad{};
        CHECK(parse_sony_report(sense_usb, bytes, pad));
        CHECK(pad.buttons == press.button);
    }
}

void test_rest()
{
    auto bytes = report(64u, 0x01u, 1u, 5u, 8u);
    for (std::size_t i = 1u; i <= 4u; ++i)
        bytes[i] = 0x80u;
    SonyPadState pad{};
    CHECK(parse_sony_report(sense_usb, bytes, pad));
    for (const std::int16_t axis : {pad.left_x, pad.left_y, pad.right_x, pad.right_y})
        CHECK(axis > -256 && axis < 256);
}

void test_refusals()
{
    SonyPadState before{};
    before.connected = true;
    before.buttons = 0x1000u;
    SonyPadState pad = before;
    CHECK(!parse_sony_report(sense_usb, {}, pad));
    // Other reports, and those of the other connection.
    CHECK(!parse_sony_report(sense_usb, report(64u, 0x02u, 1u, 5u, 8u), pad));
    CHECK(!parse_sony_report(sense_usb, report(78u, 0x31u, 2u, 6u, 9u), pad));
    CHECK(!parse_sony_report(sense_bt, report(78u, 0x11u, 3u, 10u, 7u), pad));
    CHECK(!parse_sony_report(shock_bt, report(78u, 0x31u, 2u, 6u, 9u), pad));
    // One byte less than the controls need.
    const auto whole = report(64u, 0x01u, 1u, 5u, 8u);
    CHECK(!parse_sony_report(sense_usb, std::span(whole).first(10u), pad));
    CHECK(pad == before);
    CHECK(parse_sony_report(sense_usb, std::span(whole).first(11u), pad));
}

void test_adaptor()
{
    auto bytes = report(64u, 0x01u, 1u, 8u, 5u);
    check_controls(shock_dongle, bytes);
    CHECK(!sony_adaptor_is_empty(bytes));
    bytes[31] = 0x04u; // no controller on it
    CHECK(sony_adaptor_is_empty(bytes));
    CHECK(!sony_adaptor_is_empty(std::span(bytes).first(31u)));
    CHECK(!sony_adaptor_is_empty({}));
    SonyPadState pad{};
    pad.connected = true;
    CHECK(parse_sony_report(shock_dongle, bytes, pad));
    CHECK(pad == SonyPadState{});
    check_controls(shock_usb, bytes); // the byte says something else on a controller
}

void test_devices()
{
    SonyPadDevice device{};
    CHECK(sony_pad_device(0x054Cu, 0x0CE6u, device) && device.model == SonyPadModel::dualsense);
    CHECK(sony_pad_device(0x054Cu, 0x0DF2u, device) && device.model == SonyPadModel::dualsense);
    CHECK(sony_pad_device(0x054Cu, 0x05C4u, device) && device.model == SonyPadModel::dualshock4);
    CHECK(sony_pad_device(0x054Cu, 0x09CCu, device) && !device.dongle);
    CHECK(sony_pad_device(0x054Cu, 0x0BA0u, device) && device.dongle);
    CHECK(!sony_pad_device(0x054Cu, 0x0268u, device)); // DualShock 3: other reports
    CHECK(!sony_pad_device(0x045Eu, 0x0CE6u, device));
}

// The thread that looks for a device starts, ends when told to, and starts again.
void test_reader()
{
    for (int i = 0; i < 3; ++i) {
        SonyPadState pad{};
        const bool there = read_sony_pad(pad);
        CHECK(there == pad.connected);
        release_sony_pad();
    }
    SonyPadState given{};
    given.connected = true;
    given.buttons = 0x0001u;
    set_sony_pad_for_tests(&given);
    SonyPadState pad{};
    CHECK(read_sony_pad(pad) && pad == given);
    set_sony_pad_for_tests(nullptr);
    release_sony_pad();
}

} // namespace

int main()
{
    test_layouts();
    test_buttons();
    test_rest();
    test_refusals();
    test_adaptor();
    test_devices();
    test_reader();
    if (g_failures != 0)
        std::fprintf(stderr, "%d failure(s)\n", g_failures);
    return g_failures == 0 ? 0 : 1;
}
