//! Gameplay controls using the title's pause state and station-specific radio timeline.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use zrox::__private::rt::{command::{Args, Results}, engine, link, sys};
use zrox::menu::{Event, Menu, Page, Row, RowKind};
use zrox::{Error, Flow, Game, Result};

const GAMEPLAY: u32 = 0x5647_5001;
const RADIO: u32 = 0x5647_5002;
const GET_STATION_INDEX: u64 = 0x3F95_236C_1750_883B;
const GET_STATION_HASH: u64 = 0xFB93_5746_4D71_35EA;
const GET_TRACK: u64 = 0x82C1_2348_BE8E_F532;
const GET_TRACK_TIME: u64 = 0x9F04_FC8D_DB7D_C4CA;
const GET_TRACK_REMAINING: u64 = 0xC5B4_8E0F_BDE6_25BF;
const SKIP_SECONDS: u64 = 0x26B0_B995_9763_0CA0;
const SEEK_TRACK: u64 = 0xB5F3_6A82_7459_0B89;

static PAUSED: AtomicBool = AtomicBool::new(false);
static RADIO_REQUEST: AtomicU32 = AtomicU32::new(0);

fn native(hash: u64, args: &Args) -> Result<Results> {
    zrox::core_plugin::call_native_hash(hash, args)
        .ok_or(Error::Refused("the game radio command is unavailable"))
}

fn set_paused(on: bool) -> Result<()> {
    // SET_GAME_PAUSED calls these two flag setters, then separately suspends
    // every title script except its caller. Keep the script scheduler alive
    // so the menu can process the resume action even while the world is paused.
    const PAUSE: [u8; 15] = [0xc6,0x05,0x23,0xf8,0x21,0x05,0x01,0xc6,0x05,0x1d,0xf8,0x21,0x05,0x00,0xc3];
    const RESUME: [u8; 15] = [0xc6,0x05,0x13,0xf8,0x21,0x05,0x00,0xc6,0x05,0x0d,0xf8,0x21,0x05,0x01,0xc3];
    let pause = link::game_addr(0x0222_6a50);
    let resume = link::game_addr(0x0222_6a60);
    if link::game_timestamp() != 0x6af7_83d4
        || !sys::query(pause).is_some_and(|r| r.readable() && pause + 31 <= r.base + r.size)
        || unsafe { engine::rd::<[u8; 15]>(pause) } != PAUSE
        || unsafe { engine::rd::<[u8; 15]>(resume) } != RESUME {
        return Err(Error::Unsupported("world pause on this game build"));
    }
    let set: extern "C" fn() = unsafe { core::mem::transmute(if on { pause } else { resume }) };
    set();
    PAUSED.store(on, Relaxed);
    Ok(())
}

fn current_station() -> Result<u32> {
    let index = native(GET_STATION_INDEX, &Args::new())?.i32();
    if !(0..255).contains(&index) { return Err(Error::Refused("no active radio station")); }
    let mut args = Args::new();
    args.i32(index);
    let station = native(GET_STATION_HASH, &args)?.u32();
    if station == 0 || station == 0x077e_9145 { return Err(Error::Refused("the radio is off")); }
    Ok(station)
}

fn track_value(station: u32, hash: u64) -> Result<Results> {
    let mut args = Args::new();
    args.u32(station);
    native(hash, &args)
}

fn seek_start(station: u32) -> Result<()> {
    let mut args = Args::new();
    args.u32(station).f32(0.0);
    if !native(SEEK_TRACK, &args)?.bool() {
        return Err(Error::Refused("the station refused to seek to the start of the track"));
    }
    Ok(())
}

