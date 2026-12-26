#include "psin_transcoder.hpp"
#include "xml_patch_engine.hpp"

#include <cstdint>
#include <cstring>
#include <iostream>
#include <string>
#include <string_view>
#include <vector>

namespace {

int g_failed = 0;

void check(bool cond, const char* label) {
    if (!cond) {
        std::cerr << "FAIL " << label << '\n';
        ++g_failed;
    }
}

class Blob {
public:
    void bytes(const void* data, std::size_t size) {
        const auto* p = static_cast<const unsigned char*>(data);
        buf.insert(buf.end(), p, p + size);
    }

    void u8(unsigned value) { buf.push_back(static_cast<unsigned char>(value)); }

    void u16(unsigned value) {
        buf.push_back(static_cast<unsigned char>(value & 0xFFu));
        buf.push_back(static_cast<unsigned char>((value >> 8) & 0xFFu));
    }

    void u32(std::uint32_t value) {
        for (int shift = 0; shift < 32; shift += 8) {
            buf.push_back(static_cast<unsigned char>((value >> shift) & 0xFFu));
        }
    }

    void u64(std::uint64_t value) {
        for (int shift = 0; shift < 64; shift += 8) {
            buf.push_back(static_cast<unsigned char>((value >> shift) & 0xFFu));
        }
    }

    void i32(std::int32_t value) { u32(static_cast<std::uint32_t>(value)); }

    void i64(std::int64_t value) { u64(static_cast<std::uint64_t>(value)); }

    void f32(float value) {
        static_assert(sizeof(float) == 4u, "float");
        std::uint32_t bits = 0u;
        std::memcpy(&bits, &value, sizeof(bits));
        u32(bits);
    }

    void be16(unsigned value) {
        buf.push_back(static_cast<unsigned char>((value >> 8) & 0xFFu));
        buf.push_back(static_cast<unsigned char>(value & 0xFFu));
    }

    void be32(std::uint32_t value) {
        buf.push_back(static_cast<unsigned char>((value >> 24) & 0xFFu));
        buf.push_back(static_cast<unsigned char>((value >> 16) & 0xFFu));
        buf.push_back(static_cast<unsigned char>((value >> 8) & 0xFFu));
        buf.push_back(static_cast<unsigned char>(value & 0xFFu));
    }

    void be64(std::uint64_t value) {
        for (int shift = 56; shift >= 0; shift -= 8) {
            buf.push_back(static_cast<unsigned char>((value >> shift) & 0xFFu));
        }
    }

    void pad(std::size_t count, unsigned char fill = 0) { buf.insert(buf.end(), count, fill); }

    std::size_t begin_chunk(char a, char b, char c, char d) {
        buf.push_back(static_cast<unsigned char>(a));
        buf.push_back(static_cast<unsigned char>(b));
        buf.push_back(static_cast<unsigned char>(c));
        buf.push_back(static_cast<unsigned char>(d));
        const std::size_t at = buf.size();
        be32(0u);
        return at;
    }

    void end_chunk(std::size_t size_at) {
        const auto length = static_cast<std::uint32_t>(buf.size() - (size_at - 4u));
        buf[size_at + 0u] = static_cast<unsigned char>((length >> 24) & 0xFFu);
        buf[size_at + 1u] = static_cast<unsigned char>((length >> 16) & 0xFFu);
        buf[size_at + 2u] = static_cast<unsigned char>((length >> 8) & 0xFFu);
        buf[size_at + 3u] = static_cast<unsigned char>(length & 0xFFu);
    }

    void seal() {
        const std::size_t size_at = begin_chunk('C', 'H', 'K', 'S');
        be32(0u);
        be32(0u);
        be32(0x7A707070u);
        const auto total = static_cast<std::uint32_t>(buf.size());
        const std::size_t length_at = size_at + 4u;
        buf[length_at + 0u] = static_cast<unsigned char>((total >> 24) & 0xFFu);
        buf[length_at + 1u] = static_cast<unsigned char>((total >> 16) & 0xFFu);
        buf[length_at + 2u] = static_cast<unsigned char>((total >> 8) & 0xFFu);
        buf[length_at + 3u] = static_cast<unsigned char>(total & 0xFFu);
        end_chunk(size_at);
        const std::string_view view(reinterpret_cast<const char*>(buf.data()), buf.size());
        const std::uint32_t sum = vise_vfs::psin::jenkins_checksum(view, size_at - 4u);
        const std::size_t sum_at = size_at + 8u;
        buf[sum_at + 0u] = static_cast<unsigned char>((sum >> 24) & 0xFFu);
        buf[sum_at + 1u] = static_cast<unsigned char>((sum >> 16) & 0xFFu);
        buf[sum_at + 2u] = static_cast<unsigned char>((sum >> 8) & 0xFFu);
        buf[sum_at + 3u] = static_cast<unsigned char>(sum & 0xFFu);
    }

