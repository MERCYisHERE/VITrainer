#include "byte_ranges.hpp"

#include <cstdint>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <limits>
#include <memory>
#include <string>
#include <string_view>
#include <vector>

namespace br = vise_vfs::byte_ranges;

namespace {

int g_passes = 0;
int g_failures = 0;

void check(bool cond, const char* msg) {
    if (cond) {
        ++g_passes;
    } else {
        std::fprintf(stderr, "FAIL: %s\n", msg);
        ++g_failures;
    }
}

std::shared_ptr<const std::vector<std::uint8_t>> bytes_of(std::size_t n, std::uint8_t fill) {
    return std::make_shared<const std::vector<std::uint8_t>>(n, fill);
}

std::filesystem::path make_root(const char* name) {
    const std::filesystem::path root = std::filesystem::temp_directory_path() / "vise-vfs-byte-range-fixtures" / name;
    std::error_code ec;
    std::filesystem::remove_all(root, ec);
    std::filesystem::create_directories(root, ec);
    return root;
}

void write_file(const std::filesystem::path& path, std::string_view body) {
    std::filesystem::create_directories(path.parent_path());
    std::ofstream out(path, std::ios::binary | std::ios::trunc);
    out.write(body.data(), static_cast<std::streamsize>(body.size()));
}

std::string manifest_with(std::string_view ranges) {
    return std::string(R"({"schema":"vise.byte_ranges.v1","ranges":[)") + std::string(ranges) + "]}";
}

void test_sha256() {
    const std::vector<std::uint8_t> empty;
    check(br::to_hex(br::sha256(empty)) == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
          "sha256 of nothing");
    const std::vector<std::uint8_t> abc{'a', 'b', 'c'};
    check(br::to_hex(br::sha256(abc)) == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
          "sha256 of abc");
    const std::string two_blocks = "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    const std::vector<std::uint8_t> long_input(two_blocks.begin(), two_blocks.end());
    check(br::to_hex(br::sha256(long_input)) == "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
          "sha256 across two blocks");
}

void test_parse_valid() {
    const auto r = br::parse_manifest(manifest_with(R"(
        {"file":"x64/audio/sfx/RESIDENT.rpf","offset":4096,"data":"resident.bin","note":"engine bank"},
        {"file":"x64\\levels\\levels.rpf","offset":"0x1F400","data":"sub/entry.bin","expect":"DE AD be ef"},
        {"file":"common.rpf","offset":"77","data":"c.bin",
         "expect_sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"})"));
    check(r.ok, "valid manifest parses");
    if (!r.ok) {
        std::fprintf(stderr, "  error: %s\n", r.error.c_str());
        return;
    }
    check(r.ranges.size() == 3u, "three ranges");
    check(r.ranges[0].file == "x64/audio/sfx/RESIDENT.rpf" && r.ranges[0].offset == 4096u, "integer offset");
    check(r.ranges[1].file == "x64/levels/levels.rpf", "backslashes become slashes");
    check(r.ranges[1].offset == 0x1F400u, "hex string offset");
    check(r.ranges[1].data == "sub/entry.bin", "nested data path");
    check(r.ranges[1].expect == std::vector<std::uint8_t>{0xDE, 0xAD, 0xBE, 0xEF}, "expect bytes with spaces");
    check(r.ranges[2].offset == 77u, "decimal string offset");
    check(r.ranges[2].has_expect_sha256 && r.ranges[2].expect_sha256[0] == 0xE3u, "expect_sha256");
    check(r.ranges[2].index == 2u, "range index");
    check(br::fold_key(r.ranges[0].file) == "x64/audio/sfx/resident.rpf", "fold key");
}

void test_parse_rejects() {
    const auto rejects = [](std::string_view text, const char* what) {
        const auto r = br::parse_manifest(text);
        check(!r.ok && r.ranges.empty(), what);
    };
    rejects(R"({"schema":"vise.byte_ranges.v2","ranges":[{"file":"a","offset":0,"data":"b"}]})", "wrong schema");
    rejects(R"({"ranges":[{"file":"a","offset":0,"data":"b"}]})", "missing schema");
    rejects(R"({"schema":"vise.byte_ranges.v1","ranges":[]})", "empty ranges");
    rejects(R"({"schema":"vise.byte_ranges.v1","ranges":[{"file":"a","offset":0,"data":"b"}],"x":1})",
            "unknown top-level key");
    rejects(manifest_with(R"({"file":"a","offset":0,"data":"b","expected":"00"})"), "unknown range key");
    rejects(manifest_with(R"({"file":"../a","offset":0,"data":"b"})"), "dot-dot title path");
    rejects(manifest_with(R"({"file":"/a","offset":0,"data":"b"})"), "absolute title path");
    rejects(manifest_with(R"({"file":"C:/game/a.rpf","offset":0,"data":"b"})"), "drive letter");
    rejects(manifest_with(R"({"file":"common:/data/a.meta","offset":0,"data":"b"})"), "mount prefix");
    rejects(manifest_with(R"({"file":"a//b","offset":0,"data":"b"})"), "empty segment");
    rejects(manifest_with(R"({"file":"a","offset":0,"data":"../b"})"), "data escapes the package");
    rejects(manifest_with(R"({"file":"data/tex/pool0.TTPF","offset":0,"data":"b"})"),
            "a texture pool is vise-textures' file");
    rejects(manifest_with(R"({"file":"a","offset":-1,"data":"b"})"), "negative offset");
    rejects(manifest_with(R"({"file":"a","offset":1.5,"data":"b"})"), "fractional offset");
    rejects(manifest_with(R"({"file":"a","offset":"0xZZ","data":"b"})"), "bad hex offset");
    rejects(manifest_with(R"({"file":"a","offset":"0x10000000000000000","data":"b"})"), "offset over 64 bits");
    rejects(manifest_with(R"({"file":"a","data":"b"})"), "missing offset");
    rejects(manifest_with(R"({"file":"a","offset":0,"data":"b","expect":"ABC"})"), "odd hex digits");
    rejects(manifest_with(R"({"file":"a","offset":0,"data":"b","expect":"A B"})"), "byte split by a space");
    rejects(manifest_with(R"({"file":"a","offset":0,"data":"b","expect_sha256":"00"})"), "short sha256");
    rejects(manifest_with(R"({"file":"a","offset":0,"data":"b"})") + "x", "trailing characters");
    rejects(manifest_with(std::string(R"({"file":"a","offset":0,"data":"b","expect":")") +
                          std::string(2u * (br::kMaxExpectBytes + 1u), 'a') + "\"}"),
            "expect over 4096 bytes");
    rejects(manifest_with(R"({"file":")" + std::string(251u, 'a') + R"(","offset":0,"data":"b"})"),
            "path over 250 bytes");
}

void test_overlaps() {
    br::RangeSet set;
    std::vector<br::Overlap> overlaps;
    check(set.add(10u, bytes_of(10u, 0xAA), 0u, &overlaps), "add first");
    check(overlaps.empty(), "no overlap yet");
    check(set.add(15u, bytes_of(10u, 0xBB), 1u, &overlaps), "add overlapping");
    check(set.pieces().size() == 2u, "two pieces");
    check(set.pieces()[0].offset == 10u && set.pieces()[0].size == 5u && set.pieces()[0].origin == 0u,
          "earlier range cut at the later one");
    check(set.pieces()[1].offset == 15u && set.pieces()[1].size == 10u && set.pieces()[1].origin == 1u,
          "later range whole");
    check(overlaps.size() == 1u && overlaps[0].earlier == 0u && overlaps[0].later == 1u && overlaps[0].offset == 15u &&
              overlaps[0].size == 5u,
          "overlap reported");

    // A later range inside an earlier one splits it in three.
    br::RangeSet inner;
    auto ramp = std::make_shared<std::vector<std::uint8_t>>(100u);
    for (std::size_t i = 0; i < ramp->size(); ++i) {
        (*ramp)[i] = static_cast<std::uint8_t>(i);
    }
    (void)inner.add(0u, ramp, 0u);
    (void)inner.add(40u, bytes_of(10u, 0xFF), 1u);
    check(inner.pieces().size() == 3u, "split in three");
    check(inner.pieces()[2].offset == 50u && inner.pieces()[2].bytes_at == 50u && inner.pieces()[2].size == 50u,
          "right remnant keeps its own bytes");
    std::vector<std::uint8_t> file(120u, 0u);
    check(inner.splice(0u, file) == 100u, "splice counts replaced bytes");
    check(file[39] == 39u && file[40] == 0xFFu && file[49] == 0xFFu && file[50] == 50u && file[99] == 99u &&
              file[100] == 0u,
          "split pieces spliced in place");

    // A later range covering earlier ones replaces them all.
    br::RangeSet cover;
    (void)cover.add(5u, bytes_of(2u, 1u), 0u);
    (void)cover.add(20u, bytes_of(2u, 2u), 1u);
    overlaps.clear();
    (void)cover.add(0u, bytes_of(30u, 3u), 2u, &overlaps);
    check(cover.pieces().size() == 1u && cover.pieces()[0].origin == 2u, "covering range wins whole");
    check(overlaps.size() == 2u, "two overlaps reported");

    // Order of insertion decides, not position.
    br::RangeSet order;
    (void)order.add(50u, bytes_of(10u, 9u), 0u);
    (void)order.add(0u, bytes_of(55u, 8u), 1u);
    check(order.pieces().size() == 2u && order.pieces()[0].offset == 0u && order.pieces()[0].size == 55u &&
              order.pieces()[1].offset == 55u && order.pieces()[1].size == 5u && order.pieces()[1].bytes_at == 5u,
          "later range before an earlier one");

    br::RangeSet bad;
    check(!bad.add(1u, bytes_of(0u, 0u), 0u), "empty range refused");
    check(!bad.add(std::numeric_limits<std::uint64_t>::max() - 1u, bytes_of(4u, 0u), 0u), "wrapping range refused");
    check(bad.empty(), "nothing added");
}

void test_splice_windows() {
    br::RangeSet set;
    (void)set.add(10u, bytes_of(5u, 0xAA), 0u);  // [10, 15)
    (void)set.add(20u, bytes_of(5u, 0xBB), 1u);  // [20, 25)

    check(!set.touches(0u, 10u), "window ending where a range starts");
    check(set.touches(0u, 11u), "window reaching one byte in");
    check(!set.touches(15u, 5u), "window in the gap");
    check(set.touches(24u, 100u), "window starting on a range's last byte");
    check(!set.touches(25u, 100u), "window after the ranges");
    check(!set.touches(12u, 0u), "empty window");

    std::vector<std::uint8_t> w(6u, 0u);  // [12, 18): tail of the first range
    check(set.splice(12u, w) == 3u, "tail of a range");
    check(w[0] == 0xAAu && w[2] == 0xAAu && w[3] == 0u, "tail bytes in place");

    std::vector<std::uint8_t> w2(10u, 0u);  // [13, 23): end of one, start of the other
    check(set.splice(13u, w2) == 5u, "window spanning two ranges");
    check(w2[0] == 0xAAu && w2[1] == 0xAAu && w2[2] == 0u && w2[6] == 0u && w2[7] == 0xBBu && w2[9] == 0xBBu,
          "both partial overlaps in place");

    std::vector<std::uint8_t> w3(1u, 0u);
    check(set.splice(24u, w3) == 1u && w3[0] == 0xBBu, "single last byte");
    check(set.splice(25u, w3) == 0u, "byte after the last range");

    std::vector<std::uint8_t> w4(4u, 0x11u);
    check(set.splice(std::numeric_limits<std::uint64_t>::max() - 1u, w4) == 0u && w4[0] == 0x11u,
          "window at the top of the offset space");

    std::vector<std::uint8_t> none;
    check(set.splice(10u, none) == 0u, "empty window");
}

void test_open_path_match() {
    br::Snapshot snap;
    br::TitleFile a;
    a.rel = "x64/a.rpf";
    a.key = "x64/a.rpf";
    a.open_suffix = L"\\x64\\a.rpf";
    snap.files.push_back(a);
    br::TitleFile b;
    b.rel = "update/x64/a.rpf";
    b.key = "update/x64/a.rpf";
    b.open_suffix = L"\\update\\x64\\a.rpf";
    snap.files.push_back(b);
    br::TitleFile c;
    c.rel = "common.rpf";
    c.key = "common.rpf";
    c.open_suffix = L"\\common.rpf";
    c.open_full = L"c:\\games\\gta6\\common.rpf";
    snap.files.push_back(c);

    check(snap.match_open_path(L"D:\\Game\\X64\\A.RPF") == &snap.files[0], "suffix match, any case");
    check(snap.match_open_path(L"D:/Game/x64/a.rpf") == &snap.files[0], "forward slashes");
    check(snap.match_open_path(L"\\\\?\\D:\\Game\\x64\\.\\a.rpf") == &snap.files[0], "long prefix and dot step");
    check(snap.match_open_path(L"D:\\Game\\update\\x64\\a.rpf") == &snap.files[1], "longest suffix wins");
    check(snap.match_open_path(L"D:\\Game\\xx64\\a.rpf") == nullptr, "needs a directory boundary");
    check(snap.match_open_path(L"x64\\a.rpf") == nullptr, "relative path without a boundary");
    check(snap.match_open_path(L"C:\\Games\\GTA6\\common.rpf") == &snap.files[2], "full path");
    check(snap.match_open_path(L"D:\\Game\\x64\\b.rpf") == nullptr, "other file");
    snap.excluded.push_back(L"d:\\runner\\mods\\");
    check(snap.match_open_path(L"D:\\Runner\\mods\\g\\x64\\a.rpf") == nullptr, "loose override under mods/");
    check(snap.match_open_path(L"D:\\Runner\\modsx\\x64\\a.rpf") == &snap.files[0], "only below the folder");
    check(snap.match_open_path(L"D:\\Runner\\game\\..\\mods\\g\\x64\\a.rpf") == nullptr,
          "dot-dot into an excluded folder");
    check(snap.match_open_path(L"D:\\Runner\\mods\\..\\game\\x64\\a.rpf") == &snap.files[0],
          "dot-dot out of an excluded folder");
    check(snap.match_open_path(L"D:\\Game\\x64\\..\\x64\\a.rpf") == &snap.files[0], "dot-dot inside the path");
}

void test_stock_read_path() {
    br::TitleFile file;
    file.path = L"D:\\Game\\data.rpf";
    file.open_suffix = L"\\data.rpf";
    const auto missing = [](const std::wstring&) { return true; };
    const auto present = [](const std::wstring&) { return false; };
    check(br::stock_read_path(L"G:\\data.rpf", file, present) == L"G:\\data.rpf", "the file the title opened");
    check(br::stock_read_path(L"G:\\data.rpf", file, missing) == file.path.wstring(),
          "a drive only the title sees: the title file checked at load");
    check(br::stock_read_path(L"\\\\?\\g:/x/../DATA.rpf", file, missing) == file.path.wstring(),
          "the same file, spelled another way");
    for (const wchar_t* const other : {L"G:\\update\\data.rpf", L"G:\\mods\\x\\data.rpf", L"\\\\host\\share\\data.rpf",
                                       L"\\data.rpf", L"G:data.rpf", L"G:\\xdata.rpf"}) {
        check(br::stock_read_path(other, file, missing) == other, "another file that ends the same");
    }
    br::TitleFile nested;
    nested.path = L"D:\\Game\\x64\\a.rpf";
    nested.open_suffix = L"\\x64\\a.rpf";
    check(br::stock_read_path(L"G:\\x64\\a.rpf", nested, missing) == nested.path.wstring(), "file in a folder");
    check(br::stock_read_path(L"G:\\update\\x64\\a.rpf", nested, missing) == L"G:\\update\\x64\\a.rpf",
          "another folder's file of the same name");
    check(br::stock_path_holds(L"G:\\x64\\a.rpf", nested.path.wstring(), nested), "Rescan, same file");
    br::TitleFile root;
    root.path = L"D:\\Game\\a.rpf";
    root.open_suffix = L"\\a.rpf";
    check(!br::stock_path_holds(L"G:\\x64\\a.rpf", nested.path.wstring(), root),
          "Rescan leaves only ranges of another file");
    check(br::stock_path_holds(L"E:\\x64\\a.rpf", L"E:\\x64\\a.rpf", root), "read from the path the title opened");
    file.path.clear();
    check(br::stock_read_path(L"G:\\data.rpf", file, missing) == L"G:\\data.rpf", "no title path known");
}

void test_ds_request_servable() {
    check(br::ds_request_servable(false, 4096u, 4096u), "plain read");
    check(br::ds_request_servable(true, 5583u, 65536u), "zlib read");
    check(br::ds_request_servable(true, 65536u, 65536u), "zlib read of equal sizes");
    check(!br::ds_request_servable(false, 5583u, 65536u), "packed in an unknown way");
}

void test_fold_open_path() {
    check(br::fold_open_path(L"C:\\A\\..\\..\\b") == L"c:\\b", "dot-dot stops at the root");
    check(br::fold_open_path(L"..\\a\\.\\b") == L"..\\a\\b", "relative dot-dot kept");
    check(br::fold_open_path(L"\\\\server\\share\\x\\..\\y") == L"\\\\server\\share\\y", "UNC path");
    check(br::fold_open_path(L"\\\\?\\C:\\Game\\.\\A.rpf") == L"c:\\game\\a.rpf", "long prefix");
    check(br::fold_open_path(L"c:a\\b") == L"c:a\\b", "drive-relative path");
}

void test_utf8_paths() {
    std::string out;
    std::string error;
    check(!br::normalize_relative(std::string("x64/\xC3\x28.rpf"), out, error) && error == "not valid UTF-8",
          "invalid UTF-8 path refused");
    check(!br::normalize_relative(std::string("x64/\xED\xA0\x80.rpf"), out, error), "surrogate refused");
    check(br::normalize_relative("x64/caf\xC3\xA9.rpf", out, error) && out == "x64/caf\xC3\xA9.rpf",
          "valid UTF-8 path kept");
    const auto r = br::parse_manifest(manifest_with("{\"file\":\"a\xFF.rpf\",\"offset\":0,\"data\":\"b\"}"));
    check(!r.ok && r.error.find("not valid UTF-8") != std::string::npos, "manifest with invalid UTF-8 rejected");
}

void test_build_matches_add() {
    // Pseudo-random layers: build() must give the same bytes as add() one by one.
    std::uint32_t seed = 12345u;
    const auto next = [&seed](std::uint32_t mod) {
        seed = seed * 1103515245u + 12345u;
        return (seed >> 8) % mod;
    };
    for (int round = 0; round < 50; ++round) {
        std::vector<br::Layer> layers;
        br::RangeSet by_add;
        const std::uint32_t count = 1u + next(12u);
        for (std::uint32_t i = 0; i < count; ++i) {
            const std::uint64_t offset = next(200u);
            const auto size = static_cast<std::size_t>(1u + next(40u));
            auto bytes = std::make_shared<std::vector<std::uint8_t>>(size);
            for (std::size_t k = 0; k < size; ++k) {
                (*bytes)[k] = static_cast<std::uint8_t>(i * 16u + k);
            }
            layers.push_back(br::Layer{offset, bytes, i});
            (void)by_add.add(offset, bytes, i);
        }
        br::RangeSet built;
        built.build(layers);
        std::vector<std::uint8_t> a(256u, 0xEEu);
        std::vector<std::uint8_t> b(256u, 0xEEu);
        (void)by_add.splice(0u, a);
        (void)built.splice(0u, b);
        check(a == b, "build() and add() give the same bytes");
        check(built.covered_bytes() == by_add.covered_bytes(), "build() and add() cover the same bytes");
        bool sorted = true;
        for (std::size_t k = 1; k < built.pieces().size(); ++k) {
            sorted = sorted && built.pieces()[k - 1].end() <= built.pieces()[k].offset;
        }
        check(sorted, "built pieces sorted and apart");
    }

    // Three layers over one stretch: the report names the winner over the next one down.
    br::RangeSet stack;
    std::vector<br::Overlap> overlaps;
    stack.build({{0u, bytes_of(10u, 1u), 0u}, {0u, bytes_of(10u, 2u), 1u}, {5u, bytes_of(10u, 3u), 2u}}, &overlaps);
    check(stack.pieces().size() == 2u && stack.pieces()[0].origin == 1u && stack.pieces()[0].size == 5u &&
              stack.pieces()[1].origin == 2u && stack.pieces()[1].offset == 5u && stack.pieces()[1].size == 10u,
          "stacked layers resolved");
    check(overlaps.size() == 2u && overlaps[0].later == 1u && overlaps[0].earlier == 0u && overlaps[0].size == 5u &&
              overlaps[1].later == 2u && overlaps[1].earlier == 1u && overlaps[1].offset == 5u &&
              overlaps[1].size == 5u,
          "one overlap per stretch, against the layer it hides");

    // Adjacent stretches of one layer stay one piece.
    br::RangeSet split;
    split.build({{0u, bytes_of(30u, 1u), 0u}, {10u, bytes_of(5u, 2u), 1u}, {10u, bytes_of(5u, 3u), 2u}});
    check(split.pieces().size() == 3u && split.pieces()[2].bytes_at == 15u, "remnant after the stack");
}

void test_window_digest() {
    br::RangeSet one;
    br::RangeSet same;
    br::RangeSet moved;
    (void)one.add(10u, bytes_of(4u, 7u), 0u);
    (void)same.add(10u, bytes_of(4u, 7u), 5u);
    (void)moved.add(11u, bytes_of(4u, 7u), 0u);
    check(one.window_digest(0u, 64u) == same.window_digest(0u, 64u), "same bytes, same digest");
    check(one.window_digest(0u, 64u) != moved.window_digest(0u, 64u), "moved range, other digest");
    check(one.window_digest(0u, 64u) != one.window_digest(1u, 64u), "other window start, other digest");
    check(one.window_digest(20u, 8u) == br::RangeSet{}.window_digest(20u, 8u), "window without ranges");
}

void test_data_links() {
    const auto root = make_root("links");
    const auto game = root / "game";
    write_file(game / "a.rpf", "0123456789");
    write_file(root / "outside" / "payload.bin", "XX");
    const auto ranges = root / "packages" / "lnk" / "ranges";
    write_file(ranges / "ranges.json", manifest_with(R"(
        {"file":"a.rpf","offset":0,"data":"link/payload.bin"},
        {"file":"a.rpf","offset":4,"data":"direct.bin"})"));
    write_file(ranges / "direct.bin", "YY");
    std::error_code ec;
    std::filesystem::create_directory_symlink(root / "outside", ranges / "link", ec);
    if (ec) {
        std::fprintf(stderr, "note: no symlinks here (%s); link case not run\n", ec.message().c_str());
    } else {
        br::LoadReport report;
        const auto snap = br::load({{"lnk", ranges}}, game, report);
        check(report.loaded == 1u && report.skipped == 1u, "data behind a linked folder skipped");
        check(!report.messages.empty() && report.messages[0].find("reached through a link") != std::string::npos,
              "link skip reason");
        const br::TitleFile* a = snap->find_key("a.rpf");
        check(a != nullptr && a->ranges.covered_bytes() == 2u && a->ranges.pieces()[0].offset == 4u,
              "only the direct range loaded");
    }
    std::filesystem::remove_all(root, ec);
}

void test_load() {
    const auto root = make_root("load");
    const auto game = root / "game";
    const auto pkgs = root / "packages";
    std::string stock(64u, '\0');
    for (std::size_t i = 0; i < stock.size(); ++i) {
        stock[i] = static_cast<char>('A' + (i % 26u));
    }
    write_file(game / "x64" / "audio" / "bank.rpf", stock);
    write_file(game / "other.rpf", "0123456789");

    // Package "aaa" (loads first) changes bytes 8..16 and checks the stock bytes.
    write_file(pkgs / "aaa" / "ranges" / "one.bin", "11111111");
    write_file(pkgs / "aaa" / "ranges" / "ranges.json", manifest_with(R"(
        {"file":"x64/audio/bank.rpf","offset":8,"data":"one.bin","expect":"494A4B4C4D4E4F50"},
        {"file":"x64/audio/bank.rpf","offset":30,"data":"one.bin","expect":"0000000000000000"},
        {"file":"x64/audio/bank.rpf","offset":60,"data":"one.bin"},
        {"file":"missing.rpf","offset":0,"data":"one.bin"},
        {"file":"other.rpf","offset":0,"data":"absent.bin"})"));
    // Package "bbb" (loads later) overlaps bytes 12..20 and wins there.
    write_file(pkgs / "bbb" / "ranges" / "two.bin", "22222222");
    write_file(pkgs / "bbb" / "ranges" / "ranges.json", manifest_with(R"(
        {"file":"x64\\audio\\bank.rpf","offset":"0xC","data":"two.bin",
         "expect_sha256":"0000000000000000000000000000000000000000000000000000000000000000"},
        {"file":"x64/audio/bank.rpf","offset":12,"data":"two.bin"},
        {"file":"other.rpf","offset":2,"data":"two.bin"})"));
    // Package "ccc" has a broken manifest; nothing of it loads.
    write_file(pkgs / "ccc" / "ranges" / "ranges.json", "{\"schema\":\"vise.byte_ranges.v1\"");

    const std::vector<br::PackageRanges> order{
        {"aaa", pkgs / "aaa" / "ranges"},
        {"bbb", pkgs / "bbb" / "ranges"},
        {"ccc", pkgs / "ccc" / "ranges"},
        {"ddd", pkgs / "ddd" / "ranges"},  // no ranges folder: not counted
    };
    br::LoadReport report;
    const auto snap = br::load(order, game, report, {root / "mods"});
    check(report.manifests == 3u && report.bad_manifests == 1u, "three manifests, one rejected");
    check(report.loaded == 3u, "three ranges loaded");
    // stock mismatch (expect), past the end, missing title file, missing data, sha mismatch
    check(report.skipped == 5u, "five ranges skipped");
    check(report.overlaps == 1u, "one overlap");
    check(report.files == 2u && snap->files.size() == 2u, "two title files");
    check(report.messages.size() == 7u, "a message per skip, overlap and rejected manifest");
    bool sha_reason = false;
    for (const std::string& m : report.messages) {
        if (m.rfind("bbb ranges[0] x64/audio/bank.rpf: the title file differs from what the range expects", 0) == 0u) {
            sha_reason = true;
        }
    }
    check(sha_reason, "the sha256 range is skipped for its stock bytes, not a missing file");
    const br::TitleFile* bank = snap->find_key("x64/audio/bank.rpf");
    check(bank != nullptr, "bank found by key");
    if (bank != nullptr) {
        check(bank->size == 64u, "title size recorded");
        std::vector<std::uint8_t> read(stock.begin(), stock.end());
        check(bank->ranges.splice(0u, read) == 12u, "12 bytes replaced");
        const std::string got(read.begin(), read.end());
        check(got.substr(0, 8) == stock.substr(0, 8), "bytes before the ranges are stock");
        check(got.substr(8, 4) == "1111", "earlier package where it alone writes");
        check(got.substr(12, 8) == "22222222", "later package wins the overlap");
        check(got.substr(20) == stock.substr(20), "bytes after the ranges are stock");

        // A read window that starts inside the later range and ends after it.
        std::vector<std::uint8_t> window(stock.begin() + 18, stock.begin() + 26);
        check(bank->ranges.splice(18u, window) == 2u, "window with a partial overlap");
        check(std::string(window.begin(), window.end()) == "22" + stock.substr(20, 6), "partial window bytes");
    }
    const br::TitleFile* other = snap->find_key("other.rpf");
    check(other != nullptr && other->ranges.covered_bytes() == 8u, "other.rpf has the second package's range");
    check(snap->match_open_path((game / "x64" / "audio" / "bank.rpf").wstring()) == bank, "opened by full path");
    check(br::stock_read_path(L"G:\\x64\\audio\\bank.rpf", *bank, [](const std::wstring&) { return true; }) ==
              bank->path.wstring(),
          "a loaded file on a drive only the title sees");
    check(snap->match_open_path((root / "mods" / "g" / "x64" / "audio" / "bank.rpf").wstring()) == nullptr,
          "excluded folder from load()");

    // No game folder: every range is skipped, nothing is served.
    br::LoadReport none;
    const auto empty = br::load(order, {}, none);
    check(empty->empty() && none.loaded == 0u && none.skipped == 8u, "no game folder skips all ranges");

    const std::string line = br::format_summary(report, "initial scan");
    check(line.find("3 loaded, 5 skipped, 1 overlap(s), 2 title file(s)") != std::string::npos,
          "summary line");
    check(line.find("1 manifest(s) rejected") != std::string::npos, "summary names rejected manifests");

    std::error_code ec;
    std::filesystem::remove_all(root, ec);
}

}  // namespace

int main() {
    test_sha256();
    test_parse_valid();
    test_parse_rejects();
    test_overlaps();
    test_splice_windows();
    test_open_path_match();
    test_stock_read_path();
    test_ds_request_servable();
    test_fold_open_path();
    test_utf8_paths();
    test_build_matches_add();
    test_window_digest();
    test_load();
    test_data_links();
    std::printf("vise_vfs_byte_range_tests: %d passed, %d failed\n", g_passes, g_failures);
    return g_failures == 0 ? 0 : 1;
}
