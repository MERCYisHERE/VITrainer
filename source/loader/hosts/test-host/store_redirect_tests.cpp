#include <vise/store_redirect.hpp>

#include <cstdio>

namespace {

using namespace vise::core;

int failures = 0;

void check(bool ok, const char* what)
{
    if (!ok) {
        ++failures;
        std::fprintf(stderr, "FAIL: %s\n", what);
    }
}

} // namespace

int main()
{
    constexpr uint32_t hats = 0xE74A1D30u;
    constexpr uint32_t shirts = 0x5E35092Au;

    check(store_rack_usable(0u, 0u), "a rack without a category is used when none was asked for");
    check(store_rack_usable(hats, 0u), "a rack with a category is used when none was asked for");
    check(store_rack_usable(hats, hats), "the asked category is used");
    check(!store_rack_usable(shirts, hats), "another category is not used");
    check(!store_rack_usable(0u, hats), "a rack without a category is not the asked one");

    StoreListGate gate;
    check(gate.admits(hats) && gate.admits(shirts), "every list answers before a rack is picked");

    gate.narrow(hats);
    check(gate.admits(hats) && !gate.admits(shirts), "only the picked rack's list answers");

    gate.narrow(0u);
    check(gate.admits(shirts), "unknown rack: the first list asked for answers");
    check(!gate.admits(hats), "unknown rack: later lists do not");
    check(gate.admits(shirts), "unknown rack: the first list keeps answering");

    gate.open_all();
    check(gate.admits(hats) && gate.admits(shirts), "a new redirect starts with every list");

    gate.narrow(0u);
    gate.open_all();
    check(gate.admits(hats) && gate.admits(shirts), "a new redirect drops a pending first list");

    // the heading asks without choosing the list
    gate.open_all();
    gate.narrow(0u);
    check(gate.covers(hats) && gate.covers(shirts), "unknown rack: any redirected list may be the heading");
    check(gate.admits(shirts), "asking for the heading does not pick the list");
    check(gate.covers(shirts) && !gate.covers(hats), "then only the open list is");

    if (failures == 0)
        std::puts("store redirect: ok");
    return failures == 0 ? 0 : 1;
}
