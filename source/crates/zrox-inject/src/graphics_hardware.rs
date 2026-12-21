//! Reports the physical GPU.

use windows::core::Interface;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1,
    DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
    IDXGIAdapter1, IDXGIFactory1, IDXGIFactory6,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

#[derive(Default)]
pub struct Hardware {
    pub gpu: String,
    pub vendor: u32,
    pub vram_mb: usize,
    pub ram_mb: u64,
    pub threads: usize,
}

impl Hardware {
    pub fn detect() -> Self {
        let adapter = unsafe { primary_adapter() }.unwrap_or_default();
        let mut memory = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        let ram_mb = if unsafe { GlobalMemoryStatusEx(&mut memory) } != 0 {
            memory.ullTotalPhys >> 20
        } else {
            0
        };
        Self {
            gpu: String::from_utf16_lossy(&adapter.Description).trim_matches('\0').to_owned(),
            vendor: adapter.VendorId,
            vram_mb: adapter.DedicatedVideoMemory >> 20,
            ram_mb,
            threads: std::thread::available_parallelism().map_or(1, |count| count.get()),
        }
    }

    pub fn label(&self) -> String {
        let name = if self.gpu.is_empty() { "GPU unavailable" } else { &self.gpu };
        format!("{name} | {} MB dedicated VRAM | {} logical CPUs | {} MB RAM", self.vram_mb, self.threads, self.ram_mb)
    }
}

unsafe fn primary_adapter() -> Option<DXGI_ADAPTER_DESC1> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let preferred = factory.cast::<IDXGIFactory6>().ok()
            .and_then(|f| f.EnumAdapterByGpuPreference::<IDXGIAdapter1>(0, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE).ok())
            .and_then(|adapter| adapter.GetDesc1().ok());
        if let Some(desc) = preferred.filter(is_hardware) {
            return Some(desc);
        }
        (0..32).map_while(|i| factory.EnumAdapters1(i).ok())
            .filter_map(|adapter| adapter.GetDesc1().ok())
            .filter(is_hardware)
            .max_by_key(|desc| desc.DedicatedVideoMemory)
    }
}

fn is_hardware(desc: &DXGI_ADAPTER_DESC1) -> bool {
    desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
}