    std::string str() const { return std::string(reinterpret_cast<const char*>(buf.data()), buf.size()); }

    std::vector<unsigned char> buf;
};

void disk_member(Blob& blob, std::uint32_t name, unsigned disk, unsigned selector, std::uint32_t offset, std::uint32_t extra) {
    blob.be32(name);
    blob.u8(disk);
    blob.u8(static_cast<unsigned>(((offset >> 16) & 0x3u) << 6) | (selector & 0x3Fu));
    blob.be16(offset & 0xFFFFu);
    if ((disk | 2u) == 0x0Eu) {
        blob.be32(extra);
    } else {
        blob.be16(extra & 0xFFFFu);
        blob.be16((extra >> 16) & 0xFFFFu);
    }
}

void member(Blob& blob, std::uint32_t name, std::uint32_t offset, unsigned type, unsigned subtype, std::uint32_t extra) {
    blob.u32(name);
    blob.u32(offset);
    blob.u8(type);
    blob.u8(subtype);
    blob.u16(0u);
    blob.u32(extra);
}

void structure(Blob& blob, std::uint32_t name, std::uint32_t size, unsigned members) {
    blob.u32(name);
    blob.u32(0u);
    blob.u8(0u);
    blob.u8(0u);
    blob.u16(0u);
    blob.pad(4u);
    blob.u64(0xAAAAAAAAAAAAAAAAull);
    blob.u32(size);
    blob.u16(0u);
    blob.u16(members);
}

constexpr std::uint32_t kRoot = 0xA0000001u;
constexpr std::uint32_t kChild = 0xA0000002u;
constexpr std::uint32_t kScale = 0xA0000010u;
constexpr std::uint32_t kCount = 0xA0000011u;
constexpr std::uint32_t kFlags = 0xA0000012u;
constexpr std::uint32_t kVec = 0xA0000013u;
constexpr std::uint32_t kNest = 0xA0000014u;
constexpr std::uint32_t kMode = 0xA0000015u;
constexpr std::uint32_t kLabel = 0xA0000016u;
constexpr std::uint32_t kN16 = 0xA0000017u;
constexpr std::uint32_t kU16 = 0xA0000018u;
constexpr std::uint32_t kEnum = 0xA0000030u;
constexpr std::uint32_t kAlpha = 0xA0000031u;

std::string make_tuning() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    blob.u32(kRoot);
    blob.u32(64u);
    blob.u64(0xAAAAAAAAAAAAAAAAull);
    blob.u32(kChild);
    blob.u32(16u);
    blob.u64(0xAAAAAAAAAAAAAAAAull);
    blob.f32(2.5f);
    blob.i32(7);
    blob.u64(1u);
    blob.f32(1.f);
    blob.f32(2.f);
    blob.f32(3.f);
    blob.f32(4.f);
    blob.u64(1u);
    blob.i32(0);
    blob.pad(20u);
    blob.u64((4ull << 32) | 0u);
    blob.u16(0xFFFEu);
    blob.u16(12u);
    blob.pad(4u);
    blob.end_chunk(psin);

    const std::size_t lsch = blob.begin_chunk('L', 'S', 'C', 'H');
    structure(blob, kRoot, 64u, 7u);
    structure(blob, kChild, 16u, 3u);
    member(blob, 0x00000010u, 0u, 0x00u, 0u, kRoot);
    member(blob, kScale, 0u, 0x21u, 0u, 0u);
    member(blob, kCount, 4u, 0x14u, 0u, 0u);
    member(blob, kFlags, 8u, 0x65u, 0u, 0u);
    member(blob, kVec, 16u, 0x31u, 0u, 0u);
    member(blob, kNest, 32u, 0x05u, 0u, kChild);
    member(blob, kMode, 40u, 0x62u, 0u, kEnum);
    member(blob, kLabel, 0u, 0x42u, 0u, 0u);
    member(blob, kN16, 8u, 0x12u, 0u, 0u);
    member(blob, kU16, 10u, 0x13u, 0u, 0u);
    blob.end_chunk(lsch);

    const std::size_t lenm = blob.begin_chunk('L', 'E', 'N', 'M');
    blob.u32(kEnum);
    blob.u32(0u);
    blob.u64(0xEEEEEEEEEEEEEEEEull);
    blob.u16(1u);
    blob.u8(0u);
    blob.pad(5u);
    blob.i64(0);
    blob.u32(kAlpha);
    blob.u32(0u);
    blob.end_chunk(lenm);

