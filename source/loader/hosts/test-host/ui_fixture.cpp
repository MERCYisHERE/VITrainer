#include <vise.hpp>

namespace {

const vise_host_api_v1* active_host = nullptr;
vise_handle_t active_ui{};

void VISE_CALL on_ui(void* user)
{
    vise::Host(static_cast<const vise_host_api_v1*>(user))
        .log(VISE_LOG_INFO, "ui fixture frame");
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info)
{
    const vise::Host api(host);
    if (const auto status = api.check(); status != VISE_OK)
        return status;
    if (!info)
        return VISE_ERR_INVALID_ARG;
    if (!api.has_capability("overlay")) {
        api.log(VISE_LOG_INFO, "ui fixture overlay unavailable");
        return VISE_ERR_NOT_SUPPORTED;
    }
    if (active_host != nullptr)
        return VISE_ERR_ALREADY_REGISTERED;

    if (const auto status = vise::fill_info(info, "ui-fixture", "0.1.0", "VISE");
        status != VISE_OK)
        return status;

    vise_handle_t ui_handle{};
    if (const auto status = api.register_ui(
            "Offline UI", on_ui, const_cast<vise_host_api_v1*>(host), &ui_handle);
        status != VISE_OK)
        return status;

    active_host = host;
    active_ui = ui_handle;
    api.log(VISE_LOG_INFO, "ui fixture loaded");
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host)
{
    if (!host || host != active_host)
        return;

    const vise::Host api(host);
    if (api.unregister_ui(active_ui) == VISE_OK &&
        api.unregister_ui(active_ui) == VISE_ERR_NOT_FOUND)
        api.log(VISE_LOG_INFO, "ui fixture shutdown");
    active_host = nullptr;
    active_ui = {};
}
