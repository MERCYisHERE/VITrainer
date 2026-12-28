#include <vise/game_backdrop.hpp>

#include <algorithm>
#include <array>
#include <cstring>
#include <fstream>
#include <limits>
#include <span>

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <Windows.h>
#endif

namespace vise::core {

namespace {

constexpr std::array<uint64_t, kGameBackdropPresetCount> kPresetKeys = {
    0x7186C9C8F9D86E69ull,  // native Settings smooth 3-palm silhouette (2048x1024 BC7)
    0xAA0AB9DB55F68AC8ull,  // warning screen halftone palms (2048x1024 BC7)
    0x0F5DBED6896C69C7ull,  // barbed-wire fence (2048x1024 BC7)
    0xD4F2E0FD0B83F7DDull,  // pool float (2048x1024 BC7)
    0x79A450A2AB8566A4ull,  // flamingos (2048x1024 BC7)
};

constexpr uint32_t kDxgiBc7Unorm = 98u;
constexpr uint32_t kDxgiBc7UnormSrgb = 99u;
constexpr uint32_t kMaxBackdropDim = 2048u;
constexpr std::size_t kMaxInflateBytes = 4u * 1024u * 1024u;

uint32_t read_le32(const uint8_t* p) noexcept
{
    uint32_t v = 0u;
    std::memcpy(&v, p, sizeof(v));
    return v;
}

uint32_t adler32(const uint8_t* data, std::size_t len) noexcept
{
    constexpr uint32_t kMod = 65521u;
    uint32_t s1 = 1u;
    uint32_t s2 = 0u;
    for (std::size_t i = 0u; i < len; ++i) {
        s1 += data[i];
        if (s1 >= kMod)
            s1 -= kMod;
        s2 += s1;
        if (s2 >= kMod)
            s2 -= kMod;
    }
    return (s2 << 16u) | s1;
}

// Minimal, zero-dependency, bounds-checked RFC 1950 / RFC 1951 (zlib / DEFLATE) inflater.
struct BitReader {
    const uint8_t* data = nullptr;
    std::size_t size = 0u;
    std::size_t pos = 0u;
    uint32_t bitbuf = 0u;
    uint32_t bitcnt = 0u;

    bool ensure(uint32_t n) noexcept
    {
        while (bitcnt < n) {
            if (pos >= size)
                return false;
            bitbuf |= static_cast<uint32_t>(data[pos++]) << bitcnt;
            bitcnt += 8u;
        }
        return true;
    }

    bool read_bits(uint32_t n, uint32_t& out) noexcept
    {
        if (n == 0u) {
            out = 0u;
            return true;
        }
        if (!ensure(n))
            return false;
        out = bitbuf & ((1u << n) - 1u);
        bitbuf >>= n;
        bitcnt -= n;
        return true;
    }

    void align_byte() noexcept
    {
        const uint32_t drop = bitcnt & 7u;
        bitbuf >>= drop;
        bitcnt -= drop;
    }

    bool read_aligned_bytes(uint8_t* dst, std::size_t count) noexcept
    {
        align_byte();
        while (count > 0u && bitcnt >= 8u) {
            *dst++ = static_cast<uint8_t>(bitbuf & 0xFFu);
            bitbuf >>= 8u;
            bitcnt -= 8u;
            --count;
        }
        if (pos + count > size)
            return false;
        if (count > 0u) {
            std::memcpy(dst, data + pos, count);
            pos += count;
        }
        return true;
    }
};

struct HuffTable {
    static constexpr uint32_t kMaxBits = 15u;
    std::array<uint16_t, kMaxBits + 1u> count{};
    std::array<uint16_t, 320u> symbols{};

    bool build(const uint8_t* lengths, std::size_t num_syms) noexcept
    {
        if (num_syms > symbols.size())
            return false;
        count.fill(0u);
        for (std::size_t i = 0u; i < num_syms; ++i) {
            if (lengths[i] > kMaxBits)
                return false;
            ++count[lengths[i]];
        }
        if (count[0] == num_syms)
            return true;

        int32_t left = 1;
        for (uint32_t len = 1u; len <= kMaxBits; ++len) {
            left <<= 1;
            left -= static_cast<int32_t>(count[len]);
            if (left < 0)
                return false;
        }

        std::array<uint16_t, kMaxBits + 1u> offsets{};
        for (uint32_t len = 1u; len < kMaxBits; ++len)
            offsets[len + 1u] = static_cast<uint16_t>(offsets[len] + count[len]);

        for (std::size_t sym = 0u; sym < num_syms; ++sym) {
            if (lengths[sym] != 0u)
                symbols[offsets[lengths[sym]]++] = static_cast<uint16_t>(sym);
        }
        return true;
    }

