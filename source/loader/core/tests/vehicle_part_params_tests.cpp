#include <vise/vehicle_part_params.hpp>

#include <array>
#include <bit>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <limits>
#include <map>
#include <vector>

namespace {

int g_failures = 0;

#define CHECK(expr)                                                                                \
    do {                                                                                           \
        if (!(expr)) {                                                                             \
            std::fprintf(stderr, "FAIL %s:%d: %s\n", __FILE__, __LINE__, #expr);                   \
            ++g_failures;                                                                          \
        }                                                                                          \
    } while (0)

struct FakeBox {
    uintptr_t type_obj = 0u;
    uint64_t payload = 0u;
};

struct alignas(8) FakeParamNode {
    uint32_t key = 0u;
    uint32_t pad0 = 0u;
    uint32_t desc_pad = 0u;
    uint32_t desc_tag_word = 0u;
    uint64_t desc_rest[4]{};
    uintptr_t next = 0u;
};
static_assert(offsetof(FakeParamNode, key) == vise::core::vehicle_param_node_key_offset);
static_assert(offsetof(FakeParamNode, desc_tag_word) ==
              vise::core::vehicle_param_node_descriptor_offset +
                  vise::core::vehicle_param_descriptor_tag_offset);
static_assert(offsetof(FakeParamNode, next) == vise::core::vehicle_param_node_next_offset);

struct alignas(8) FakePartRecord {
    const uint32_t* key_ptr = nullptr;
    uint64_t reserved[3]{};
};
static_assert(sizeof(FakePartRecord) == vise::core::vehicle_archetype_part_stride);

struct alignas(8) FakeArchetype {
    uint8_t pad[0x14C]{};
    uint32_t part_count = 0u;
    uintptr_t part_array = 0u;
};
static_assert(offsetof(FakeArchetype, part_count) == vise::core::vehicle_archetype_part_count_offset);
static_assert(offsetof(FakeArchetype, part_array) == vise::core::vehicle_archetype_part_array_offset);

struct FakeVehicleWorld {
    uint64_t valid_veh_lo = 0x1111222233334444ull;
    uint64_t valid_veh_hi = 0x5555666677778888ull;

    uint32_t part_ids[3] = {0x10101010u, 0x20202020u, 0x30303030u};
    FakePartRecord part_records[3]{};
    FakeArchetype archetype{};
    uint64_t fake_vehicle_obj = 0xCAFEBABEull;

    uintptr_t type_bool = 0x10000100u;
    uintptr_t type_f32 = 0x10000200u;
    uintptr_t type_int = 0x10000300u;

    FakeParamNode nodes[4]{};
    uintptr_t bucket_storage[4]{};
    uintptr_t buckets_ptr = 0u;
    uint32_t bucket_count = 4u;

    std::map<uint64_t, float> f32_values;
    std::map<uint64_t, int32_t> i32_values;
    std::map<uint64_t, uint8_t> bool_values;
    std::vector<FakeBox> allocated_boxes;
    int reset_calls = 0;

    static uint64_t make_key(uint32_t part, uint32_t param) noexcept
    {
        return (static_cast<uint64_t>(part) << 32u) | param;
    }

    void init()
    {
        for (int i = 0; i < 3; ++i)
            part_records[i].key_ptr = &part_ids[i];
        archetype.part_count = 3u;
        archetype.part_array = reinterpret_cast<uintptr_t>(part_records);

        // 0xA001 -> f32 (tag 2), 0xA005 -> collides with 0xA001 in bucket 1 -> i32 (tag 4),
        // 0xA002 -> bool (tag 1), 0xA003 -> u32 (tag 3).
        nodes[0].key = 0xA001u;
        nodes[0].desc_tag_word = 0x99000002u;
        nodes[0].next = reinterpret_cast<uintptr_t>(&nodes[1]);

        nodes[1].key = 0xA005u;
        nodes[1].desc_tag_word = 0x88000004u;
        nodes[1].next = 0u;

        nodes[2].key = 0xA002u;
        nodes[2].desc_tag_word = 0x77000001u;
        nodes[2].next = 0u;

        nodes[3].key = 0xA003u;
        nodes[3].desc_tag_word = 0x66000003u;
        nodes[3].next = 0u;

        bucket_storage[0xA001u % 4u] = reinterpret_cast<uintptr_t>(&nodes[0]);
        bucket_storage[0xA002u % 4u] = reinterpret_cast<uintptr_t>(&nodes[2]);
        bucket_storage[0xA003u % 4u] = reinterpret_cast<uintptr_t>(&nodes[3]);
        buckets_ptr = reinterpret_cast<uintptr_t>(bucket_storage);

        f32_values[make_key(0x10101010u, 0xA001u)] = 0.25f;
        i32_values[make_key(0x10101010u, 0xA005u)] = -7;
        i32_values[make_key(0x20202020u, 0xA003u)] = 42;
        bool_values[make_key(0x20202020u, 0xA002u)] = 1u;
        allocated_boxes.reserve(32u);
    }

    bool matches_vehicle(uint64_t lo, uint64_t hi) const noexcept
    {
        return lo == valid_veh_lo && hi == valid_veh_hi;
    }
};

FakeVehicleWorld* g_world = nullptr;

bool mock_read(uintptr_t addr, void* dst, std::size_t size) noexcept
{
    if (addr < 0x10000u || !dst || size == 0u)
        return false;
    std::memcpy(dst, reinterpret_cast<const void*>(addr), size);
    return true;
}

bool mock_write(uintptr_t addr, const void* src, std::size_t size) noexcept
{
    if (addr < 0x10000u || !src || size == 0u)
        return false;
    std::memcpy(reinterpret_cast<void*>(addr), src, size);
    return true;
}

uintptr_t mock_resolve_vehicle(const uint64_t* guid)
{
    if (!g_world || !guid)
        return 0u;
    if (g_world->matches_vehicle(guid[0], guid[1]))
        return reinterpret_cast<uintptr_t>(&g_world->fake_vehicle_obj);
    return 0u;
}

uintptr_t mock_get_archetype(uintptr_t veh_ptr)
{
    if (!g_world || veh_ptr != reinterpret_cast<uintptr_t>(&g_world->fake_vehicle_obj))
        return 0u;
    return reinterpret_cast<uintptr_t>(&g_world->archetype);
}

vise_status_t fake_game_get_param(void* user, vise::core::NativeCallContext& ctx) noexcept
{
    auto& w = *static_cast<FakeVehicleWorld*>(user);
    ctx.set_return_u64(0u);
    if (ctx.arg_count < 4u || !w.matches_vehicle(ctx.args[0], ctx.args[1]))
        return VISE_OK;
    const uint32_t part = static_cast<uint32_t>(ctx.args[2]);
    const uint32_t param = static_cast<uint32_t>(ctx.args[3]);
    const uint64_t k = FakeVehicleWorld::make_key(part, param);
    if (auto it = w.f32_values.find(k); it != w.f32_values.end()) {
        FakeBox box{w.type_f32, std::bit_cast<uint32_t>(it->second)};
        w.allocated_boxes.push_back(box);
        ctx.set_return_u64(reinterpret_cast<uint64_t>(&w.allocated_boxes.back()));
        return VISE_OK;
    }
    if (auto it = w.i32_values.find(k); it != w.i32_values.end()) {
        FakeBox box{w.type_int, static_cast<uint32_t>(it->second)};
        w.allocated_boxes.push_back(box);
        ctx.set_return_u64(reinterpret_cast<uint64_t>(&w.allocated_boxes.back()));
        return VISE_OK;
    }
    if (auto it = w.bool_values.find(k); it != w.bool_values.end()) {
        FakeBox box{w.type_bool, it->second};
        w.allocated_boxes.push_back(box);
        ctx.set_return_u64(reinterpret_cast<uint64_t>(&w.allocated_boxes.back()));
        return VISE_OK;
    }
    return VISE_OK;
}

vise_status_t fake_game_set_param(void* user, vise::core::NativeCallContext& ctx) noexcept
{
    auto& w = *static_cast<FakeVehicleWorld*>(user);
    ctx.set_return_u64(0u);
    if (ctx.arg_count < 5u || !w.matches_vehicle(ctx.args[0], ctx.args[1]))
        return VISE_OK;
    const uint32_t part = static_cast<uint32_t>(ctx.args[2]);
    const uint32_t param = static_cast<uint32_t>(ctx.args[3]);
    const auto* box = reinterpret_cast<const FakeBox*>(ctx.args[4]);
    if (!box)
        return VISE_OK;
    const uint64_t k = FakeVehicleWorld::make_key(part, param);
    if (box->type_obj == w.type_f32 && w.f32_values.count(k)) {
        w.f32_values[k] = std::bit_cast<float>(static_cast<uint32_t>(box->payload));
        ctx.set_return_u64(1u);
    } else if (box->type_obj == w.type_int && w.i32_values.count(k)) {
        w.i32_values[k] = static_cast<int32_t>(static_cast<uint32_t>(box->payload));
        ctx.set_return_u64(1u);
    } else if (box->type_obj == w.type_bool && w.bool_values.count(k)) {
        w.bool_values[k] = static_cast<uint8_t>(box->payload & 0xFFu);
        ctx.set_return_u64(1u);
    }
    return VISE_OK;
}

vise_status_t fake_game_reset_param(void* user, vise::core::NativeCallContext& ctx) noexcept
{
    auto& w = *static_cast<FakeVehicleWorld*>(user);
    ctx.set_return_u64(0u);
    if (ctx.arg_count < 4u || !w.matches_vehicle(ctx.args[0], ctx.args[1]))
        return VISE_OK;
    const uint32_t part = static_cast<uint32_t>(ctx.args[2]);
    const uint32_t param = static_cast<uint32_t>(ctx.args[3]);
    const uint64_t k = FakeVehicleWorld::make_key(part, param);
    if (w.f32_values.count(k)) {
        w.f32_values[k] = 0.0f;
        ++w.reset_calls;
        ctx.set_return_u64(1u);
    }
    return VISE_OK;
}

bool g_thread_ok = true;
bool mock_thread_ready() noexcept { return g_thread_ok; }

void test_tag_decoder_and_prologue()
{
    using vise::core::VehiclePartParamTag;
    CHECK(vise::core::decode_vehicle_part_param_tag(0x00000001u) == VehiclePartParamTag::boolean);
    CHECK(vise::core::decode_vehicle_part_param_tag(0xABCD0002u) == VehiclePartParamTag::f32);
    CHECK(vise::core::decode_vehicle_part_param_tag(0x12340003u) == VehiclePartParamTag::u32);
    CHECK(vise::core::decode_vehicle_part_param_tag(0xFFFF0004u) == VehiclePartParamTag::i32);
    CHECK(vise::core::decode_vehicle_part_param_tag(0x00000000u) == VehiclePartParamTag::unknown);
    CHECK(vise::core::decode_vehicle_part_param_tag(0x00000005u) == VehiclePartParamTag::unknown);
    CHECK(vise::core::decode_vehicle_part_param_tag(0x0000000Fu) == VehiclePartParamTag::unknown);

    const uint8_t good_sig[] = {0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x76, 0x22, 0x70, 0xFF, 0x48, 0x85};
    uint8_t bad_sig[12]{};
    CHECK(vise::core::vehicle_resolve_prologue_matches(good_sig, sizeof(good_sig)));
    CHECK(!vise::core::vehicle_resolve_prologue_matches(bad_sig, sizeof(bad_sig)));
    CHECK(!vise::core::vehicle_resolve_prologue_matches(good_sig, 4u));
}

void test_introspection_and_typed_round_trips()
{
    FakeVehicleWorld world{};
    world.init();
    g_world = &world;

    vise::core::NativeRegistry registry;
    CHECK(registry.register_native(vise::core::vehicle_part_param_get_hash, &fake_game_get_param,
                                   &world, "VEHICLE::_GET_VEHICLE_PART_PARAMETER") == VISE_OK);
    CHECK(registry.register_native(vise::core::vehicle_part_param_set_hash, &fake_game_set_param,
                                   &world, "VEHICLE::_SET_VEHICLE_PART_PARAMETER") == VISE_OK);
    CHECK(registry.register_native(vise::core::vehicle_part_param_default_hash, &fake_game_reset_param,
                                   &world, "VEHICLE::_SET_VEHICLE_PARAMETER_TO_DEFAULT") == VISE_OK);

    vise::core::VehiclePartParamsNative state{};
    state.natives = &registry;
    state.thread_ready = &mock_thread_ready;
    state.resolve_vehicle = &mock_resolve_vehicle;
    state.get_archetype = &mock_get_archetype;
    state.param_map_buckets_addr = reinterpret_cast<uintptr_t>(&world.buckets_ptr);
    state.param_map_count_addr = reinterpret_cast<uintptr_t>(&world.bucket_count);
    state.type_obj_bool_addr = reinterpret_cast<uintptr_t>(&world.type_bool);
    state.type_obj_f32_addr = reinterpret_cast<uintptr_t>(&world.type_f32);
    state.type_obj_int_addr = reinterpret_cast<uintptr_t>(&world.type_int);
    state.read_bytes = &mock_read;
    state.write_bytes = &mock_write;
    CHECK(vise::core::register_vehicle_part_param_natives(registry, state) == VISE_OK);

    // 1. Archetype part introspection
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        CHECK(registry.invoke(vise::core::get_vehicle_part_count_hash, ctx) == VISE_OK);
        CHECK(ctx.return_i32() == 3);
    }
    for (int32_t i = 0; i < 3; ++i) {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_i32(i);
        CHECK(registry.invoke(vise::core::get_vehicle_part_id_at_hash, ctx) == VISE_OK);
        CHECK(static_cast<uint32_t>(ctx.return_u64()) == world.part_ids[i]);
    }
    // Out-of-range index returns 0
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_i32(3);
        CHECK(registry.invoke(vise::core::get_vehicle_part_id_at_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64() == 0u);
    }

    // 2. Runtime parameter hash map introspection (including bucket collision chain)
    {
        vise::core::NativeCallContext ctx{};
        CHECK(registry.invoke(vise::core::get_vehicle_param_count_hash, ctx) == VISE_OK);
        CHECK(ctx.return_i32() == 4);
    }
    {
        std::map<uint32_t, int32_t> seen;
        for (int32_t i = 0; i < 4; ++i) {
            vise::core::NativeCallContext ctx{};
            ctx.push_i32(i);
            CHECK(registry.invoke(vise::core::get_vehicle_param_at_hash, ctx) == VISE_OK);
            seen[static_cast<uint32_t>(ctx.return_u64(0u))] = ctx.return_i32(1u);
        }
        CHECK(seen.size() == 4u);
        CHECK(seen[0xA001u] == 2); // f32
        CHECK(seen[0xA002u] == 1); // bool
        CHECK(seen[0xA003u] == 3); // u32
        CHECK(seen[0xA005u] == 4); // i32 (collision link)
    }

    // 3. F32 get / set / NaN reject / reset
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_u64(0x10101010u);
        ctx.push_u64(0xA001u);
        CHECK(registry.invoke(vise::core::get_vehicle_part_param_f32_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64(0u) != 0u);
        CHECK(std::fabs(ctx.return_f32(1u) - 0.25f) < 1e-6f);
    }
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_u64(0x10101010u);
        ctx.push_u64(0xA001u);
        ctx.push_f32(0.85f);
        CHECK(registry.invoke(vise::core::set_vehicle_part_param_f32_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64() != 0u);
        CHECK(std::fabs(world.f32_values[FakeVehicleWorld::make_key(0x10101010u, 0xA001u)] - 0.85f) < 1e-6f);
    }
    // Reject NaN on F32 setter
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_u64(0x10101010u);
        ctx.push_u64(0xA001u);
        ctx.push_f32(std::numeric_limits<float>::quiet_NaN());
        CHECK(registry.invoke(vise::core::set_vehicle_part_param_f32_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64() == 0u);
    }
    // Reject mismatched type (asking for i32 on f32 param)
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_u64(0x10101010u);
        ctx.push_u64(0xA001u);
        CHECK(registry.invoke(vise::core::get_vehicle_part_param_i32_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64(0u) == 0u);
    }
    // Reset to default
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_u64(0x10101010u);
        ctx.push_u64(0xA001u);
        CHECK(registry.invoke(vise::core::reset_vehicle_part_param_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64() != 0u);
        CHECK(world.reset_calls == 1);
        CHECK(std::fabs(world.f32_values[FakeVehicleWorld::make_key(0x10101010u, 0xA001u)]) < 1e-6f);
    }

    // 4. I32 / U32 get & set (both tag 3 and tag 4)
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_u64(0x10101010u);
        ctx.push_u64(0xA005u);
        CHECK(registry.invoke(vise::core::get_vehicle_part_param_i32_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64(0u) != 0u && ctx.return_i32(1u) == -7);
    }
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_u64(0x20202020u);
        ctx.push_u64(0xA003u);
        ctx.push_i32(99);
        CHECK(registry.invoke(vise::core::set_vehicle_part_param_i32_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64() != 0u);
        CHECK(world.i32_values[FakeVehicleWorld::make_key(0x20202020u, 0xA003u)] == 99);
    }

    // 5. Bool get & set
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_u64(0x20202020u);
        ctx.push_u64(0xA002u);
        CHECK(registry.invoke(vise::core::get_vehicle_part_param_bool_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64(0u) != 0u && ctx.return_u64(1u) != 0u);
    }
    {
        vise::core::NativeCallContext ctx{};
        ctx.push_u64(world.valid_veh_lo);
        ctx.push_u64(world.valid_veh_hi);
        ctx.push_u64(0x20202020u);
        ctx.push_u64(0xA002u);
        ctx.push_u64(0u);
        CHECK(registry.invoke(vise::core::set_vehicle_part_param_bool_hash, ctx) == VISE_OK);
        CHECK(ctx.return_u64() != 0u);
        CHECK(world.bool_values[FakeVehicleWorld::make_key(0x20202020u, 0xA002u)] == 0u);
    }

    // 6. Off-game-thread guard returns VISE_ERR_UNAVAILABLE
    g_thread_ok = false;
    {
        vise::core::NativeCallContext ctx{};
        CHECK(registry.invoke(vise::core::get_vehicle_param_count_hash, ctx) == VISE_ERR_UNAVAILABLE);
    }
    g_thread_ok = true;
    g_world = nullptr;
}

} // namespace

int main()
{
    test_tag_decoder_and_prologue();
    test_introspection_and_typed_round_trips();
    if (g_failures != 0) {
        std::fprintf(stderr, "vise_vehicle_part_params_tests: %d failure(s)\n", g_failures);
        return 1;
    }
    return 0;
}