    const std::size_t lsns = blob.begin_chunk('L', 'S', 'N', 'S');
    blob.u32(1u);
    blob.u32(0x00010101u);
    blob.u32(4u);
    blob.bytes("beta", 4u);
    blob.end_chunk(lsns);

    const std::size_t lgid = blob.begin_chunk('L', 'G', 'I', 'D');
    blob.end_chunk(lgid);

    const std::size_t lrsc = blob.begin_chunk('L', 'R', 'S', 'C');
    blob.pad(0x38u);
    blob.u16(2u);
    blob.u16(1u);
    blob.u16(2u);
    blob.pad(0x50u - 0x3Eu);
    blob.end_chunk(lrsc);
    blob.seal();
    return blob.str();
}

std::string make_array() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    blob.u32(kRoot);
    blob.u32(32u);
    blob.u64(0xAAAAAAAAAAAAAAAAull);
    const std::uint64_t pointer = (16ull << 20) | 1ull;
    blob.u64(pointer);
    blob.u64(2u);
    blob.i32(3);
    blob.i32(4);
    blob.pad(8u);
    blob.end_chunk(psin);

    const std::size_t lsch = blob.begin_chunk('L', 'S', 'C', 'H');
    structure(blob, kRoot, 32u, 1u);
    member(blob, kCount, 0u, 0x52u, 0x14u, 0u);
    blob.end_chunk(lsch);

    const std::size_t lenm = blob.begin_chunk('L', 'E', 'N', 'M');
    blob.end_chunk(lenm);
    const std::size_t lsns = blob.begin_chunk('L', 'S', 'N', 'S');
    blob.u32(0u);
    blob.u32(0x00010101u);
    blob.u32(0u);
    blob.end_chunk(lsns);
    const std::size_t lgid = blob.begin_chunk('L', 'G', 'I', 'D');
    blob.end_chunk(lgid);
    const std::size_t lrsc = blob.begin_chunk('L', 'R', 'S', 'C');
    blob.pad(0x38u);
    blob.u16(1u);
    blob.u16(0u);
    blob.u16(1u);
    blob.pad(0x50u - 0x3Eu);
    blob.end_chunk(lrsc);
    blob.seal();
    return blob.str();
}

std::string make_recursive() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    blob.u32(kRoot);
    blob.u32(16u);
    blob.u64(0xAAAAAAAAAAAAAAAAull);
    blob.u64(0u);
    blob.pad(8u);
    blob.end_chunk(psin);
    const std::size_t lsch = blob.begin_chunk('L', 'S', 'C', 'H');
    structure(blob, kRoot, 16u, 1u);
    member(blob, kNest, 0u, 0x05u, 0u, kRoot);
    blob.end_chunk(lsch);
    const std::size_t lenm = blob.begin_chunk('L', 'E', 'N', 'M');
    blob.end_chunk(lenm);
    const std::size_t lsns = blob.begin_chunk('L', 'S', 'N', 'S');
    blob.u32(0u);
    blob.u32(0u);
    blob.u32(0u);
    blob.end_chunk(lsns);
    const std::size_t lgid = blob.begin_chunk('L', 'G', 'I', 'D');
    blob.end_chunk(lgid);
    const std::size_t lrsc = blob.begin_chunk('L', 'R', 'S', 'C');
    blob.pad(0x38u);
    blob.u16(1u);
    blob.u16(0u);
    blob.u16(1u);
    blob.pad(0x50u - 0x3Eu);
    blob.end_chunk(lrsc);
    blob.seal();
    return blob.str();
}

std::string make_oob() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    blob.u32(kRoot);
    blob.u32(16u);
    blob.u64(0xAAAAAAAAAAAAAAAAull);
    blob.pad(16u);
    blob.end_chunk(psin);
    const std::size_t lsch = blob.begin_chunk('L', 'S', 'C', 'H');
    structure(blob, kRoot, 16u, 1u);
    member(blob, kCount, 0x1000u, 0x14u, 0u, 0u);
    blob.end_chunk(lsch);
    const std::size_t lenm = blob.begin_chunk('L', 'E', 'N', 'M');
    blob.end_chunk(lenm);
    const std::size_t lsns = blob.begin_chunk('L', 'S', 'N', 'S');
    blob.u32(0u);
    blob.u32(0u);
    blob.u32(0u);
    blob.end_chunk(lsns);
    const std::size_t lgid = blob.begin_chunk('L', 'G', 'I', 'D');
    blob.end_chunk(lgid);
    const std::size_t lrsc = blob.begin_chunk('L', 'R', 'S', 'C');
    blob.pad(0x38u);
    blob.u16(1u);
    blob.u16(0u);
    blob.u16(1u);
    blob.pad(0x50u - 0x3Eu);
    blob.end_chunk(lrsc);
    blob.seal();
    return blob.str();
}

