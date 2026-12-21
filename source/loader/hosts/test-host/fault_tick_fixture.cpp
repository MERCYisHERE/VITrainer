#include <vise.hpp>

namespace {

#if defined(_WIN32) && defined(_MSC_VER)
__declspec(noinline) void trigger_null_pointer_read()
{
    static volatile const int* volatile g_null_ptr = nullptr;
    const volatile int* ptr = g_null_ptr;
    const int value = *ptr;
    (void)value;
}
#endif

void VISE_CALL on_tick(void* user, double)
{
    vise::Host(static_cast<const vise_host_api_v1*>(user))
        .log(VISE_LOG_INFO, "fault-tick entering");
#if defined(_WIN32) && defined(_MSC_VER)
    trigger_null_pointer_read();
#endif
}

} // namespace

VISE_PLUGIN_ENTRY(const vise_host_api_v1* host, vise_plugin_info_v1* info)
{
    const vise::Host api(host);
    if (const auto status = api.check(); status != VISE_OK)
        return status;

    if (const auto status = vise::fill_info(info, "fault-tick-fixture", "0.1.0", "VISE");
        status != VISE_OK)
        return status;

    vise_handle_t tick{};
    return api.register_tick(on_tick, const_cast<vise_host_api_v1*>(host), &tick);
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* host)
{
    if (!host)
        return;

    vise::Host(host).log(VISE_LOG_ERROR, "fault-tick unexpected shutdown");
}