    bool decode(BitReader& br, uint32_t& out_sym) const noexcept
    {
        int32_t code = 0;
        int32_t first = 0;
        int32_t index = 0;
        for (uint32_t len = 1u; len <= kMaxBits; ++len) {
            uint32_t bit = 0u;
            if (!br.read_bits(1u, bit))
                return false;
            code |= static_cast<int32_t>(bit);
            const int32_t c = static_cast<int32_t>(count[len]);
            if (code - c < first) {
                const int32_t idx = index + (code - first);
                if (idx < 0 || static_cast<std::size_t>(idx) >= symbols.size())
                    return false;
                out_sym = symbols[static_cast<std::size_t>(idx)];
                return true;
            }
            index += c;
            first = (first + c) << 1;
            code <<= 1;
        }
        return false;
    }
};

bool inflate_block_huffman(BitReader& br,
                           const HuffTable& litlen,
                           const HuffTable& dist,
                           std::vector<uint8_t>& out,
                           std::size_t max_out) noexcept
{
    static constexpr std::array<uint16_t, 29> kLenBase = {
        3,  4,  5,  6,  7,  8,  9,  10, 11,  13,  15,  17,  19,  23, 27,
        31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258};
    static constexpr std::array<uint8_t, 29> kLenExtra = {
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2,
        2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0};
    static constexpr std::array<uint16_t, 30> kDistBase = {
        1,    2,    3,    4,    5,    7,    9,    13,    17,    25,
        33,   49,   65,   97,   129,  193,  257,  385,   513,   769,
        1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577};
    static constexpr std::array<uint8_t, 30> kDistExtra = {
        0, 0, 0, 0, 1, 1, 2, 2,  3,  3,  4,  4,  5,  5,  6,
        6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13};

    for (;;) {
        uint32_t sym = 0u;
        if (!litlen.decode(br, sym))
            return false;
        if (sym < 256u) {
            if (out.size() >= max_out)
                return false;
            out.push_back(static_cast<uint8_t>(sym));
            continue;
        }
        if (sym == 256u)
            return true;
        if (sym > 285u)
            return false;
        const std::size_t lidx = sym - 257u;
        uint32_t extra = 0u;
        if (!br.read_bits(kLenExtra[lidx], extra))
            return false;
        const std::size_t length = static_cast<std::size_t>(kLenBase[lidx]) + extra;

        uint32_t dsym = 0u;
        if (!dist.decode(br, dsym) || dsym >= 30u)
            return false;
        uint32_t dextra = 0u;
        if (!br.read_bits(kDistExtra[dsym], dextra))
            return false;
        const std::size_t distance = static_cast<std::size_t>(kDistBase[dsym]) + dextra;
        if (distance == 0u || distance > out.size() || out.size() + length > max_out)
            return false;
        for (std::size_t i = 0u; i < length; ++i)
            out.push_back(out[out.size() - distance]);
    }
}

bool zlib_inflate(std::span<const uint8_t> src,
                  std::size_t expected_size,
                  std::vector<uint8_t>& out,
                  std::string& error_out)
{
    out.clear();
    if (src.size() < 6u) {
        error_out = "zlib stream truncated";
        return false;
    }
    const uint8_t cmf = src[0];
    const uint8_t flg = src[1];
    if ((cmf & 0x0Fu) != 8u || (cmf >> 4u) > 7u ||
        (((static_cast<uint32_t>(cmf) << 8u) | flg) % 31u) != 0u ||
        (flg & 0x20u) != 0u) {
        error_out = "unsupported zlib header";
        return false;
    }
    if (expected_size == 0u || expected_size > kMaxInflateBytes) {
        error_out = "unexpected inflated size";
        return false;
    }

    out.reserve(expected_size);
    BitReader br{src.data(), src.size() - 4u, 2u, 0u, 0u};

    uint32_t bfinal = 0u;
    do {
        uint32_t btype = 0u;
        if (!br.read_bits(1u, bfinal) || !br.read_bits(2u, btype)) {
            error_out = "truncated deflate block header";
            return false;
        }
        if (btype == 0u) {
            uint8_t hdr[4]{};
            if (!br.read_aligned_bytes(hdr, 4u)) {
                error_out = "truncated stored deflate block";
                return false;
            }
            const uint16_t len = static_cast<uint16_t>(hdr[0] | (static_cast<uint16_t>(hdr[1]) << 8u));
            const uint16_t nlen = static_cast<uint16_t>(hdr[2] | (static_cast<uint16_t>(hdr[3]) << 8u));
            if (static_cast<uint16_t>(len ^ nlen) != 0xFFFFu ||
                out.size() + len > expected_size) {
                error_out = "invalid stored deflate block";
                return false;
            }
            const std::size_t old_sz = out.size();
            out.resize(old_sz + len);
            if (!br.read_aligned_bytes(out.data() + old_sz, len)) {
                error_out = "truncated stored deflate payload";
                return false;
            }
        } else if (btype == 1u) {
            std::array<uint8_t, 288> lit_lens{};
            std::array<uint8_t, 32> dist_lens{};
            for (std::size_t i = 0u; i <= 143u; ++i)
                lit_lens[i] = 8u;
            for (std::size_t i = 144u; i <= 255u; ++i)
                lit_lens[i] = 9u;
            for (std::size_t i = 256u; i <= 279u; ++i)
                lit_lens[i] = 7u;
            for (std::size_t i = 280u; i <= 287u; ++i)
                lit_lens[i] = 8u;
            dist_lens.fill(5u);
            HuffTable lt{};
            HuffTable dt{};
            if (!lt.build(lit_lens.data(), lit_lens.size()) ||
                !dt.build(dist_lens.data(), dist_lens.size()) ||
                !inflate_block_huffman(br, lt, dt, out, expected_size)) {
                error_out = "fixed huffman inflate failed";
                return false;
            }
        } else if (btype == 2u) {
            uint32_t hlit = 0u;
            uint32_t hdist = 0u;
            uint32_t hclen = 0u;
            if (!br.read_bits(5u, hlit) || !br.read_bits(5u, hdist) || !br.read_bits(4u, hclen)) {
                error_out = "truncated dynamic huffman header";
                return false;
            }
            hlit += 257u;
            hdist += 1u;
            hclen += 4u;
            if (hlit > 286u || hdist > 30u) {
                error_out = "invalid dynamic huffman counts";
                return false;
            }
            static constexpr std::array<uint8_t, 19> kOrder = {
                16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15};
            std::array<uint8_t, 19> cl_lens{};
            for (uint32_t i = 0u; i < hclen; ++i) {
                uint32_t v = 0u;
                if (!br.read_bits(3u, v)) {
                    error_out = "truncated code-length table";
                    return false;
                }
                cl_lens[kOrder[i]] = static_cast<uint8_t>(v);
            }
            HuffTable cl_tab{};
            if (!cl_tab.build(cl_lens.data(), cl_lens.size())) {
                error_out = "invalid code-length huffman tree";
                return false;
            }
            const std::size_t total = static_cast<std::size_t>(hlit) + hdist;
            std::array<uint8_t, 320> lens{};
            std::size_t i = 0u;
            while (i < total) {
                uint32_t sym = 0u;
                if (!cl_tab.decode(br, sym)) {
                    error_out = "invalid dynamic huffman length symbol";
                    return false;
                }
                if (sym < 16u) {
                    lens[i++] = static_cast<uint8_t>(sym);
                } else {
                    uint8_t val = 0u;
                    uint32_t rep = 0u;
                    if (sym == 16u) {
                        if (i == 0u || !br.read_bits(2u, rep)) {
                            error_out = "invalid repeat-prev code";
                            return false;
                        }
                        val = lens[i - 1u];
                        rep += 3u;
                    } else if (sym == 17u) {
                        if (!br.read_bits(3u, rep)) {
                            error_out = "invalid repeat-zero code";
                            return false;
                        }
                        rep += 3u;
                    } else if (sym == 18u) {
                        if (!br.read_bits(7u, rep)) {
                            error_out = "invalid repeat-zero-long code";
                            return false;
                        }
                        rep += 11u;
                    } else {
                        error_out = "unexpected code-length symbol";
                        return false;
                    }
                    if (i + rep > total) {
                        error_out = "dynamic huffman length overflow";
                        return false;
                    }
                    for (uint32_t r = 0u; r < rep; ++r)
                        lens[i++] = val;
                }
            }
            HuffTable lt{};
            HuffTable dt{};
            if (!lt.build(lens.data(), hlit) ||
                !dt.build(lens.data() + hlit, hdist) ||
                !inflate_block_huffman(br, lt, dt, out, expected_size)) {
                error_out = "dynamic huffman inflate failed";
                return false;
            }
        } else {
            error_out = "reserved deflate block type";
            return false;
        }
    } while (bfinal == 0u);

    if (out.size() != expected_size) {
        error_out = "inflated size mismatch";
        return false;
    }

    const std::size_t tail = src.size() - 4u;
    const uint32_t expect_adler =
        (static_cast<uint32_t>(src[tail]) << 24u) |
        (static_cast<uint32_t>(src[tail + 1u]) << 16u) |
        (static_cast<uint32_t>(src[tail + 2u]) << 8u) |
        static_cast<uint32_t>(src[tail + 3u]);
    if (adler32(out.data(), out.size()) != expect_adler) {
        error_out = "zlib adler32 mismatch";
        return false;
    }
    return true;
}

uint32_t swizzle_part(const int8_t* pattern, std::size_t n, uint32_t v, bool from_x) noexcept
{
    uint32_t acc = 0u;
    for (std::size_t bit = 0u; bit < n; ++bit) {
        const int8_t shift = pattern[bit];
        if (from_x && shift > 0)
            acc |= ((v >> static_cast<uint32_t>(shift - 1)) & 1u) << bit;
        else if (!from_x && shift < 0)
            acc |= ((v >> static_cast<uint32_t>(-shift - 1)) & 1u) << bit;
    }
    return acc;
}

bool untile_bc7_mip0(std::span<const uint8_t> tiled,
                     uint32_t width,
                     uint32_t height,
                     uint32_t tile_bytes,
                     std::vector<uint8_t>& out_linear)
{
    if ((width & 3u) != 0u || (height & 3u) != 0u || width == 0u || height == 0u)
        return false;
    constexpr uint32_t kElem = 16u;  // BC7 block = 16 bytes
    const uint32_t across = width / 4u;
    const uint32_t down = height / 4u;
    const uint32_t tile_across = (tile_bytes == 4096u) ? 16u : 64u;
    const uint32_t tile_down = (tile_bytes == 4096u) ? 16u : 64u;
    const uint32_t stored_across = ((across + tile_across - 1u) / tile_across) * tile_across;
    const uint32_t stored_down = ((down + tile_down - 1u) / tile_down) * tile_down;
    const std::size_t expected_tiled =
        static_cast<std::size_t>(stored_across) * static_cast<std::size_t>(stored_down) * kElem;
    if (tiled.size() < expected_tiled)
        return false;

    // Gfx10 16-byte-element (128bpp) swizzle patterns:
    // 64 KiB uses AMD RDNA2 SW_64KB_D (x0, y0, x1, y1, y2, x2, ...).
    static constexpr std::array<int8_t, 12> kPat4k = {
        0, 0, 0, 0, -1, -2, 1, 2, -3, 3, -4, 4};
    static constexpr std::array<int8_t, 16> kPat64k = {
        0, 0, 0, 0, 1, -1, 2, -2, -3, 3, -4, 4, -5, 5, -6, 6};
    const int8_t* pat = (tile_bytes == 4096u) ? kPat4k.data() : kPat64k.data();
    const std::size_t pat_len = (tile_bytes == 4096u) ? kPat4k.size() : kPat64k.size();

    std::vector<uint32_t> xparts(across);
    for (uint32_t x = 0u; x < across; ++x)
        xparts[x] = swizzle_part(pat, pat_len, x, true);

    out_linear.resize(static_cast<std::size_t>(across) * static_cast<std::size_t>(down) * kElem);
    const uint32_t tiles_across = stored_across / tile_across;
    std::size_t dst = 0u;
    for (uint32_t y = 0u; y < down; ++y) {
        const uint32_t tile_row = (y / tile_down) * tiles_across;
        const uint32_t ypart = swizzle_part(pat, pat_len, y, false);
        for (uint32_t x = 0u; x < across; ++x) {
            const uint32_t tile_idx = tile_row + (x / tile_across);
            const std::size_t at =
                static_cast<std::size_t>(tile_idx) * tile_bytes + (xparts[x] | ypart);
            if (at + kElem > tiled.size())
                return false;
            std::memcpy(out_linear.data() + dst, tiled.data() + at, kElem);
            dst += kElem;
        }
    }
    return true;
}

bool pool_exists_under(const std::filesystem::path& dir, std::filesystem::path& out_pool)
{
    if (dir.empty())
        return false;
    std::error_code ec;
    const std::filesystem::path cand = dir / "data" / "ttdb" / "ui" / "ttdb_ui.ttpf";
    if (std::filesystem::is_regular_file(cand, ec) && !ec) {
        out_pool = cand;
        return true;
    }
    return false;
}

}  // namespace

std::filesystem::path find_ui_texture_pool(const std::filesystem::path& vise_root)
{
    std::filesystem::path found;
    auto check_dir = [&](const std::filesystem::path& p) -> bool {
        if (pool_exists_under(p, found))
            return true;
        if (p.has_parent_path() && pool_exists_under(p.parent_path() / "game", found))
            return true;
        return false;
    };

    if (check_dir(vise_root))
        return found;

    {
        std::error_code cwd_ec;
        const auto cwd = std::filesystem::current_path(cwd_ec);
        if (!cwd_ec && check_dir(cwd))
            return found;
    }

#ifdef _WIN32
    wchar_t exe_buf[4096]{};
    const DWORD exe_len = GetModuleFileNameW(nullptr, exe_buf, static_cast<DWORD>(std::size(exe_buf)));
    if (exe_len > 0u && exe_len < std::size(exe_buf)) {
        if (check_dir(std::filesystem::path(exe_buf).parent_path()))
            return found;
    }

    if (const wchar_t* cmd = GetCommandLineW()) {
        std::vector<std::wstring> args;
        const wchar_t* cur = cmd;
        while (*cur != L'\0') {
            while (*cur == L' ' || *cur == L'\t')
                ++cur;
            if (*cur == L'\0')
                break;
            std::wstring tok;
            bool in_quotes = false;
            while (*cur != L'\0' && (in_quotes || (*cur != L' ' && *cur != L'\t'))) {
                if (*cur == L'"') {
                    in_quotes = !in_quotes;
                } else {
                    tok.push_back(*cur);
                }
                ++cur;
            }
            if (!tok.empty())
                args.push_back(std::move(tok));
        }
        for (std::size_t i = 1u; i < args.size(); ++i) {
            std::wstring arg = args[i];
            const auto eq = arg.find(L'=');
            if (eq != std::wstring::npos && eq + 1u < arg.size())
                arg = arg.substr(eq + 1u);
            std::error_code ec;
            const std::filesystem::path p(arg);
            if (std::filesystem::is_directory(p, ec) && !ec) {
                if (check_dir(p))
                    return found;
            } else if (std::filesystem::is_regular_file(p, ec) && !ec) {
                if (check_dir(p.parent_path()))
                    return found;
            }
        }
    }

    static constexpr const wchar_t* kEnvVars[] = {
        L"VISE_GAME_DIR", L"GAME_DIR",
    };
    for (const wchar_t* var : kEnvVars) {
        wchar_t val[4096]{};
        const DWORD n = GetEnvironmentVariableW(var, val, static_cast<DWORD>(std::size(val)));
        if (n > 0u && n < std::size(val)) {
            if (check_dir(std::filesystem::path(val)))
                return found;
        }
    }
#endif

    // Bounded ancestor scan for multi-runtime layouts where the host directory sits
    // beside the title package folder under a shared workspace directory.
    std::filesystem::path cur = vise_root;
    for (int up = 0; up < 4 && cur.has_parent_path(); ++up) {
        cur = cur.parent_path();
        if (pool_exists_under(cur, found))
            return found;
        std::error_code ec;
        std::filesystem::directory_iterator it(
            cur, std::filesystem::directory_options::skip_permission_denied, ec);
        const std::filesystem::directory_iterator end;
        int checked = 0;
        for (; !ec && it != end && checked < 32; it.increment(ec), ++checked) {
            std::error_code dec;
            if (it->is_directory(dec) && !dec && pool_exists_under(it->path(), found))
                return found;
        }
    }
    return {};
}

bool load_game_backdrop_from_pool(const std::filesystem::path& pool_path,
                                  uint32_t preset,
                                  GameBackdropTexture& out,
                                  std::string& error_out)
{
    out = {};
    error_out.clear();
    if (preset >= kGameBackdropPresetCount) {
        error_out = "unknown backdrop preset";
        return false;
    }
    const uint64_t target_key = kPresetKeys[preset];

    std::ifstream in(pool_path, std::ios::binary);
    if (!in) {
        error_out = "could not open ttdb_ui.ttpf";
        return false;
    }

    uint8_t head[16]{};
    if (!in.read(reinterpret_cast<char*>(head), sizeof(head)) ||
        std::memcmp(head, "RDS5", 4) != 0) {
        error_out = "invalid RDS5 pool header";
        return false;
    }
    const uint32_t chunk_count = read_le32(head + 4);
    if (chunk_count < 3u || chunk_count > 4000000u) {
        error_out = "invalid RDS5 chunk count";
        return false;
    }

    std::vector<uint64_t> rows(chunk_count);
    if (!in.read(reinterpret_cast<char*>(rows.data()),
                 static_cast<std::streamsize>(chunk_count * sizeof(uint64_t)))) {
        error_out = "truncated RDS5 chunk table";
        return false;
    }

    const uint64_t etpf_off =
        ((24ull + static_cast<uint64_t>(chunk_count - 1u) * 8ull + 255ull) / 256ull) * 256ull;
    in.seekg(static_cast<std::streamoff>(etpf_off), std::ios::beg);
    uint8_t etpf_hdr[16]{};
    if (!in.read(reinterpret_cast<char*>(etpf_hdr), sizeof(etpf_hdr)) ||
        std::memcmp(etpf_hdr, "ETPF", 4) != 0) {
        error_out = "missing ETPF table";
        return false;
    }
    const uint32_t etpf_ver = read_le32(etpf_hdr + 4);
    const uint32_t tex_count = read_le32(etpf_hdr + 8);
    if (etpf_ver != 634u || tex_count == 0u || tex_count > 1000000u) {
        error_out = "unsupported ETPF directory";
        return false;
    }

    const uint64_t records_off = etpf_off + 16ull;
    const uint64_t keys_off = records_off + static_cast<uint64_t>(tex_count) * 16ull;
    in.seekg(static_cast<std::streamoff>(keys_off), std::ios::beg);
    std::vector<uint64_t> keys(tex_count);
    if (!in.read(reinterpret_cast<char*>(keys.data()),
                 static_cast<std::streamsize>(tex_count * sizeof(uint64_t)))) {
        error_out = "truncated ETPF key table";
        return false;
    }

    const auto it = std::lower_bound(keys.begin(), keys.end(), target_key);
    if (it == keys.end() || *it != target_key) {
        error_out = "backdrop key not found in ttdb_ui.ttpf";
        return false;
    }
    const std::size_t tex_idx = static_cast<std::size_t>(it - keys.begin());

    in.seekg(static_cast<std::streamoff>(records_off + tex_idx * 16ull), std::ios::beg);
    uint8_t rec[16]{};
    if (!in.read(reinterpret_cast<char*>(rec), sizeof(rec))) {
        error_out = "could not read ETPF record";
        return false;
    }
    const uint32_t a = read_le32(rec);
    const uint32_t b = read_le32(rec + 4);
    const uint32_t c = read_le32(rec + 8);
    const uint32_t width = (a & 0x3FFFu) + 1u;
    const uint32_t height = ((a >> 14u) & 0x3FFFu) + 1u;
    const uint32_t mips = (a >> 28u) + (b & 7u);
    const uint32_t fmt = (b >> 3u) & 0x7Fu;
    const uint32_t mode = b >> 23u;
    const uint32_t base_pages = c & 0x1FFFFFu;
    if (width == 0u || height == 0u || width > kMaxBackdropDim || height > kMaxBackdropDim ||
        (width & 3u) != 0u || (height & 3u) != 0u || mips != 1u ||
        (fmt != kDxgiBc7Unorm && fmt != kDxgiBc7UnormSrgb) ||
        base_pages == 0u || base_pages == 0x1FFFFFu) {
        error_out = "unsupported backdrop texture descriptor";
        return false;
    }
    const uint64_t base_va = static_cast<uint64_t>(base_pages) * 4096ull;
    const uint32_t tile_bytes = (((mode >> 1u) & 0xFu) == 0u) ? 65536u : 4096u;
    const uint32_t tile_across = (tile_bytes == 4096u) ? 16u : 64u;
    const uint32_t tile_down = (tile_bytes == 4096u) ? 16u : 64u;
    const uint32_t stored_across = (((width / 4u) + tile_across - 1u) / tile_across) * tile_across;
    const uint32_t stored_down = (((height / 4u) + tile_down - 1u) / tile_down) * tile_down;
    const std::size_t layout_size =
        static_cast<std::size_t>(stored_across) * static_cast<std::size_t>(stored_down) * 16u;
    if (layout_size == 0u || layout_size > kMaxInflateBytes) {
        error_out = "backdrop texture too large";
        return false;
    }

    // Locate the chunk(s) contiguously covering [base_va, base_va + layout_size).
    std::vector<uint8_t> tiled(layout_size, 0u);
    uint64_t covered_end = base_va;
    for (uint32_t i = 0u; i + 1u < chunk_count; ++i) {
        const uint64_t word = rows[i];
        const uint64_t next = rows[i + 1u];
        const uint64_t va = ((word >> 30u) & 0x3FFFFFull) * 4096ull;
        const uint64_t va_end = ((next >> 30u) & 0x3FFFFFull) * 4096ull;
        if (va_end <= base_va)
            continue;
        if (va >= base_va + layout_size)
            break;
        if (va != covered_end || va_end > base_va + layout_size || va_end <= va) {
            error_out = "misaligned backdrop chunk span";
            return false;
        }
        const uint64_t off = (word & 0x3FFFFFFull) * 256ull;
        const uint64_t end = (next & 0x3FFFFFFull) * 256ull;
        const uint32_t codec = static_cast<uint32_t>((word >> 26u) & 0xFu);
        const uint64_t pad = word >> 52u;
        if (end <= off || end - off <= pad) {
            error_out = "invalid backdrop chunk bounds";
            return false;
        }
        const std::size_t comp_len = static_cast<std::size_t>((end - off) - pad);
        const std::size_t chunk_va_size = static_cast<std::size_t>(va_end - va);
        if (comp_len > kMaxInflateBytes) {
            error_out = "oversized compressed chunk";
            return false;
        }
        std::vector<uint8_t> raw_chunk(comp_len);
        in.seekg(static_cast<std::streamoff>(off), std::ios::beg);
        if (!in.read(reinterpret_cast<char*>(raw_chunk.data()),
                     static_cast<std::streamsize>(comp_len))) {
            error_out = "failed reading backdrop chunk";
            return false;
        }
        const std::size_t dst_off = static_cast<std::size_t>(va - base_va);
        if (codec == 0u) {
            if (raw_chunk.size() != chunk_va_size) {
                error_out = "uncompressed chunk size mismatch";
                return false;
            }
            std::memcpy(tiled.data() + dst_off, raw_chunk.data(), chunk_va_size);
        } else if (codec == 8u) {
            std::vector<uint8_t> inflated;
            if (!zlib_inflate(raw_chunk, chunk_va_size, inflated, error_out))
                return false;
            std::memcpy(tiled.data() + dst_off, inflated.data(), chunk_va_size);
        } else {
            error_out = "unsupported RDS5 chunk codec";
            return false;
        }
        covered_end = va_end;
    }
    if (covered_end != base_va + layout_size) {
        error_out = "incomplete RDS5 chunk coverage for backdrop texture";
        return false;
    }

    std::vector<uint8_t> linear;
    if (!untile_bc7_mip0(tiled, width, height, tile_bytes, linear)) {
        error_out = "failed untiling BC7 backdrop";
        return false;
    }

    out.preset = preset;
    out.width = width;
    out.height = height;
    out.dxgi_format = kDxgiBc7Unorm;
    out.linear_blocks = std::move(linear);
    return true;
}

}  // namespace vise::core