std::string make_pmap() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    blob.end_chunk(psin);
    const std::size_t pmap = blob.begin_chunk('P', 'M', 'A', 'P');
    blob.be32(0u);
    blob.end_chunk(pmap);
    const std::size_t psch = blob.begin_chunk('P', 'S', 'C', 'H');
    blob.end_chunk(psch);
    const std::size_t psig = blob.begin_chunk('P', 'S', 'I', 'G');
    blob.end_chunk(psig);
    const std::size_t stns = blob.begin_chunk('S', 'T', 'N', 'S');
    blob.u32(0u);
    blob.u32(0x00010101u);
    blob.u32(0u);
    blob.end_chunk(stns);
    blob.seal();
    return blob.str();
}

vise_vfs::psin::NameTable names() {
    vise_vfs::psin::NameTable table;
    table.emplace(kRoot, "Root");
    table.emplace(kChild, "Child");
    table.emplace(kScale, "scale");
    table.emplace(kCount, "count");
    table.emplace(kFlags, "flags");
    table.emplace(kVec, "vec");
    table.emplace(kNest, "child");
    table.emplace(kMode, "mode");
    table.emplace(kLabel, "label");
    table.emplace(kN16, "n16");
    table.emplace(kU16, "u16");
    table.emplace(kEnum, "Mode");
    table.emplace(kAlpha, "Alpha");
    return table;
}

void test_round_trip() {
    const std::string blob = make_tuning();
    vise_vfs::psin::PsinInfo info;
    std::string error;
    check(vise_vfs::psin::inspect_psin(blob, info, error), "inspect tuning");
    check(info.checksum_ok, "checksum ok");
    check(info.sections.size() == 7u, "seven chunks");
    check(info.platform_tag == 0x7A707070u, "platform tag");
    check(!info.pmap_layout, "local layout");

    const vise_vfs::psin::NameTable table = names();
    vise_vfs::psin::TranscodeResult decoded;
    check(vise_vfs::psin::transcode_psin_to_xml(blob, &table, decoded), "transcode tuning");
    const std::string expect =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
        "<Psin><Root><scale value=\"2.5\"/><count value=\"7\"/><flags hex=\"1\">00000001</flags>"
        "<vec x=\"1\" y=\"2\" z=\"3\" w=\"4\"/>"
        "<child><label>beta</label><n16 value=\"-2\"/><u16 value=\"12\"/></child>"
        "<mode>Alpha</mode></Root></Psin>";
    if (decoded.xml != expect) {
        std::cerr << "XML [" << decoded.xml << "]\n";
    }
    check(decoded.xml == expect, "xml shape");

    const char* json =
        R"({"schema":"vise.xml_patch.v1","mod":"demo","priority":1,"target":"common:/data/tuning.ymt","ops":[)"
        R"({"op":"scale_attr","path":"Psin/Root/scale","attr":"value","factor":2},)"
        R"({"op":"bitset_set","path":"Psin/Root/flags","mask":"0x10"},)"
        R"({"op":"set_text","path":"Psin/Root/child/label","value":"zeta"}]})";
    vise_vfs::xml_patch::PatchDocument doc;
    check(vise_vfs::xml_patch::parse_patch_document(json, "demo.vpatch.json", doc, error), "parse patch");
    const vise_vfs::xml_patch::ApplyResult applied =
        vise_vfs::xml_patch::apply_patches(decoded.xml, std::vector<vise_vfs::xml_patch::PatchDocument>{doc});
    if (!applied.ok) {
        for (const std::string& err : applied.report.errors) {
            std::cerr << err << '\n';
        }
    }
    const std::string patched =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
        "<Psin><Root><scale value=\"5\"/><count value=\"7\"/><flags hex=\"1\">00000011</flags>"
        "<vec x=\"1\" y=\"2\" z=\"3\" w=\"4\"/>"
        "<child><label>zeta</label><n16 value=\"-2\"/><u16 value=\"12\"/></child>"
        "<mode>Alpha</mode></Root></Psin>";
    if (applied.xml != patched) {
        std::cerr << "PATCHED [" << applied.xml << "]\n";
    }
    check(applied.ok, "patch ok");
    check(applied.report.applied_ops == 3u, "three ops");
    check(applied.xml == patched, "patched xml");
}

