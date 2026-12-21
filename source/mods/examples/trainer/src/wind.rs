use alloc::{format, vec};
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Error, Game, Result};
use core::{ffi::c_void, sync::atomic::{AtomicU32,AtomicUsize,Ordering}};
use zrox::__private::rt::{hooks,link};

pub const PAGE: u32 = 372;
const SPEEDS: [Option<f32>; 7] = [None, Some(0.0), Some(3.0), Some(8.0), Some(15.0), Some(25.0), Some(40.0)];
const DIRECTIONS: [&str; 9] = ["Game", "North", "North East", "East", "South East", "South", "South West", "West", "North West"];
const WIND: u32 = 0x00b0_d480;
const HEAD: [u8;16]=[0x56,0x57,0x53,0x48,0x83,0xec,0x30,0xc5,0xfa,0x10,0x05,0x11,0x39,0x36,0x09,0x48];
static ORIGINAL: AtomicUsize=AtomicUsize::new(0);
static PATCH: zrox::host::Mutex<Option<u128>>=zrox::host::Mutex::new(None);
static SPEED: AtomicU32=AtomicU32::new((-1.0f32).to_bits());
static DIRECTION: AtomicUsize=AtomicUsize::new(0);


#[derive(Default)]
struct Selection {
    speed: usize,
    direction: usize,
    custom_speed: Option<f32>,
}
static SELECTION: zrox::host::Mutex<Selection> = zrox::host::Mutex::new(Selection {
    speed: 0,
    direction: 0,
    custom_speed: None,
});

impl Selection {
    fn speed_value(&self) -> Option<f32> {
        self.custom_speed.or(SPEEDS[self.speed])
    }
}

pub fn page() -> Page {
    let selected = SELECTION.lock();
    Page::new(PAGE, "Wind Controls", vec![
        Row::action("Wind Speed").detail(selected.speed_value().map_or_else(|| "Game".into(), |mps| format!("{mps} m/s"))).with_horizontal_adjustment(true),
        Row::action("Wind Direction").detail(DIRECTIONS[selected.direction]).with_horizontal_adjustment(true),
        Row::action("Restore Game Wind"),
        Row::action("Custom Wind Speed").description("Enter a speed from 0 to 50 m/s."),
    ])
}

pub fn restore() {
    SPEED.store((-1.0f32).to_bits(),Ordering::Release);
    DIRECTION.store(0,Ordering::Release);
}

pub fn unload() {
    restore();
    if let Some(patch)=PATCH.lock().take() {
        let _=unsafe {hooks::swap_code_u128(link::game_addr(WIND),patch,u128::from_le_bytes(HEAD))};
    }
}

/// The game's resolver normally clamps wind to the greater of weather and script minimums.
/// After the native calculation, replace only the chosen speed or direction.
unsafe extern "C" fn resolved(speed:*mut f32,direction:*mut [f32;4]) {
    let original:extern "C" fn(*mut f32,*mut [f32;4])=core::mem::transmute(ORIGINAL.load(Ordering::Acquire));
    original(speed,direction);
    let value=f32::from_bits(SPEED.load(Ordering::Acquire));
    if value>=0.0 && !speed.is_null() {speed.write(value);}
    let dir=DIRECTION.load(Ordering::Acquire);
    if dir>0 && !direction.is_null() {
        let radians=((dir-1) as f32*45.0).to_radians();
        // Game coordinates: +X east, +Y north. Wind direction is where the wind comes from.
        direction.write([-libm::sinf(radians),-libm::cosf(radians),0.0,0.0]);
    }
}

fn apply(speed: Option<f32>, direction: usize) -> Result<()> {
    if speed.is_none() && direction==0 {restore(); return Ok(());}
    let mut patch=PATCH.lock();
    if patch.is_none() {
        // First seven bytes are the push/sub prologue; relocate vmovss xmm0,[rip+disp32].
        let mut code=alloc::vec::Vec::from(&HEAD[..7]);
        code.extend_from_slice(&[0x48,0xb8]);
        code.extend_from_slice(&(link::game_addr(0x09e7_0da0) as u64).to_le_bytes());
        code.extend_from_slice(&[0xc5,0xfa,0x10,0x00]);
        *patch=Some(crate::water::rip_detour(WIND,HEAD,&code,resolved as *const c_void as usize,&ORIGINAL)
            .map_err(|_|Error::Unsupported("the game's wind resolver changed"))?);
    }
    SPEED.store(speed.unwrap_or(-1.0).to_bits(),Ordering::Release);
    DIRECTION.store(direction,Ordering::Release);
    Ok(())
}

pub fn event(g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
    let (row,right)=match *event {
        Event::Selected {page:PAGE,row} => (row,true),
        Event::Adjust {page:PAGE,right} if menu.page().is_some_and(|p|p.selected()<2) => (menu.page().unwrap().selected(),right),
        _=>return Ok(false),
    };
    let mut selected = SELECTION.lock();
    match row {
        0 => {
            selected.speed = (selected.speed + if right {1} else {SPEEDS.len()-1}) % SPEEDS.len();
            selected.custom_speed = None;
        }
        1 => selected.direction = (selected.direction + if right {1} else {DIRECTIONS.len()-1}) % DIRECTIONS.len(),
        2 => *selected = Selection::default(),
        3 => {
            let initial = selected.speed_value().map_or_else(|| "0".into(), |mps| format!("{mps}"));
            drop(selected);
            g.ask_text("Wind Speed (m/s)", &initial, |g, value| {
                let Some(value) = value else { return Ok(()) };
                let Some(speed) = value.trim().parse::<f32>().ok().filter(|speed| speed.is_finite()) else {
                    crate::say(g, "Enter a finite wind speed");
                    return Ok(());
                };
                let speed = speed.clamp(0.0, 50.0);
                let mut selected = SELECTION.lock();
                selected.custom_speed = Some(speed);
                apply(selected.speed_value(), selected.direction)?;
                crate::say(g, &format!("Wind speed set to {speed:.2} m/s"));
                Ok(())
            })?;
            menu.close();
            return Ok(true);
        }
        _ => return Ok(false),
    }
    apply(selected.speed_value(), selected.direction)?;
    drop(selected);
    if let Some(visible) = menu.page_mut() {
        visible.set_rows(page().rows);
    }
    Ok(true)
}
