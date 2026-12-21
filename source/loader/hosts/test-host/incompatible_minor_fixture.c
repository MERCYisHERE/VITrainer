#include <vise.h>

#include <string.h>

static vise_str_view_t view(const char *text)
{
    const vise_str_view_t result = {text, strlen(text)};
    return result;
}

VISE_PLUGIN_ENTRY(const vise_host_api_v1 *host, vise_plugin_info_v1 *info)
{
    if (!vise_host_compatible(host))
        return VISE_ERR_ABI_MISMATCH;
    if (!info)
        return VISE_ERR_INVALID_ARG;

    *info = (vise_plugin_info_v1){
        (uint32_t)sizeof(*info),
        (uint16_t)VISE_ABI_MAJOR,
        (uint16_t)(VISE_ABI_MINOR + 1),
        view("incompatible-minor-fixture"),
        view("1"),
        view("VISE")
    };
    return VISE_OK;
}
