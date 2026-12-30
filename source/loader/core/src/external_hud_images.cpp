#include <vise/external_hud_images.hpp>
#include <vise/overlay_asset_validation.hpp>
#include <cstring>
#include <map>
#include <mutex>
#ifdef _WIN32
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <objbase.h>
#include <wincodec.h>
#include <wrl/client.h>
#endif

namespace vise::core
{
namespace
{
constexpr size_t max_bytes = 128u * 1024u * 1024u;
struct Image
{
    uint32_t id = 0, w = 0, h = 0;
    uint64_t revision = 1;
    std::vector<uint8_t> pixels;
};
struct Store
{
    std::mutex mutex;
    std::vector<std::filesystem::path> roots;
    std::map<std::filesystem::path, Image> files;
    Image atlas;
    uint32_t next_id = 1;
    size_t bytes = 0;
};
Store &store()
{
    static Store s;
    return s;
}
} // namespace
void external_hud_set_asset_roots(const std::vector<std::filesystem::path> &roots)
{
    auto &s = store();
    std::lock_guard lock(s.mutex);
    s.roots = roots;
    s.files.clear();
    s.bytes = s.atlas.pixels.size();
}
uint32_t external_hud_load_image(const char *path) noexcept
{
    if (!path)
        return 0;
    try
    {
        auto &s = store();
        std::lock_guard lock(s.mutex);
        std::filesystem::path target;
        if (!resolve_overlay_asset_path(s.roots, path, target) ||
            !has_allowed_extension(target,
                                   {".png", ".jpg", ".jpeg", ".bmp", ".gif", ".tif", ".tiff"}))
            return 0;
        auto it = s.files.find(target);
        if (it != s.files.end())
            return it->second.id;
        if (s.files.size() >= 64u)
            return 0;
        // Keep failures too, so malformed files do not decode on every HUD tick.
        auto &image = s.files[target];
#ifdef _WIN32
        using Microsoft::WRL::ComPtr;
        // Balance only our successful COM initialization, preserving an existing apartment.
        const HRESULT co = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
        struct Apartment
        {
            HRESULT hr;
            ~Apartment()
            {
                if (SUCCEEDED(hr))
                    CoUninitialize();
            }
        } apartment{co};
        ComPtr<IWICImagingFactory> factory;
        if (FAILED(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER,
                                    IID_PPV_ARGS(&factory))))
            return 0;
        ComPtr<IWICBitmapDecoder> decoder;
        if (FAILED(factory->CreateDecoderFromFilename(target.c_str(), nullptr, GENERIC_READ,
                                                      WICDecodeMetadataCacheOnDemand, &decoder)))
            return 0;
        ComPtr<IWICBitmapFrameDecode> frame;
        if (FAILED(decoder->GetFrame(0, &frame)))
            return 0;
        UINT w = 0, h = 0;
        if (FAILED(frame->GetSize(&w, &h)) || !validate_static_atlas_dimensions(w, h))
            return 0;
        const size_t bytes = static_cast<size_t>(w) * h * 4u;
        if (bytes > max_bytes - s.bytes)
            return 0;
        ComPtr<IWICFormatConverter> converter;
        if (FAILED(factory->CreateFormatConverter(&converter)) ||
            FAILED(converter->Initialize(frame.Get(), GUID_WICPixelFormat32bppRGBA,
                                         WICBitmapDitherTypeNone, nullptr, 0,
                                         WICBitmapPaletteTypeCustom)))
            return 0;
        std::vector<uint8_t> pixels(bytes);
        if (FAILED(converter->CopyPixels(nullptr, w * 4u, static_cast<UINT>(bytes), pixels.data())))
            return 0;
        image.w = w;
        image.h = h;
        image.pixels = std::move(pixels);
        image.id = s.next_id++;
        s.bytes += bytes;
        return image.id;
#else
        (void)image;
        return 0;
#endif
    }
    catch (...)
    {
        return 0;
    }
}
bool external_hud_store_atlas(const uint8_t *rgba, uint32_t w, uint32_t h) noexcept
{
    if (!rgba || !validate_static_atlas_dimensions(w, h))
        return false;
    try
    {
        auto &s = store();
        std::lock_guard lock(s.mutex);
        const size_t bytes = static_cast<size_t>(w) * h * 4u;
        if (bytes > max_bytes - (s.bytes - s.atlas.pixels.size()))
            return false;
        std::vector<uint8_t> pixels(rgba, rgba + bytes);
        s.bytes = s.bytes - s.atlas.pixels.size() + bytes;
        if (!s.atlas.id)
            s.atlas.id = s.next_id++;
        s.atlas.w = w;
        s.atlas.h = h;
        s.atlas.pixels.swap(pixels);
        ++s.atlas.revision;
        return true;
    }
    catch (...)
    {
        return false;
    }
}
uint32_t external_hud_atlas_id() noexcept
{
    auto &s = store();
    std::lock_guard lock(s.mutex);
    return s.atlas.id;
}
int external_hud_read_image(vise_external_hud_image_v1_t *io) noexcept
{
    if (!io || io->size < sizeof(*io) || !io->image_id)
        return 0;
    auto &s = store();
    std::lock_guard lock(s.mutex);
    const Image *image = s.atlas.id == io->image_id ? &s.atlas : nullptr;
    if (!image)
        for (const auto &[path, file] : s.files)
        {
            (void)path;
            if (file.id == io->image_id)
            {
                image = &file;
                break;
            }
        }
    if (!image)
        return 0;
    io->width = image->w;
    io->height = image->h;
    io->revision = image->revision;
    io->required_bytes = static_cast<uint32_t>(image->pixels.size());
    if (io->known_revision == image->revision)
        return 1;
    if (io->pixels && io->capacity >= io->required_bytes)
        std::memcpy(io->pixels, image->pixels.data(), image->pixels.size());
    return 1;
}
} // namespace vise::core
