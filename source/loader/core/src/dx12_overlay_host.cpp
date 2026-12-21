#include <vise/dx12_overlay_host.hpp>

#ifdef _WIN32

#include <limits>

namespace vise::core {

Dx12OverlayHost::~Dx12OverlayHost() noexcept
{
    detach();
}

HRESULT Dx12OverlayHost::create_render_targets(uint32_t new_buffer_count) noexcept
{
    if (!swap_chain_ || !device_ || new_buffer_count == 0u || new_buffer_count > max_buffers)
        return E_INVALIDARG;

    if (!rtv_heap_ || new_buffer_count != buffer_count_) {
        rtv_heap_.Reset();
        D3D12_DESCRIPTOR_HEAP_DESC heap_desc{};
        heap_desc.Type = D3D12_DESCRIPTOR_HEAP_TYPE_RTV;
        heap_desc.NumDescriptors = new_buffer_count;
        heap_desc.Flags = D3D12_DESCRIPTOR_HEAP_FLAG_NONE;
        heap_desc.NodeMask = 0;
        const HRESULT hr = device_->CreateDescriptorHeap(&heap_desc, IID_PPV_ARGS(&rtv_heap_));
        if (FAILED(hr))
            return hr;
    }

    D3D12_CPU_DESCRIPTOR_HANDLE rtv_handle = rtv_heap_->GetCPUDescriptorHandleForHeapStart();
    for (uint32_t i = 0; i < new_buffer_count; ++i) {
        if (!buffers_[i].command_allocator) {
            const HRESULT alloc_hr = device_->CreateCommandAllocator(
                D3D12_COMMAND_LIST_TYPE_DIRECT,
                IID_PPV_ARGS(&buffers_[i].command_allocator));
            if (FAILED(alloc_hr)) {
                for (auto& slot : buffers_)
                    slot.render_target.Reset();
                return alloc_hr;
            }
        }

        buffers_[i].render_target.Reset();
        const HRESULT buf_hr = swap_chain_->GetBuffer(i, IID_PPV_ARGS(&buffers_[i].render_target));
        if (FAILED(buf_hr)) {
            for (auto& slot : buffers_)
                slot.render_target.Reset();
            return buf_hr;
        }

        device_->CreateRenderTargetView(buffers_[i].render_target.Get(), nullptr, rtv_handle);
        rtv_handle.ptr += static_cast<SIZE_T>(rtv_descriptor_size_);
        buffers_[i].fence_value = 0;
    }

    for (uint32_t i = new_buffer_count; i < max_buffers; ++i) {
        buffers_[i].render_target.Reset();
        buffers_[i].command_allocator.Reset();
        buffers_[i].fence_value = 0;
    }

    return S_OK;
}

HRESULT Dx12OverlayHost::wait_for_fence_value(UINT64 target_value) noexcept
{
    if (!fence_ || !fence_event_)
        return E_UNEXPECTED;
    if (target_value == 0)
        return S_OK;

    const UINT64 completed = fence_->GetCompletedValue();
    if (completed == (std::numeric_limits<UINT64>::max)())
        return device_ ? device_->GetDeviceRemovedReason() : DXGI_ERROR_DEVICE_REMOVED;

    if (completed < target_value) {
        const HRESULT hr = fence_->SetEventOnCompletion(target_value, fence_event_);
        if (FAILED(hr))
            return hr;
        const DWORD wait_result = WaitForSingleObject(fence_event_, INFINITE);
        if (wait_result != WAIT_OBJECT_0)
            return HRESULT_FROM_WIN32(GetLastError());
    }

    return S_OK;
}

HRESULT Dx12OverlayHost::attach(IDXGISwapChain3* swap_chain,
                                ID3D12CommandQueue* command_queue) noexcept
{
    if (!swap_chain || !command_queue) {
        stats_.last_hr = E_INVALIDARG;
        return E_INVALIDARG;
    }

    if (attached_)
        detach();

    stats_ = {};

    Microsoft::WRL::ComPtr<ID3D12Device> device;
    HRESULT hr = swap_chain->GetDevice(IID_PPV_ARGS(&device));
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    DXGI_SWAP_CHAIN_DESC1 desc{};
    hr = swap_chain->GetDesc1(&desc);
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    if (desc.BufferCount == 0u || desc.BufferCount > max_buffers) {
        stats_.last_hr = E_INVALIDARG;
        return E_INVALIDARG;
    }

    swap_chain_ = swap_chain;
    command_queue_ = command_queue;
    device_ = device;
    rtv_descriptor_size_ =
        device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);

