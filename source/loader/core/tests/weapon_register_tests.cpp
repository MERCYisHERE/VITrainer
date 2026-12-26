#include <vise/weapon_register.hpp>

#include <array>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <memory>
#include <string>
#include <vector>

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

constexpr uint32_t kTemplateWeapon = 0x28950C71u; // weapon_melee_machete
constexpr uint32_t kTemplateSpec = 0xED6E6008u;   // weaponspec_melee_machete_default
constexpr uint32_t kOtherWeapon = 0x10000001u;
constexpr uint32_t kOtherSpec = 0x10000002u;
constexpr uint32_t kNewWeapon = 0x50000001u;
constexpr uint32_t kNewSpec = 0x60000001u;
constexpr uint32_t kLabelText = 0x12345678u;

using vise::core::WeaponCatalogHeader;
using vise::core::WeaponInfoRecord;
using vise::core::WeaponItemHookRequest;
using vise::core::WeaponItemHookResult;
using vise::core::WeaponRegisterRequest;
using vise::core::WeaponRegistry;
using vise::core::WeaponTablesView;

uint32_t read_u32(const void* p, size_t off)
{
    uint32_t v = 0;
    std::memcpy(&v, static_cast<const uint8_t*>(p) + off, sizeof(v));
    return v;
}

uint64_t read_u64(const void* p, size_t off)
{
    uint64_t v = 0;
    std::memcpy(&v, static_cast<const uint8_t*>(p) + off, sizeof(v));
    return v;
}

void write_u32(void* p, size_t off, uint32_t v)
{
    std::memcpy(static_cast<uint8_t*>(p) + off, &v, sizeof(v));
}

void write_u64(void* p, size_t off, uint64_t v)
{
    std::memcpy(static_cast<uint8_t*>(p) + off, &v, sizeof(v));
}

void write_u8(void* p, size_t off, uint8_t v)
{
    static_cast<uint8_t*>(p)[off] = v;
}

void write_ptr(void* p, size_t off, const void* pointer)
{
    write_u64(p, off, static_cast<uint64_t>(reinterpret_cast<uintptr_t>(pointer)));
}

struct World {
    static constexpr size_t kArenaSize = 1u << 20;
    std::unique_ptr<uint8_t[]> arena{new uint8_t[kArenaSize]};
    size_t cursor = 0x100;
    size_t used_before_register = 0;
    WeaponCatalogHeader weapon_header{};
    WeaponCatalogHeader spec_header{};
    uint8_t* weapon_offsets = nullptr;
    uint8_t* spec_offsets = nullptr;
    uint8_t* template_weapon = nullptr;
    uint8_t* other_weapon = nullptr;
    uint8_t* template_spec = nullptr;
    uint8_t* other_spec = nullptr;
    uint8_t* template_info = nullptr;
    uint8_t* other_info = nullptr;

    void* alloc_arena(size_t size)
    {
        const size_t aligned = (cursor + 15u) & ~size_t(15u);
        if (aligned + size > kArenaSize)
            return nullptr;
        void* p = arena.get() + aligned;
        cursor = aligned + size;
        std::memset(p, 0, size);
        return p;
    }

    static void* bump_alloc(void* user, size_t size) noexcept
    {
        return static_cast<World*>(user)->alloc_arena(size);
    }

