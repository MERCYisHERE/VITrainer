//! Native ocean height, grid and swell overrides, verified against the 1.0.2.1 water update.
use alloc::{vec, vec::Vec};
use core::{ffi::c_void, sync::atomic::{AtomicU32, AtomicUsize, Ordering}};
use zrox::{Error, Result};
use zrox::__private::rt::{engine, hooks, link, sys};

const BUILD: u32 = 0x6af783d4;
const MANAGER: u32 = 0x092d_b3b0;
const BASELINE: u32 = 0x0856_f194;
const OFFSET: u32 = 0x0a91_d744;
const SURFACE: u32 = 0x076a_f360;
const WAVE_FLAGS: u32 = 0x0a92_28f0;
const WAVE_LEVEL: u32 = 0x0a92_28f4;
const SWELL: u32 = 0x00c1_7a20;
const SWELL_OUTPUT: u32 = 0x07ec_84e8;
const GRID_BYTES: usize = 0xbf40;
const CELL_BYTES: usize = 12;
const QUAD_BYTES: usize = 0x2c;
static ACTUAL_HEIGHT: AtomicU32 = AtomicU32::new(0);
static HEIGHT_ACTIVE: AtomicU32 = AtomicU32::new(0);
static HEIGHT: AtomicU32 = AtomicU32::new(0);
static WAVES: AtomicU32 = AtomicU32::new((-1.0f32).to_bits());
static SWELL_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static SWELL_HOOK: zrox::host::Mutex<Option<hooks::AlignedDetour>> = zrox::host::Mutex::new(None);
static CULL_HOOKS: zrox::host::Mutex<Vec<hooks::AlignedDetour>> = zrox::host::Mutex::new(Vec::new());
static BOUNDS_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static BOUNDS_PATCH: zrox::host::Mutex<Option<u128>> = zrox::host::Mutex::new(None);
static WATER: zrox::host::Mutex<Option<Water>> = zrox::host::Mutex::new(None);
static WAVE_ORIGINAL: zrox::host::Mutex<Option<(u16, f32)>> = zrox::host::Mutex::new(None);

struct Water {
    offset: f32,
    surface: f32,
    baseline: f32,
    grid: Option<Grid>,
}

struct Grid {
    manager: usize,
    quads: usize,
    count: u16,
    ocean: usize,
    bounds: [i16; 4],
    cells: Vec<u8>,
}

fn region(address: usize, size: usize, write: bool) -> bool {
    address.checked_add(size).is_some_and(|end| sys::query(address).is_some_and(|r|
        r.readable() && (!write || r.writable()) && address >= r.base && end <= r.base.saturating_add(r.size)))
}

fn checked(rva: u32, size: usize) -> bool {
    link::game_timestamp() == BUILD && region(link::game_addr(rva), size, true)
}

fn get(rva: u32) -> f32 { unsafe { engine::rd::<f32>(link::game_addr(rva)) } }
fn set(rva: u32, value: f32) {
    unsafe { (link::game_addr(rva) as *mut f32).write_volatile(value); }
}

fn water_manager() -> Option<(usize, usize, u16)> {
    if link::game_timestamp() != BUILD || !region(link::game_addr(MANAGER), 8, false) { return None; }
    unsafe {
        let manager = engine::rd::<usize>(link::game_addr(MANAGER));
        if !region(manager, 0x138 + GRID_BYTES, true) || engine::rd::<u8>(manager + 0x130) == 0 { return None; }
        let quads = engine::rd::<usize>(manager);
        let count = engine::rd::<u16>(manager + 8);
        if count == 0 || count > 0x3fff || !region(quads, usize::from(count) * QUAD_BYTES, true) { return None; }
        Some((manager, quads, count))
    }
}

impl Grid {
    fn capture() -> Option<Self> {
        let (manager, quads, count) = water_manager()?;
        // The game's sea-level quad, selected by size, sea height, type, and opacity.
        let mut best = None;
        unsafe {
            for i in 0..usize::from(count) {
                let address = quads + i * QUAD_BYTES;
                let [x1,y1,x2,y2] = engine::rd::<[i16;4]>(address);
                let z = engine::rd::<f32>(address + 0x18);
                if !z.is_finite() || z.abs() > 1.0 || x2 <= x1 || y2 <= y1 { continue; }
                let score = i64::from(i32::from(x2)-i32::from(x1)) * i64::from(i32::from(y2)-i32::from(y1))
                    + if engine::rd::<u8>(address+0x1c)==0 { 1_000_000_000 } else { 0 }
                    + if z.abs() <= 0.05 { 500_000_000 } else { 0 }
                    + if engine::rd::<u32>(address+8)==u32::MAX { 250_000_000 } else { 0 };
                if best.is_none_or(|(last,_)| score > last) { best = Some((score,i)); }
            }
            let (_, ocean) = best?;
            let bounds = engine::rd::<[i16;4]>(quads + ocean * QUAD_BYTES);
            let mut cells = vec![0; GRID_BYTES];
            core::ptr::copy_nonoverlapping((manager+0x138) as *const u8, cells.as_mut_ptr(), GRID_BYTES);
            Some(Self { manager, quads, count, ocean, bounds, cells })
        }
    }