void test_array_and_hash_fallback() {
    const std::string blob = make_array();
    vise_vfs::psin::TranscodeResult decoded;
    check(vise_vfs::psin::transcode_psin_to_xml(blob, nullptr, decoded), "transcode array");
    const std::string expect =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
        "<Psin><_0xA0000001><_0xA0000011><Item value=\"3\"/><Item value=\"4\"/></_0xA0000011></_0xA0000001></Psin>";
    if (decoded.xml != expect) {
        std::cerr << "ARRAY [" << decoded.xml << "] err " << decoded.error << '\n';
    }
    check(decoded.xml == expect, "array xml");
}

void test_rejects() {
    const std::string good = make_tuning();
    vise_vfs::psin::PsinInfo info;
    std::string error;
    vise_vfs::psin::TranscodeResult decoded;

    check(!vise_vfs::psin::inspect_psin(std::string_view(good).substr(0u, 12u), info, error), "truncated");
    check(!vise_vfs::psin::transcode_psin_to_xml("XXXX", nullptr, decoded), "non psin");
    check(decoded.error.find("PSIN") != std::string::npos, "non psin error");

    std::string bad_sum = good;
    bad_sum[8] = static_cast<char>(static_cast<unsigned char>(bad_sum[8]) ^ 0x5Au);
    check(!vise_vfs::psin::inspect_psin(bad_sum, info, error), "bad checksum");
    check(error.find("checksum") != std::string::npos, "checksum error");

    unsigned char tiny[] = {'P', 'S', 'I', 'N', 0, 0, 0, 4};
    check(!vise_vfs::psin::inspect_psin(std::string_view(reinterpret_cast<const char*>(tiny), sizeof(tiny)), info, error),
          "chunk below 8");
    check(error.find("below 8") != std::string::npos, "below 8 error");

    unsigned char huge[8] = {'P', 'S', 'I', 'N', 0x7F, 0, 0, 0};
    check(!vise_vfs::psin::inspect_psin(std::string_view(reinterpret_cast<const char*>(huge), sizeof(huge)), info, error),
          "chunk past end");
    check(error.find("exceeds") != std::string::npos, "exceeds error");

    const std::string oob = make_oob();
    check(vise_vfs::psin::inspect_psin(oob, info, error), "oob still framed");
    check(!vise_vfs::psin::transcode_psin_to_xml(oob, nullptr, decoded), "oob member");
    check(decoded.error.find("offset") != std::string::npos, "offset error");

    const std::string loop = make_recursive();
    check(vise_vfs::psin::inspect_psin(loop, info, error), "loop framed");
    check(!vise_vfs::psin::transcode_psin_to_xml(loop, nullptr, decoded), "recursion");
    check(decoded.error.find("recursion") != std::string::npos, "recursion error");

    const std::string pmap = make_pmap();
    check(vise_vfs::psin::inspect_psin(pmap, info, error), "pmap inspect");
    check(info.pmap_layout, "pmap flag");
    check(info.checksum_ok, "pmap checksum");
    check(!vise_vfs::psin::transcode_psin_to_xml(pmap, nullptr, decoded), "pmap short psch");
    check(decoded.error.find("PSCH") != std::string::npos, "pmap short error");
}

void write_instances(Blob& blob) {
    blob.u32(kRoot);
    blob.u32(64u);
    blob.u64(0xAAAAAAAAAAAAAAAAull);
    blob.u32(kChild);
    blob.u32(16u);
    blob.u64(0xAAAAAAAAAAAAAAAAull);
    blob.f32(2.5f);
    blob.i32(7);
    blob.u64(1u);
    blob.f32(1.f);
    blob.f32(2.f);
    blob.f32(3.f);
    blob.f32(4.f);
    blob.u64(1u);
    blob.i32(0);
    blob.pad(20u);
    blob.u64((4ull << 32) | 0u);
    blob.u16(0xFFFEu);
    blob.u16(12u);
    blob.pad(4u);
}

void write_psch_defs(Blob& blob, std::uint32_t root_off, std::uint32_t child_off, std::uint32_t enum_off) {
    blob.be32(3u);
    blob.be32(kRoot);
    blob.be32(root_off);
    blob.be32(kChild);
    blob.be32(child_off);
    blob.be32(kEnum);
    blob.be32(enum_off);
}