    void build()
    {
        std::memset(arena.get(), 0, kArenaSize);
        cursor = 0x100;
        template_info = static_cast<uint8_t*>(alloc_arena(0x200));
        other_info = static_cast<uint8_t*>(alloc_arena(0x200));
        template_weapon = static_cast<uint8_t*>(alloc_arena(vise::core::kWeaponEntrySize));
        other_weapon = static_cast<uint8_t*>(alloc_arena(vise::core::kWeaponEntrySize));
        template_spec = static_cast<uint8_t*>(alloc_arena(vise::core::kWeaponSpecEntrySize));
        other_spec = static_cast<uint8_t*>(alloc_arena(vise::core::kWeaponSpecEntrySize));

        std::memset(template_weapon, 0x5A, vise::core::kWeaponEntrySize);
        std::memset(other_weapon, 0x5A, vise::core::kWeaponEntrySize);
        std::memset(template_spec, 0x5A, vise::core::kWeaponSpecEntrySize);
        std::memset(other_spec, 0x5A, vise::core::kWeaponSpecEntrySize);

        auto setup_weapon = [&](uint8_t* entry, uint32_t key, uint8_t* info) {
            write_u32(entry, vise::core::kWeaponEntryKey, key);
            write_u8(entry, vise::core::kWeaponEntryValid, 1u);
            write_u8(entry, vise::core::kWeaponEntryNeedsBuild, 0u);
            write_ptr(entry, vise::core::kWeaponEntryInfo, info);
        };
        auto setup_spec = [&](uint8_t* entry, uint32_t key, uint8_t* base) {
            write_u32(entry, vise::core::kWeaponEntryKey, key);
            write_u8(entry, vise::core::kWeaponEntryValid, 1u);
            write_u8(entry, vise::core::kWeaponEntryNeedsBuild, 0u);
            write_ptr(entry, vise::core::kWeaponEntryInfo, base);
            write_ptr(entry, 0x10u, template_info);
        };
        setup_weapon(other_weapon, kOtherWeapon, other_info);
        setup_weapon(template_weapon, kTemplateWeapon, template_info);
        setup_spec(other_spec, kOtherSpec, other_weapon);
        setup_spec(template_spec, kTemplateSpec, template_weapon);

        weapon_offsets = static_cast<uint8_t*>(alloc_arena(2u * sizeof(uint32_t)));
        spec_offsets = static_cast<uint8_t*>(alloc_arena(2u * sizeof(uint32_t)));
        const auto weapon_base = reinterpret_cast<uintptr_t>(arena.get());
        write_u32(weapon_offsets, 0u, static_cast<uint32_t>(reinterpret_cast<uintptr_t>(other_weapon) - weapon_base));
        write_u32(weapon_offsets, 4u, static_cast<uint32_t>(reinterpret_cast<uintptr_t>(template_weapon) - weapon_base));
        write_u32(spec_offsets, 0u, static_cast<uint32_t>(reinterpret_cast<uintptr_t>(other_spec) - weapon_base));
        write_u32(spec_offsets, 4u, static_cast<uint32_t>(reinterpret_cast<uintptr_t>(template_spec) - weapon_base));

        weapon_header = WeaponCatalogHeader{};
        weapon_header.vtable = 0x1111u;
        weapon_header.tag = 0xE3F5F1A0u;
        weapon_header.capacity = 8u;
        weapon_header.count = 2u;
        weapon_header.offsets = reinterpret_cast<uint64_t>(weapon_offsets);
        weapon_header.sorted = 1u;
        weapon_header.dirty = 0u;
        weapon_header.needs_sort = 0u;
        spec_header = WeaponCatalogHeader{};
        spec_header.vtable = 0x2222u;
        spec_header.tag = 0x664A1360u;
        spec_header.capacity = 8u;
        spec_header.count = 2u;
        spec_header.offsets = reinterpret_cast<uint64_t>(spec_offsets);
        spec_header.sorted = 1u;
        spec_header.dirty = 0u;
        spec_header.needs_sort = 0u;
        used_before_register = cursor;
    }
};

struct HookState {
    int calls = 1; // 0 to skip hook
    vise_status_t status = VISE_OK;
    uint32_t item_hash = 0;
    uint32_t template_item_hash = 2520u;
    uint64_t icon_key = 0;
    uint64_t template_icon_key = 0;
    char label[256]{};
    char icon_name[256]{};
    uint32_t label_text = kLabelText;
    uint32_t icon_swapped = 3;
    uint32_t label_served = 1;
};

void copy_cstr(char* out, size_t cap, const char* text)
{
    if (!text) {
        out[0] = '\0';
        return;
    }
    size_t i = 0;
    for (; i + 1u < cap && text[i] != '\0'; ++i)
        out[i] = text[i];
    out[i] = '\0';
}

vise_status_t test_hook(void* user, const WeaponItemHookRequest& request,
                        WeaponItemHookResult& result) noexcept
{
    auto& state = *static_cast<HookState*>(user);
    if (state.calls > 0)
        ++state.calls;
    state.item_hash = request.item_hash;
    state.template_item_hash = request.template_item_hash;
    state.icon_key = request.icon_key;
    state.template_icon_key = request.template_icon_key;
    copy_cstr(state.label, sizeof(state.label), request.label);
    copy_cstr(state.icon_name, sizeof(state.icon_name), request.icon_name);
    result.label_text = state.label_text;
    result.icon_swapped = state.icon_swapped;
    result.label_served = state.label_served;
    return state.status;
}

