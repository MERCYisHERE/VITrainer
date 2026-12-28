// When a shop asking for a vehicle's parts becomes an event.
#include <vise/vehicle_shop_event.hpp>

#include <cstdint>
#include <cstdio>

using namespace vise::core;

namespace {

int g_failures = 0;

void check(bool condition, const char* expr, int line)
{
    if (!condition) {
        std::fprintf(stderr, "FAIL [line %d]: %s\n", line, expr);
        ++g_failures;
    }
}
#define CHECK(expr) check((expr), #expr, __LINE__)

constexpr uint32_t emerus = 0xFC517ACCu;

void a_visit_is_an_event_a_second_at_most()
{
    const uint8_t hypercars[6] = {0x04u, 0u, 0u, 0u, 0u, 0u};
    const uint8_t two_types[6] = {0x01u, 0u, 0u, 0u, 0u, 0x80u};
    const uint8_t no_shop[6] = {};

    VehicleShopVisits visits;
    CHECK(visits.take(5000u).empty());
    visits.note(emerus, no_shop);
    visits.note(0u, hypercars);
    CHECK(visits.take(5000u).empty());

    // A shop asks for a list for each slot: one event.
    for (int i = 0; i < 88; ++i)
        visits.note(emerus, hypercars);
    CHECK(visits.take(5000u) == "{\"vehicle\":4233198284,\"shop_types\":[2]}");
    CHECK(visits.take(9000u).empty());

    // Those asked for too soon after it wait, and the latest counts.
    visits.note(emerus, hypercars);
    CHECK(!visits.take(9000u).empty());
    visits.note(emerus, hypercars);
    visits.note(1u, two_types);
    CHECK(visits.take(9999u).empty());
    CHECK(visits.take(10000u) == "{\"vehicle\":1,\"shop_types\":[0,47]}");

    // Those asked for while nobody wants the event are not sent later.
    visits.note(emerus, hypercars);
    CHECK(visits.take(20000u, false).empty());
    CHECK(visits.take(20001u, true).empty());
    visits.note(emerus, hypercars);
    CHECK(!visits.take(20002u, true).empty());
}

} // namespace

int main()
{
    a_visit_is_an_event_a_second_at_most();
    if (g_failures == 0)
        std::puts("vehicle shop event: ok");
    return g_failures == 0 ? 0 : 1;
}
