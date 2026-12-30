#include "budget.hpp"
#include "dgtex.hpp"
#include "game_root.hpp"
#include "../../vodka_paths.hpp"
#include "planner.hpp"
#include "pool_file_view.hpp"
#include "pool_io.hpp"
#include "pool_match.hpp"
#include "residency.hpp"
#include "start_gate.hpp"

#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <limits>
#include <map>
#include <span>
#include <string>
#include <thread>
#include <vector>

namespace {

using namespace vise_textures;

int g_failures = 0;

void check(bool ok, const char* what) {
    if (!ok) {
        ++g_failures;
        std::fprintf(stderr, "FAIL: %s\n", what);
    }
}

void write_u16(std::uint8_t* p, std::uint16_t v) { std::memcpy(p, &v, sizeof(v)); }
void write_u32(std::uint8_t* p, std::uint32_t v) { std::memcpy(p, &v, sizeof(v)); }
void write_u64(std::uint8_t* p, std::uint64_t v) { std::memcpy(p, &v, sizeof(v)); }

std::uint32_t read_u32(const std::vector<std::uint8_t>& b, std::size_t at) {
    std::uint32_t v = 0;
    std::memcpy(&v, b.data() + at, sizeof(v));
    return v;
}

std::uint64_t chunk_word(std::uint64_t file_at, std::uint64_t virtual_at) {
    return (file_at / 256u) | ((virtual_at / 4096u) << 30u);
}

std::vector<std::uint8_t> make_item_bytes(DgtexItem item) {
    std::vector<std::uint8_t> b(512 + item.data.size(), 0);
    std::memcpy(b.data(), "DGTX", 4);
    write_u32(b.data() + 4, 2);
    write_u32(b.data() + 8, static_cast<std::uint32_t>(item.action));
    write_u32(b.data() + 12, item.align);
    write_u64(b.data() + 16, item.key);
    std::memcpy(b.data() + 24, item.record.data(), item.record.size());
    write_u32(b.data() + 40, static_cast<std::uint32_t>(item.data.size()));
    write_u32(b.data() + 44, static_cast<std::uint32_t>(item.pieces.size()));
    for (std::size_t i = 0; i < item.pieces.size(); ++i) {
        write_u32(b.data() + 48 + i * 4, item.pieces[i]);
    }
    std::memcpy(b.data() + 178, item.pool_rel.data(), item.pool_rel.size());
    write_u16(b.data() + 176, static_cast<std::uint16_t>(item.pool_rel.size()));
    std::memcpy(b.data() + 512, item.data.data(), item.data.size());
    return b;
}

DgtexItem make_item(DgtexAction action, std::uint64_t key, std::size_t data_bytes,
                    const std::string& name = "my_tex", std::uint32_t align = 4096) {
    DgtexItem item;
    item.action = action;
    item.align = align;
    item.key = key;
    for (std::size_t i = 0; i < 16; ++i) {
        item.record[i] = static_cast<std::uint8_t>(0x10 + i);
    }
    write_u32(item.record.data() + 8, 0x12345678u);
    item.data.assign(data_bytes, 0xAB);
    const std::size_t pieces = data_bytes / 4096u;
    item.pieces.assign(pieces, 4096u);
    item.pool_rel = "data\\ttdb\\props\\ttdb_assets_1_3.ttpf";
    item.file_name = name;
    return item;
}

StockPool make_stock(std::uint64_t virtual_size = 0x10000u, std::uint64_t file_size = 0x20000u) {
    StockPool stock;
    stock.file_size = file_size;
    stock.virtual_size = virtual_size;
    stock.etpf = 0x1000;
    stock.chunk_count = 3;
    stock.chunks = {0, 0, chunk_word(file_size, virtual_size)};
    stock.textures = 2;
    stock.record_bytes = 0x100;
    stock.header.fill(0);
    std::memcpy(stock.header.data(), "ETPF", 4);
    write_u32(stock.header.data() + 4, 634);
    write_u32(stock.header.data() + 8, 2);
    write_u32(stock.header.data() + 12, 0x100);
    stock.records.assign(2 * 16, 0x22);
    write_u32(stock.records.data() + 8, 0x00100000u);
    write_u32(stock.records.data() + 16 + 8, 0x00110000u);
    stock.keys = {0x1000u, 0x2000u};
    return stock;
}

void test_parse_valid_and_invalid() {
    const DgtexItem item = make_item(DgtexAction::Add, 0x1122334455667788ull, 8192);
    const auto bytes = make_item_bytes(item);
    DgtexItem parsed;
    check(parse_dgtex(bytes, "a.dgtex", parsed).empty(), "valid .dgtex parses");
    check(parsed.action == DgtexAction::Add && parsed.align == 4096u, "parsed action/align");
    check(parsed.key == 0x1122334455667788ull, "parsed key");
    check(parsed.pieces.size() == 2u && parsed.pieces[0] == 4096u, "parsed pieces");
    check(parsed.data.size() == 8192u && parsed.data[0] == 0xAB, "parsed data");
    check(parsed.pool_rel == "data\\ttdb\\props\\ttdb_assets_1_3.ttpf", "parsed pool path");
    check(parsed.record[8] == 0x78u, "parsed record");
    check(parsed.file_name == "a.dgtex", "parsed file name");

    auto bad = bytes;
    bad[0] = 'X';
    check(!parse_dgtex(bad, "x", parsed).empty(), "bad magic rejected");

    bad = bytes;
    write_u32(bad.data() + 4, 1);
    check(!parse_dgtex(bad, "x", parsed).empty(), "old version rejected");

    bad = bytes;
    write_u32(bad.data() + 8, 3);
    check(!parse_dgtex(bad, "x", parsed).empty(), "unknown action rejected");

    bad = bytes;
    write_u32(bad.data() + 12, 8192);
    check(!parse_dgtex(bad, "x", parsed).empty(), "bad alignment rejected");

    bad = bytes;
    write_u32(bad.data() + 48, 4096 + 512);
    check(!parse_dgtex(bad, "x", parsed).empty(), "piece not 4 KiB multiple rejected");

    bad = bytes;
    write_u32(bad.data() + 40, 4096);
    check(!parse_dgtex(bad, "x", parsed).empty(), "data size mismatch rejected");

    bad = bytes;
    bad.resize(bytes.size() - 1);
    check(!parse_dgtex(bad, "x", parsed).empty(), "truncated file rejected");

    bad = bytes;
    const std::string evil = "..\\..\\Windows\\system32\\x.ttpf";
    std::memcpy(bad.data() + 178, evil.data(), evil.size());
    write_u16(bad.data() + 176, static_cast<std::uint16_t>(evil.size()));
    check(!parse_dgtex(bad, "x", parsed).empty(), "pool path traversal rejected");

    bad = bytes;
    write_u16(bad.data() + 176, 0);
    check(!parse_dgtex(bad, "x", parsed).empty(), "empty pool path rejected");
}

void test_find_entry() {
    const std::uint8_t stock[kFindEntryBytes]{0x56, 0x48, 0x83, 0xEC, 0x20, 0x65, 0x48, 0x8B, 0x04, 0x25, 0x58, 0x00,
                                              0x00, 0x00, 0x48, 0x89, 0xCE, 0x48, 0x8B, 0x00, 0x83, 0xB8, 0x20};
    std::uint8_t code[kFindEntryBytes]{};
    std::memcpy(code, stock, sizeof(code));
    check(is_find_entry(code), "stock texture lookup accepted");
    const std::uint8_t redirect[]{0xE8, 0x12, 0x34, 0x56, 0xFF, 0x0F, 0x1F, 0x40, 0x00};
    std::memcpy(code + 5, redirect, sizeof(redirect));
    check(is_find_entry(code), "lookup with a redirected thread-block load accepted");
    code[10] = 0x90;
    check(!is_find_entry(code), "unknown redirect rejected");
    std::memcpy(code, stock, sizeof(code));
    code[14] = 0xCC;
    check(!is_find_entry(code), "different lookup code rejected");
}

void test_plan_pool_add() {
    const StockPool stock = make_stock();
    const DgtexItem item = make_item(DgtexAction::Add, 0x3000u, 8192);
    PoolPlan plan;
    std::vector<std::string> log;
    const std::string err = plan_pool(stock, item.pool_rel, false, {&item}, plan, log);
    check(err.empty(), "add plan succeeds");
    check(plan.added == 1u && plan.replaced == 0u && plan.textures == 3u, "add counts");
    check(plan.keys.size() == 3u && plan.keys.back() == 0x3000u, "added key appended");
    check(plan.records.size() == 3u * 16u, "records grew");
    const std::uint32_t addr = read_u32(plan.records, 2u * 16u + 8u);
    check((addr & 0x1FFFFFu) == 0x10u, "added record address points at new data");
    check((addr & ~0x1FFFFFu) == (0x12345678u & ~0x1FFFFFu), "high address bits kept");
    check(read_u32(std::vector<std::uint8_t>(plan.header.begin(), plan.header.end()), 8) == 3u,
          "header texture count updated");
    check(read_u32(std::vector<std::uint8_t>(plan.header.begin(), plan.header.end()), 12) == stock.record_bytes,
          "adding a key does not invent extra metadata after the keys");
    check(plan.new_virtual_size == 0x12000u, "new virtual size");
    check(plan.region.size() == 0x2000u && plan.region[0] == 0xAB, "new data region");
    check(plan.spans.size() == 1u && plan.spans[0].at == 0u && plan.spans[0].size == 0x2000u &&
              plan.spans[0].key == 0x3000u,
          "span covers new data");
    check(plan.new_chunks.size() == 5u, "chunk table length");
    check(plan.new_chunks[2] == chunk_word(0x20000u, 0x10000u), "first new chunk maps start of data");
    check(plan.new_chunks[3] == chunk_word(0x21000u, 0x11000u), "second piece chunk");
    check((plan.new_chunks.back() & 0x3FFFFFFu) == (0x22000u / 256u) &&
              ((plan.new_chunks.back() >> 30u) & 0x3FFFFFu) == (0x12000u / 4096u),
          "sentinel word maps the extended end");
    bool saw_ready = false;
    for (const auto& line : log) {
        if (line.find("pool ready: 0 replaced, 1 added") != std::string::npos) {
            saw_ready = true;
        }
    }
    check(saw_ready, "pool ready log line");

    // Added keys must sort after the stock pool's last key.
    const DgtexItem low = make_item(DgtexAction::Add, 0x2000u, 4096);
    PoolPlan unused;
    log.clear();
    check(plan_pool(stock, low.pool_rel, false, {&low}, unused, log) == "nothing to do",
          "unsorted add key rejected");
    bool saw_skip = false;
    for (const auto& line : log) {
        if (line.find("does not sort after the pool's last key") != std::string::npos) {
            saw_skip = true;
        }
    }
    check(saw_skip, "unsorted add key logged");
}

void test_added_base_and_tail() {
    // Interiors 3_3, ETPF row 732 (0x24F99B4113561B3F). The high nibble
    // counts six base mips. The low three bits of byte 4 count one extra.
    StockPool stock = make_stock(0xA7E0D000, 0x35B24300);
    stock.keys = {0x24F99B4113561B3Full, 0xFFF2767B93D1E73Bull};
    stock.record_bytes = 180800;
    write_u32(stock.header.data() + 12, stock.record_bytes);
    DgtexItem item = make_item(DgtexAction::Add, 0xFFF2767B93D1E73Full, 90112);
    item.record = {0xFF, 0xC1, 0x3F, 0x60, 0x41, 0x02, 0x20, 0x02,
                   0x8E, 0x70, 0xC1, 0x2C, 0, 0, 0, 0};
    std::copy(item.record.begin(), item.record.end(), stock.records.begin());
    // dgtex.write_dgtex clears the stock page before serializing.
    write_u32(item.record.data() + 8, 0x2CC00000u);
    item.pieces = {24576, 65536};
    // BC1 mip 0, 1, 2 and the four packed levels in the first page.
    constexpr std::array<std::size_t, 7> offsets{24576, 8192, 4096, 2048, 1536, 1280, 1024};
    for (std::size_t i = 0; i < offsets.size(); ++i) {
        item.data[offsets[i]] = static_cast<std::uint8_t>(i + 1);
    }
    DgtexItem parsed;
    check(parse_dgtex(make_item_bytes(item), "seven.dgtex", parsed).empty(), "seven mips parse");
    PoolPlan plan;
    std::vector<std::string> log;
    check(plan_pool(stock, item.pool_rel, false, {&parsed}, plan, log).empty(), "seven mips plan");
    if (plan.records.size() != 48 || plan.new_chunks.size() != 5 || plan.region.size() != 90112) {
        check(false, "seven mips need one record and two chunks");
        return;
    }
    check(std::equal(stock.records.begin(), stock.records.end(), plan.records.begin()), "stock records unchanged");
    auto expected = item.record;
    write_u32(expected.data() + 8, 0x2CC00000u | 0xA7E0Du);
    check(std::equal(expected.begin(), expected.end(), plan.records.begin() + 32),
          "only the low 21 base-page bits change");
    check(plan.added_keys().size() == 1 && plan.added_keys()[0] == item.key, "new key needs a base reference");
    check(plan.new_chunks[2] == chunk_word(stock.file_size, stock.virtual_size) &&
          plan.new_chunks[3] == chunk_word(stock.file_size + 24576, stock.virtual_size + 24576) &&
          plan.new_chunks[4] == chunk_word(stock.file_size + 90112, stock.virtual_size + 90112),
          "base read starts at the tail and ends at the mip 0 boundary");
    for (std::size_t i = 0; i < offsets.size(); ++i) {
        check(plan.region[offsets[i]] == i + 1, "all mip markers survive relocation");
    }

    // Each reference encodes a 15-bit slot. The last valid slot is 32767.
    stock.textures = 0x7FFF;
    stock.keys.resize(stock.textures);
    stock.records.resize(stock.textures * 16u);
    for (std::uint32_t i = 0; i < stock.textures; ++i) {
        stock.keys[i] = i + 1u;
    }
    write_u32(stock.header.data() + 8, stock.textures);
    check(plan_pool(stock, item.pool_rel, false, {&item}, plan, log).empty(), "last set slot fits");
    auto extra = item;
    extra.key += 4;
    check(!plan_pool(stock, item.pool_rel, false, {&item, &extra}, plan, log).empty(),
          "added set slot cannot spill into the pool id");
}

void test_added_single_mip_residency() {
    const StockPool stock = make_stock();
    auto replacement = make_item(DgtexAction::Replace, stock.keys[0], 4096);
    auto tiny = make_item(DgtexAction::Add, 0x3000, 4096);
    // Weapons row 4, 4x4 BC7. No extra tiers or explicit piece-size codes.
    tiny.record = {3, 0xC0, 0, 0x10, 0x10, 3, 0x20, 1, 0xB9, 5, 0, 0, 0, 0, 0, 0};
    tiny.data[0] = 0x51;
    auto diffuse = make_item(DgtexAction::Add, 0x4000, 8192);
    write_u32(diffuse.record.data(), 0x101FC07Fu); // 128x128, one mip
    write_u32(diffuse.record.data() + 4, 0x01200240u);
    write_u64(diffuse.record.data() + 8, 0);
    diffuse.pieces = {8192};
    diffuse.data[0] = 0x71;
    auto skipped = make_item(DgtexAction::Add, 0x10, 4096);
    PoolPlan plan;
    std::vector<std::string> log;
    check(plan_pool(stock, tiny.pool_rel, false, {&diffuse, &skipped, &tiny, &replacement}, plan, log).empty(),
          "mixed pool plans single-mip additions");
    auto keys = plan.added_keys();
    if (keys.size() != 2 || plan.records.size() != 64 || plan.region.size() != 16384) {
        check(false, "two valid single-mip additions");
        return;
    }
    check(keys[0] == tiny.key && keys[1] == diffuse.key, "only accepted adds need residency, in key order");
    check(read_u32(plan.records, 40) == 17 && read_u32(plan.records, 56) == 18 &&
          plan.region[4096] == 0x51 && plan.region[8192] == 0x71, "single-mip pages follow replacement");
    check(std::equal(tiny.record.begin(), tiny.record.begin() + 8, plan.records.begin() + 32) &&
          read_u32(plan.records, 44) == 0, "4x4 implicit size and mip split preserved");

    static bool published;
    static bool loaded;
    static int requests;
    static int releases;
    const TextureSetApi api{
        [](std::uint64_t key) -> const void* { return key == 0x3000 || published ? &published : nullptr; },
        [](std::uint32_t* handle, const TextureKeys* range, std::uint8_t tier, std::uint8_t flags, std::uint8_t mode) {
            check(*handle == BaseMipSet::invalid && tier == 0 && flags == 0 && mode == 0, "base tier request ABI");
            check(range->count == 2 && range->data[0] == 0x3000 && range->data[1] == 0x4000,
                  "request includes both single-mip keys");
            if (++requests == 2) {
                *handle = 17;
            }
        },
        [](std::uint32_t handle) { return handle == 17 && loaded; },
        [](std::uint32_t* handle) {
            check(*handle == 17, "release the acquired reference");
            ++releases;
        },
    };
    BaseMipSet set{keys};
    set.update(api);
    check(requests == 0, "wait until every key resolves");
    published = true;
    set.update(api);
    set.release(api);
    check(!set.requested() && releases == 0, "no release on allocation failure");
    set.update(api);
    set.update(api);
    check(set.requested() && !set.resident && requests == 2, "retry once and keep asynchronous request alive");
    loaded = true;
    set.update(api);
    set.update(api);
    check(set.resident && requests == 2 && releases == 0, "retain base group across ticks");
    set.release(api);
    set.release(api);
    check(!set.requested() && !set.resident && releases == 1, "shutdown releases exactly once");
}

const PoolPlan::Span* span_for(const PoolPlan& plan, std::uint64_t key) {
    for (const PoolPlan::Span& span : plan.spans) {
        if (span.key == key) {
            return &span;
        }
    }
    return nullptr;
}

void test_blank_added_payloads_are_not_pinned() {
    check(image_payload_is_blank(std::span<const std::uint8_t>{}), "an empty image payload is blank");
    const std::uint8_t zeros[8]{};
    const std::uint8_t tail[4]{0, 0, 0, 1};
    const std::uint8_t head[4]{1, 0, 0, 0};
    check(image_payload_is_blank(std::span<const std::uint8_t>(zeros, 8)), "all-zero compressed or raw pixels are blank");
    check(!image_payload_is_blank(std::span<const std::uint8_t>(tail, 4)), "a trailing non-zero byte fills the payload");
    check(!image_payload_is_blank(std::span<const std::uint8_t>(head, 4)), "a leading non-zero byte fills the payload");

    // virtual size 0x11000 forces the 64 KiB texture onto a later page, with a zero gap in front.
    const StockPool stock = make_stock(0x11000u, 0x21000u);
    auto replaced = make_item(DgtexAction::Replace, stock.keys[0], 4096, "rep.dgtex");
    replaced.data.assign(4096u, 0);
    auto blank = make_item(DgtexAction::Add, 0x3000u, 4096, "blank.dgtex");
    blank.data.assign(4096u, 0);
    auto real = make_item(DgtexAction::Add, 0x4000u, 8192, "real.dgtex");
    real.data.assign(8192u, 0);
    real.data.back() = 0x5A;
    auto gapped = make_item(DgtexAction::Add, 0x5000u, 4096, "gapped.dgtex", 65536);
    gapped.data.assign(4096u, 0);
    gapped.data.front() = 0x11;

    PoolPlan plan;
    std::vector<std::string> log;
    check(plan_pool(stock, blank.pool_rel, false, {&replaced, &blank, &real, &gapped}, plan, log).empty(),
          "blank and real additions plan together");
    if (plan.added != 3u) {
        check(false, "three additions were planned");
        return;
    }
    const PoolPlan::Span* blank_span = span_for(plan, blank.key);
    const PoolPlan::Span* real_span = span_for(plan, real.key);
    const PoolPlan::Span* gap_span = span_for(plan, gapped.key);
    if (blank_span == nullptr || real_span == nullptr || gap_span == nullptr || gap_span->at == 0u ||
        gap_span->size != 4096u || real_span->size != 8192u) {
        check(false, "each addition has its own image span");
        return;
    }
    check(plan.region[static_cast<std::size_t>(gap_span->at - 1u)] == 0u, "alignment gap is zero filled");
    check(plan.region[static_cast<std::size_t>(gap_span->at)] == 0x11u, "gapped payload starts after the gap");
    check(plan.region[static_cast<std::size_t>(real_span->at + real_span->size - 1u)] == 0x5A,
          "a non-zero byte on the last page still counts");
    check(added_key_payload_is_blank(plan, blank.key), "all-zero added image is a placeholder");
    check(!added_key_payload_is_blank(plan, real.key), "sparse non-zero payload is not a placeholder");
    check(!added_key_payload_is_blank(plan, gapped.key), "gap zeros are not the image payload");
    check(!added_key_payload_is_blank(plan, replaced.key), "a blank replacement is not an added placeholder");

    const auto pinned = pinnable_added_keys(plan);
    check(pinned.size() == 2u && pinned[0] == real.key && pinned[1] == gapped.key,
          "blank added keys are skipped and real ones stay pinned in key order");

    std::vector<std::uint8_t> too_small(3u, 1u);
    check(!write_added_payload(plan, blank.key, too_small), "a short fill does not replace the placeholder");
    std::vector<std::uint8_t> replacement(4096u, 1u);
    check(!write_added_payload(plan, replaced.key, replacement), "replacements are not filled as added slots");
    check(added_key_payload_is_blank(plan, blank.key), "rejected fills leave the placeholder blank");

    std::vector<std::uint8_t> filled(4096u, 0u);
    filled.back() = 0x2;
    check(write_added_payload(plan, blank.key, filled), "a same-sized fill writes the image payload");
    check(plan.region[static_cast<std::size_t>(blank_span->at + blank_span->size - 1u)] == 0x2u,
          "the filled bytes are what the pool serves");
    check(!added_key_payload_is_blank(plan, blank.key), "filled bytes are no longer blank");
    const auto after = pinnable_added_keys(plan);
    check(after.size() == 3u && after[0] == blank.key && after[1] == real.key && after[2] == gapped.key,
          "a later non-blank fill pins the placeholder with the other added keys");

    // A reload plans the file again. The same key is pinned once its payload is non-zero.
    auto reloaded = blank;
    reloaded.data = filled;
    PoolPlan again;
    check(plan_pool(stock, blank.pool_rel, false, {&reloaded}, again, log).empty(), "reloaded placeholder plans");
    const auto reloaded_keys = pinnable_added_keys(again);
    check(reloaded_keys.size() == 1u && reloaded_keys[0] == blank.key,
          "a rescan of non-blank bytes includes the previously skipped key");
}

void test_plan_pool_replace() {
    const StockPool stock = make_stock();
    std::vector<std::string> log;
    DgtexItem item = make_item(DgtexAction::Replace, 0x1000u, 4096, "rep.dgtex");
    // Matching first 8 bytes of the stock record avoids the shape mismatch note.
    for (std::size_t i = 0; i < 8; ++i) {
        item.record[i] = 0x22;
    }
    PoolPlan plan;
    check(plan_pool(stock, item.pool_rel, false, {&item}, plan, log).empty(), "replace plan succeeds");
    check(plan.replaced == 1u && plan.added == 0u && plan.textures == 2u, "replace counts");
    check(plan.keys == stock.keys, "replace keeps keys");
    check(plan.added_keys().empty(), "replace uses stock residency");
    check(read_u32(std::vector<std::uint8_t>(plan.header.begin(), plan.header.end()), 8) == 2u,
          "replace keeps texture count");
    const std::uint32_t addr = read_u32(plan.records, 8);
    check((addr & 0x1FFFFFu) == 0x10u, "replace points record at new data");
    check(plan.region.size() == 4096u, "replace data region");
    check(plan.new_chunks.size() == 4u, "replace chunk table length");

    DgtexItem missing = make_item(DgtexAction::Replace, 0x9999u, 4096);
    PoolPlan unused;
    check(plan_pool(stock, missing.pool_rel, false, {&missing}, unused, log) == "nothing to do",
          "unknown replace key rejected");
}

void test_plan_pool_alignment_gap() {
    const StockPool stock = make_stock(0x11000u, 0x21000u);
    const DgtexItem item = make_item(DgtexAction::Add, 0x3000u, 4096, "gap.dgtex", 65536);
    PoolPlan plan;
    std::vector<std::string> log;
    check(plan_pool(stock, item.pool_rel, false, {&item}, plan, log).empty(), "aligned add succeeds");
    check(plan.new_virtual_size == 0x21000u, "add aligned to 64 KiB boundary");
    check(plan.new_chunks.size() == 5u, "gap + piece + sentinel chunks");
    check(plan.new_chunks[2] == chunk_word(0x21000u, 0x11000u), "gap chunk maps start of gap");
    check(plan.new_chunks[3] == chunk_word(0x30000u, 0x20000u), "piece chunk starts at aligned address");
    check(plan.region.size() == 0x10000u, "region covers gap and data");
    check(plan.region[0] == 0u && plan.region[0xEFFFu] == 0u, "gap is zero filled");
    check(plan.region[0xF000u] == 0xAB, "data starts after gap");
    check(plan.spans.size() == 1u && plan.spans[0].at == 0xF000u, "span offset includes gap");
}

void test_plan_all_dedupe_and_grouping() {
    const StockPool stock = make_stock();
    std::vector<NamedDgtex> files;
    NamedDgtex a;
    a.file = "a.dgtex";
    a.item = make_item(DgtexAction::Add, 0x3000u, 4096, "a.dgtex");
    a.item.pool_rel = "data\\ttdb\\props\\same.ttpf";
    a.item.data.assign(4096u, 0x11);
    files.push_back(a);
    NamedDgtex b = a;
    b.file = "b.dgtex";
    b.item.data.assign(4096u, 0x22);
    files.push_back(b);

    std::map<std::string, int> reads;
    std::vector<PoolPlan> plans;
    std::vector<std::string> log;
    const StockPoolReader reader = [&](const std::string& rel, StockPool& out) {
        ++reads[lower_ascii(rel)];
        out = stock;
        return std::string();
    };
    check(plan_all(files, reader, plans, log).empty(), "plan_all succeeds with duplicate keys");
    check(plans.size() == 1u, "one pool planned");
    check(plans[0].added == 1u && plans[0].region.size() == 4096u && plans[0].region[0] == 0x22u,
          "later file name wins duplicate key");
    check(reads["data\\ttdb\\props\\same.ttpf"] == 1, "pool read once");
    bool saw_conflict = false;
    for (const auto& line : log) {
        if (line.find("both change") != std::string::npos && line.find("using b.dgtex") != std::string::npos) {
            saw_conflict = true;
        }
    }
    check(saw_conflict, "duplicate key logged");

    // Pool grouping is case-insensitive and keeps the first spelling.
    NamedDgtex c = a;
    c.file = "c.dgtex";
    c.item.key = 0x4000u;
    c.item.pool_rel = "DATA\\TTDB\\PROPS\\SAME.TTPF";
    files.clear();
    files.push_back(a);
    files.push_back(c);
    reads.clear();
    plans.clear();
    log.clear();
    check(plan_all(files, reader, plans, log).empty(), "case-insensitive pool grouping succeeds");
    check(plans.size() == 1u && plans[0].rel == "data\\ttdb\\props\\same.ttpf", "first pool spelling kept");
    check(plans[0].added == 2u, "both items planned into one pool");
    check(reads["data\\ttdb\\props\\same.ttpf"] == 1, "grouped pool read once");

    // Forward slashes are the same pool, and a pack/ prefix is remembered for the hook.
    NamedDgtex slash = a;
    slash.file = "slash.dgtex";
    slash.item.key = 0x5000u;
    slash.item.pool_rel = "data/ttdb/props/same.ttpf";
    NamedDgtex packed;
    packed.file = "packed.dgtex";
    packed.item = make_item(DgtexAction::Add, 0x3000u, 4096, "packed.dgtex");
    packed.item.pool_rel = "pack/data/foo.ttpf";
    files.clear();
    files.push_back(a);
    files.push_back(slash);
    files.push_back(packed);
    reads.clear();
    plans.clear();
    log.clear();
    check(plan_all(files, reader, plans, log).empty(), "slash and pack paths plan");
    check(plans.size() == 2u, "slash path shares the backslash pool");
    const PoolPlan* same = nullptr;
    const PoolPlan* pack = nullptr;
    for (const PoolPlan& planned : plans) {
        if (planned.rel == "data\\ttdb\\props\\same.ttpf") {
            same = &planned;
        }
        if (planned.rel == "pack\\data\\foo.ttpf") {
            pack = &planned;
        }
    }
    check(same != nullptr && same->added == 2u && same->rel.find('/') == std::string::npos, "slash path normalized");
    check(pack != nullptr && pack->in_pack, "pack/ prefix marked in_pack");

    // Both files using forward slashes (or a slash file followed by a backslash file)
    // still count as the same key. The later path wins.
    NamedDgtex slash_a = a;
    slash_a.file = "slash_a.dgtex";
    slash_a.item.pool_rel = "data/ttdb/props/same.ttpf";
    slash_a.item.data.assign(4096u, 0x31);
    NamedDgtex slash_b = slash_a;
    slash_b.file = "slash_b.dgtex";
    slash_b.item.data.assign(4096u, 0x32);
    NamedDgtex back = slash_a;
    back.file = "back.dgtex";
    back.item.pool_rel = "data\\ttdb\\props\\same.ttpf";
    back.item.data.assign(4096u, 0x33);
    files.clear();
    files.push_back(slash_a);
    files.push_back(slash_b);
    files.push_back(back);
    reads.clear();
    plans.clear();
    log.clear();
    check(plan_all(files, reader, plans, log).empty(), "forward-slash duplicates plan");
    check(plans.size() == 1u && plans[0].added == 1u && plans[0].region.size() == 4096u &&
              plans[0].region[0] == 0x33u,
          "later file wins when only the slashes differ");

    // A missing pool is reported and stops the plan.
    files.clear();
    files.push_back(a);
    std::vector<NamedDgtex> missing = files;
    missing[0].item.pool_rel = "data\\ttdb\\missing.ttpf";
    log.clear();
    const StockPoolReader failing = [](const std::string&, StockPool&) { return std::string("cannot open the pool"); };
    check(plan_all(missing, failing, plans, log) == "no pool could be changed", "reader failure reported");
    bool saw_unreadable = false;
    for (const auto& line : log) {
        if (line.find("cannot open the pool") != std::string::npos) {
            saw_unreadable = true;
        }
    }
    check(saw_unreadable, "reader failure logged");
}

void test_dgtex_budget() {
    constexpr std::uint64_t mib = 1ull << 20;
    check(kMaxDgtexBytes == 1024u * mib && kMaxDgtexTotalBytes == 2048u * mib, "file and total limits");
    check(fits_dgtex_budget(0, kMaxDgtexBytes), "largest file fits an empty budget");
    check(fits_dgtex_budget(1023u * mib, 140u * mib), "total may pass the single-file limit");
    check(fits_dgtex_budget(kMaxDgtexTotalBytes - 4096u, 4096u), "budget can be filled exactly");
    check(!fits_dgtex_budget(kMaxDgtexTotalBytes - 4096u, 4097u), "one byte over the budget is rejected");
    check(!fits_dgtex_budget(kMaxDgtexTotalBytes, 1u), "full budget rejects any file");
    check(!fits_dgtex_budget(4096u, (std::numeric_limits<std::uint64_t>::max)()), "budget check does not wrap");
}

void test_for_each_index() {
    for (const std::size_t threads : {std::size_t{0}, std::size_t{1}, std::size_t{4}, std::size_t{64}}) {
        for (const std::size_t count : {std::size_t{0}, std::size_t{1}, std::size_t{3}, std::size_t{1000}}) {
            std::vector<std::atomic<int>> seen(count);
            for_each_index(count, threads, [&](std::size_t i) { seen[i].fetch_add(1); });
            check(std::all_of(seen.begin(), seen.end(), [](const std::atomic<int>& n) { return n.load() == 1; }),
                  "every index runs once");
        }
    }
}

void test_start_gate() {
    using namespace std::chrono_literals;
    StartGate gate;
    check(!gate.is_open() && !gate.wait(5ms), "a closed gate gives up after the limit");
    std::atomic<bool> files_read{false};
    std::atomic<bool> passed_early{false};
    std::thread game([&] {
        if (!gate.wait(10s) || !files_read.load()) {
            passed_early.store(true);
        }
    });
    std::this_thread::sleep_for(20ms);
    files_read.store(true);
    gate.open();
    game.join();
    check(!passed_early.load(), "a held thread goes on only once the gate is open");
    check(gate.is_open() && gate.wait(0ms), "an open gate does not hold");
    gate.close();
    check(!gate.is_open() && !gate.wait(0ms), "a gate can be closed again");
}

void test_pool_match_handles_and_scan_windows() {
    // Case-insensitive \pack\ filtering prevents pack pools from aliasing non-pack pools.
    check(path_matches_pool(LR"(G:\Games\GTA6\data\ttdb\vehicles\ttdb_vehicles.ttpf)",
                            "data\\ttdb\\vehicles\\ttdb_vehicles.ttpf", false),
          "non-pack pool matches exact relative suffix");
    check(!path_matches_pool(LR"(G:\Games\GTA6\Pack\data\ttdb\vehicles\ttdb_vehicles.ttpf)",
                             "data\\ttdb\\vehicles\\ttdb_vehicles.ttpf", false),
          "non-pack pool rejects mixed-case Pack segment");
    check(!path_matches_pool(LR"(G:\Games\GTA6\PACK\data\ttdb\vehicles\ttdb_vehicles.ttpf)",
                             "data\\ttdb\\vehicles\\ttdb_vehicles.ttpf", false),
          "non-pack pool rejects uppercase PACK segment");
    check(path_matches_pool(LR"(G:\Games\GTA6\PACK\data\ttdb\vehicles\ttdb_vehicles.ttpf)",
                            "pack\\data\\ttdb\\vehicles\\ttdb_vehicles.ttpf", true),
          "in_pack pool matches uppercase PACK segment");
    check(!path_matches_pool(LR"(G:\Games\GTA6\xttdb_vehicles.ttpf)",
                             "ttdb_vehicles.ttpf", false),
          "path match requires separator boundary");

    // PoolHandleTable preserves multiple open file handles and independent swap flags.
    PoolHandleTable handles;
    int fake_a = 1;
    int fake_b = 2;
    int fake_c = 3;
    const std::size_t idx_a = handles.bind(&fake_a);
    const std::size_t idx_a_dup = handles.bind(&fake_a);
    const std::size_t idx_b = handles.bind(&fake_b);
    check(idx_a == 0u && idx_a_dup == 0u && idx_b == 1u && handles.size() == 2u,
          "duplicate bind deduplicates while second handle preserves first");
    auto* bind_a = handles.find(&fake_a);
    auto* bind_b = handles.find(&fake_b);
    check(bind_a != nullptr && bind_b != nullptr && handles.find(&fake_c) == nullptr,
          "both opened handles resolve lock-free");
    check(!handles.any_swapped() && handles.any_unswapped(), "initial handle swap state");
    bind_a->swapped.store(true);
    check(handles.any_swapped() && handles.any_unswapped(),
          "swapping first handle leaves second handle pending swap");
    bind_b->swapped.store(true);
    check(handles.any_swapped() && !handles.any_unswapped(),
          "both handles swapped clears pending state");

    // EarlyOpenQueue buffers and deduplicates early .ttpf opens before gate opens.
    EarlyOpenQueue early;
    early.record(LR"(D:\game\data\ttdb\vehicles\ttdb_vehicles.ttpf)", &fake_a);
    early.record(LR"(D:\game\data\ttdb\vehicles\ttdb_vehicles.ttpf)", &fake_a);
    early.record(LR"(D:\game\data\ttdb\vehicles\ttdb_vehicles_loose_0_1.ttpf)", &fake_b);
    const auto drained = early.drain();
    check(drained.size() == 2u && drained[0].file_object == &fake_a && drained[1].file_object == &fake_b,
          "early open queue preserves unique opens in order");
    check(early.drain().empty(), "draining early open queue empties it");

    // Scan windows overlap by (record_size - align) so records straddling a window boundary are never missed.
    constexpr std::uintptr_t base = 0x100000u;
    constexpr std::size_t region_len = 0x2400u;
    constexpr std::size_t window = 0x1000u;
    constexpr std::size_t rec_size = 48u;
    constexpr std::size_t align = 8u;
    std::vector<std::uintptr_t> targets = {
        base + 0u,
        base + window - 48u,
        base + window - 40u,  // straddles first 4 KiB window boundary
        base + window - 24u,  // straddles first 4 KiB window boundary
        base + window - 8u,   // straddles first 4 KiB window boundary
        base + window,
        base + 2u * window - 16u,  // straddles second window boundary
        base + region_len - 48u,
    };
    std::vector<int> hits(targets.size(), 0);
    for_each_scan_window(base, base + region_len, window, rec_size, align,
                         [&](std::uintptr_t at, std::size_t n) {
                             for (std::size_t i = 0; i + rec_size <= n; i += align) {
                                 const std::uintptr_t addr = at + i;
                                 for (std::size_t t = 0; t < targets.size(); ++t) {
                                     if (addr == targets[t]) {
                                         ++hits[t];
                                     }
                                 }
                             }
                             return true;
                         });
    bool all_once = true;
    for (int h : hits) {
        if (h != 1) {
            all_once = false;
        }
    }
    check(all_once, "every aligned 48-byte record including boundary straddlers is visited once");
    check(ranges_overlap(0x1000u, 0x1000u, 0x1800u, 0x100u), "overlapping ranges detected");
    check(!ranges_overlap(0x1000u, 0x1000u, 0x2000u, 0x100u), "adjacent ranges do not overlap");
}

void test_plan_all_large_pack_dedupe() {
    const StockPool stock = make_stock();
    std::vector<NamedDgtex> files;
    files.reserve(1500u);
    for (std::size_t i = 0; i < 1500u; ++i) {
        NamedDgtex entry;
        entry.file = "tex_" + std::to_string(i) + ".dgtex";
        const std::uint64_t key = 0x3000u + static_cast<std::uint64_t>(i % 500u);
        entry.item = make_item(DgtexAction::Add, key, 4096u, entry.file);
        entry.item.pool_rel = (i % 2u == 0u) ? "data\\ttdb\\vehicles\\v.ttpf" : "DATA/TTDB/VEHICLES/V.TTPF";
        entry.item.data.assign(4096u, static_cast<std::uint8_t>(i / 500u + 1u));
        files.push_back(std::move(entry));
    }
    int reads = 0;
    const StockPoolReader reader = [&](const std::string&, StockPool& out) {
        ++reads;
        out = stock;
        return std::string();
    };
    std::vector<PoolPlan> plans;
    std::vector<std::string> log;
    check(plan_all(files, reader, plans, log).empty(), "large pack plan_all succeeds");
    check(reads == 1 && plans.size() == 1u && plans[0].added == 500u,
          "large pack deduplicates to 500 unique keys in one pool");
    check(plans[0].region.size() == 500u * 4096u && plans[0].region[0] == 3u,
          "later duplicate overwrites earlier duplicate across mixed case and slashes");
}

void test_pool_io_roundtrip() {
    namespace fs = std::filesystem;
    const StockPool stock = make_stock();
    std::vector<std::uint8_t> file(static_cast<std::size_t>(stock.file_size), 0);
    std::memcpy(file.data(), "RDS5", 4);
    write_u32(file.data() + 4, stock.chunk_count);
    write_u64(file.data() + 8, stock.virtual_size);
    for (std::size_t i = 0; i < stock.chunks.size(); ++i) {
        write_u64(file.data() + 16 + i * 8, stock.chunks[i]);
    }
    const std::uint64_t etpf = (24u + (stock.chunk_count - 1u) * 8u + 255u) / 256u * 256u;
    std::memcpy(file.data() + etpf, "ETPF", 4);
    write_u32(file.data() + etpf + 4, 634);
    write_u32(file.data() + etpf + 8, stock.textures);
    write_u32(file.data() + etpf + 12, stock.record_bytes);
    std::memcpy(file.data() + etpf + 16, stock.records.data(), stock.records.size());
    std::memcpy(file.data() + etpf + 16 + stock.records.size(), stock.keys.data(), stock.keys.size() * 8u);

    const fs::path dir = fs::temp_directory_path() / "vise-textures-tests";
    std::error_code ec;
    fs::remove_all(dir, ec);
    fs::create_directories(dir / "data" / "ttdb" / "props", ec);
    using vise::launcher::game_dir_utf8;
    check(game_dir_utf8(R"({"paths":{"gamePath":"D:\\GTA"}})") == R"(D:\GTA)", "nested gamePath");
    check(game_dir_utf8(R"({"gameDir":null,"installDir":"D:\\GTA"})") == R"(D:\GTA)", "installDir fallback");
    check(game_dir_utf8(R"({"titleDir":"unfinished)").empty(), "truncated titleDir");
    check(game_dir_utf8(R"({"paths":{"gameDir":"D:\\Games\\GTA VI"}})") == R"(D:\Games\GTA VI)",
          "VODKA path with escaped backslashes");
    check(game_dir_utf8(R"({"paths":{"game_dir":"D:\\Games\\GTA VI"}})") == R"(D:\Games\GTA VI)",
          "VODKA snake_case game_dir key");
    check(game_dir_utf8(R"({"gameDir":null,"paths":{"game_dir":"D:\\Games\\GTA VI"}})") == R"(D:\Games\GTA VI)",
          "fallback to game_dir when gameDir is null");
    check(game_dir_utf8(R"({"gameDir": "D:\/games"})") == "D:/games", "escaped slash");
    check(game_dir_utf8(R"({"gameDir":null})").empty(), "null gameDir ignored");
    check(game_dir_utf8(R"({"gameDir":"bad\)").empty(), "truncated launcher path ignored");
    check(has_game_data(dir), "absolute game directory with texture pools");
    check(!has_game_data(dir / "data") && !has_game_data({}), "missing texture pools rejected");
    check(!has_game_data("."), "relative launcher path ignored");

    const fs::path game_dir_txt = dir / "game-dir.txt";
    {
        std::ofstream out(game_dir_txt, std::ios::binary);
        const auto utf8 = dir.u8string();
        out << "\xEF\xBB\xBF\"" << std::string(reinterpret_cast<const char*>(utf8.data()), utf8.size()) << "\"\r\n";
    }
    check(read_game_dir_txt(game_dir_txt) == dir, "game-dir.txt reads quoted UTF-8 path with BOM");
    check(read_game_dir_txt(dir / "missing-game-dir.txt").empty(), "missing game-dir.txt ignored");

    const fs::path pool_path = dir / "data" / "ttdb" / "props" / "test.ttpf";
    {
        std::ofstream out(pool_path, std::ios::binary);
        out.write(reinterpret_cast<const char*>(file.data()), static_cast<std::streamsize>(file.size()));
    }
    StockPool loaded;
    const std::string err = read_stock_pool_file(dir, "data\\ttdb\\props\\test.ttpf", loaded);
    check(err.empty(), "stock pool file reads");
    check(loaded.file_size == stock.file_size && loaded.virtual_size == stock.virtual_size, "pool sizes read");
    check(loaded.chunk_count == stock.chunk_count && loaded.chunks == stock.chunks, "chunk table read");
    check(loaded.etpf == etpf && loaded.textures == stock.textures && loaded.record_bytes == stock.record_bytes,
          "ETPF directory read");
    check(loaded.keys == stock.keys && loaded.records == stock.records, "records and keys read");

    check(read_stock_pool_file(dir, "data\\ttdb\\props\\missing.ttpf", loaded) == "cannot open the pool",
          "missing pool reported");
    check(read_stock_pool_file(dir, "..\\..\\Windows\\system32\\x.ttpf", loaded) == "bad pool path",
          "pool path cannot escape the game folder");

    // Corrupt the second key's order so the reader rejects the pool.
    write_u64(file.data() + etpf + 16 + stock.records.size() + 8u, 0x900u);
    {
        std::ofstream out(pool_path, std::ios::binary | std::ios::trunc);
        out.write(reinterpret_cast<const char*>(file.data()), static_cast<std::streamsize>(file.size()));
    }
    check(read_stock_pool_file(dir, "data\\ttdb\\props\\test.ttpf", loaded) == "the pool's keys are not sorted",
          "unsorted pool keys rejected");

    fs::remove_all(dir, ec);
}

}  // namespace

void test_pool_file_view() {
    StockPool stock = make_stock();
    stock.size_word = 0x0200000000000000ull | stock.virtual_size;
    stock.after_chunks.fill(0x5A);
    const DgtexItem item = make_item(DgtexAction::Replace, 0x2000u, 8192);
    const std::vector<const DgtexItem*> items{&item};
    std::vector<std::string> log;
    PoolPlan plan;
    check(plan_pool(stock, "pool", false, items, plan, log).empty(), "a replacement plans");
    const PoolPlan planned = plan;
    PoolFileView view;
    check(PoolFileView::make(std::move(plan), view).empty(), "a replacement can be shown as a file");
    check(view.size() == stock.file_size + 8192u, "the new data follows the file");

    // A whole read over a stock file of 0x77.
    std::vector<std::uint8_t> all(static_cast<std::size_t>(view.size()) + 50u, 0x77);
    check(view.apply(0u, all) == view.size(), "a read ends with the file");
    check(std::memcmp(all.data(), "RDS5", 4) == 0 && read_u32(all, 4) == planned.new_chunks.size(), "the longer table's head");
    check(std::memcmp(all.data() + 16, planned.new_chunks.data(), planned.new_chunks.size() * 8u) == 0, "the longer table");
    check(all[16 + planned.new_chunks.size() * 8u] == 0x5A, "the bytes behind the table");
    check(std::memcmp(all.data() + stock.etpf + 16u, planned.records.data(), planned.records.size()) == 0, "the records");
    check(all[static_cast<std::size_t>(stock.etpf)] == 0x77 && all[static_cast<std::size_t>(stock.file_size) - 1u] == 0x77,
          "everything else is the stock file's");
    check(all[static_cast<std::size_t>(stock.file_size)] == 0xAB && all.back() == 0x77, "the new data, and nothing behind it");

    // In parts of any size the same comes out, from the directory on.
    for (const std::size_t step : {std::size_t{1}, std::size_t{7}, std::size_t{4096}}) {
        std::vector<std::uint8_t> parts(all.size(), 0x77);
        for (std::size_t at = static_cast<std::size_t>(stock.etpf); at < parts.size(); at += step) {
            const std::size_t bytes = (std::min)(step, parts.size() - at);
            if (view.changes(at, bytes)) {
                view.apply(at, std::span(parts).subspan(at, bytes));
            }
        }
        check(std::equal(parts.begin() + static_cast<std::ptrdiff_t>(stock.etpf), parts.end(),
                         all.begin() + static_cast<std::ptrdiff_t>(stock.etpf)),
              "reads in parts agree with one read");
    }
    check(!view.changes(stock.etpf, 16u) && view.changes(stock.etpf, 17u), "the records begin 16 bytes into the directory");
    check(!view.changes(stock.file_size - 1u, 1u) && view.changes(stock.file_size - 1u, 2u), "the stock end");
    check(!view.changes(0u, 0u) && view.changes(~0ull, 1u), "an empty read, and one far behind");
    check(view.apply(view.size(), all) == 0u, "nothing is behind the end");

    const DgtexItem added = make_item(DgtexAction::Add, 0x3000u, 4096);
    PoolPlan adding;
    check(plan_pool(stock, "pool", false, {&added}, adding, log).empty(), "an addition plans");
    PoolPlan unread = adding;
    check(!PoolFileView::make(std::move(unread), view).empty(), "but not as a file while the directory's end is unknown");
    std::uint32_t behind = 0;
    std::memcpy(&behind, stock.header.data() + 12, 4u);
    adding.after_keys.assign(behind, 0x6B);
    adding.new_chunks[1] = 0x2000u / 256u;  // where the pixels begin
    PoolPlan crowded = adding;
    crowded.new_chunks[1] = (stock.etpf + 256u) / 256u;  // the pixels begin right behind the stock directory
    crowded.after_keys.assign(4096u, 0x6B);
    const std::uint32_t much = 4096u;
    std::memcpy(crowded.header.data() + 12, &much, 4u);
    check(PoolFileView::make(std::move(crowded), view) == "no room for a longer texture list", "a list without room");

    const PoolPlan longer = adding;
    check(PoolFileView::make(std::move(adding), view).empty(), "an addition can be shown as a file");
    check(!view.keys_read(), "nobody has read its keys yet");
    std::vector<std::uint8_t> with(static_cast<std::size_t>(view.size()), 0x77);
    check(view.apply(0u, with) == view.size() && view.keys_read(), "a read has the keys");
    std::size_t at = static_cast<std::size_t>(stock.etpf);
    check(read_u32(with, at + 8u) == stock.textures + 1u, "the directory counts one more");
    check(std::memcmp(with.data() + at + 16u, longer.records.data(), longer.records.size()) == 0, "its records");
    at += 16u + longer.records.size();
    check(std::memcmp(with.data() + at, longer.keys.data(), longer.keys.size() * 8u) == 0, "its keys");
    at += longer.keys.size() * 8u;
    check(with[at] == 0x6B && with[at + behind - 1u] == 0x6B && with[at + behind] == 0x77,
          "what stood behind the keys follows, then the stock file's own again");

    check(without_dot_segments(L"a\\.\\b/./c\\..\\d") == L"a\\b/c\\..\\d", "\"\\.\\\" steps go");
}

int main() {
    test_pool_file_view();
    test_parse_valid_and_invalid();
    test_find_entry();
    test_plan_pool_add();
    test_added_base_and_tail();
    test_added_single_mip_residency();
    test_blank_added_payloads_are_not_pinned();
    test_plan_pool_replace();
    test_plan_pool_alignment_gap();
    test_plan_all_dedupe_and_grouping();
    test_dgtex_budget();
    test_for_each_index();
    test_start_gate();
    test_pool_match_handles_and_scan_windows();
    test_plan_all_large_pack_dedupe();
    test_pool_io_roundtrip();
    if (g_failures != 0) {
        std::fprintf(stderr, "%d check(s) failed\n", g_failures);
        return 1;
    }
    std::puts("vise_textures_tests PASS");
    return 0;
}