    hr = create_render_targets(desc.BufferCount);
    if (FAILED(hr)) {
        detach();
        stats_.last_hr = hr;
        return hr;
    }

    hr = device_->CreateCommandList(
        0,
        D3D12_COMMAND_LIST_TYPE_DIRECT,
        buffers_[0].command_allocator.Get(),
        nullptr,
        IID_PPV_ARGS(&command_list_));
    if (FAILED(hr)) {
        detach();
        stats_.last_hr = hr;
        return hr;
    }

    hr = command_list_->Close();
    if (FAILED(hr)) {
        detach();
        stats_.last_hr = hr;
        return hr;
    }

    hr = device_->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_PPV_ARGS(&fence_));
    if (FAILED(hr)) {
        detach();
        stats_.last_hr = hr;
        return hr;
    }

    fence_event_ = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    if (!fence_event_) {
        hr = HRESULT_FROM_WIN32(GetLastError());
        detach();
        stats_.last_hr = hr;
        return hr;
    }

    next_fence_value_ = 0;
    buffer_count_ = desc.BufferCount;
    attached_ = true;
    resize_pending_ = false;

    stats_.frames_presented = 0;
    stats_.width = desc.Width;
    stats_.height = desc.Height;
    stats_.buffer_count = desc.BufferCount;
    stats_.resize_count = 0;
    stats_.last_hr = S_OK;
    return S_OK;
}

void Dx12OverlayHost::before_resize() noexcept
{
    if (!attached_)
        return;

    (void)wait_for_gpu();

    for (auto& slot : buffers_) {
        slot.render_target.Reset();
        if (slot.command_allocator)
            (void)slot.command_allocator->Reset();
        slot.fence_value = 0;
    }

    resize_pending_ = true;
}

HRESULT Dx12OverlayHost::after_resize() noexcept
{
    if (!attached_ || !swap_chain_ || !device_) {
        stats_.last_hr = E_UNEXPECTED;
        return E_UNEXPECTED;
    }

    if (!resize_pending_)
        before_resize();

    DXGI_SWAP_CHAIN_DESC1 desc{};
    HRESULT hr = swap_chain_->GetDesc1(&desc);
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    if (desc.BufferCount == 0u || desc.BufferCount > max_buffers) {
        stats_.last_hr = E_INVALIDARG;
        return E_INVALIDARG;
    }

    hr = create_render_targets(desc.BufferCount);
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    buffer_count_ = desc.BufferCount;
    resize_pending_ = false;
    stats_.width = desc.Width;
    stats_.height = desc.Height;
    stats_.buffer_count = desc.BufferCount;
    ++stats_.resize_count;
    stats_.last_hr = S_OK;
    return S_OK;
}