WeaponTablesView view_of(World& world, HookState* hook)
{
    WeaponTablesView view{};
    view.db_base = world.arena.get();
    view.weapon_header = &world.weapon_header;
    view.spec_header = &world.spec_header;
    view.alloc = &World::bump_alloc;
    view.alloc_user = &world;
    view.item_hook = hook ? &test_hook : nullptr;
    view.item_user = hook;
    return view;
}

WeaponRegisterRequest basic_request()
{
    WeaponRegisterRequest request{};
    request.weapon_hash = kNewWeapon;
    request.spec_hash = kNewSpec;
    request.template_hash = kTemplateSpec;
    request.label = "Katana";
    request.icon_name = "weaponspec_melee_katana_default";
    request.template_icon_name = "weaponspec_melee_machete_default";
    return request;
}

uint8_t* find_entry_by_key(const World& world, const WeaponCatalogHeader& header, uint32_t key)
{
    const auto* offsets = reinterpret_cast<const uint32_t*>(static_cast<uintptr_t>(header.offsets));
    for (uint32_t i = 0; i < header.count; ++i) {
        const uint32_t offset = read_u32(offsets + i, 0u);
        uint8_t* entry = world.arena.get() + offset;
        if (read_u32(entry, vise::core::kWeaponEntryKey) == key)
            return entry;
    }
    return nullptr;
}

std::vector<uint32_t> keys_of(const World& world, const WeaponCatalogHeader& header, size_t entry_size)
{
    std::vector<uint32_t> keys;
    (void)entry_size;
    const auto* offsets = reinterpret_cast<const uint32_t*>(static_cast<uintptr_t>(header.offsets));
    for (uint32_t i = 0; i < header.count; ++i)
        keys.push_back(read_u32(world.arena.get() + read_u32(offsets + i, 0u),
                                vise::core::kWeaponEntryKey));
    return keys;
}

void test_mm3_and_replace()
{
    CHECK(vise::core::weapon_mm3_64("weaponspec_melee_machete_default") == 0x35033DB14F5A016Eu);
    CHECK(vise::core::weapon_mm3_64("GRID_SML_L_WPN_melee_machete") == 0xF2C2DCC9AD9F7330u);
    CHECK(vise::core::weapon_mm3_64("WEAPONSPEC_MELEE_MACHETE_DEFAULT") ==
          vise::core::weapon_mm3_64("weaponspec_melee_machete_default"));
    CHECK(vise::core::weapon_mm3_64("a\\b") == vise::core::weapon_mm3_64("a/b"));
    CHECK(vise::core::weapon_mm3_64("") == 0u);
    CHECK(vise::core::weapon_mm3_64(nullptr) == 0u);

    uint8_t records[0x18 * 2]{};
    const uint64_t stock = 0x1122334455667788ull;
    write_u64(records, 0x00u, stock);
    write_u64(records, 0x10u, stock);
    write_u64(records, 0x18u + 0x08u, 0xAABBCCDDEEFF0011ull);
    CHECK(vise::core::weapon_replace_u64(records, sizeof(records), stock, 0x9999u) == 2u);
    CHECK(read_u64(records, 0x00u) == 0x9999u);
    CHECK(read_u64(records, 0x10u) == 0x9999u);
    CHECK(read_u64(records, 0x18u + 0x08u) == 0xAABBCCDDEEFF0011ull);
    CHECK(vise::core::weapon_replace_u64(records, sizeof(records), 0u, 1u) == 0u);
    CHECK(vise::core::weapon_replace_u64(nullptr, 16u, 1u, 2u) == 0u);
}

