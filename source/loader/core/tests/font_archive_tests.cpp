#include <vise/game_files.hpp>
#include "../../hosts/test-host/gfx_test_files.hpp"
#include <array>
#include <cstdio>
#include <filesystem>
#include <fstream>
#include <vector>
using namespace vise::core;
#define CHECK(x) do { if (!(x)) { std::fprintf(stderr, "line %d: %s\n", __LINE__, #x); return 1; } } while (false)
static void write(const std::filesystem::path& path, const std::vector<uint8_t>& bytes)
{
    std::ofstream file(path, std::ios::binary);
    file.write(reinterpret_cast<const char*>(bytes.data()), static_cast<std::streamsize>(bytes.size()));
}
int main()
{
    const auto root = std::filesystem::current_path() / "font_archive_fixture";
    struct Cleanup {
        std::filesystem::path path;
        ~Cleanup() { std::error_code ec; std::filesystem::remove_all(path, ec); }
    } cleanup{root};
    std::filesystem::create_directories(root / "pack");
    std::vector<uint8_t> out{1, 2, 3};
    std::string reason;
    CHECK(!read_disk_fontlib(root, out, reason) && out.empty());
    const auto font = gfx_test::font_file({"gta_art_deco_regular"});
    auto archive = std::vector<uint8_t>(4096, 0xCC);
    archive.insert(archive.end(), font.begin(), font.end());
    archive.resize(archive.size() + 4096, 0xCC);
    const auto path = root / "pack" / "scaleform_fontlib.rpf";
    write(path, archive);
    CHECK(read_disk_fontlib(root, out, reason) && out == font);
    archive[4100] = 0xFF; archive[4101] = 0xFF; archive[4102] = 0xFF; archive[4103] = 0x7F;
    write(path, archive);
    CHECK(!read_disk_fontlib(root, out, reason) && out.empty());
    // A complete movie without the atlas font cannot be mistaken for it.
    write(path, gfx_test::font_file({"unrelated"}));
    CHECK(!read_disk_fontlib(root, out, reason));
    auto truncated = font;
    truncated.pop_back();
    write(path, truncated);
    CHECK(!read_disk_fontlib(root, out, reason));
    std::filesystem::remove(path);
    write(root / "pack" / "gfxfontlib_efigs.gfx", font);
    CHECK(read_disk_fontlib(root, out, reason) && out == font);
    return 0;
}