fn change_track(g: &Game<'_>, previous: bool) -> Result<()> {
    let station = current_station()?;
    let track = track_value(station, GET_TRACK)?.u32();
    if track == 0 { return Err(Error::Refused("no track is playing")); }
    // The station's real timeline uses a signed delta in seconds. Move just
    // across the adjacent track boundary, then seek that track to time zero.
    let boundary = track_value(station, if previous { GET_TRACK_TIME } else { GET_TRACK_REMAINING })?.f32();
    if !boundary.is_finite() || boundary < 0.0 { return Err(Error::Refused("the radio timeline is unavailable")); }
    let delta = (boundary + 0.35) * if previous { -1.0 } else { 1.0 };
    let mut args = Args::new();
    args.u32(station).f32(delta);
    if !native(SKIP_SECONDS, &args)?.bool() {
        return Err(Error::Refused("the station refused the track change"));
    }
    let generation = RADIO_REQUEST.fetch_add(1, Relaxed).wrapping_add(1);
    let deadline = g.now_ms() + 3_000;
    g.every(50, move |g| {
        if RADIO_REQUEST.load(Relaxed) != generation || current_station().ok() != Some(station) {
            return Ok(Flow::Stop);
        }
        if let Ok(now) = track_value(station, GET_TRACK) {
            if now.u32() != 0 && now.u32() != track {
                match seek_start(station) {
                    Ok(()) => crate::say(g, if previous { "Previous radio track" } else { "Next radio track" }),
                    Err(error) => crate::say(g, &alloc::format!("Couldn't restart the selected track ({error})")),
                }
                return Ok(Flow::Stop);
            }
        }
        if g.now_ms() >= deadline {
            crate::say(g, "The radio did not confirm a new track");
            return Ok(Flow::Stop);
        }
        Ok(Flow::Continue)
    });
    Ok(())
}

pub fn page() -> Page {
    Page::new(GAMEPLAY, "Gameplay", alloc::vec![
        Row::toggle("Hide HUD", crate::hud_visibility::hidden()).description("Hide game HUD elements and restore their prior settings when switched off."),
        Row::toggle("Pause Game", PAUSED.load(Relaxed)).description("Stops the world while the trainer remains available to resume it."),
        Row::toggle("Mute Combat & Wanted Music", crate::combat_music::enabled()).description("Silence the gameplay score while wanted or fighting, and resume its normal volume afterward."),
        Row::submenu("Radio"),
    ])
}

pub fn event(g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
    match *event {
        Event::Toggled { page: GAMEPLAY, row, on } if row < 2 => {
            let result = if row == 0 { crate::hud_visibility::set_hidden(g, on) } else { set_paused(on) };
            if let Some(r) = menu.page_mut().and_then(|p| p.rows.get_mut(row)) {
                r.kind = RowKind::Toggle(if row == 0 { crate::hud_visibility::hidden() } else { PAUSED.load(Relaxed) });
            }
            result?;
        }
        Event::Toggled { page: GAMEPLAY, row: 2, on } => {
            let result = crate::combat_music::set(g, on);
            if let Some(r) = menu.page_mut().and_then(|p| p.rows.get_mut(2)) { r.kind = RowKind::Toggle(crate::combat_music::enabled()); }
            result?;
        }
        Event::Selected { page: GAMEPLAY, row: 3 } => menu.push(Page::new(RADIO, "Radio", alloc::vec![
            Row::action("Next Radio Track"), Row::action("Previous Radio Track"), Row::action("Restart Song"),
        ])),
        Event::Selected { page: RADIO, row: 0 } => change_track(g, false)?,
        Event::Selected { page: RADIO, row: 1 } => change_track(g, true)?,
        Event::Selected { page: RADIO, row: 2 } => {
            RADIO_REQUEST.fetch_add(1, Relaxed);
            seek_start(current_station()?)?;
            crate::say(g, "Song restarted");
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn unload(g: &Game<'_>) {
    if PAUSED.load(Relaxed) { let _ = set_paused(false); }
    if crate::hud_visibility::hidden() { let _ = crate::hud_visibility::set_hidden(g, false); }
    RADIO_REQUEST.fetch_add(1, Relaxed);
}