void test_register_clones_both_catalogs()
{
    World world;
    world.build();
    std::vector<uint8_t> stock(world.arena.get(), world.arena.get() + world.used_before_register);
    const uint8_t* stock_template_weapon = world.template_weapon;
    const uint8_t* stock_template_spec = world.template_spec;

    HookState hook{};
    WeaponRegistry registry;
    WeaponTablesView view = view_of(world, &hook);
    WeaponInfoRecord out{};
    CHECK(registry.register_weapon(view, basic_request(), out) == VISE_OK);
    CHECK(registry.registered_count() == 1u);
    CHECK(registry.is_registered(kNewWeapon));
    CHECK(registry.is_registered(kNewSpec));
    CHECK(!registry.is_registered(123u));

    // Hook saw the new item hashes and both icon keys.
    CHECK(hook.calls == 2);
    CHECK(hook.item_hash == kNewSpec);
    CHECK(hook.template_item_hash == kTemplateSpec);
    CHECK(std::strcmp(hook.label, "Katana") == 0);
    CHECK(std::strcmp(hook.icon_name, "weaponspec_melee_katana_default") == 0);
    CHECK(hook.icon_key == vise::core::weapon_mm3_64("weaponspec_melee_katana_default"));
    CHECK(hook.template_icon_key == vise::core::weapon_mm3_64("weaponspec_melee_machete_default"));

    CHECK(out.weapon_hash == kNewWeapon);
    CHECK(out.spec_hash == kNewSpec);
    CHECK(out.template_weapon_hash == kTemplateWeapon);
    CHECK(out.template_spec_hash == kTemplateSpec);
    CHECK(out.label_text == kLabelText);
    CHECK(out.icon_key == hook.icon_key);
    CHECK(out.template_icon_key == hook.template_icon_key);
    CHECK(out.icon_swapped == 3u);
    CHECK(out.droppable == 1u);
    CHECK(out.label != nullptr && std::strcmp(out.label, "Katana") == 0);
    CHECK(out.icon_name != nullptr && std::strcmp(out.icon_name, "weaponspec_melee_katana_default") == 0);

    // Headers grew and stay sorted by key.
    CHECK(world.weapon_header.count == 3u);
    CHECK(world.weapon_header.capacity == 3u);
    CHECK(world.spec_header.count == 3u);
    CHECK(world.spec_header.capacity == 3u);
    const auto weapon_keys = keys_of(world, world.weapon_header, vise::core::kWeaponEntrySize);
    const auto spec_keys = keys_of(world, world.spec_header, vise::core::kWeaponSpecEntrySize);
    CHECK(weapon_keys.size() == 3u);
    CHECK(weapon_keys[0] == kOtherWeapon && weapon_keys[1] == kTemplateWeapon && weapon_keys[2] == kNewWeapon);
    CHECK(spec_keys[0] == kOtherSpec && spec_keys[1] == kNewSpec && spec_keys[2] == kTemplateSpec);

    // New rows copy the template and rewrite only their identity.
    uint8_t* new_weapon = find_entry_by_key(world, world.weapon_header, kNewWeapon);
    uint8_t* new_spec = find_entry_by_key(world, world.spec_header, kNewSpec);
    CHECK(new_weapon != nullptr && new_spec != nullptr);
    CHECK(new_weapon != stock_template_weapon && new_spec != stock_template_spec);
    uint8_t expected_weapon[vise::core::kWeaponEntrySize];
    std::memcpy(expected_weapon, stock_template_weapon, sizeof(expected_weapon));
    write_u32(expected_weapon, vise::core::kWeaponEntryKey, kNewWeapon);
    write_u8(expected_weapon, vise::core::kWeaponEntryValid, 1u);
    write_u8(expected_weapon, vise::core::kWeaponEntryNeedsBuild, 0u);
    CHECK(std::memcmp(new_weapon, expected_weapon, sizeof(expected_weapon)) == 0);
    uint8_t expected_spec[vise::core::kWeaponSpecEntrySize];
    std::memcpy(expected_spec, stock_template_spec, sizeof(expected_spec));
    write_u32(expected_spec, vise::core::kWeaponEntryKey, kNewSpec);
    write_u8(expected_spec, vise::core::kWeaponEntryValid, 1u);
    write_u8(expected_spec, vise::core::kWeaponEntryNeedsBuild, 0u);
    write_ptr(expected_spec, vise::core::kWeaponEntryInfo, new_weapon);
    CHECK(std::memcmp(new_spec, expected_spec, sizeof(expected_spec)) == 0);
    // The new spec's base row is the new weapon row, not the template.
    CHECK(reinterpret_cast<uint8_t*>(static_cast<uintptr_t>(
              read_u64(new_spec, vise::core::kWeaponEntryInfo))) == new_weapon);
    // The new weapon shares only the read-only info object.
    CHECK(reinterpret_cast<uint8_t*>(static_cast<uintptr_t>(
              read_u64(new_weapon, vise::core::kWeaponEntryInfo))) == world.template_info);

    // Stock rows and both original offset arrays are untouched.
    CHECK(std::memcmp(world.arena.get(), stock.data(), stock.size()) == 0);

    // Same request again is idempotent and does not publish new rows.
    WeaponInfoRecord again{};
    CHECK(registry.register_weapon(view, basic_request(), again) == VISE_OK);
    CHECK(again.weapon_hash == kNewWeapon && again.spec_hash == kNewSpec);
    CHECK(registry.registered_count() == 1u);
    CHECK(world.weapon_header.count == 3u);

    // Changing identity for an existing weapon or spec is refused.
    WeaponRegisterRequest conflict = basic_request();
    conflict.spec_hash = 0x60000002u;
    conflict.label = "Other";
    conflict.weapon_hash = kNewWeapon;
    conflict.template_hash = kTemplateSpec;
    WeaponInfoRecord ignored{};
    CHECK(registry.register_weapon(view, conflict, ignored) == VISE_ERR_ALREADY_REGISTERED);
    WeaponRegisterRequest stock_collision = basic_request();
    stock_collision.weapon_hash = kTemplateWeapon;
    CHECK(registry.register_weapon(view, stock_collision, ignored) == VISE_ERR_ALREADY_REGISTERED);
    WeaponRegisterRequest spec_collision = basic_request();
    spec_collision.spec_hash = kTemplateSpec;
    CHECK(registry.register_weapon(view, spec_collision, ignored) == VISE_ERR_ALREADY_REGISTERED);

    registry.release();
    CHECK(world.weapon_header.count == 2u);
    CHECK(world.weapon_header.capacity == 8u);
    CHECK(world.weapon_header.offsets == reinterpret_cast<uint64_t>(world.weapon_offsets));
    CHECK(world.spec_header.count == 2u);
    CHECK(world.spec_header.capacity == 8u);
    CHECK(world.spec_header.offsets == reinterpret_cast<uint64_t>(world.spec_offsets));
    CHECK(registry.registered_count() == 0u);
    CHECK(std::memcmp(world.arena.get(), stock.data(), stock.size()) == 0);
}

