#include "plugin/plugin_state.hpp"

#include <windows.h>

#include <fstream>
#include <sstream>
#include <cstdio>

namespace mt::plugin {
namespace {
SharedState g_shared;
Config g_config;

std::int64_t qpc_frequency() {
    LARGE_INTEGER f;
    QueryPerformanceFrequency(&f);
    return f.QuadPart;
}
const std::int64_t g_frequency = qpc_frequency();
}  // namespace

SharedState& shared() { return g_shared; }

const Config& config() { return g_config; }
void set_config(const Config& c) { g_config = c; }

std::uint64_t now_ms() {
    LARGE_INTEGER t;
    QueryPerformanceCounter(&t);
    return static_cast<std::uint64_t>(t.QuadPart / (g_frequency / 1000));
}

std::optional<std::string> read_text_file(const std::wstring& path) {
#ifdef _MSC_VER
    std::ifstream file(path, std::ios::binary);
    if (!file) return std::nullopt;
    std::stringstream text;
    text << file.rdbuf();
    return text.str();
#else
    FILE* f = _wfopen(path.c_str(), L"rb");
    if (f == nullptr) return std::nullopt;
    std::string text;
    char buf[4096];
    for (std::size_t n; (n = std::fread(buf, 1, sizeof(buf), f)) > 0;) text.append(buf, n);
    std::fclose(f);
    return text;
#endif
}

}  // namespace mt::plugin
