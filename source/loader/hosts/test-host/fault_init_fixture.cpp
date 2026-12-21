#include <vise.hpp>

namespace {

void VISE_CALL on_tick(void* user, double)
{
    vise::Host(static_cast<const vise_host_api_v1*>(user))
        .log(VISE_LOG_ERROR, "fault-init leaked tick");
}

#if defined(_WIN32) && defined(_MSC_VER)
__declspec(noinline) void trigger_null_pointer_read()
{
    static volatile const int* volatile g_null_ptr = nullptr;
    const volatile int* ptr = g_null_ptr;
    const int value = *ptr;
    (void)value;
}
#endif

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

#if defined(_WIN32) && defined(_MSC_VER)
    trigger_null_pointer_read();
#endif
    return VISE_ERR_INTERNAL;
}