void test_template_weapon_and_declared_spec()
{
    World world;
    world.build();
    HookState hook{};
    WeaponRegistry registry;
    WeaponTablesView view = view_of(world, &hook);
    WeaponInfoRecord out{};
    WeaponRegisterRequest request{};
    request.weapon_hash = 0x50000010u;
    request.spec_hash = 0x60000010u;
    request.template_hash = kTemplateWeapon;
    CHECK(registry.register_weapon(view, request, out) == VISE_OK);
    CHECK(out.template_weapon_hash == kTemplateWeapon);
    CHECK(out.template_spec_hash == kTemplateSpec);
    CHECK(out.label == nullptr);
    CHECK(out.icon_key == 0u);
    CHECK(hook.label[0] == '\0');

    // Explicit template_spec_hash works when the template weapon has variants.
    WeaponRegisterRequest explicit_spec{};
    explicit_spec.weapon_hash = 0x50000011u;
    explicit_spec.spec_hash = 0x60000011u;
    explicit_spec.template_hash = kTemplateWeapon;
    explicit_spec.template_spec_hash = kTemplateSpec;
    CHECK(registry.register_weapon(view, explicit_spec, out) == VISE_OK);
    CHECK(out.template_spec_hash == kTemplateSpec);
    CHECK(world.weapon_header.count == 4u);
    const auto keys = keys_of(world, world.weapon_header, vise::core::kWeaponEntrySize);
    for (size_t i = 1; i < keys.size(); ++i)
        CHECK(keys[i - 1u] < keys[i]);
}

