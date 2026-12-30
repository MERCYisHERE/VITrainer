#pragma once
namespace vise_menu
{
// DComposition Commit only enqueues a transaction. Do not submit the next
// surface update until DWM has processed this one, including when occluded.
// Otherwise BeginDraw can accumulate driver-owned backing allocations.
template <class Device> auto commit_composition_frame(Device *device) noexcept
{
    const auto result = device->Commit();
    if (result < 0)
        return result;
    return device->WaitForCommitCompletion();
}
} // namespace vise_menu