HRESULT Dx12OverlayHost::render_frame(vise::offline::Core& core,
                                      const float clear_color[4],
                                      bool clear_target,
                                      vise::offline::Core::UiTabObserver observer,
                                      void* observer_ctx) noexcept
{
    if (!attached_ || resize_pending_) {
        stats_.last_hr = E_UNEXPECTED;
        return E_UNEXPECTED;
    }

    if (clear_target && clear_color == nullptr) {
        stats_.last_hr = E_INVALIDARG;
        return E_INVALIDARG;
    }

    const UINT back_buffer_index = swap_chain_->GetCurrentBackBufferIndex();
    if (back_buffer_index >= buffer_count_) {
        stats_.last_hr = E_UNEXPECTED;
        return E_UNEXPECTED;
    }

    BufferSlot& slot = buffers_[back_buffer_index];
    if (!slot.render_target || !slot.command_allocator) {
        stats_.last_hr = E_UNEXPECTED;
        return E_UNEXPECTED;
    }

    if (slot.fence_value != 0) {
        const HRESULT wait_hr = wait_for_fence_value(slot.fence_value);
        if (FAILED(wait_hr)) {
            stats_.last_hr = wait_hr;
            return wait_hr;
        }
    }

    HRESULT hr = slot.command_allocator->Reset();
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    hr = command_list_->Reset(slot.command_allocator.Get(), nullptr);
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    ID3D12Resource* back_buffer = slot.render_target.Get();

    D3D12_RESOURCE_BARRIER to_rt{};
    to_rt.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    to_rt.Flags = D3D12_RESOURCE_BARRIER_FLAG_NONE;
    to_rt.Transition.pResource = back_buffer;
    to_rt.Transition.Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    to_rt.Transition.StateBefore = D3D12_RESOURCE_STATE_PRESENT;
    to_rt.Transition.StateAfter = D3D12_RESOURCE_STATE_RENDER_TARGET;
    command_list_->ResourceBarrier(1, &to_rt);

    D3D12_CPU_DESCRIPTOR_HANDLE rtv_handle =
        rtv_heap_->GetCPUDescriptorHandleForHeapStart();
    rtv_handle.ptr += static_cast<SIZE_T>(back_buffer_index) *
                      static_cast<SIZE_T>(rtv_descriptor_size_);

    command_list_->OMSetRenderTargets(1, &rtv_handle, FALSE, nullptr);

    if (clear_target)
        command_list_->ClearRenderTargetView(rtv_handle, clear_color, 0, nullptr);

    const vise_status_t ui_status = core.dispatch_ui(observer, observer_ctx);
    if (ui_status != VISE_OK) {
        (void)command_list_->Close();
        stats_.last_hr = E_FAIL;
        return E_FAIL;
    }

    D3D12_RESOURCE_BARRIER to_present{};
    to_present.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    to_present.Flags = D3D12_RESOURCE_BARRIER_FLAG_NONE;
    to_present.Transition.pResource = back_buffer;
    to_present.Transition.Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;
    to_present.Transition.StateBefore = D3D12_RESOURCE_STATE_RENDER_TARGET;
    to_present.Transition.StateAfter = D3D12_RESOURCE_STATE_PRESENT;
    command_list_->ResourceBarrier(1, &to_present);

    hr = command_list_->Close();
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    ID3D12CommandList* lists[] = {command_list_.Get()};
    command_queue_->ExecuteCommandLists(1, lists);

    const UINT64 signal_value = ++next_fence_value_;
    hr = command_queue_->Signal(fence_.Get(), signal_value);
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    slot.fence_value = signal_value;
    ++stats_.frames_presented;
    stats_.last_hr = S_OK;
    return S_OK;
}

HRESULT Dx12OverlayHost::present_and_wait(UINT sync_interval,
                                          UINT present_flags) noexcept
{
    if (!attached_ || resize_pending_ || !swap_chain_) {
        stats_.last_hr = E_UNEXPECTED;
        return E_UNEXPECTED;
    }

    HRESULT hr = swap_chain_->Present(sync_interval, present_flags);
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    hr = wait_for_gpu();
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    stats_.last_hr = S_OK;
    return S_OK;
}

HRESULT Dx12OverlayHost::wait_for_gpu() noexcept
{
    if (!command_queue_ || !fence_ || !fence_event_)
        return S_OK;

    const UINT64 target = ++next_fence_value_;
    HRESULT hr = command_queue_->Signal(fence_.Get(), target);
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    hr = wait_for_fence_value(target);
    if (FAILED(hr)) {
        stats_.last_hr = hr;
        return hr;
    }

    return S_OK;
}

void Dx12OverlayHost::detach() noexcept
{
    if (command_queue_ && fence_ && fence_event_)
        (void)wait_for_gpu();

    if (fence_event_) {
        CloseHandle(fence_event_);
        fence_event_ = nullptr;
    }

    fence_.Reset();
    command_list_.Reset();

    for (auto& slot : buffers_) {
        slot.render_target.Reset();
        slot.command_allocator.Reset();
        slot.fence_value = 0;
    }

    rtv_heap_.Reset();
    device_.Reset();
    command_queue_.Reset();
    swap_chain_.Reset();

    next_fence_value_ = 0;
    rtv_descriptor_size_ = 0;
    buffer_count_ = 0;
    attached_ = false;
    resize_pending_ = false;
}

bool Dx12OverlayHost::attached() const noexcept
{
    return attached_;
}

Dx12FrameStats Dx12OverlayHost::stats() const noexcept
{
    return stats_;
}

} // namespace vise::core

#endif // _WIN32