void test_rejections_and_rollback()
{
    World world;
    world.build();
    std::vector<uint8_t> stock(world.arena.get(), world.arena.get() + world.used_before_register);
    HookState hook{};
    WeaponRegistry registry;
    WeaponTablesView view = view_of(world, &hook);
    WeaponInfoRecord out{};

    WeaponRegisterRequest bad = basic_request();
    bad.weapon_hash = 0u;
    CHECK(registry.register_weapon(view, bad, out) == VISE_ERR_INVALID_ARG);
    bad = basic_request();
    bad.flags = 1u;
    CHECK(registry.register_weapon(view, bad, out) == VISE_ERR_INVALID_ARG);
    bad = basic_request();
    bad.label = "bad\nlabel";
    CHECK(registry.register_weapon(view, bad, out) == VISE_ERR_INVALID_ARG);
    bad = basic_request();
    bad.template_hash = 0xDEADBEEFu;
    CHECK(registry.register_weapon(view, bad, out) == VISE_ERR_NOT_FOUND);
    bad = basic_request();
    bad.template_spec_hash = 0xDEADBEEFu;
    CHECK(registry.register_weapon(view, bad, out) == VISE_ERR_NOT_FOUND);
    CHECK(world.weapon_header.count == 2u && world.spec_header.count == 2u);

    // A failing item hook rolls both catalog headers back.
    hook.status = VISE_ERR_UNAVAILABLE;
    CHECK(registry.register_weapon(view, basic_request(), out) == VISE_ERR_UNAVAILABLE);
    CHECK(registry.registered_count() == 0u);
    CHECK(world.weapon_header.count == 2u);
    CHECK(world.spec_header.count == 2u);
    CHECK(world.weapon_header.offsets == reinterpret_cast<uint64_t>(world.weapon_offsets));
    CHECK(world.spec_header.offsets == reinterpret_cast<uint64_t>(world.spec_offsets));
    CHECK(world.weapon_header.capacity == 8u);
    CHECK(world.weapon_header.dirty == 0u);
    CHECK(std::memcmp(world.arena.get(), stock.data(), stock.size()) == 0);
    CHECK(find_entry_by_key(world, world.weapon_header, kNewWeapon) == nullptr);
    CHECK(find_entry_by_key(world, world.spec_header, kNewSpec) == nullptr);

    // Retry after the hook recovers succeeds.
    hook.status = VISE_OK;
    CHECK(registry.register_weapon(view, basic_request(), out) == VISE_OK);
    CHECK(world.weapon_header.count == 3u);
    registry.release();
    CHECK(world.weapon_header.count == 2u);
}

void test_custom_cap_and_list()
{
    World world;
    world.build();
    HookState hook{};
    WeaponRegistry registry;
    WeaponTablesView view = view_of(world, &hook);
    WeaponInfoRecord out{};
    for (uint32_t i = 0; i < vise::core::kWeaponMaxCustom; ++i) {
        WeaponRegisterRequest request{};
        request.weapon_hash = 0x70000000u + i;
        request.spec_hash = 0x71000000u + i;
        request.template_hash = kTemplateSpec;
        request.label = "Custom";
        CHECK(registry.register_weapon(view, request, out) == VISE_OK);
    }
    CHECK(registry.registered_count() == vise::core::kWeaponMaxCustom);
    WeaponRegisterRequest extra{};
    extra.weapon_hash = 0x7FFFFFF0u;
    extra.spec_hash = 0x7FFFFFF1u;
    extra.template_hash = kTemplateSpec;
    CHECK(registry.register_weapon(view, extra, out) == VISE_ERR_OUT_OF_MEMORY);
    CHECK(world.weapon_header.count == 2u + vise::core::kWeaponMaxCustom);

    std::array<WeaponInfoRecord, vise::core::kWeaponMaxCustom> rows{};
    uint32_t count = 0u;
    CHECK(registry.list_registered(rows.data(), static_cast<uint32_t>(rows.size()), &count) == VISE_OK);
    CHECK(count == vise::core::kWeaponMaxCustom);
    CHECK(rows[0].weapon_hash == 0x70000000u);
    CHECK(rows[0].label != nullptr && std::strcmp(rows[0].label, "Custom") == 0);
    count = 7u;
    CHECK(registry.list_registered(nullptr, 0u, &count) == VISE_OK);
    CHECK(count == 0u);
    CHECK(registry.list_registered(nullptr, 2u, &count) == VISE_ERR_INVALID_ARG);
    CHECK(registry.list_registered(rows.data(), 2u, nullptr) == VISE_ERR_INVALID_ARG);

    registry.release();
    CHECK(world.weapon_header.count == 2u);
    CHECK(world.weapon_header.offsets == reinterpret_cast<uint64_t>(world.weapon_offsets));
    CHECK(world.spec_header.count == 2u);
}

} // namespace

int main()
{
    test_mm3_and_replace();
    test_register_clones_both_catalogs();
    test_template_weapon_and_declared_spec();
    test_rejections_and_rollback();
    test_custom_cap_and_list();
    if (g_failures != 0) {
        std::fprintf(stderr, "%d weapon register failure(s)\n", g_failures);
        return 1;
    }
    std::printf("weapon register tests passed\n");
    return 0;
}
