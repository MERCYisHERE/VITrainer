#include <vise.hpp>

#include <cstdint>

namespace {

const vise_host_api_v1* active_host = nullptr;
vise_handle_t active_tick{};

void VISE_CALL on_tick(void* user, double)
{
    vise::Host(static_cast<const vise_host_api_v1*>(user))
        .log(VISE_LOG_ERROR, "incompatible ABI fixture tick");
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info)
{
    const vise::Host api(host);
    if (const auto status = api.check(); status != VISE_OK)
        return status;
    if (!info)
        return VISE_ERR_INVALID_ARG;

    vise_handle_t tick{};
    if (const auto status = api.register_tick(on_tick, const_cast<vise_host_api_v1*>(host), &tick);
        status != VISE_OK)
        return status;

    active_host = host;
    active_tick = tick;
    api.log(VISE_LOG_INFO, "incompatible ABI fixture registered");

    if (const auto status = vise::fill_info(info, "incompatible-abi-fixture", "1", "VISE");
        status != VISE_OK)
        return status;
    info->abi_major = static_cast<uint16_t>(VISE_ABI_MAJOR + 1);
    info->abi_minor = 0;
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host)
{
    if (!host || host != active_host)
        return;

    const vise::Host api(host);
    if (api.unregister_tick(active_tick) == VISE_OK)
        api.log(VISE_LOG_INFO, "incompatible ABI fixture shutdown");
    active_host = nullptr;
    active_tick = {};
}
