#include <vise/compat/vicehook_host.hpp>
#include <vise/compat/vicehook_v030.h>
#include <vise/entity_pools.hpp>
#include <vise/game_ui.hpp>
#include <vise_natives.hpp>

#include <wincodec.h>
#include <wrl/client.h>

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <limits>
#include <map>
#include <string>
#include <string_view>
#include <unordered_map>
#include <unordered_set>
#include <vector>

namespace {

#define CHECK(expr)                                                                                 \
    do {                                                                                            \
        if (!(expr)) {                                                                              \
            std::fprintf(stderr, "vicehook_0340_parity_tests:%d: FAILED: %s\n", __LINE__, #expr);  \
            return 1;                                                                               \
        }                                                                                           \
    } while (false)

using vise::core::NativeCallContext;

constexpr uint64_t kWeaponStatGetHash = 0x5649534557534754ull;
constexpr uint64_t kWeaponStatSetHash = 0x5649534557535354ull;
constexpr uint64_t kPedBodyCountHash = 0x5649534550424354ull;
constexpr uint64_t kPedBodyAtHash = 0x5649534550424154ull;
constexpr uint64_t kPedBodyGetHash = 0x5649534550424754ull;
constexpr uint64_t kPedBodySetHash = 0x5649534550425354ull;
constexpr uint64_t kAwardAddHash = 0x5649534541574144ull;
constexpr uint64_t kAwardRemoveHash = 0x564953454157524Dull;
constexpr uint64_t kWheelInfoHash = 0x5649534556574849ull;
constexpr uint64_t kOutfitCategoryHash = 0x564953454F434154ull;
constexpr uint64_t kOutfitItemHash = 0x564953454F434931ull;
constexpr uint64_t kOutfitLoadHash = 0x564953454F434C31ull;
constexpr uint64_t kPhoneContactCountHash = 0x5649534550434354ull;
constexpr uint64_t kPhoneContactAtHash = 0x5649534550434154ull;
constexpr uint64_t kPhoneSimCountHash = 0x5649534550534354ull;
constexpr uint64_t kPhoneSimAtHash = 0x5649534550534154ull;
constexpr uint64_t kPhoneSimThreadCountHash = 0x5649534550544354ull;
constexpr uint64_t kPhoneSimThreadAtHash = 0x5649534550544154ull;

uint32_t f32_bits(float v) noexcept
{
    uint32_t b = 0u;
    std::memcpy(&b, &v, sizeof(b));
    return b;
}

float bits_f32(uint32_t b) noexcept
{
    float v = 0.0f;
    std::memcpy(&v, &b, sizeof(v));
    return v;
}

uint32_t count_pe_exports(HMODULE mod) noexcept
{
    if (!mod)
        return 0u;
    const auto* base = reinterpret_cast<const uint8_t*>(mod);
    const auto* dos = reinterpret_cast<const IMAGE_DOS_HEADER*>(base);
    if (dos->e_magic != IMAGE_DOS_SIGNATURE)
        return 0u;
    const auto* nt = reinterpret_cast<const IMAGE_NT_HEADERS64*>(base + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE)
        return 0u;
    const auto& dir = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    if (dir.VirtualAddress == 0u || dir.Size == 0u)
        return 0u;
    const auto* exp = reinterpret_cast<const IMAGE_EXPORT_DIRECTORY*>(base + dir.VirtualAddress);
    return exp->NumberOfNames;
}

std::string wide_to_utf8(std::wstring_view ws)
{
    if (ws.empty())
        return {};
    const int n = WideCharToMultiByte(CP_UTF8, 0, ws.data(), static_cast<int>(ws.size()),
                                      nullptr, 0, nullptr, nullptr);
    if (n <= 0)
        return {};
    std::string out(static_cast<size_t>(n), '\0');
    WideCharToMultiByte(CP_UTF8, 0, ws.data(), static_cast<int>(ws.size()), out.data(), n, nullptr, nullptr);
    return out;
}

bool write_solid_png(const std::filesystem::path& path, uint32_t w, uint32_t h, uint32_t rgba)
{
    const HRESULT hr = CoInitializeEx(nullptr, COINIT_MULTITHREADED);
    const bool owned = (hr == S_OK || hr == S_FALSE);
    struct Guard {
        bool o;
        ~Guard() { if (o) CoUninitialize(); }
    } guard{owned};

    Microsoft::WRL::ComPtr<IWICImagingFactory> wic;
    Microsoft::WRL::ComPtr<IWICStream> stream;
    Microsoft::WRL::ComPtr<IWICBitmapEncoder> enc;
    Microsoft::WRL::ComPtr<IWICBitmapFrameEncode> frame;
    if (FAILED(CoCreateInstance(CLSID_WICImagingFactory, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(&wic))) ||
        FAILED(wic->CreateStream(&stream)) ||
        FAILED(stream->InitializeFromFilename(path.wstring().c_str(), GENERIC_WRITE)) ||
        FAILED(wic->CreateEncoder(GUID_ContainerFormatPng, nullptr, &enc)) ||
        FAILED(enc->Initialize(stream.Get(), WICBitmapEncoderNoCache)) ||
        FAILED(enc->CreateNewFrame(&frame, nullptr)) ||
        FAILED(frame->Initialize(nullptr)) ||
        FAILED(frame->SetSize(w, h))) {
        return false;
    }
    WICPixelFormatGUID fmt = GUID_WICPixelFormat32bppRGBA;
    if (FAILED(frame->SetPixelFormat(&fmt)))
        return false;
    std::vector<uint8_t> px(static_cast<size_t>(w) * h * 4u);
    for (size_t i = 0u; i < px.size(); i += 4u) {
        px[i + 0u] = static_cast<uint8_t>((rgba >> 24u) & 0xFFu);
        px[i + 1u] = static_cast<uint8_t>((rgba >> 16u) & 0xFFu);
        px[i + 2u] = static_cast<uint8_t>((rgba >> 8u) & 0xFFu);
        px[i + 3u] = static_cast<uint8_t>(rgba & 0xFFu);
    }
    return SUCCEEDED(frame->WritePixels(h, w * 4u, static_cast<UINT>(px.size()), px.data())) &&
           SUCCEEDED(frame->Commit()) &&
           SUCCEEDED(enc->Commit());
}

bool write_test_raw1_ttpf(const std::filesystem::path& path, uint64_t key, uint32_t byte_size)
{
    // Synthetic RDS5 + ETPF with one RAW1 test entry pointing at offset 128.
    std::vector<uint8_t> buf(128u + byte_size, 0u);
    std::memcpy(buf.data(), "RDS5", 4u);
    std::memcpy(buf.data() + 16u, "ETPF", 4u);
    const uint32_t count = 1u;
    std::memcpy(buf.data() + 20u, &count, 4u);
    const uint32_t rec_flags = 0x52415731u; // "RAW1"
    const uint32_t rec_off = 128u;
    std::memcpy(buf.data() + 32u, &rec_flags, 4u);
    std::memcpy(buf.data() + 36u, &byte_size, 4u);
    std::memcpy(buf.data() + 40u, &rec_off, 4u);
    std::memcpy(buf.data() + 44u, &byte_size, 4u);
    std::memcpy(buf.data() + 48u, &key, 8u);
    std::ofstream ofs(path, std::ios::binary | std::ios::trunc);
    if (!ofs.is_open())
        return false;
    ofs.write(reinterpret_cast<const char*>(buf.data()), static_cast<std::streamsize>(buf.size()));
    return ofs.good();
}

struct ParityProbe {
    vise::core::NativeRegistry natives;
    vise_gameui_api_v1 gameui{};

    // Entities
    Ped ped1{0x11001ull, 0x22001ull};
    Vehicle veh1{0x33001ull, 0x44001ull};
    std::vector<Ped> world_peds;

    // Siren traffic
    std::unordered_map<uint64_t, int> siren_state;

    // Vehicle wheels
    std::vector<VhWheel> wheels;

    // Weapon stats: (weapon << 32 | stat_idx) -> float
    std::unordered_map<uint64_t, float> weapon_stats;

    // Ped ammo
    uint32_t held_weapon = 0x63701876u;
    uint64_t held_guid[2]{0xAAA1ull, 0xBBB2ull};
    uint32_t held_ammo_type = 0x11223344u;
    int32_t held_mag = 12;
    int32_t held_clip = 7;
    int32_t held_reserve = 30;

    // Awards
    std::unordered_set<uint32_t> stock_awards;
    std::unordered_set<uint32_t> custom_awards;

    // Outfits & worn pieces
    uint32_t next_coll = 0x00010001u;
    std::unordered_map<uint32_t, std::vector<uint64_t>> collections;
    std::vector<uint64_t> ped_worn_pairs; // (variant << 32 | item)
    std::unordered_map<uint32_t, uint32_t> item_categories;
    uint32_t equipped_outfit_hash = 0x1001u;

    // Ped body controls
    std::vector<VhBodyControl> body_controls;

    // HUD text cards & phone state
    uint32_t next_card_id = 500u;
    std::unordered_map<int, int> card_status;
    std::vector<int> cleared_cards;
    bool phone_open = false;
    int phone_layer_shown = 0;
    vise_gameui_phone_call_info_t call_info{};

    // Phone contacts / SIMs
    std::vector<VhPhoneContact> contacts;
    std::vector<VhPhoneSim> sims;
    std::unordered_map<uint32_t, std::vector<uint32_t>> sim_threads;

    // Events observed
    std::vector<std::string> events;

    // Script run results
    bool phase1_ok = false;
    bool phase2_ok = false;
    bool phase3_ok = false;
    int phase = 0;
};

ParityProbe* g_probe = nullptr;

int VISE_CALL mock_get_gameui_api(void* ctx, void* out_api, uint32_t api_size) noexcept
{
    auto* p = static_cast<ParityProbe*>(ctx);
    if (!out_api || api_size < sizeof(vise_gameui_api_v1))
        return 0;
    std::memcpy(out_api, &p->gameui, sizeof(vise_gameui_api_v1));
    return 1;
}

void on_test_event(const char* name, const char* data, void*)
{
    if (g_probe && name)
        g_probe->events.push_back(std::string(name) + ":" + (data ? data : ""));
}

int register_parity_mocks(ParityProbe& p)
{
    CHECK(p.natives.register_native(
              vise::natives::ENTITY::DOES_ENTITY_EXIST,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint64_t a = ctx.arg_u64(0u);
                  const uint64_t b = ctx.arg_u64(1u);
                  const bool ok = (a == pr->ped1.a && b == pr->ped1.b) ||
                                  (a == pr->veh1.a && b == pr->veh1.b);
                  ctx.set_return_u64(ok ? 1u : 0u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::ENTITY::IS_ENTITY_A_PED,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  ctx.set_return_u64((ctx.arg_u64(0u) == pr->ped1.a && ctx.arg_u64(1u) == pr->ped1.b) ? 1u : 0u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::ENTITY::IS_ENTITY_A_VEHICLE,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  ctx.set_return_u64((ctx.arg_u64(0u) == pr->veh1.a && ctx.arg_u64(1u) == pr->veh1.b) ? 1u : 0u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::core::pool_snapshot_hash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  ctx.set_return_i32(ctx.arg_i32(0u) == VH_WORLD_PEDS
                                         ? static_cast<int32_t>(pr->world_peds.size())
                                         : 0);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::core::pool_snapshot_at_hash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const int idx = ctx.arg_i32(1u);
                  if (ctx.arg_i32(0u) == VH_WORLD_PEDS && idx >= 0 &&
                      static_cast<size_t>(idx) < pr->world_peds.size()) {
                      ctx.set_return_u64(pr->world_peds[static_cast<size_t>(idx)].a, 0u);
                      ctx.set_return_u64(pr->world_peds[static_cast<size_t>(idx)].b, 1u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    // Siren traffic
    CHECK(p.natives.register_native(
              vise::natives::VEHICLE::_SET_VEHICLE_AI_CAN_USE_SIREN,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  pr->siren_state[ctx.arg_u64(0u)] = ctx.arg_i32(2u);
                  ctx.set_return_u64(1u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    // Vehicle wheels
    CHECK(p.natives.register_native(
              vise::natives::VEHICLE::_GET_VEHICLE_WHEEL_COUNT,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_i32(static_cast<int32_t>(static_cast<ParityProbe*>(u)->wheels.size()));
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kWheelInfoHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t idx = static_cast<uint32_t>(ctx.arg_u64(2u));
                  auto* dst = reinterpret_cast<VhWheel*>(ctx.arg_u64(3u));
                  if (idx < pr->wheels.size() && dst) {
                      *dst = pr->wheels[idx];
                      ctx.set_return_u64(1u);
                  } else {
                      ctx.set_return_u64(0u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    // Weapon stats
    CHECK(p.natives.register_native(
              kWeaponStatGetHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint64_t key = (ctx.arg_u64(0u) << 32u) | (ctx.arg_u64(1u) & 0xFFFFFFFFu);
                  const auto it = pr->weapon_stats.find(key);
                  if (it == pr->weapon_stats.end()) {
                      ctx.set_return_u64(0u, 0u);
                      ctx.set_return_u64(0u, 1u);
                  } else {
                      ctx.set_return_u64(1u, 0u);
                      ctx.set_return_u64(f32_bits(it->second), 1u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kWeaponStatSetHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint64_t key = (ctx.arg_u64(0u) << 32u) | (ctx.arg_u64(1u) & 0xFFFFFFFFu);
                  if (!pr->weapon_stats.contains(key)) {
                      ctx.set_return_u64(0u);
                  } else {
                      pr->weapon_stats[key] = bits_f32(static_cast<uint32_t>(ctx.arg_u64(2u)));
                      ctx.set_return_u64(1u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    // Ped ammo natives
    CHECK(p.natives.register_native(
              vise::natives::WEAPON::GET_CURRENT_PED_WEAPON,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const int attach = ctx.arg_i32(3u);
                  auto* out_hash = reinterpret_cast<uint64_t*>(ctx.arg_u64(2u));
                  if (attach == 0 && out_hash) {
                      *out_hash = pr->held_weapon;
                      ctx.set_return_u64(1u);
                  } else {
                      ctx.set_return_u64(0u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::WEAPON::_GET_CURRENT_PED_WEAPON_GUID,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  auto* out_guid = reinterpret_cast<uint64_t*>(ctx.arg_u64(2u));
                  if (out_guid) {
                      out_guid[0] = pr->held_guid[0];
                      out_guid[1] = pr->held_guid[1];
                      ctx.set_return_u64(1u);
                  } else {
                      ctx.set_return_u64(0u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::WEAPON::GET_MAX_AMMO_IN_CLIP,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_i32(static_cast<ParityProbe*>(u)->held_mag);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::WEAPON::GET_AMMO_IN_CLIP_BY_INVENTORY_UID,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_i32(static_cast<ParityProbe*>(u)->held_clip);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::WEAPON::GET_PED_AMMO_TYPE_FROM_WEAPON,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_u64(static_cast<ParityProbe*>(u)->held_ammo_type);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::WEAPON::GET_PED_AMMO_BY_TYPE,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_i32(static_cast<ParityProbe*>(u)->held_reserve);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::WEAPON::SET_AMMO_IN_CLIP,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  static_cast<ParityProbe*>(u)->held_clip = ctx.arg_i32(3u);
                  ctx.set_return_u64(1u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::WEAPON::SET_PED_AMMO_BY_TYPE,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  static_cast<ParityProbe*>(u)->held_reserve = ctx.arg_i32(3u);
                  ctx.set_return_u64(1u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    // Awards
    CHECK(p.natives.register_native(
              vise::natives::ITEMDATABASE::_ITEMDATABASE_IS_AWARD_VALID,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t k = static_cast<uint32_t>(ctx.arg_u64(0u));
                  ctx.set_return_u64((pr->stock_awards.contains(k) || pr->custom_awards.contains(k)) ? 1u : 0u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kAwardAddHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  pr->custom_awards.insert(static_cast<uint32_t>(ctx.arg_u64(0u)));
                  ctx.set_return_u64(1u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kAwardRemoveHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const size_t n = pr->custom_awards.erase(static_cast<uint32_t>(ctx.arg_u64(0u)));
                  ctx.set_return_u64(n > 0u ? 1u : 0u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    // Outfits & worn
    CHECK(p.natives.register_native(
              vise::natives::PED::_GET_EQUIPPED_OUTFIT_FOR_PED,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_u64(static_cast<ParityProbe*>(u)->equipped_outfit_hash);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::MISC::_REQUEST_OUTFIT_COLLECTION,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t id = pr->next_coll++;
                  pr->collections[id] = {};
                  ctx.set_return_u64(id);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::MISC::_COPY_PED_OUTFIT_TO_COLLECTION,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t coll = static_cast<uint32_t>(ctx.arg_u64(2u));
                  pr->collections[coll] = pr->ped_worn_pairs;
                  ctx.set_return_u64(1u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kOutfitItemHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t coll = static_cast<uint32_t>(ctx.arg_u64(0u));
                  const uint32_t idx = static_cast<uint32_t>(ctx.arg_u64(1u));
                  const auto it = pr->collections.find(coll);
                  if (it != pr->collections.end() && idx < it->second.size())
                      ctx.set_return_u64(it->second[idx]);
                  else
                      ctx.set_return_u64(0u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kOutfitCategoryHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const auto it = pr->item_categories.find(static_cast<uint32_t>(ctx.arg_u64(0u)));
                  ctx.set_return_u64(it != pr->item_categories.end() ? it->second : 0u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::MISC::_INSERT_OUTFIT_COLLECTION_ITEM,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t coll = static_cast<uint32_t>(ctx.arg_u64(0u));
                  pr->collections[coll].push_back(ctx.arg_u64(1u));
                  ctx.set_return_u64(1u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kOutfitLoadHash,
              [](void*, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_u64(1u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::MISC::_FORCE_APPLY_OUTFIT_FROM_COLLECTION_TO_PED,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t coll = static_cast<uint32_t>(ctx.arg_u64(0u));
                  const auto it = pr->collections.find(coll);
                  if (it != pr->collections.end()) {
                      pr->ped_worn_pairs = it->second;
                      ctx.set_return_u64(1u);
                  } else {
                      ctx.set_return_u64(0u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::MISC::_RELEASE_OUTFIT_COLLECTION,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  static_cast<ParityProbe*>(u)->collections.erase(static_cast<uint32_t>(ctx.arg_u64(0u)));
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::PED::_REMOVE_OUTFIT_KIT_FROM_PED,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t item = static_cast<uint32_t>(ctx.arg_u64(2u));
                  std::erase_if(pr->ped_worn_pairs, [item](uint64_t pair) {
                      return static_cast<uint32_t>(pair & 0xFFFFFFFFu) == item;
                  });
                  return VISE_OK;
              },
              &p) == VISE_OK);

    // Ped body controls
    CHECK(p.natives.register_native(
              kPedBodyCountHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_i32(static_cast<int32_t>(static_cast<ParityProbe*>(u)->body_controls.size()));
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kPedBodyAtHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t idx = static_cast<uint32_t>(ctx.arg_u64(2u));
                  if (idx < pr->body_controls.size()) {
                      ctx.set_return_u64(pr->body_controls[idx].id, 0u);
                      ctx.set_return_u64(f32_bits(pr->body_controls[idx].value), 1u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kPedBodyGetHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t id = static_cast<uint32_t>(ctx.arg_u64(2u));
                  for (const auto& c : pr->body_controls) {
                      if (c.id == id) {
                          ctx.set_return_u64(1u, 0u);
                          ctx.set_return_u64(f32_bits(c.value), 1u);
                          return VISE_OK;
                      }
                  }
                  ctx.set_return_u64(0u, 0u);
                  ctx.set_return_u64(0u, 1u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kPedBodySetHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t id = static_cast<uint32_t>(ctx.arg_u64(2u));
                  const float v = bits_f32(static_cast<uint32_t>(ctx.arg_u64(3u)));
                  for (auto& c : pr->body_controls) {
                      if (c.id == id) {
                          c.value = v;
                          ctx.set_return_u64(1u);
                          return VISE_OK;
                      }
                  }
                  ctx.set_return_u64(0u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    // HUD message request status & clear
    CHECK(p.natives.register_native(
              vise::natives::HUD::_GET_MESSAGE_REQUEST_STATUS,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const int id = ctx.arg_i32(1u);
                  const auto it = pr->card_status.find(id);
                  ctx.set_return_i32(it != pr->card_status.end() ? it->second : 6);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              vise::natives::HUD::_CLEAR_MESSAGE_REQUEST,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const int id = ctx.arg_i32(1u);
                  pr->cleared_cards.push_back(id);
                  pr->card_status[id] = 6;
                  ctx.set_return_u64(1u);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    // Phone contacts / SIMs / SIM threads
    CHECK(p.natives.register_native(
              kPhoneContactCountHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_i32(static_cast<int32_t>(static_cast<ParityProbe*>(u)->contacts.size()));
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kPhoneContactAtHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t idx = static_cast<uint32_t>(ctx.arg_u64(0u));
                  auto* dst = reinterpret_cast<VhPhoneContact*>(ctx.arg_u64(1u));
                  if (idx < pr->contacts.size() && dst) {
                      *dst = pr->contacts[idx];
                      ctx.set_return_u64(1u);
                  } else {
                      ctx.set_return_u64(0u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kPhoneSimCountHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  ctx.set_return_i32(static_cast<int32_t>(static_cast<ParityProbe*>(u)->sims.size()));
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kPhoneSimAtHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const uint32_t idx = static_cast<uint32_t>(ctx.arg_u64(0u));
                  auto* dst = reinterpret_cast<VhPhoneSim*>(ctx.arg_u64(1u));
                  if (idx < pr->sims.size() && dst) {
                      *dst = pr->sims[idx];
                      ctx.set_return_u64(1u);
                  } else {
                      ctx.set_return_u64(0u);
                  }
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kPhoneSimThreadCountHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const auto it = pr->sim_threads.find(static_cast<uint32_t>(ctx.arg_u64(0u)));
                  ctx.set_return_i32(it != pr->sim_threads.end() ? static_cast<int32_t>(it->second.size()) : -1);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    CHECK(p.natives.register_native(
              kPhoneSimThreadAtHash,
              [](void* u, NativeCallContext& ctx) noexcept -> vise_status_t {
                  auto* pr = static_cast<ParityProbe*>(u);
                  const auto it = pr->sim_threads.find(static_cast<uint32_t>(ctx.arg_u64(0u)));
                  const uint32_t idx = static_cast<uint32_t>(ctx.arg_u64(1u));
                  if (it != pr->sim_threads.end() && idx < it->second.size())
                      ctx.set_return_u64(it->second[idx]);
                  return VISE_OK;
              },
              &p) == VISE_OK);

    return 0;
}

void script_test_parity()
{
    ParityProbe* p = g_probe;
    if (!p)
        return;

    // Phase 1: siren traffic, wheels, weapon stats, ped ammo, awards, worn/body/outfits, phone, HUD card.
    {
        bool ok = true;

        // Siren traffic
        ok = ok && vehicleSirenTraffic(Entity{}, TRUE) == FALSE;
        ok = ok && vehicleSirenTraffic(p->ped1, TRUE) == FALSE;
        ok = ok && vehicleSirenTraffic(p->veh1, TRUE) == TRUE;
        ok = ok && p->siren_state[p->veh1.a] == 1;
        ok = ok && vehicleSirenTraffic(p->veh1, FALSE) == TRUE;
        ok = ok && p->siren_state[p->veh1.a] == 0;
        ok = ok && vehicleSirenTraffic(p->veh1, TRUE) == TRUE; // Leave on to test unload cleanup!

        // Vehicle wheels
        ok = ok && vehicleWheels(p->ped1, nullptr, 0) == -1;
        ok = ok && vehicleWheels(p->veh1, nullptr, -1) == -1;
        ok = ok && vehicleWheels(p->veh1, nullptr, 1) == -1;
        ok = ok && vehicleWheels(p->veh1, nullptr, 0) == 2;
        VhWheel wbuf[2]{};
        ok = ok && vehicleWheels(p->veh1, wbuf, 2) == 2;
        ok = ok && std::fabs(wbuf[0].radius - 0.36f) < 1e-4f && wbuf[0].driven == 0u;
        ok = ok && std::fabs(wbuf[1].driveShare - 0.5f) < 1e-4f && wbuf[1].driven == 1u;

        // Weapon stats
        float sv = -1.0f;
        ok = ok && weaponStatGet(0u, "accuracy_spread", &sv) == FALSE;
        ok = ok && weaponStatGet(p->held_weapon, "unknown_stat", &sv) == FALSE;
        ok = ok && weaponStatGet(p->held_weapon, "accuracy_spread", nullptr) == FALSE;
        ok = ok && weaponStatGet(p->held_weapon, "accuracy_spread", &sv) == TRUE && std::fabs(sv - 2.5f) < 1e-4f;
        ok = ok && weaponStatSet(p->held_weapon, "accuracy_spread", -0.1f) == FALSE;
        ok = ok && weaponStatSet(p->held_weapon, "accuracy_spread", 100.1f) == FALSE;
        ok = ok && weaponStatSet(p->held_weapon, "accuracy_spread", std::numeric_limits<float>::quiet_NaN()) == FALSE;
        ok = ok && weaponStatSet(p->held_weapon, "accuracy_spread", 0.25f) == TRUE;
        ok = ok && weaponStatGet(p->held_weapon, "accuracy_spread", &sv) == TRUE && std::fabs(sv - 0.25f) < 1e-4f;
        ok = ok && weaponStatClear(p->held_weapon, "accuracy_spread") == TRUE;
        ok = ok && weaponStatClear(p->held_weapon, "accuracy_spread") == FALSE;
        ok = ok && weaponStatGet(p->held_weapon, "accuracy_spread", &sv) == TRUE && std::fabs(sv - 2.5f) < 1e-4f;
        // Leave recoil_accuracy_max modified to verify automatic plugin-unload restoration!
        ok = ok && weaponStatSet(p->held_weapon, "recoil_accuracy_max", 4.0f) == TRUE;

        // Ped ammo
        ok = ok && pedAmmo(p->ped1, nullptr, -1) == -1;
        ok = ok && pedAmmo(p->ped1, nullptr, 1) == -1;
        ok = ok && pedAmmo(p->ped1, nullptr, 0) == 1;
        VhAmmo abuf[2]{};
        ok = ok && pedAmmo(p->ped1, abuf, 2) == 1;
        ok = ok && abuf[0].weapon == p->held_weapon && abuf[0].magazineSize == 12 &&
                   abuf[0].rounds == 7 && abuf[0].total == 37;
        ok = ok && pedAmmoSet(p->ped1, p->held_weapon, -1, 10) == FALSE;
        ok = ok && pedAmmoSet(p->ped1, p->held_weapon, 15, 20) == FALSE; // > magazineSize
        ok = ok && pedAmmoSet(p->ped1, p->held_weapon, 10, 5) == FALSE;  // rounds > total
        ok = ok && pedAmmoSet(p->ped1, p->held_weapon, 10, 100001) == FALSE;
        ok = ok && pedAmmoSet(p->ped1, p->held_weapon, 10, 50) == TRUE;
        ok = ok && pedAmmo(p->ped1, abuf, 2) == 1 && abuf[0].rounds == 10 && abuf[0].total == 50;

        // Awards
        ok = ok && awardHas(0u) == FALSE;
        ok = ok && awardHas(0xAAAA1111u) == TRUE;
        ok = ok && awardAdd(0xAAAA1111u, 0x10u, 0x20u) == FALSE; // already exists
        ok = ok && awardAdd(0xBBBB2222u, 0x10u, 0x20u) == TRUE;
        ok = ok && awardHas(0xBBBB2222u) == TRUE;
        ok = ok && awardRemove(0xBBBB2222u) == TRUE;
        ok = ok && awardHas(0xBBBB2222u) == FALSE;
        ok = ok && awardRemove(0xBBBB2222u) == FALSE;

        // Ped worn, keys, equip, remove, removeCategories, outfitSave/Apply/Release
        ok = ok && pedWorn(p->ped1, nullptr, -1) == -1;
        ok = ok && pedWorn(p->ped1, nullptr, 0) == 2;
        VhWornPiece worn[4]{};
        ok = ok && pedWorn(p->ped1, worn, 4) == 2;
        ok = ok && worn[0].item == 0x1001u && worn[0].category == 0xC001u;
        ok = ok && worn[1].item == 0x1002u && worn[1].category == 0xC002u;

        VhWornKey keys[4]{};
        ok = ok && pedWornKeys(p->ped1, keys, 4) == 2;
        ok = ok && keys[0].item == 0x1001u && keys[0].hasKey == 1u && keys[0].key[11] == 0xFFu;
        uint32_t k0_item = 0u;
        std::memcpy(&k0_item, keys[0].key, 4u);
        ok = ok && k0_item == 0x1001u;

        // Invalid equip keys refused; already worn returns TRUE; new valid key equips!
        uint8_t bad_key[12]{};
        ok = ok && pedWornEquip(p->ped1, nullptr) == FALSE;
        ok = ok && pedWornEquip(p->ped1, bad_key) == FALSE;
        ok = ok && pedWornEquip(p->ped1, keys[0].key) == TRUE;
        uint8_t new_key[12]{};
        const uint32_t new_item = 0x1003u;
        const uint32_t new_var = 0x44E21C90u;
        std::memcpy(new_key + 0u, &new_item, 4u);
        std::memcpy(new_key + 4u, &new_var, 4u);
        new_key[11] = 0xFFu;
        ok = ok && pedWornEquip(p->ped1, new_key) == TRUE;
        ok = ok && pedWorn(p->ped1, nullptr, 0) == 3;

        ok = ok && pedWornRemove(p->ped1, 0x9999u) == FALSE;
        ok = ok && pedWornRemove(p->ped1, 0x1003u) == TRUE;
        ok = ok && pedWorn(p->ped1, nullptr, 0) == 2;

        const uint32_t cats[1] = {0xC002u};
        ok = ok && pedWornRemoveCategories(p->ped1, nullptr, 1) == FALSE;
        ok = ok && pedWornRemoveCategories(p->ped1, cats, 0) == FALSE;
        ok = ok && pedWornRemoveCategories(p->ped1, cats, 65) == FALSE;
        ok = ok && pedWornRemoveCategories(p->ped1, cats, 1) == TRUE;
        ok = ok && pedWorn(p->ped1, nullptr, 0) == 1;

        // outfitSave / outfitApply / outfitRelease
        const uint32_t saved_outfit = outfitSave(p->ped1);
        ok = ok && saved_outfit != 0u;
        ok = ok && outfitApply(p->ped1, saved_outfit) == TRUE;
        outfitRelease(saved_outfit);

        // Ped body controls
        ok = ok && pedBody(p->ped1, nullptr, -1) == -1;
        ok = ok && pedBody(p->ped1, nullptr, 0) == 2;
        VhBodyControl bcs[2]{};
        ok = ok && pedBody(p->ped1, bcs, 2) == 2 && bcs[0].id == 0xB001u && std::fabs(bcs[0].value - 0.5f) < 1e-4f;
        ok = ok && pedBodySet(p->ped1, 0u, 1.0f) == FALSE;
        ok = ok && pedBodySet(p->ped1, 0xB001u, 10.5f) == FALSE;
        ok = ok && pedBodySet(p->ped1, 0xB001u, -10.5f) == FALSE;
        ok = ok && pedBodySet(p->ped1, 0xB001u, std::numeric_limits<float>::infinity()) == FALSE;
        ok = ok && pedBodySet(p->ped1, 0xB001u, 1.25f) == TRUE;
        ok = ok && pedBody(p->ped1, bcs, 2) == 2 && std::fabs(bcs[0].value - 1.25f) < 1e-4f;

        // Phone contacts, SIMs, SIM threads, and phoneCall state machine
        ok = ok && phoneContacts(nullptr, -1) == -1;
        ok = ok && phoneContacts(nullptr, 0) == 1;
        VhPhoneContact ct{};
        ok = ok && phoneContacts(&ct, 1) == 1 && ct.contact == 0x5555u && ct.simCount == 1 && ct.sims[0] == 0x7777u;
        VhPhoneSim sim{};
        ok = ok && phoneSims(&sim, 1) == 1 && sim.sim == 0x7777u && sim.lead == 0x8888u;
        uint32_t tids[2]{};
        ok = ok && phoneSimThreads(0u, tids, 2) == -1;
        ok = ok && phoneSimThreads(0x7777u, tids, 2) == 2 && tids[0] == 0x9001u && tids[1] == 0x9002u;

        VhPhoneCall call{};
        p->call_info.state = VISE_GAMEUI_PHONE_CALL_IDLE;
        ok = ok && phoneCall(&call) == 0 && call.state == VH_CALL_NONE;
        p->call_info.state = VISE_GAMEUI_PHONE_CALL_RINGING;
        p->call_info.active_id = 42u;
        ok = ok && phoneCall(&call) == 1 && call.state == VH_CALL_RINGING && call.handle == 42;
        p->call_info.state = VISE_GAMEUI_PHONE_CALL_CONNECTED;
        ok = ok && phoneCall(&call) == 1 && call.state == VH_CALL_TALKING && (call.flags & 2u) != 0u;
        p->call_info.state = VISE_GAMEUI_PHONE_CALL_IDLE;
        ok = ok && phoneCall(&call) == 0 && call.state == VH_CALL_ENDED && call.end == VH_CALL_HUNG_UP;

        // Start pedsDressed watching (first call always returns 0)
        ok = ok && pedsDressed(nullptr, 0) == 0;

        // HUD text card + recorded layer
        const int card_layer = layerBegin(0);
        ok = ok && card_layer > 0;
        drawBlur(0.1f, 0.1f, 0.5f, 0.5f, 0.25f, 0x11223388u);
        layerEnd();
        ok = ok && hudTextCard("", "hello", 0u, 5.0f, 0) == 0;
        ok = ok && hudTextCard("Jason", "", 0u, 5.0f, 0) == 0;
        ok = ok && hudTextCard("Jason", "hi", 0u, 0.0f, 0) == 0;
        ok = ok && hudTextCard("Jason", "hi", 0u, 61.0f, 0) == 0;
        const int cid = hudTextCard("Jason", "Meet at the pier", 0x123456789ABCDEF0ull, 10.0f, card_layer);
        ok = ok && cid == 500;
        ok = ok && hudTextCardStatus(cid) == 2;
        ok = ok && hudTextCardOpened(cid) == FALSE;

        p->phase1_ok = ok;
    }

    // Wait 1 tick: open phone (triggers phone_card + hudTextCardOpened) AND change ped outfit (triggers pedsDressed + ped_dressed).
    p->phone_open = true;
    p->equipped_outfit_hash = 0x2002u;
    scriptWait(0u);

    {
        bool ok = true;
        ok = ok && hudTextCardOpened(500) == TRUE && p->phone_layer_shown == 1;
        hudTextCardClear(500);
        ok = ok && hudTextCardStatus(500) == 6 && p->phone_layer_shown == 0;

        // Note: ped1 was suppressed for 3s by outfitApply above; add a second ped to world_peds to verify detection!
        Ped ped2{0x11002ull, 0x22002ull};
        p->world_peds.push_back(ped2);
        p->phase2_ok = ok;
    }

    scriptWait(0u);

    {
        Ped dressed[4]{};
        const int n = pedsDressed(dressed, 4);
        p->phase3_ok = (n == 1 && dressed[0].a == 0x11002ull && dressed[0].b == 0x22002ull);
    }
}

} // namespace

int main()
{
    const HMODULE dll = GetModuleHandleW(L"ViceHook.dll");
    CHECK(dll != nullptr);

    wchar_t dll_path_w[MAX_PATH * 4]{};
    const DWORD dll_len = GetModuleFileNameW(dll, dll_path_w, static_cast<DWORD>(std::size(dll_path_w)));
    CHECK(dll_len > 0u && dll_len < std::size(dll_path_w));

    // 1. Exact PE export count = 356 (all 351 ViceHook 0.34.0 SDK exports + 5 VISE host bindings),
    //    preserving @1..@315 untouched and appending @316..@356 in exact order.
    CHECK(count_pe_exports(dll) == 356u);
    CHECK(GetProcAddress(dll, "scriptRegister") == GetProcAddress(dll, MAKEINTRESOURCEA(20)));
    CHECK(GetProcAddress(dll, "savesCancel") == GetProcAddress(dll, MAKEINTRESOURCEA(315)));

    constexpr const char* kParityExports[] = {
        "drawBlur",                // @316
        "catalogGet",              // @317
        "catalogGetError",         // @318
        "vehiclePartValue",        // @319
        "thumbGet",                // @320
        "thumbGetError",           // @321
        "vehicleSirenTraffic",     // @322
        "weaponStatGet",           // @323
        "weaponStatSet",           // @324
        "weaponStatClear",         // @325
        "pedAmmo",                 // @326
        "pedAmmoSet",              // @327
        "awardAdd",                // @328
        "awardRemove",             // @329
        "awardHas",                // @330
        "vehicleWheels",           // @331
        "updatesState",            // @332
        "updatesAnswer",           // @333
        "updatesCheck",            // @334
        "updatesStatus",           // @335
        "updatesList",             // @336
        "hudTextCard",             // @337
        "hudTextCardStatus",       // @338
        "hudTextCardOpened",       // @339
        "hudTextCardClear",        // @340
        "textureSwapAdd",          // @341
        "textureSwapRemove",       // @342
        "textureReplace",          // @343
        "textureSwapReads",        // @344
        "pedsDressed",             // @345
        "pedWorn",                 // @346
        "pedWornRemove",           // @347
        "pedWornRemoveCategories", // @348
        "pedWornKeys",             // @349
        "pedWornEquip",            // @350
        "pedBody",                 // @351
        "pedBodySet",              // @352
        "phoneContacts",           // @353
        "phoneSims",               // @354
        "phoneSimThreads",         // @355
        "phoneCall",               // @356
    };
    static_assert(std::size(kParityExports) == 41u);
    for (size_t i = 0u; i < std::size(kParityExports); ++i) {
        const auto by_name = GetProcAddress(dll, kParityExports[i]);
        const auto by_ord = GetProcAddress(dll, MAKEINTRESOURCEA(316u + i));
        CHECK(by_name != nullptr && by_name == by_ord);
        CHECK(getHookFeature(kParityExports[i]) >= 0);
    }
    CHECK(getHookFeature("definitelyNotAnExport_527") == -1);

    // Prepare temp workspace for catalog, thumbs, textureReplace, and ViceHook.ini tests.
    std::error_code ec;
    const std::filesystem::path tmp_root =
        std::filesystem::temp_directory_path(ec) / L"vise_vh0340_parity_tests";
    std::filesystem::remove_all(tmp_root, ec);
    const std::filesystem::path local_app = tmp_root / L"localapp";
    const std::filesystem::path cat_dir = local_app / L"ViceHook" / L"cache" / L"catalog" / L"1794606036";
    const std::filesystem::path thumb_dir = local_app / L"ViceHook" / L"cache" / L"thumbs" / L"vehicle";
    CHECK(std::filesystem::create_directories(cat_dir, ec));
    CHECK(std::filesystem::create_directories(thumb_dir, ec));

    // Seed part.json with wheel-step values and weapon.json with empty name filled by label.
    {
        std::ofstream pf(cat_dir / L"part.json", std::ios::binary | std::ios::trunc);
        pf << R"([{"kind":"part","key":"12345678","id":"rim_step_1","label":"","name":"Rim 1","slot":"wheels","values":{"3d37e0df":0.75,"50a76e0e":0.15,"96beeca0":-0.05}}])";
        std::ofstream wf(cat_dir / L"weapon.json", std::ios::binary | std::ios::trunc);
        wf << R"([{"kind":"weapon","key":"63701876","id":"WEAPONSPEC_PISTOL_SERVICE_DEFAULT","label":"0x00001234","name":""}])";
    }
    const std::filesystem::path thumb_png = thumb_dir / L"0123456789abcdef_128.png";
    CHECK(write_solid_png(thumb_png, 4u, 4u, 0xFF4488FFu));

    const std::filesystem::path replace_png = tmp_root / L"replace_2x2.png";
    CHECK(write_solid_png(replace_png, 2u, 2u, 0x11AA22FFu));
    const std::filesystem::path test_store = tmp_root / L"ttdb_test.ttpf";
    CHECK(write_test_raw1_ttpf(test_store, 0xFEEDFACECAFEBEEFull, 2u * 2u * 4u));

    SetEnvironmentVariableW(L"LOCALAPPDATA", local_app.c_str());

    // Build offline VISE host with mocks
    ParityProbe probe{};
    g_probe = &probe;
    probe.world_peds.push_back(probe.ped1);
    probe.wheels.push_back(VhWheel{0.36f, 12.0f, 3800.0f, 0.0f, 0u});
    probe.wheels.push_back(VhWheel{0.36f, 12.0f, 3900.0f, 0.5f, 1u});
    probe.weapon_stats[(static_cast<uint64_t>(probe.held_weapon) << 32u) | 0u] = 2.5f;
    probe.weapon_stats[(static_cast<uint64_t>(probe.held_weapon) << 32u) | 1u] = 1.0f;
    probe.stock_awards.insert(0xAAAA1111u);
    probe.ped_worn_pairs.push_back((0x44E21C90ull << 32u) | 0x1001u);
    probe.ped_worn_pairs.push_back((0x44E21C90ull << 32u) | 0x1002u);
    probe.item_categories[0x1001u] = 0xC001u;
    probe.item_categories[0x1002u] = 0xC002u;
    probe.item_categories[0x1003u] = 0xC003u;
    probe.body_controls.push_back(VhBodyControl{0xB001u, 0.5f});
    probe.body_controls.push_back(VhBodyControl{0xB002u, -0.25f});
    probe.contacts.push_back(VhPhoneContact{0x5555u, 1, {0x7777u, 0u, 0u, 0u}});
    probe.sims.push_back(VhPhoneSim{0x7777u, 0x8888u, 0x9001u});
    probe.sim_threads[0x7777u] = {0x9001u, 0x9002u};

    probe.gameui.size = sizeof(probe.gameui);
    probe.gameui.version = VISE_GAMEUI_API_VERSION;
    probe.gameui.available = 1u;
    probe.gameui.ctx = &probe;
    probe.gameui.hud_show = [](void* ctx, int32_t kind, const char*, const char*, uint64_t,
                               float, const char* const*, uint32_t, uint32_t* out_id) noexcept -> vise_status_t {
        auto* pr = static_cast<ParityProbe*>(ctx);
        if (kind != VISE_GAMEUI_NOTICE_CARD)
            return VISE_ERR_INVALID_ARG;
        const uint32_t id = pr->next_card_id++;
        pr->card_status[static_cast<int>(id)] = 2;
        if (out_id)
            *out_id = id;
        return VISE_OK;
    };
    probe.gameui.phone_is_open = [](void* ctx, int32_t* out_open) noexcept -> vise_status_t {
        if (out_open)
            *out_open = static_cast<ParityProbe*>(ctx)->phone_open ? 1 : 0;
        return VISE_OK;
    };
    probe.gameui.phone_overlay_set = [](void* ctx, uint32_t, int32_t active, const char*) noexcept -> vise_status_t {
        static_cast<ParityProbe*>(ctx)->phone_layer_shown = active;
        return VISE_OK;
    };
    probe.gameui.phone_screen_rect = [](void*, float* x, float* y, float* w, float* h) noexcept -> vise_status_t {
        if (x) *x = 0.7f;
        if (y) *y = 0.3f;
        if (w) *w = 0.25f;
        if (h) *h = 0.6f;
        return VISE_OK;
    };
    probe.gameui.phone_call_state = [](void* ctx, vise_gameui_phone_call_info_t* out) noexcept -> vise_status_t {
        auto* pr = static_cast<ParityProbe*>(ctx);
        if (!out || out->size < sizeof(vise_gameui_phone_call_info_t))
            return VISE_ERR_INVALID_ARG;
        *out = pr->call_info;
        out->size = sizeof(vise_gameui_phone_call_info_t);
        return VISE_OK;
    };

    CHECK(register_parity_mocks(probe) == 0);

    vise::offline::Core core(nullptr, nullptr, true);
    core.set_native_registry(&probe.natives);

    vise_vh_compat_services_v1 services{};
    services.size = sizeof(services);
    services.live_game = 0u;
    services.ctx = &probe;
    services.layer = vise_str_view_t{"vh-parity-mock", 14u};
    services.get_gameui_api = &mock_get_gameui_api;

    vise::compat::ViceHookHostAttachment attachment(core);
    CHECK(attachment.attach_from_path(dll_path_w, &services));

    // All 41 features should report 1 with full mocks attached.
    for (const char* sym : kParityExports)
        CHECK(getHookFeature(sym) == 1);

    // 2. Catalog, part values & thumbs (any-thread)
    {
        CHECK(textLabelSet(0x1234u, "Duke 1922") == TRUE);
        char buf[1024]{};
        CHECK(catalogGet("bogus", buf, sizeof(buf)) == -1);
        CHECK(catalogGet("vehicle", buf, sizeof(buf)) == -1);
        char err[256]{};
        CHECK(catalogGetError(err, sizeof(err)) > 0);

        const int wlen = catalogGet("weapon", nullptr, 0);
        CHECK(wlen > 0 && wlen < static_cast<int>(sizeof(buf)));
        CHECK(catalogGet("weapon", buf, sizeof(buf)) == wlen);
        CHECK(std::string_view(buf).find("Duke 1922") != std::string_view::npos);
        CHECK(catalogGetError(err, sizeof(err)) == 0);

        float val = 0.0f;
        CHECK(vehiclePartValue(0u, VH_PART_RIM_SIZE, &val) == FALSE);
        CHECK(vehiclePartValue(0x12345678u, VH_PART_RIM_SIZE, nullptr) == FALSE);
        CHECK(vehiclePartValue(0x12345678u, VH_PART_RIM_SIZE, &val) == TRUE && std::fabs(val - 0.75f) < 1e-4f);
        CHECK(vehiclePartValue(0x12345678u, VH_PART_WHEEL_SIZE, &val) == TRUE && std::fabs(val - 0.15f) < 1e-4f);
        CHECK(vehiclePartValue(0x12345678u, VH_PART_WHEEL_WIDTH, &val) == TRUE && std::fabs(val + 0.05f) < 1e-4f);
        CHECK(vehiclePartValue(0x12345678u, 0xDEADBEEFu, &val) == FALSE);

        CHECK(thumbGet("invalid", "01234567", 128) == -1);
        CHECK(thumbGet("vehicle", "UPPERHEX", 128) == -1);
        CHECK(thumbGet("vehicle", "01234567", 8) == -1);
        CHECK(thumbGet("vehicle", "01234567", 2048) == -1);
        CHECK(thumbGet("vehicle", "deadbeef", 128) == -1);
        CHECK(thumbGetError(err, sizeof(err)) > 0);

        const int tex = thumbGet("vehicle", "0123456789abcdef", 128);
        CHECK(tex >= 0);
        CHECK(thumbGetError(err, sizeof(err)) == 0);
        releaseTexture(tex);
    }

    // 3. Texture swaps (any-thread)
    {
        const uint8_t payload[16]{1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16};
        CHECK(textureSwapAdd("ttdb_vehicles.ttpf", 0u, 16u, 0u, payload) == 0);
        CHECK(textureSwapAdd("ttdb_vehicles.ttpf", 0u, 16u, 16u, nullptr) == 0);
        CHECK(textureSwapReads(99999) == -1);
        CHECK(textureSwapRemove(99999) == FALSE);

        const int sid = textureSwapAdd("ttdb_vehicles.ttpf", 4096u, 16u, 16u, payload);
        CHECK(sid > 0);
        CHECK(textureSwapReads(sid) == 0);
        CHECK(textureSwapRemove(sid) == TRUE);
        CHECK(textureSwapRemove(sid) == FALSE);
        CHECK(textureSwapReads(sid) == -1);

        const std::string store_u8 = wide_to_utf8(test_store.wstring());
        const std::string png_u8 = wide_to_utf8(replace_png.wstring());
        CHECK(textureReplace(store_u8.c_str(), 0x1111111111111111ull, png_u8.c_str()) == 0);
        const int rid = textureReplace(store_u8.c_str(), 0xFEEDFACECAFEBEEFull, png_u8.c_str());
        CHECK(rid > 0);
        CHECK(textureSwapReads(rid) == 0);
        CHECK(textureSwapRemove(rid) == TRUE);
    }

    // 4. Updates offline state machine
    {
        // Keep any existing configuration intact while testing the default -1 -> 0 -> 1 flow.
        const std::filesystem::path vh_ini = std::filesystem::path(dll_path_w).parent_path() / L"ViceHook.ini";
        const auto backup = vh_ini.wstring() + L".parity-test-backup";
        const bool had_ini = std::filesystem::exists(vh_ini);
        if (had_ini) {
            CHECK(!std::filesystem::exists(backup));
            std::filesystem::rename(vh_ini, backup, ec);
            CHECK(!ec);
        }
        struct RestoreIni {
            std::filesystem::path path, saved;
            ~RestoreIni()
            {
                std::error_code err;
                std::filesystem::remove(path, err);
                if (!saved.empty())
                    std::filesystem::rename(saved, path, err);
            }
        } restore{vh_ini, had_ini ? backup : L""};
        CHECK(updatesState() == -1);
        updatesAnswer(FALSE);
        CHECK(updatesState() == 0);
        CHECK(updatesCheck() == FALSE);
        updatesAnswer(TRUE);
        CHECK(updatesState() == 1);
        CHECK(updatesCheck() == TRUE);
        CHECK(updatesCheck() == FALSE); // 60s cooldown active
        int reqs = -1;
        CHECK(updatesStatus(&reqs) == 2 && reqs == 0);
        VhUpdate ups[4]{};
        const int ucnt = updatesList(ups, 4);
        CHECK(ucnt >= 1 && std::strcmp(ups[0].name, "ViceHook") == 0);
    }

    // 5. Off-script rejections for script-thread parity exports
    {
        CHECK(vehicleSirenTraffic(probe.veh1, TRUE) == FALSE);
        CHECK(vehicleWheels(probe.veh1, nullptr, 0) == -1);
        float sv = 0.0f;
        CHECK(weaponStatGet(probe.held_weapon, "accuracy_spread", &sv) == FALSE);
        CHECK(weaponStatSet(probe.held_weapon, "accuracy_spread", 1.0f) == FALSE);
        CHECK(weaponStatClear(0u, nullptr) == FALSE);
        CHECK(pedAmmo(probe.ped1, nullptr, 0) == -1);
        CHECK(pedAmmoSet(probe.ped1, probe.held_weapon, 1, 1) == FALSE);
        CHECK(awardHas(0xAAAA1111u) == FALSE);
        CHECK(awardAdd(0x1111u, 0x2222u, 0x3333u) == FALSE);
        CHECK(awardRemove(0x1111u) == FALSE);
        CHECK(pedsDressed(nullptr, 0) == -1);
        CHECK(pedWorn(probe.ped1, nullptr, 0) == -1);
        CHECK(pedWornRemove(probe.ped1, 0x1001u) == FALSE);
        CHECK(pedWornKeys(probe.ped1, nullptr, 0) == -1);
        CHECK(pedBody(probe.ped1, nullptr, 0) == -1);
        CHECK(pedBodySet(probe.ped1, 0xB001u, 0.0f) == FALSE);
        CHECK(hudTextCard("a", "b", 0u, 5.0f, 0) == 0);
        CHECK(hudTextCardStatus(500) == -1);
        CHECK(hudTextCardOpened(500) == FALSE);
        CHECK(phoneContacts(nullptr, 0) == -1);
        CHECK(phoneSims(nullptr, 0) == -1);
        CHECK(phoneSimThreads(0x7777u, nullptr, 0) == -1);
        CHECK(phoneCall(nullptr) == -1);
    }

    // 6. Script-thread end-to-end execution + events + plugin unload cleanup
    {
        const HMODULE self_mod = GetModuleHandleW(nullptr);
        const int sub_card = eventSubscribe(self_mod, "phone_card", &on_test_event, nullptr);
        const int sub_dressed = eventSubscribe(self_mod, "ped_dressed", &on_test_event, nullptr);
        CHECK(sub_card > 0 && sub_dressed > 0);

        scriptRegister(self_mod, &script_test_parity);
        CHECK(core.dispatch(0.016) == VISE_OK);
        CHECK(probe.phase1_ok);
        CHECK(core.dispatch(0.016) == VISE_OK);
        CHECK(probe.phase2_ok);
        CHECK(core.dispatch(0.016) == VISE_OK);
        CHECK(probe.phase3_ok);

        // Verify both events fired with expected JSON payloads!
        CHECK(std::ranges::find(probe.events, "phone_card:{\"id\":500}") != probe.events.end());
        CHECK(std::ranges::find(probe.events, "ped_dressed:{\"count\":1}") != probe.events.end());

        // Trigger plugin unload cleanup -> siren traffic must turn off AND weapon stat must restore!
        attachment.control().before_unload(self_mod);
        scriptUnregister(self_mod);
        CHECK(core.dispatch(0.016) == VISE_OK);
        CHECK(probe.siren_state[probe.veh1.a] == 0);
        CHECK(std::fabs(probe.weapon_stats[(static_cast<uint64_t>(probe.held_weapon) << 32u) | 1u] - 1.0f) < 1e-4f);

        eventUnsubscribe(sub_card);
        eventUnsubscribe(sub_dressed);
    }

    attachment.detach();
    std::filesystem::remove_all(tmp_root, ec);
    std::puts("ViceHook 0.34.0 full-parity (351/351) tests PASSED");
    return 0;
}