std::string make_portable() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    write_instances(blob);
    blob.end_chunk(psin);

    const std::size_t pmap = blob.begin_chunk('P', 'M', 'A', 'P');
    blob.be32(2u);
    blob.be32(kRoot);
    blob.be32(0u);
    blob.be32(kChild);
    blob.be32(0u);
    blob.end_chunk(pmap);

    const std::size_t psch = blob.begin_chunk('P', 'S', 'C', 'H');
    constexpr std::uint32_t kRootDef = 0x0Cu + 24u;
    constexpr std::uint32_t kChildDef = kRootDef + 0x0Cu + 7u * 12u;
    constexpr std::uint32_t kEnumDef = kChildDef + 0x0Cu + 3u * 12u;
    write_psch_defs(blob, kRootDef, kChildDef, kEnumDef);
    blob.u8(0u);
    blob.u8(0u);
    blob.be16(7u);
    blob.be32(64u);
    blob.be16(0u);
    blob.pad(2u);
    disk_member(blob, 0x00000010u, 0x00u, 0u, 0u, kRoot);
    disk_member(blob, kScale, 0x07u, 0u, 0u, 0u);
    disk_member(blob, kCount, 0x05u, 0u, 4u, 0u);
    disk_member(blob, kFlags, 0x0Fu, 0u, 8u, 0u);
    disk_member(blob, kVec, 0x13u, 0u, 16u, 0u);
    disk_member(blob, kNest, 0x0Cu, 0u, 32u, kChild);
    disk_member(blob, kMode, 0x0Eu, 1u, 40u, kEnum);
    blob.u8(0u);
    blob.u8(0u);
    blob.be16(3u);
    blob.be32(16u);
    blob.be16(0u);
    blob.pad(2u);
    disk_member(blob, kLabel, 0x0Bu, 1u, 0u, 0u);
    disk_member(blob, kN16, 0x03u, 0u, 8u, 0u);
    disk_member(blob, kU16, 0x04u, 0u, 10u, 0u);
    blob.u8(1u);
    blob.u8(0u);
    blob.be16(1u);
    blob.be32(kAlpha);
    blob.pad(4u);
    blob.be64(0u);
    blob.end_chunk(psch);

    const std::size_t psig = blob.begin_chunk('P', 'S', 'I', 'G');
    blob.u32(0x11111111u);
    blob.u32(0x22222222u);
    blob.u32(0x33333333u);
    blob.end_chunk(psig);

    const std::size_t stdn = blob.begin_chunk('S', 'T', 'D', 'N');
    blob.u32(0u);
    blob.u32(0x00010101u);
    blob.u32(0u);
    blob.end_chunk(stdn);

    const std::size_t stns = blob.begin_chunk('S', 'T', 'N', 'S');
    blob.u32(1u);
    blob.u32(0x00010101u);
    blob.u32(4u);
    blob.bytes("beta", 4u);
    blob.end_chunk(stns);
    blob.seal();
    return blob.str();
}

std::string make_portable_broken_def() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    blob.end_chunk(psin);
    const std::size_t pmap = blob.begin_chunk('P', 'M', 'A', 'P');
    blob.be32(0u);
    blob.end_chunk(pmap);
    const std::size_t psch = blob.begin_chunk('P', 'S', 'C', 'H');
    blob.be32(1u);
    blob.be32(kRoot);
    blob.be32(0x00F00000u);
    blob.end_chunk(psch);
    const std::size_t psig = blob.begin_chunk('P', 'S', 'I', 'G');
    blob.end_chunk(psig);
    const std::size_t stns = blob.begin_chunk('S', 'T', 'N', 'S');
    blob.u32(0u);
    blob.u32(0u);
    blob.u32(0u);
    blob.end_chunk(stns);
    blob.seal();
    return blob.str();
}

std::string make_portable_member_overrun() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    blob.end_chunk(psin);
    const std::size_t pmap = blob.begin_chunk('P', 'M', 'A', 'P');
    blob.be32(0u);
    blob.end_chunk(pmap);
    const std::size_t psch = blob.begin_chunk('P', 'S', 'C', 'H');
    blob.be32(1u);
    blob.be32(kRoot);
    blob.be32(0x14u);
    blob.u8(0u);
    blob.u8(0u);
    blob.be16(40u);
    blob.be32(16u);
    blob.be16(0u);
    blob.pad(2u);
    blob.end_chunk(psch);
    const std::size_t psig = blob.begin_chunk('P', 'S', 'I', 'G');
    blob.end_chunk(psig);
    const std::size_t stns = blob.begin_chunk('S', 'T', 'N', 'S');
    blob.u32(0u);
    blob.u32(0u);
    blob.u32(0u);
    blob.end_chunk(stns);
    blob.seal();
    return blob.str();
}

