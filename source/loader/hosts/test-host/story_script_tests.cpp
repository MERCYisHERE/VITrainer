#include <vise/story_script.hpp>
#include <vise/native_registry.hpp>
#include <vise_natives.hpp>

#include "../../core/src/story_flow_layout.hpp"

#include <cstdio>
#include <vector>

namespace {
using namespace vise::core;
int failures{};
#define CHECK(x) do { if (!(x)) { std::fprintf(stderr, "%d: %s\n", __LINE__, #x); ++failures; } } while (false)

void decisions()
{
    using enum StoryLaunchDecision;
    static_assert(sizeof(StoryLaunchPacket) == 32);
    for (unsigned i = 0; i < 256; ++i)
        CHECK(story_arg_kind(i) == ((i & 0x1C) ? StoryArgKind::value : StoryArgKind::reference));
    for (unsigned i = 0; i <= UINT16_MAX; ++i)
        CHECK(story_payload_qwords(static_cast<uint16_t>(i)) == (i + 7) / 8);
    CHECK(story_launch_allowed(0, false, 0, 0, 0) == allow);
    CHECK(story_launch_allowed(0, true, 0, 0, 0) == invalid_type);
    CHECK(story_launch_allowed(0, false, 0, 1, 0) == size_mismatch);
    CHECK(story_launch_allowed(1, false, 4, 8, 8) == need_descriptor);
    CHECK(story_launch_allowed(2, false, 0, 0, 0) == need_descriptor);
    CHECK(story_launch_allowed(2, true, 0, 8, 8) == invalid_type);
    CHECK(story_launch_allowed(1, true, 0x80000000u, 0, 0) == invalid_type);
    CHECK(story_launch_allowed(1, true, 4, 7, 7) == allow);
    CHECK(story_launch_allowed(1, true, 4, 6, 7) == size_mismatch);
    CHECK(story_launch_allowed(1, true, 4, 8, 7) == size_mismatch);
    CHECK(story_launch_allowed(1, true, 0, 0, 7) == allow);
    CHECK(story_launch_allowed(1, true, 0, 6, 7) == allow);
    CHECK(story_launch_allowed(1, true, 0, 8, 7) == size_mismatch);
    uint8_t fields[16]{};
    fields[12] = 1;
    CHECK(story_plain_slots(fields, 8));
    CHECK(!story_plain_slots(fields, 9));
    CHECK(!story_plain_slots(fields, 17));
    CHECK(story_heap_contains(0x200000, 16, 0x200000, 0));
    CHECK(!story_heap_contains(0x200001, 16, 0x200000, 0));
    CHECK(!story_heap_contains(0x3FFFF8, 16, 0x200000, 0));
    CHECK(story_heap_contains(0x3FFFF8, 8, 0x200000, 0));
    CHECK(story_heap_contains(0x10FFFF8, 8, 0, 0x100000));
    CHECK(!story_heap_contains(0x1100000, 8, 0, 0x100000));
    CHECK(!story_heap_contains(UINTPTR_MAX - 7, 8, 0, UINTPTR_MAX - 15));
}

alignas(8) uint8_t memory[0x1000]{};
const auto root = reinterpret_cast<uintptr_t>(memory);
constexpr uint64_t hash = 0xD1BA5181F20C7C5Cull;

template<class T>
void put(size_t off, T value)
{
    std::memcpy(memory + off, &value, sizeof(value));
}

void seed()
{
    std::memset(memory, 0, sizeof(memory));
    put(0x10, 42u);
    put(0xC8, 2u);
    put(0x100, root + 0x400);
    put(0x400, ProgramEntryRecord{123, 1000, 0});
    put(0x40C, ProgramEntryRecord{456, 2000, 1});
    put(0x30, root + 0x500);
    put(0x144, 2u);
    put(0x148, root + 0x800);
    put(0x800, root);
    put(0x808, 42u);
    put(0x810, 8u);
    put(0x814, 10u);
    put(0x818, root + 0x200);
    put(0x820, 43u);
    put(0x828, 10u);
    put(0x82C, 11u);
    put(0x210, 43u);
    put(0x230, root + 0x700);
    put(0x510, hash);
    put(0x518, 0xABCD1234u);
    put(0x550, root);
    put(0x56C, 4u);
    put(0x570, uint16_t{3});
    put(0x598, hash + 1);
    put(0x5A4, 1u);
    put(0x5D8, root);
    put(0x5F4, 0x4000u);
    put(0x5F8, uint16_t{12});
    put(0x710, hash + 2);
    put(0x750, root + 0x200);
}

void parsing()
{
    seed();
    ScriptProgramView view{root, [](uintptr_t p, size_t n) {
        return p >= root && n <= sizeof(memory) && p - root <= sizeof(memory) - n;
    }};
    ScriptProgramInfo info{};
    ProgramEntryRecord entries[2]{};
    CHECK(view.entries(42, info, entries, 2));
    CHECK(info.entry_count == 2 && info.first_entry_hash == 123 && info.first_entry_pc == 1000);
    CHECK(entries[1].hash == 456 && entries[1].pc == 2000 && entries[1].arg_count == 1);
    CHECK(!view.entries(43, info) && !info.loaded);
    put(0x100, root + 0xFF0);
    CHECK(!view.entries(42, info));
    put(0xC8, 4097u);
    CHECK(!view.entries(42, info));
    put(0xC8, 0u);
    CHECK(view.entries(42, info) && !info.first_entry_valid);
    const auto value = story_type_at(view, 0);
    CHECK(value.info.type_hash == hash && value.info.kind == 0xABCD1234u && !value.info.has_ctor);
    CHECK(value.info.flags == 4 && value.info.payload_size == 3 && value.arg_kind == StoryArgKind::value);
    const auto ref = find_type_by_hash(view, hash + 1);
    CHECK(ref.address == root + 0x588 && ref.info.has_ctor && ref.info.local_index == 1);
    CHECK(ref.arg_kind == StoryArgKind::reference && ref.info.payload_size == 12);
    CHECK(find_type_by_hash(view, hash + 2).info.program_hash == 43);
    CHECK(!find_type_by_hash(view, 11).address);
    CHECK(!story_type_at(view, 2).address && !story_type_at(view, UINT32_MAX).address);
    vise_story_type_v1 types[4]{};
    CHECK(list_story_types(view, types) == 2);
    CHECK(list_story_types(view, {types, 1}) == 1);
    put(0x550, root + 0x200);
    CHECK(!story_type_at(view, 0).address && !find_type_by_hash(view, hash).address);
    CHECK(list_story_types(view, types) == 1 && types[0].local_index == 1);
    put(0x5A4, 2u);
    CHECK(!story_type_at(view, 1).address);
    put(0x820, 44u);
    CHECK(!find_type_by_hash(view, hash + 2).address);
    put(0x820, 43u);
    put(0x82C, 9u);
    CHECK(!find_type_by_hash(view, hash + 2).address);
    put(0x82C, 11u);
    put(0x144, 513u);
    CHECK(!find_type_by_hash(view, hash + 2).address);
    put(0x30, UINTPTR_MAX - 7u);
    CHECK(!story_type_at(view, 1).address);
    put(0x30, root + 0xF80);
    CHECK(!story_type_at(view, 0).address);
    CHECK(!list_story_types(view, types));
    view.program = root + 0xF00;
    CHECK(!view.entries(42, info) && !story_type_at(view, 0).address);
}

#if defined(_WIN32) && defined(_MSC_VER)
alignas(8) uint64_t object[4]{};
uint64_t gc[0x3980 / 8]{};
uint32_t calls{};
bool collect{}, pointer_slot{};

void allocate(uintptr_t* out, uintptr_t type)
{
    object[0] = type;
    object[1] = pointer_slot ? 0x100000000ull : 0;
    *out = reinterpret_cast<uintptr_t>(object);
}

void launcher()
{
    seed();
    using namespace story_flow_layout;
    std::vector<uint8_t> globals(old_heap_rva + 8 - kLoadedScrProgramsArrayRva);
    const auto image = reinterpret_cast<uintptr_t>(globals.data()) - kLoadedScrProgramsArrayRva;
    LoadedProgramSlot slot{42, 0, root};
    const auto slots = reinterpret_cast<uintptr_t>(&slot);
    std::memcpy(globals.data(), &slots, 8);
    globals[8] = 1;
    const auto young = reinterpret_cast<uintptr_t>(object);
    std::memcpy(globals.data() + young_heap_rva - kLoadedScrProgramsArrayRva, &young, 8);
    uint8_t thread[32]{};
    thread[0x10] = 1;
    uintptr_t tls[0x1480 / 8]{};
    tls[0x1470 / 8] = reinterpret_cast<uintptr_t>(gc);
    tls[0x1478 / 8] = reinterpret_cast<uintptr_t>(thread);
    NativeRegistry natives;
    CHECK(natives.register_native(0x5ACCC56D14E3983Cull, [](void*, NativeCallContext& c) noexcept {
        CHECK(c.arg_count == 3 && c.args[0] == 42);
        if (c.args[2] == 123) {
            CHECK(!c.args[1]);
        } else {
            CHECK(c.args[2] == 456 && c.args[1] == reinterpret_cast<uintptr_t>(object));
            CHECK(object[1] == 0x030201);
        }
        ++calls;
        if (collect)
            ++gc[0x3978 / 8];
        c.set_return_i32(91);
        return VISE_OK;
    }) == VISE_OK);
    CHECK(natives.register_native(0x2387008DF9672C78ull, [](void*, NativeCallContext& c) noexcept {
        CHECK(calls == 1 && c.args[0] == 91 && c.args[1] == 42 && c.args[2] == 77 && c.args[3] == 42);
        ++calls;
        return VISE_OK;
    }) == VISE_OK);
    CHECK(natives.register_native(0x16D61BD21189FA24ull, [](void*, NativeCallContext& c) noexcept {
        CHECK(calls == 2 && c.args[0] == 91 && !c.args[1]);
        ++calls;
        return VISE_OK;
    }) == VISE_OK);
    StoryScriptLauncher service;
    vise_story_script_api_v1 api{};
    CHECK(!service.copy_api(&api, sizeof(api)));
    service.install(image, natives, allocate);
    CHECK(!service.copy_api(nullptr, sizeof(api)) && !service.copy_api(&api, 12));
    CHECK(service.copy_api(&api, 16) && api.size == 16 && !api.inspect);
    CHECK(service.copy_api(&api, sizeof(api)) && api.size == sizeof(api));
    uint32_t id{}, tid{};
    vise_story_launch_v1 opt{};
    opt.script_hash = 42;
    opt.stage_hash = 77;
    auto tick = [&] { service.tick(reinterpret_cast<uintptr_t>(thread), reinterpret_cast<uintptr_t>(tls)); };
    CHECK(api.launch(api.ctx, &opt, nullptr, 0, &id) == VISE_STORY_QUEUED);
    CHECK(service.pending() && api.status(api.ctx, id, &tid) == VISE_STORY_QUEUED && !tid);
    CHECK(api.launch(api.ctx, &opt, nullptr, 0, &tid) == VISE_STORY_BUSY);
    tick();
    CHECK(!service.pending() && calls == 3 && api.status(api.ctx, id, &tid) == VISE_STORY_STARTED && tid == 91);
    opt.entry_hash = 456;
    opt.skip_guid = opt.skip_unpause = 1;
    CHECK(api.launch(api.ctx, &opt, nullptr, 0, &id) == VISE_STORY_NEED_DESCRIPTOR);
    opt.type_hash = hash;
    uint8_t bytes[]{1, 2, 3};
    CHECK(api.launch(api.ctx, &opt, bytes, 2, &id) == VISE_STORY_SIZE_MISMATCH);
    CHECK(api.launch(api.ctx, &opt, bytes, 3, &id) == VISE_STORY_QUEUED);
    bytes[0] = 9;
    tick();
    CHECK(calls == 4 && api.status(api.ctx, id, &tid) == VISE_STORY_STARTED);
    opt.type_hash = hash + 1;
    put(0x5F4, 0u);
    bytes[0] = 1;
    pointer_slot = true;
    CHECK(api.launch(api.ctx, &opt, bytes, 3, &id) == VISE_STORY_QUEUED);
    tick();
    CHECK(api.status(api.ctx, id, &tid) == VISE_STORY_POINTER_SLOT && calls == 4);
    pointer_slot = false;
    collect = true;
    CHECK(api.launch(api.ctx, &opt, bytes, 3, &id) == VISE_STORY_QUEUED);
    tick();
    CHECK(api.status(api.ctx, id, &tid) == VISE_STORY_GC_CHANGED && tid == 91 && calls == 5);
    CHECK(api.launch(api.ctx, &opt, bytes, 3, &id) == VISE_STORY_QUEUED);
    put(0x5D8, root + 0x200);
    tick();
    CHECK(api.status(api.ctx, id, &tid) == VISE_STORY_INVALID_TYPE && !tid && calls == 5);
}
#endif
} // namespace

int main()
{
    decisions();
    parsing();
#if defined(_WIN32) && defined(_MSC_VER)
    launcher();
#endif
    return failures ? 1 : 0;
}
