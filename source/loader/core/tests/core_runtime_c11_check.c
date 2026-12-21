#include <vise/core_runtime.h>

int vise_core_runtime_c11_header_check(void)
{
    vise_core_status_info_t info;
    info.size = VISE_CORE_STATUS_INFO_V1_SIZE;
    info.state = VISE_CORE_STOPPED;
    return (info.size == 24u && info.state == 0) ? 1 : 0;
}
