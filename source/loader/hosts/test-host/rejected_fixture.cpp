#include <vise.hpp>

namespace {

void VISE_CALL on_tick(void* user, double)
{
    vise::Host(static_cast<const vise_host_api_v1*>(user))
        .log(VISE_LOG_ERROR, "rejected fixture tick");
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1*)
{
    const vise::Host api(host);
    if (const auto status = api.check(); status != VISE_OK)
        return status;

    vise_handle_t tick{};
    const auto status = api.register_tick(on_tick, const_cast<vise_host_api_v1*>(host), &tick);
    if (status != VISE_OK)
        return status;

    api.log(VISE_LOG_INFO, "rejected fixture registered");
    return VISE_ERR_INTERNAL;
}
