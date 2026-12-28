#include <vise/game_backdrop.hpp>

#include <array>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <string>
#include <vector>

namespace {

int fail(const char* msg)
{
    std::fprintf(stderr, "game_backdrop_tests FAIL: %s\n", msg);
    return 1;
}

void push_le32(std::vector<uint8_t>& out, uint32_t v)
{
    out.push_back(static_cast<uint8_t>(v & 0xFFu));
    out.push_back(static_cast<uint8_t>((v >> 8u) & 0xFFu));
    out.push_back(static_cast<uint8_t>((v >> 16u) & 0xFFu));
    out.push_back(static_cast<uint8_t>((v >> 24u) & 0xFFu));
}

void push_le64(std::vector<uint8_t>& out, uint64_t v)
{
    for (unsigned i = 0u; i < 8u; ++i)
        out.push_back(static_cast<uint8_t>((v >> (i * 8u)) & 0xFFu));
}

uint32_t compute_adler32(const uint8_t* data, std::size_t len)
{
    constexpr uint32_t kMod = 65521u;
    uint32_t s1 = 1u;
    uint32_t s2 = 0u;
    for (std::size_t i = 0u; i < len; ++i) {
        s1 = (s1 + data[i]) % kMod;
        s2 = (s2 + s1) % kMod;
    }
    return (s2 << 16u) | s1;
}

// Wraps raw payload in a valid RFC 1950 zlib stream using stored deflate blocks (btype=0).
std::vector<uint8_t> zlib_store(const std::vector<uint8_t>& raw)
{
    std::vector<uint8_t> out;
    out.push_back(0x78u);
    out.push_back(0x01u);
    std::size_t pos = 0u;
    while (pos < raw.size() || (raw.empty() && pos == 0u)) {
        const std::size_t remain = raw.size() - pos;
        const uint16_t chunk = static_cast<uint16_t>(remain > 65535u ? 65535u : remain);
        const bool last = (pos + chunk >= raw.size());
        out.push_back(last ? 1u : 0u);
        out.push_back(static_cast<uint8_t>(chunk & 0xFFu));
        out.push_back(static_cast<uint8_t>((chunk >> 8u) & 0xFFu));
        const uint16_t nchunk = static_cast<uint16_t>(~chunk);
        out.push_back(static_cast<uint8_t>(nchunk & 0xFFu));
        out.push_back(static_cast<uint8_t>((nchunk >> 8u) & 0xFFu));
        out.insert(out.end(), raw.begin() + static_cast<std::ptrdiff_t>(pos),
                   raw.begin() + static_cast<std::ptrdiff_t>(pos + chunk));
        pos += chunk;
        if (last)
            break;
    }
    const uint32_t adl = compute_adler32(raw.data(), raw.size());
    out.push_back(static_cast<uint8_t>((adl >> 24u) & 0xFFu));
    out.push_back(static_cast<uint8_t>((adl >> 16u) & 0xFFu));
    out.push_back(static_cast<uint8_t>((adl >> 8u) & 0xFFu));
    out.push_back(static_cast<uint8_t>(adl & 0xFFu));
    return out;
}

// Encodes linear BC7 blocks into Gfx10 SW_64KB_D (mode=0) or 4KiB (mode=4) tiled layout.
std::vector<uint8_t> tile_bc7(const std::vector<uint8_t>& linear,
                              uint32_t width, uint32_t height, uint32_t tile_bytes)
{
    static constexpr std::array<int8_t, 12> kPat4k = {
        0, 0, 0, 0, -1, -2, 1, 2, -3, 3, -4, 4};
    static constexpr std::array<int8_t, 16> kPat64k = {
        0, 0, 0, 0, 1, -1, 2, -2, -3, 3, -4, 4, -5, 5, -6, 6};
    const int8_t* pat = (tile_bytes == 4096u) ? kPat4k.data() : kPat64k.data();
    const std::size_t pat_len = (tile_bytes == 4096u) ? kPat4k.size() : kPat64k.size();
    auto part = [&](uint32_t v, bool from_x) -> uint32_t {
        uint32_t acc = 0u;
        for (std::size_t bit = 0u; bit < pat_len; ++bit) {
            const int8_t s = pat[bit];
            if (from_x && s > 0)
                acc |= ((v >> static_cast<uint32_t>(s - 1)) & 1u) << bit;
            else if (!from_x && s < 0)
                acc |= ((v >> static_cast<uint32_t>(-s - 1)) & 1u) << bit;
        }
        return acc;
    };

    const uint32_t across = width / 4u;
    const uint32_t down = height / 4u;
    const uint32_t ta = (tile_bytes == 4096u) ? 16u : 64u;
    const uint32_t td = (tile_bytes == 4096u) ? 16u : 64u;
    const uint32_t stored_across = ((across + ta - 1u) / ta) * ta;
    const uint32_t stored_down = ((down + td - 1u) / td) * td;
    const uint32_t tiles_across = stored_across / ta;
    std::vector<uint8_t> out(
        static_cast<std::size_t>(stored_across) * static_cast<std::size_t>(stored_down) * 16u, 0u);
    std::size_t src = 0u;
    for (uint32_t y = 0u; y < down; ++y) {
        const uint32_t row = (y / td) * tiles_across;
        const uint32_t yp = part(y, false);
        for (uint32_t x = 0u; x < across; ++x) {
            const uint32_t ti = row + (x / ta);
            const std::size_t at = static_cast<std::size_t>(ti) * tile_bytes + (part(x, true) | yp);
            std::memcpy(out.data() + at, linear.data() + src, 16u);
            src += 16u;
        }
    }
    return out;
}

bool write_synthetic_pool(const std::filesystem::path& path,
                          uint64_t key,
                          uint32_t width,
                          uint32_t height,
                          uint32_t mode,
                          uint32_t codec,
                          const std::vector<uint8_t>& chunk_payload,
                          uint32_t va_size_bytes)
{
    // Minimal 3-row RDS5 chunk table (2 intervals: dummy + texture chunk).
    constexpr uint32_t kChunkCount = 3u;
    const uint64_t etpf_off = ((24ull + (kChunkCount - 1u) * 8ull + 255ull) / 256ull) * 256ull;
    const uint64_t data_off = ((etpf_off + 16ull + 24ull + 255ull) / 256ull) * 256ull;
    const uint64_t padded_len = ((chunk_payload.size() + 255ull) / 256ull) * 256ull;
    const uint64_t pad = padded_len - chunk_payload.size();
    const uint64_t data_end = data_off + padded_len;
    const uint64_t base_va = 4096ull;
    const uint64_t end_va = base_va + va_size_bytes;

    auto pack_row = [](uint64_t off, uint32_t c, uint64_t va, uint64_t p) -> uint64_t {
        return ((off / 256ull) & 0x3FFFFFFull) |
               ((static_cast<uint64_t>(c) & 0xFu) << 26u) |
               (((va / 4096ull) & 0x3FFFFFull) << 30u) |
               ((p & 0xFFFull) << 52u);
    };

    std::vector<uint8_t> file(static_cast<std::size_t>(data_end), 0u);
    std::memcpy(file.data(), "RDS5", 4u);
    std::vector<uint8_t> hdr;
    push_le32(hdr, kChunkCount);
    push_le64(hdr, end_va);
    push_le64(hdr, pack_row(data_off, 0u, 0ull, 0ull));
    push_le64(hdr, pack_row(data_off, codec, base_va, pad));
    push_le64(hdr, pack_row(data_end, 0u, end_va, 0ull));
    std::memcpy(file.data() + 4u, hdr.data(), hdr.size());

    // ETPF directory
    std::memcpy(file.data() + etpf_off, "ETPF", 4u);
    std::vector<uint8_t> etpf;
    push_le32(etpf, 634u);  // version
    push_le32(etpf, 1u);    // count
    push_le32(etpf, 16u);   // record_bytes
    const uint32_t a = (width - 1u) | ((height - 1u) << 14u) | (1u << 28u);
    const uint32_t b = (98u << 3u) | (mode << 23u);
    const uint32_t c = static_cast<uint32_t>(base_va / 4096ull);
    push_le32(etpf, a);
    push_le32(etpf, b);
    push_le32(etpf, c);
    push_le32(etpf, 0u);
    push_le64(etpf, key);
    std::memcpy(file.data() + etpf_off + 4u, etpf.data(), etpf.size());

    if (!chunk_payload.empty())
        std::memcpy(file.data() + data_off, chunk_payload.data(), chunk_payload.size());

    std::ofstream out(path, std::ios::binary);
    if (!out)
        return false;
    out.write(reinterpret_cast<const char*>(file.data()),
              static_cast<std::streamsize>(file.size()));
    return static_cast<bool>(out);
}

int test_roundtrip_64k_zlib_and_4k_raw()
{
    const auto tmp = std::filesystem::temp_directory_path() / "vise_game_backdrop_tests";
    std::error_code ec;
    std::filesystem::remove_all(tmp, ec);
    std::filesystem::create_directories(tmp, ec);

    // 1. 256x256 BC7_UNORM, 64 KiB tile (SW_64KB_D), zlib-compressed (codec=8)
    {
        constexpr uint32_t w = 256u;
        constexpr uint32_t h = 256u;
        std::vector<uint8_t> expected((w / 4u) * (h / 4u) * 16u);
        for (std::size_t i = 0u; i < expected.size(); ++i)
            expected[i] = static_cast<uint8_t>((i * 37u + 11u) & 0xFFu);

        const auto tiled = tile_bc7(expected, w, h, 65536u);
        const auto compressed = zlib_store(tiled);
        const auto pool_path = tmp / "pool_64k.ttpf";
        if (!write_synthetic_pool(pool_path, 0x7186C9C8F9D86E69ull, w, h, 0u, 8u,
                                  compressed, static_cast<uint32_t>(tiled.size()))) {
            return fail("could not write synthetic 64k pool");
        }

        vise::core::GameBackdropTexture tex{};
        std::string err;
        if (!vise::core::load_game_backdrop_from_pool(
                pool_path, vise::core::kGameBackdropSettingsPalms, tex, err)) {
            std::fprintf(stderr, "load_game_backdrop_from_pool error: %s\n", err.c_str());
            return fail("64k zlib round-trip failed");
        }
        if (tex.width != w || tex.height != h || tex.dxgi_format != 98u ||
            tex.linear_blocks != expected) {
            return fail("64k SW_64KB_D untiled blocks did not match expected linear BC7 data");
        }
    }

    // 2. 64x64 BC7_UNORM, 4 KiB tile (mode=2 -> tile=4096), uncompressed (codec=0)
    {
        constexpr uint32_t w = 64u;
        constexpr uint32_t h = 64u;
        std::vector<uint8_t> expected((w / 4u) * (h / 4u) * 16u);
        for (std::size_t i = 0u; i < expected.size(); ++i)
            expected[i] = static_cast<uint8_t>((i * 53u + 7u) & 0xFFu);

        const auto tiled = tile_bc7(expected, w, h, 4096u);
        const auto pool_path = tmp / "pool_4k.ttpf";
        if (!write_synthetic_pool(pool_path, 0xAA0AB9DB55F68AC8ull, w, h, 2u, 0u,
                                  tiled, static_cast<uint32_t>(tiled.size()))) {
            return fail("could not write synthetic 4k pool");
        }

        vise::core::GameBackdropTexture tex{};
        std::string err;
        if (!vise::core::load_game_backdrop_from_pool(
                pool_path, vise::core::kGameBackdropAlertPalms, tex, err)) {
            std::fprintf(stderr, "load_game_backdrop_from_pool 4k error: %s\n", err.c_str());
            return fail("4k raw round-trip failed");
        }
        if (tex.linear_blocks != expected)
            return fail("4k untiled blocks did not match expected linear BC7 data");
    }

    // 3. Malformed inputs must fail cleanly
    {
        vise::core::GameBackdropTexture tex{};
        std::string err;
        if (vise::core::load_game_backdrop_from_pool(
                tmp / "pool_64k.ttpf", 99u, tex, err)) {
            return fail("out-of-range preset must be rejected");
        }
        if (vise::core::load_game_backdrop_from_pool(
                tmp / "pool_64k.ttpf", vise::core::kGameBackdropFlamingos, tex, err)) {
            return fail("missing key must fail cleanly");
        }
        const auto bad = tmp / "corrupt.ttpf";
        {
            std::ofstream out(bad, std::ios::binary);
            out.write("NOTR", 4);
        }
        if (vise::core::load_game_backdrop_from_pool(
                bad, vise::core::kGameBackdropSettingsPalms, tex, err)) {
            return fail("non-RDS5 file must fail cleanly");
        }
        // Partial chunk coverage (32 KiB instead of required 64 KiB layout) must be rejected.
        std::vector<uint8_t> partial_chunk(32768u, 0x42u);
        const auto partial_pool = tmp / "partial_64k.ttpf";
        if (!write_synthetic_pool(partial_pool, 0x7186C9C8F9D86E69ull, 256u, 256u, 0u, 0u,
                                  partial_chunk, static_cast<uint32_t>(partial_chunk.size()))) {
            return fail("could not write partial synthetic pool");
        }
        if (vise::core::load_game_backdrop_from_pool(
                partial_pool, vise::core::kGameBackdropSettingsPalms, tex, err)) {
            return fail("incomplete RDS5 chunk coverage must be rejected");
        }
    }

    // 4. find_ui_texture_pool locates ttdb_ui.ttpf in vise_root and sibling layouts
    {
        const auto root = tmp / "workspace";
        const auto pkg = root / "game_pkg" / "data" / "ttdb" / "ui";
        const auto runtime = root / "runtimes" / "demo" / "release";
        std::filesystem::create_directories(pkg, ec);
        std::filesystem::create_directories(runtime, ec);
        {
            std::ofstream out(pkg / "ttdb_ui.ttpf", std::ios::binary);
            out.write("RDS5", 4);
        }
        const auto direct = vise::core::find_ui_texture_pool(root / "game_pkg");
        if (direct.empty() || !std::filesystem::equivalent(direct, pkg / "ttdb_ui.ttpf", ec))
            return fail("find_ui_texture_pool failed on direct game directory");
        const auto sibling = vise::core::find_ui_texture_pool(runtime);
        if (sibling.empty() || !std::filesystem::equivalent(sibling, pkg / "ttdb_ui.ttpf", ec))
            return fail("find_ui_texture_pool failed on sibling runtime layout");
    }

    std::filesystem::remove_all(tmp, ec);
    return 0;
}

}  // namespace

int main()
{
    if (const int rc = test_roundtrip_64k_zlib_and_4k_raw(); rc != 0)
        return rc;
    std::printf("VISE game backdrop tests: all passed\n");
    return 0;
}