    fn live(&self) -> bool { water_manager() == Some((self.manager, self.quads, self.count)) }

    fn flood(&self) {
        // Each cell has a min/max Z range, count, and quad index. Map the cells to the
        // expanded ocean quad; the count is published last, as in the reference.
        unsafe {
            ((self.quads+self.ocean*QUAD_BYTES) as *mut [i16;4]).write([-0x5000,-0x5000,0x5000,0x5000]);
            for i in 0..GRID_BYTES/CELL_BYTES {
                let cell = self.manager+0x138+i*CELL_BYTES;
                ((cell+8) as *mut u16).write_volatile(0);
                (cell as *mut f32).write(-100000.0);
                ((cell+4) as *mut f32).write(100000.0);
                ((cell+10) as *mut u16).write(self.ocean as u16);
                ((cell+8) as *mut u16).write_volatile(1);
            }
        }
    }

    fn restore(self) {
        if !self.live() { return; }
        unsafe {
            for i in 0..GRID_BYTES/CELL_BYTES {
                let cell = self.manager + 0x138 + i*CELL_BYTES;
                let old = &self.cells[i*CELL_BYTES..(i+1)*CELL_BYTES];
                ((cell+8) as *mut u16).write_volatile(0);
                core::ptr::copy_nonoverlapping(old.as_ptr(), cell as *mut u8, 8);
                ((cell+10) as *mut u16).write(u16::from_le_bytes([old[10],old[11]]));
                ((cell+8) as *mut u16).write_volatile(u16::from_le_bytes([old[8],old[9]]));
            }
            ((self.quads+self.ocean*QUAD_BYTES) as *mut [i16;4]).write(self.bounds);
        }
    }
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Vector([f32;4]);

unsafe extern "C" fn water_cull(ctx: usize, low: *const Vector, high: *const Vector, data: usize, flags: u8) -> u32 {
    let original: extern "C" fn(usize,*const Vector,*const Vector,usize,u8)->u32 =
        core::mem::transmute(link::game_addr(0x054a_2a60));
    if HEIGHT_ACTIVE.load(Ordering::Acquire)==0 || low.is_null() || high.is_null() {
        return original(ctx,low,high,data,flags);
    }
    let mut min = low.read();
    let mut max = high.read();
    for i in 0..3 {
        min.0[i] -= 128.0;
        max.0[i] += 128.0;
    }
    let result = original(ctx,&min,&max,data,flags);
    if result >= 3 || ctx == 0 { return result; }
    let x = engine::rd::<f32>(ctx+8);
    let y = engine::rd::<f32>(ctx+12);
    let dx = (low.read().0[0]-x).max(x-high.read().0[0]).max(0.0);
    let dy = (low.read().0[1]-y).max(y-high.read().0[1]).max(0.0);
    if dx*dx+dy*dy <= 160.0*160.0 { 8 } else { result }
}

const BOUNDS: u32 = 0x0089_db00;
const BOUNDS_HEAD: [u8;16] = [0x48,0x8b,0x05,0x89,0xcc,0x2f,0x07,0xc5,0xfb,0x10,0x80,0xc0,0,0,0,0xc5];

unsafe extern "C" fn water_bounds(out: *mut [f32;2]) {
    let original: extern "C" fn(*mut [f32;2]) = core::mem::transmute(BOUNDS_ORIGINAL.load(Ordering::Acquire));
    original(out);
    if HEIGHT_ACTIVE.load(Ordering::Acquire)==0 || out.is_null() { return; }
    let water = f32::from_bits(ACTUAL_HEIGHT.load(Ordering::Relaxed));
    let [lo,hi] = out.read();
    let bounds = if lo.is_finite() && hi.is_finite() && hi>=lo { [lo.min(water)-128.0,hi.max(water)+128.0] }
        else { [water-128.0,water+128.0] };
    out.write(bounds);
}

// The stock entry's RIP-relative load is relocated explicitly, keeping every original instruction.
pub(crate) fn rip_detour(rva: u32, head: [u8;16], prologue: &[u8], target: usize, original: &AtomicUsize) -> Result<u128> {
    let at = link::game_addr(rva);
    if link::game_timestamp()!=BUILD || !region(at,16,false) || unsafe { engine::rd::<[u8;16]>(at) }!=head {
        return Err(Error::Unsupported("the native world function changed"));
    }
    let mut relay = Vec::from(prologue);
    relay.extend_from_slice(&[0xff,0x25,0,0,0,0]);
    relay.extend_from_slice(&((at+15) as u64).to_le_bytes());
    let address = unsafe { hooks::place_code(&relay) }.map_err(|_| Error::Refused("could not allocate world hook"))?;
    original.store(address,Ordering::Release);
    let mut bytes = head;
    bytes[..6].copy_from_slice(&[0xff,0x25,0,0,0,0]);
    bytes[6..14].copy_from_slice(&(target as u64).to_le_bytes());
    bytes[14]=0x90;
    let installed=u128::from_le_bytes(bytes);
    unsafe { hooks::swap_code_u128(at,u128::from_le_bytes(head),installed) }
        .map_err(|_| Error::Refused("could not install world hook"))?;
    Ok(installed)
}

fn install_height_hooks() -> Result<()> {
    let mut patch=BOUNDS_PATCH.lock();
    if patch.is_some() { return Ok(()); }
    // mov rax,[rip+disp32] -> mov rax,absolute / mov rax,[rax].
    let mut code=vec![0x48,0xb8];
    code.extend_from_slice(&(link::game_addr(0x07b9_a790) as u64).to_le_bytes());
    code.extend_from_slice(&[0x48,0x8b,0]);
    code.extend_from_slice(&BOUNDS_HEAD[7..15]);
    let installed=rip_detour(BOUNDS,BOUNDS_HEAD,&code,water_bounds as *const c_void as usize,&BOUNDS_ORIGINAL)?;
    let mut culls=CULL_HOOKS.lock();
    for site in [0x0292_1600,0x00c4_adc2] {
        match unsafe { hooks::detour_aligned_call(site,0x054a_2a60,water_cull as *const c_void) } {
            Ok(hook)=>culls.push(hook),
            Err(e)=>{
                for hook in culls.drain(..) { let _=hook.restore(); }
                let _=unsafe { hooks::swap_code_u128(link::game_addr(BOUNDS),installed,u128::from_le_bytes(BOUNDS_HEAD)) };
                zrox::log!("water culling hook: {e}");
                return Err(Error::Unsupported("the native water culling code changed"));
            }
        }
    }
    *patch=Some(installed);
    Ok(())
}

pub fn set_height(value:f32) -> Result<()> {
    if !value.is_finite() || !(-60.0..=150.0).contains(&value) { return Err(Error::InvalidArgument("water height outside supported range")); }
    if !checked(OFFSET,4) || !checked(SURFACE,4) || !region(link::game_addr(BASELINE),4,false) {
        return Err(Error::Unsupported("water height on this game build"));
    }
    let mut saved=WATER.lock();
    if value==0.0 {
        HEIGHT_ACTIVE.store(0,Ordering::Release);
        HEIGHT.store(0,Ordering::Release);
        if let Some(previous)=saved.take() {
            if let Some(grid)=previous.grid { grid.restore(); }
            set(OFFSET,previous.offset);
            set(SURFACE,previous.surface);
        }
        return Ok(());
    }
    if !get(BASELINE).is_finite() { return Err(Error::Refused("water baseline is unavailable")); }
    if value > 0.0 {
        install_height_hooks()?;
    }
    let state=saved.get_or_insert_with(|| Water { offset:get(OFFSET),surface:get(SURFACE),baseline:get(BASELINE),grid:None });
    if value>0.0 {
        if state.grid.as_ref().is_some_and(|grid| !grid.live()) { state.grid=None; }
        if state.grid.is_none() {
            let grid=Grid::capture().ok_or(Error::Refused("the world's ocean grid is unavailable"))?;
            grid.flood();
            state.grid=Some(grid);
        }
    } else if let Some(grid)=state.grid.take() { grid.restore(); }
    let actual=state.baseline+value;
    ACTUAL_HEIGHT.store(actual.to_bits(),Ordering::Relaxed);
    HEIGHT.store(value.to_bits(),Ordering::Release);
    HEIGHT_ACTIVE.store(u32::from(value>0.0),Ordering::Release);
    set(OFFSET,value);
    set(SURFACE,actual);
    zrox::log!("water: offset={value}, surface={actual}, full-world grid={}",value>0.0);
    Ok(())
}

unsafe extern "C" fn ocean_swell(a:f32,b:f32,count:u32,out:*mut f32) {
    let original:extern "C" fn(f32,f32,u32,*mut f32)=core::mem::transmute(SWELL_ORIGINAL.load(Ordering::Acquire));
    original(a,b,count,out);
    let strength=f32::from_bits(WAVES.load(Ordering::Relaxed));
    // The game's own three-layer ocean constants, from the verified water render call.
    if strength<0.0 || count!=3 || out as usize!=link::game_addr(SWELL_OUTPUT) { return; }
    let scale=|index:usize,factor:f32| {
        let field=out.add(index);
        let old=field.read();
        if old.is_finite() { field.write(old*factor); }
    };
    if strength <= 1.0 {
        for i in 6..9 { scale(i,strength); }
    } else {
        let factor=libm::powf(strength,1.15);
        scale(1,libm::sqrtf(factor));
        for i in 2..5 { scale(i,factor); }
        scale(5,libm::powf(factor,0.75));
        for (i,power,minimum) in [(6,0.12,0.6),(7,0.22,0.45),(8,0.35,0.3),(9,0.3,0.25),(10,0.3,0.25),(11,0.3,0.25)] {
            scale(i,(1.0/libm::powf(strength,power)).clamp(minimum,1.0));
        }
    }
}

pub fn set_waves(value:f32) -> Result<()> {
    if !checked(WAVE_FLAGS,2) || !checked(WAVE_LEVEL,4) { return Err(Error::Unsupported("waves on this game build")); }
    let mut saved=WAVE_ORIGINAL.lock();
    if value<0.0 {
        WAVES.store((-1.0f32).to_bits(),Ordering::Release);
        if let Some((flags,level))=saved.take() {
            unsafe { (link::game_addr(WAVE_FLAGS) as *mut u16).write_volatile(flags); }
            set(WAVE_LEVEL,level);
        }
        return Ok(());
    }
    if !(0.0..=12.0).contains(&value) { return Err(Error::InvalidArgument("wave strength must be 0 to 12")); }
    let mut hook=SWELL_HOOK.lock();
    if hook.is_none() {
        *hook=Some(unsafe { hooks::detour_aligned_entry(SWELL,[0x41,0x57,0x41,0x56,0x41,0x55,0x41,0x54],ocean_swell as *const c_void,&SWELL_ORIGINAL) }
            .map_err(|_| Error::Unsupported("the game's wave function changed"))?);
    }
    saved.get_or_insert_with(|| (unsafe {engine::rd::<u16>(link::game_addr(WAVE_FLAGS))},get(WAVE_LEVEL)));
    WAVES.store(value.to_bits(),Ordering::Release);
    unsafe { (link::game_addr(WAVE_FLAGS) as *mut u16).write_volatile(0x0101); }
    set(WAVE_LEVEL,value);
    zrox::log!("water: wave strength={value}");
    Ok(())
}

/// Keep the two native water heights and the wave overrides set when enabled.
pub fn tick() {
    let height=f32::from_bits(HEIGHT.load(Ordering::Relaxed));
    if height!=0.0 {
        let actual=f32::from_bits(ACTUAL_HEIGHT.load(Ordering::Relaxed));
        if get(OFFSET)!=height { set(OFFSET,height); }
        if get(SURFACE)!=actual { set(SURFACE,actual); }
    }
    let wave=f32::from_bits(WAVES.load(Ordering::Relaxed));
    if wave>=0.0 {
        if get(WAVE_LEVEL)!=wave {set(WAVE_LEVEL,wave);}
        unsafe {
            let flags=link::game_addr(WAVE_FLAGS) as *mut u16;
            if flags.read_volatile()!=0x0101 {flags.write_volatile(0x0101);}
        }
    }
}

pub fn unload() {
    let _=set_height(0.0);
    let _=set_waves(-1.0);
    if let Some(hook)=SWELL_HOOK.lock().take() {let _=hook.restore();}
    for hook in CULL_HOOKS.lock().drain(..) {let _=hook.restore();}
    if let Some(bytes)=BOUNDS_PATCH.lock().take() {let _=unsafe {hooks::swap_code_u128(link::game_addr(BOUNDS),bytes,u128::from_le_bytes(BOUNDS_HEAD))};}
}