std::string make_portable_bad_schema() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    blob.u32(kRoot);
    blob.u32(16u);
    blob.u64(0u);
    blob.pad(16u);
    blob.end_chunk(psin);
    const std::size_t pmap = blob.begin_chunk('P', 'M', 'A', 'P');
    blob.be32(0u);
    blob.end_chunk(pmap);
    const std::size_t psch = blob.begin_chunk('P', 'S', 'C', 'H');
    blob.be32(0u);
    blob.end_chunk(psch);
    const std::size_t psig = blob.begin_chunk('P', 'S', 'I', 'G');
    blob.end_chunk(psig);
    const std::size_t stns = blob.begin_chunk('S', 'T', 'N', 'S');
    blob.u32(0u);
    blob.u32(0u);
    blob.u32(0x00FFFFFFu);
    blob.end_chunk(stns);
    blob.seal();
    return blob.str();
}

std::string make_portable_enum_overrun() {
    Blob blob;
    const std::size_t psin = blob.begin_chunk('P', 'S', 'I', 'N');
    blob.end_chunk(psin);
    const std::size_t pmap = blob.begin_chunk('P', 'M', 'A', 'P');
    blob.be32(0u);
    blob.end_chunk(pmap);
    const std::size_t psch = blob.begin_chunk('P', 'S', 'C', 'H');
    blob.be32(1u);
    blob.be32(kEnum);
    blob.be32(0x14u);
    blob.u8(1u);
    blob.u8(0u);
    blob.be16(8u);
    blob.end_chunk(psch);
    const std::size_t psig = blob.begin_chunk('P', 'S', 'I', 'G');
    blob.end_chunk(psig);
    const std::size_t stns = blob.begin_chunk('S', 'T', 'N', 'S');
    blob.u32(0u);
    blob.u32(0u);
    blob.u32(0u);
    blob.end_chunk(stns);
    blob.seal();
    return blob.str();
}

void test_name_table() {
    const char* text =
        "# comment\n"
        "\n"
        "// also a comment\r\n"
        "0xA0000001=WitnessInformation\n"
        "0xA0000001=Duplicate\n"
        "0xA0000012 = Flags\n"
        "0xA0000014=CarHandlingData\n"
        "not a mapping\n"
        "0xZZZZ=Nope\n"
        "0xA0000099=\n"
        "0xA0000098=1bad\n"
        "0xA0000010=scale\n";
    vise_vfs::psin::NameTable table;
    check(vise_vfs::psin::load_name_table_text(text, table), "load names");
    check(table.size() == 4u, "four names");
    check(table[kRoot] == "WitnessInformation", "root name");
    check(table[kFlags] == "Flags", "flags name");
    check(table[kNest] == "CarHandlingData", "handling name");
    check(table[kScale] == "scale", "scale name");
    check(table[kRoot] != "Duplicate", "first hash wins");
}

