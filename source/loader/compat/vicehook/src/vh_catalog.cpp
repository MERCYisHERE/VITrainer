#include "vh_catalog.hpp"

#include <windows.h>
#include <vise_game.hpp>
#include <winrt/Windows.Data.Json.h>
#include <winrt/Windows.Foundation.Collections.h>

#include <charconv>
#include <filesystem>
#include <fstream>
#include <string>

namespace vise::compat {

PartCatalog read_part_catalog(uint32_t build) noexcept
{
    // Read only an existing vicerpf export. Never launch a tool from a mod.
    using namespace winrt::Windows::Data::Json;
    try {
        wchar_t root[32768];
        const auto len = GetEnvironmentVariableW(L"LOCALAPPDATA", root, 32768);
        if (!len || len >= 32768 || !build)
            return {};
        const auto path = std::filesystem::path(root) / L"ViceHook/cache/catalog" /
                          std::to_wstring(build) / L"part.json";
        std::ifstream input(path, std::ios::binary | std::ios::ate);
        const std::streamoff size = input.tellg();
        if (size <= 0 || size > 32 * 1024 * 1024)
            return {};
        std::string text(static_cast<size_t>(size), '\0');
        if (!input.seekg(0).read(text.data(), size))
            return {};

        winrt::init_apartment();
        struct Apartment { ~Apartment() { winrt::uninit_apartment(); } } apartment;
        PartCatalog parts;
        for (const auto& row : JsonArray::Parse(winrt::to_hstring(text))) {
            const auto obj = row.GetObject();
            const auto key = winrt::to_string(obj.GetNamedString(L"key"));
            auto digits = std::string_view(key);
            if (digits.starts_with("0x") || digits.starts_with("0X"))
                digits.remove_prefix(2);
            uint32_t hash{};
            const auto end = digits.data() + digits.size();
            const auto result = std::from_chars(digits.data(), end, hash, 16);
            if (result.ec != std::errc{} || result.ptr != end || !obj.HasKey(L"models"))
                continue;
            const auto models = obj.GetNamedValue(L"models");
            if (models.ValueType() != JsonValueType::Array)
                continue;
            std::vector<uint64_t> allowed;
            for (const auto& model : models.GetArray())
                allowed.push_back(vise::game::model_hash64(winrt::to_string(model.GetString())));
            parts.emplace(hash, std::move(allowed));
        }
        return parts;
    } catch (...) {
        return {};
    }
}

} // namespace vise::compat