void test_portable() {
    const std::string blob = make_portable();
    vise_vfs::psin::PsinInfo info;
    std::string error;
    check(vise_vfs::psin::inspect_psin(blob, info, error), "inspect portable");
    check(info.pmap_layout, "portable flag");
    check(info.sections.size() == 7u, "portable chunks");
    check(info.sections[4].tag == "STDN", "stdn present");
    check(info.sections[5].tag == "STNS", "stns present");

    vise_vfs::psin::NameTable table;
    const char* text =
        "0xA0000001=WitnessInformation\n"
        "0xA0000010=scale\n"
        "0xA0000011=count\n"
        "0xA0000012=Flags\n"
        "0xA0000013=vec\n"
        "0xA0000014=CarHandlingData\n"
        "0xA0000015=mode\n"
        "0xA0000016=label\n"
        "0xA0000017=n16\n"
        "0xA0000018=u16\n"
        "0xA0000031=Alpha\n";
    check(vise_vfs::psin::load_name_table_text(text, table), "portable names");
    vise_vfs::psin::TranscodeResult decoded;
    check(vise_vfs::psin::transcode_psin_to_xml(blob, &table, decoded), "transcode portable");
    const std::string expect =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
        "<Psin><WitnessInformation><scale value=\"2.5\"/><count value=\"7\"/><Flags hex=\"1\">00000001</Flags>"
        "<vec x=\"1\" y=\"2\" z=\"3\" w=\"4\"/>"
        "<CarHandlingData><label>beta</label><n16 value=\"-2\"/><u16 value=\"12\"/></CarHandlingData>"
        "<mode>Alpha</mode></WitnessInformation></Psin>";
    if (decoded.xml != expect) {
        std::cerr << "PMAP [" << decoded.xml << "] err " << decoded.error << '\n';
    }
    check(decoded.xml == expect, "portable xml");

    const char* json =
        R"({"schema":"vise.xml_patch.v1","mod":"demo","priority":1,"target":"common:/data/handling.ymt","ops":[)"
        R"({"op":"scale_attr","path":"Psin/WitnessInformation/scale","attr":"value","factor":2},)"
        R"({"op":"set_text","path":"Psin/WitnessInformation/CarHandlingData/label","value":"zeta"}]})";
    vise_vfs::xml_patch::PatchDocument doc;
    check(vise_vfs::xml_patch::parse_patch_document(json, "handling.vpatch.json", doc, error), "portable patch parse");
    const vise_vfs::xml_patch::ApplyResult applied =
        vise_vfs::xml_patch::apply_patches(decoded.xml, std::vector<vise_vfs::xml_patch::PatchDocument>{doc});
    if (!applied.ok) {
        for (const std::string& err : applied.report.errors) {
            std::cerr << err << '\n';
        }
    }
    check(applied.ok, "portable patch ok");
    check(applied.xml.find("<scale value=\"5\"/>") != std::string::npos, "scaled");
    check(applied.xml.find("<label>zeta</label>") != std::string::npos, "renamed label");

    vise_vfs::psin::TranscodeResult broken;
    check(!vise_vfs::psin::transcode_psin_to_xml(make_portable_broken_def(), nullptr, broken), "bad def");
    check(broken.error.find("definition") != std::string::npos, "bad def error");
    check(!vise_vfs::psin::transcode_psin_to_xml(make_portable_member_overrun(), nullptr, broken), "member overrun");
    check(broken.error.find("members") != std::string::npos, "member overrun error");
    check(!vise_vfs::psin::transcode_psin_to_xml(make_portable_bad_schema(), nullptr, broken), "bad schema");
    check(broken.error.find("schema") != std::string::npos, "bad schema error");
    check(!vise_vfs::psin::transcode_psin_to_xml(make_portable_enum_overrun(), nullptr, broken), "enum overrun");
    check(broken.error.find("enum") != std::string::npos, "enum overrun error");

    Blob short_map;
    const std::size_t sp = short_map.begin_chunk('P', 'S', 'I', 'N');
    short_map.end_chunk(sp);
    const std::size_t mp = short_map.begin_chunk('P', 'M', 'A', 'P');
    short_map.be32(4u);
    short_map.end_chunk(mp);
    const std::size_t sc = short_map.begin_chunk('P', 'S', 'C', 'H');
    short_map.be32(0u);
    short_map.end_chunk(sc);
    const std::size_t ig = short_map.begin_chunk('P', 'S', 'I', 'G');
    short_map.end_chunk(ig);
    const std::size_t ns = short_map.begin_chunk('S', 'T', 'N', 'S');
    short_map.u32(0u);
    short_map.u32(0u);
    short_map.u32(0u);
    short_map.end_chunk(ns);
    short_map.seal();
    check(!vise_vfs::psin::transcode_psin_to_xml(short_map.str(), nullptr, broken), "pmap records");
    check(broken.error.find("PMAP") != std::string::npos, "pmap records error");

    Blob bad_pool = short_map;
    bad_pool.buf.clear();
    const std::size_t sp2 = bad_pool.begin_chunk('P', 'S', 'I', 'N');
    bad_pool.end_chunk(sp2);
    const std::size_t mp2 = bad_pool.begin_chunk('P', 'M', 'A', 'P');
    bad_pool.be32(0u);
    bad_pool.end_chunk(mp2);
    const std::size_t sc2 = bad_pool.begin_chunk('P', 'S', 'C', 'H');
    bad_pool.be32(0u);
    bad_pool.end_chunk(sc2);
    const std::size_t ig2 = bad_pool.begin_chunk('P', 'S', 'I', 'G');
    bad_pool.end_chunk(ig2);
    const std::size_t ns2 = bad_pool.begin_chunk('S', 'T', 'N', 'S');
    bad_pool.u32(0u);
    bad_pool.u32(0u);
    bad_pool.u32(0x00FFFFFFu);
    bad_pool.end_chunk(ns2);
    bad_pool.seal();
    check(!vise_vfs::psin::transcode_psin_to_xml(bad_pool.str(), nullptr, broken), "stns overrun");
    check(broken.error.find("STNS") != std::string::npos, "stns overrun error");
}

}  // namespace

int main() {
    test_round_trip();
    test_array_and_hash_fallback();
    test_rejects();
    test_name_table();
    test_portable();
    if (g_failed != 0) {
        std::cerr << g_failed << " failed\n";
        return 1;
    }
    std::cout << "psin_transcoder_tests ok\n";
    return 0;
}
