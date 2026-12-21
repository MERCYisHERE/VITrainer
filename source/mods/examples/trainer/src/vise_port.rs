//! Features brought over from the VISE mod menu that VITrainer didn't have yet. Each one sits at the
//! end of the VITrainer page it belongs on (no page of its own, nothing twice):
//!
//! * Vehicle > Doors: Lock doors.
//! * Vehicle tools: Burnout, Handbrake, Interior light, Mute siren, Engine health, Add nitrous.
//! * Weapon tools: Damage multiplier, Long guns you can carry.
//! * Time & Physics: Pause game, Hide HUD, Hide minimap, Next radio track.
//! * Teleport: Nearest road.
//! * Chaos: Black hole.
//!
//! Most of them are game script commands, run through the VITrainer core by the same hashes the
//! VISE menu used; the teleports and the black hole use VITrainer's own engine calls.

use alloc::format;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use zrox::__private::rt::command::{Args, Results};
use zrox::menu::{Event, Menu, Row};
use zrox::{Error, Flow, Game, Result, Vec3};

// ------------------------------------------------------------------------------------------------
// Script commands (hashes as the VISE menu calls them, signatures in the comments)
// ------------------------------------------------------------------------------------------------

/// `(Vehicle, i32 lock state)`: 1 unlocked, 2 locked.
const SET_VEHICLE_DOORS_LOCKED: u64 = 0xF8A2_AA26_6908_7595;
/// `(Vehicle, bool)`.
const SET_VEHICLE_BURNOUT: u64 = 0x7DC6_79BC_88D6_D0F1;
/// `(Vehicle, bool)`.
const SET_VEHICLE_HANDBRAKE: u64 = 0x3B16_68EF_6E41_AE51;
/// `(Vehicle, bool)`.
const SET_VEHICLE_INTERIOR_LIGHT: u64 = 0x0A0E_B658_A091_99B2;
/// `(Vehicle, bool)`: the lightbar stays on, the siren goes quiet.
const SET_VEHICLE_HAS_MUTED_SIRENS: u64 = 0xA8F2_1F3C_1960_BF50;
/// `(Vehicle, f32 0..1)`.
const SET_VEHICLE_ENGINE_HEALTH: u64 = 0x74B9_AB10_7423_A466;
/// `(Vehicle, f32)`.
const OVERRIDE_NITROUS_CAPACITY: u64 = 0x2004_0CD6_E831_8D64;
/// `(Vehicle, f32 0..1)`.
const SET_NITROUS_LEVEL: u64 = 0xF860_8BD9_6BB7_A1E7;
/// `(Ped, i32 damage type 0..18, f32)`: how much damage the ped deals of that type.
const SET_DAMAGE_MODIFIER_FOR_DAMAGE_TYPE: u64 = 0x3820_10F8_E2E7_29CB;
/// `(bool)`.
const SET_GAME_PAUSED: u64 = 0xD74E_21B5_0513_F772;
/// `(bool)`.
const SET_HUD_ENABLED: u64 = 0xE517_4438_7071_BD00;
/// `(bool)`.
const SET_SHOW_MINIMAP_OVERRIDE: u64 = 0xA1EA_197B_4968_2366;
/// `(Ped) -> i32`: the ped's weapon inventory (0 or -1: none).
const GET_INVENTORY_ID_FROM_PED: u64 = 0x5C09_919C_EC2D_CB5D;
/// `(i32 inventory, u32 limit 0..50) -> bool`: how many long guns the inventory holds (2 normally).
const SET_LONGARM_CARRY_LIMIT: u64 = 0x8534_B36C_6846_E0EF;
/// `()`.
const SKIP_RADIO_FORWARD: u64 = 0x71D1_63DA_9224_4226;
/// `(Vec3, AlignedVec3* out position, f32* out heading in radians, i32 flags) -> bool`.
const GET_CLOSEST_VEHICLE_NODE_WITH_HEADING: u64 = 0x34DB_CCAB_DC30_02B3;

const DAMAGE_TYPES: i32 = 19;

fn run(hash: u64, args: &Args) -> Result<Results> {
    zrox::core_plugin::call_native_hash(hash, args).ok_or(Error::Refused("the VITrainer core couldn't run that game command"))
}

/// The script command pauses the script threads, so its dispatcher cannot run the
/// unpause command. Call the verified underlying implementation's resume branch.
fn set_game_paused(paused: bool) -> Result<()> {
    if paused {
        let mut a=Args::new();
        a.bool(true);
        return run(SET_GAME_PAUSED,&a).map(|_| ());
    }
    use zrox::__private::rt::{engine,link,sys};
    const HEAD:[u8;16]=[0x56,0x48,0x83,0xec,0x30,0x84,0xc9,0x74,0x26,0xe8,0xe2,0x06,0x39,0xfe,0x48,0x8d];
    let address=link::game_addr(0x03e9_6360);
    if link::game_timestamp()!=0x6af7_83d4 || !sys::query(address).is_some_and(|r| r.readable() && address+16<=r.base+r.size)
        || unsafe { engine::rd::<[u8;16]>(address) }!=HEAD {
        return Err(Error::Unsupported("native game pause on this build"));
    }
    let resume:extern "C" fn(u8)=unsafe { core::mem::transmute(address) };
    resume(0);
    Ok(())
}

fn vehicle_args(g: &Game<'_>) -> Result<Args> {
    let me = g.player()?;
    let v = me.vehicle()?.ok_or(Error::Refused("not in a vehicle"))?;
    let mut a = Args::new();
    a.handle(v.handle()?);
    Ok(a)
}

fn on_vehicle(g: &Game<'_>, hash: u64, extra: impl FnOnce(&mut Args)) -> Result<()> {
    let mut a = vehicle_args(g)?;
    extra(&mut a);
    run(hash, &a).map(|_| ())
}

// ------------------------------------------------------------------------------------------------
// Where the rows go
// ------------------------------------------------------------------------------------------------

/// The pages this module adds rows to, and the first of its rows on each (set when the page is
/// built).
pub struct Pages {
    pub doors: u32,
    pub vehicle_tools: u32,
    pub weapon_tools: u32,
    pub world: u32,
    pub teleport: u32,
    pub chaos: u32,
}

static PAGES: [AtomicU32; 6] = [const { AtomicU32::new(u32::MAX) }; 6];
static FIRST: [AtomicUsize; 6] = [const { AtomicUsize::new(usize::MAX) }; 6];

const DOORS: usize = 0;
const VEHICLE: usize = 1;
const WEAPONS: usize = 2;
const WORLD: usize = 3;
const TELEPORT: usize = 4;
const CHAOS: usize = 5;

/// Tells the module which pages are which (once, at start).
pub fn set_pages(p: Pages) {
    for (i, id) in [p.doors, p.vehicle_tools, p.weapon_tools, p.world, p.teleport, p.chaos].into_iter().enumerate() {
        PAGES[i].store(id, Ordering::Relaxed);
    }
}

fn slot_of(page: u32) -> Option<usize> {
    PAGES.iter().position(|p| p.load(Ordering::Relaxed) == page)
}

// ------------------------------------------------------------------------------------------------
// State
// ------------------------------------------------------------------------------------------------

static BURNOUT: AtomicBool = AtomicBool::new(false);
static HANDBRAKE: AtomicBool = AtomicBool::new(false);
static INTERIOR_LIGHT: AtomicBool = AtomicBool::new(false);
static SIREN_MUTED: AtomicBool = AtomicBool::new(false);
static DOORS_LOCKED: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static HUD_HIDDEN: AtomicBool = AtomicBool::new(false);
static MINIMAP_HIDDEN: AtomicBool = AtomicBool::new(false);
/// Index into [`ENGINE_HEALTH`] (last: full).
static ENGINE: AtomicUsize = AtomicUsize::new(ENGINE_HEALTH.len() - 1);
/// Index into [`DAMAGE_MULT`] (0: the game's own).
static DAMAGE_PICK: AtomicUsize = AtomicUsize::new(0);
static ONE_HIT: AtomicBool = AtomicBool::new(false);

pub fn one_hit() -> bool {
    flag(&ONE_HIT)
}

pub fn set_one_hit(g: &Game<'_>, on: bool) -> Result<()> {
    let h = g.player()?.handle()?;
    let mult = DAMAGE_MULT[DAMAGE_PICK.load(Ordering::Relaxed)].1;
    let previous = ONE_HIT.swap(on, Ordering::Relaxed);
    if let Err(error) = apply_damage_to(h, mult, on) {
        ONE_HIT.store(previous, Ordering::Relaxed);
        let _ = apply_damage_to(h, mult, previous);
        return Err(error);
    }
    start(g);
    Ok(())
}
pub fn restore_one_hit(g: &Game<'_>, on: bool) {
    if ONE_HIT.swap(on, Ordering::Relaxed) != on {
        start(g);
    }
}

/// Index into [`LONGARMS`] (0: the game's two).
static LONGARM_PICK: AtomicUsize = AtomicUsize::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);

const ENGINE_HEALTH: [(&str, f32); 5] = [("Wrecked", 0.0), ("25%", 0.25), ("50%", 0.5), ("75%", 0.75), ("Full", 1.0)];
const DAMAGE_MULT: [(&str, f32); 7] = [("Normal", 1.0), ("1.5x", 1.5), ("2x", 2.0), ("3x", 3.0), ("5x", 5.0), ("10x", 10.0), ("0.5x", 0.5)];

const LONGARMS: [(&str, u32); 7] = [("2 (normal)", 2), ("3", 3), ("4", 4), ("5", 5), ("10", 10), ("25", 25), ("50", 50)];

const BLACK_HOLE_AHEAD_M: f32 = 12.0;
const BLACK_HOLE_RADIUS_M: f32 = 40.0;
const BLACK_HOLE_MS: u64 = 5_000;

fn flag(a: &AtomicBool) -> bool {
    a.load(Ordering::Relaxed)
}

// ------------------------------------------------------------------------------------------------
// Rows
// ------------------------------------------------------------------------------------------------

pub fn weapon_damage_row() -> Row {
    Row::action("Damage Multiplier")
        .detail(DAMAGE_MULT[DAMAGE_PICK.load(Ordering::Relaxed)].0)
        .with_horizontal_adjustment(true)
        .description("D-pad Left or Right changes the damage you deal.")
}

pub fn weapon_carry_row() -> Row {
    Row::action("Long Guns You Can Carry")
        .detail(LONGARMS[LONGARM_PICK.load(Ordering::Relaxed)].0)
        .with_horizontal_adjustment(true)
        .description("D-pad Left or Right changes the inventory limit. Give All Weapons fills existing carry slots.")
}

fn rows_for(slot: usize) -> Vec<Row> {
    match slot {
        DOORS => alloc::vec![Row::toggle("Lock doors", flag(&DOORS_LOCKED)).description("Locks or unlocks the doors of the vehicle you're in.")],
        VEHICLE => alloc::vec![
            Row::toggle("Burnout", flag(&BURNOUT)).description("Holds the vehicle you're in in a burnout: the wheels spin, it stays put."),
            Row::toggle("Handbrake", flag(&HANDBRAKE)).description("Holds the handbrake of the vehicle you're in."),
            Row::toggle("Interior light", flag(&INTERIOR_LIGHT)).description("Turns the cabin light of the vehicle you're in on or off."),
            Row::toggle("Mute siren (lights only)", flag(&SIREN_MUTED)).description("Keeps an emergency vehicle's lights going with its siren silent."),
            Row::action("Engine health")
                .detail(ENGINE_HEALTH[ENGINE.load(Ordering::Relaxed)].0)
                .with_horizontal_adjustment(true)
                .description("Left / Right: how healthy the engine of the vehicle you're in is. Select applies it again."),
            Row::action("Add nitrous").description("Gives the vehicle you're in a full nitrous tank, even one that has none."),
        ],
        WORLD => alloc::vec![
            Row::toggle("Pause game", flag(&PAUSED)).description("Stops the world until you turn it off again."),
            Row::toggle("Hide HUD", flag(&HUD_HIDDEN)).description("Hides the game's HUD."),
            Row::toggle("Hide minimap", flag(&MINIMAP_HIDDEN)).description("Hides the minimap."),
            Row::action("Next radio track").description("Skips to the next track on the radio station playing."),
        ],
        TELEPORT => alloc::vec![
            Row::action("Nearest road").description("Puts you (and your vehicle) on the closest road, facing along it."),
        ],
        CHAOS => alloc::vec![Row::action("Black hole").description("Pulls the people and cars around you into a point 12 m ahead for five seconds.")],
        _ => Vec::new(),
    }
}

/// Adds this module's rows to the end of `page`'s rows (if it's one of its pages).
pub fn append(page: u32, rows: &mut Vec<Row>) {
    let Some(slot) = slot_of(page) else { return };
    FIRST[slot].store(rows.len(), Ordering::Relaxed);
    rows.extend(rows_for(slot));
}

// ------------------------------------------------------------------------------------------------
// Events
// ------------------------------------------------------------------------------------------------

/// Handles this module's rows; `Ok(false)` for every other event.
pub fn event(g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
    let (page, row) = match *event {
        Event::Selected { page, row } | Event::Toggled { page, row, .. } => (page, row),
        Event::Adjust { page, .. } => match menu.page() {
            Some(p) if p.id == page => (page, p.selected()),
            _ => return Ok(false),
        },
        _ => return Ok(false),
    };
    let Some(slot) = slot_of(page) else { return Ok(false) };
    let i = if slot == WEAPONS {
        match row {
            crate::extras::WT_DAMAGE => 0,
            crate::extras::WT_LONGARM => 1,
            _ => return Ok(false),
        }
    } else {
        let first = FIRST[slot].load(Ordering::Relaxed);
        if first == usize::MAX || row < first || row - first >= rows_for(slot).len() {
            return Ok(false);
        }
        row - first
    };
    start(g);
    let on = match *event {
        Event::Toggled { on, .. } => Some(on),
        _ => None,
    };
    let right = match *event {
        Event::Adjust { right, .. } => Some(right),
        _ => None,
    };
    let done = match (slot, i) {
        (DOORS, 0) => toggle(&DOORS_LOCKED, on, |v| on_vehicle(g, SET_VEHICLE_DOORS_LOCKED, |a| { a.i32(if v { 2 } else { 1 }); })),
        (VEHICLE, 0) => toggle(&BURNOUT, on, |v| on_vehicle(g, SET_VEHICLE_BURNOUT, |a| { a.bool(v); }).or_else(|e| if v { Ok(()) } else { Err(e) })),
        (VEHICLE, 1) => toggle(&HANDBRAKE, on, |v| on_vehicle(g, SET_VEHICLE_HANDBRAKE, |a| { a.bool(v); })),
        (VEHICLE, 2) => toggle(&INTERIOR_LIGHT, on, |v| on_vehicle(g, SET_VEHICLE_INTERIOR_LIGHT, |a| { a.bool(v); })),
        (VEHICLE, 3) => toggle(&SIREN_MUTED, on, |v| on_vehicle(g, SET_VEHICLE_HAS_MUTED_SIRENS, |a| { a.bool(v); })),
        (VEHICLE, 4) => {
            let i = step(&ENGINE, ENGINE_HEALTH.len(), right);
            show_detail(menu, row, ENGINE_HEALTH[i].0);
            on_vehicle(g, SET_VEHICLE_ENGINE_HEALTH, |a| { a.f32(ENGINE_HEALTH[i].1); })
                .map(|_| crate::say(g, &format!("Engine health: {}", ENGINE_HEALTH[i].0)))
        }
        (VEHICLE, 5) => {
            on_vehicle(g, OVERRIDE_NITROUS_CAPACITY, |a| { a.f32(100.0); })?;
            on_vehicle(g, SET_NITROUS_LEVEL, |a| { a.f32(1.0); })?;
            crate::say(g, "Nitrous added and filled");
            Ok(())
        }
        (WEAPONS, 0) => {
            let i = step(&DAMAGE_PICK, DAMAGE_MULT.len(), right.or(Some(true)));
            show_detail(menu, row, DAMAGE_MULT[i].0);
            apply_damage(g, DAMAGE_MULT[i].1)?;
            crate::say(g, &format!("Damage multiplier: {}", DAMAGE_MULT[i].0));
            Ok(())
        }
        (WEAPONS, 1) => {
            let i = step(&LONGARM_PICK, LONGARMS.len(), right.or(Some(true)));
            show_detail(menu, row, LONGARMS[i].0);
            apply_longarms(g, LONGARMS[i].1)?;
            crate::say(g, &format!("Long guns you can carry: {}", LONGARMS[i].1));
            Ok(())
        }
        (WORLD, 0) => toggle(&PAUSED, Some(on.unwrap_or_else(|| !flag(&PAUSED))), set_game_paused),
        (WORLD, 1) => toggle(&HUD_HIDDEN, on, |v| {
            let mut a = Args::new();
            a.bool(!v);
            run(SET_HUD_ENABLED, &a).map(|_| ())
        }),
        (WORLD, 2) => toggle(&MINIMAP_HIDDEN, on, |v| {
            let mut a = Args::new();
            a.bool(!v);
            run(SET_SHOW_MINIMAP_OVERRIDE, &a).map(|_| ())
        }),
        (WORLD, 3) => {
            run(SKIP_RADIO_FORWARD, &Args::new())?;
            crate::say(g, "Next radio track");
            Ok(())
        }
        (TELEPORT, 0) => crate::locations::record(g, || nearest_road(g)),
        (CHAOS, 0) => {
            black_hole(g)?;
            crate::say(g, "Black hole");
            Ok(())
        }
        _ => return Ok(false),
    };
    if let Err(e) = done {
        // A toggle that couldn't be applied shows its old state again.
        if let (Some(v), Some(p)) = (on, menu.page_mut()) {
            if let Some(r) = p.rows.get_mut(row) {
                r.kind = zrox::menu::RowKind::Toggle(!v);
            }
        }
        reset_flag(slot, i, on);
        return Err(e);
    }
    if slot==WORLD && i==0 {
        if let Some(r)=menu.page_mut().and_then(|p|p.rows.get_mut(row)) { r.kind=zrox::menu::RowKind::Toggle(flag(&PAUSED)); }
    }
    Ok(true)
}

/// Sets `a` to the toggle's new value and applies it; Select on a toggle row applies it again.
fn toggle(a: &AtomicBool, on: Option<bool>, apply: impl FnOnce(bool) -> Result<()>) -> Result<()> {
    let v = on.unwrap_or_else(|| flag(a));
    a.store(v, Ordering::Relaxed);
    apply(v)
}

fn reset_flag(slot: usize, i: usize, on: Option<bool>) {
    let Some(v) = on else { return };
    let a = match (slot, i) {
        (DOORS, 0) => &DOORS_LOCKED,
        (VEHICLE, 0) => &BURNOUT,
        (VEHICLE, 1) => &HANDBRAKE,
        (VEHICLE, 2) => &INTERIOR_LIGHT,
        (VEHICLE, 3) => &SIREN_MUTED,
        (WORLD, 0) => &PAUSED,
        (WORLD, 1) => &HUD_HIDDEN,
        (WORLD, 2) => &MINIMAP_HIDDEN,
        _ => return,
    };
    a.store(!v, Ordering::Relaxed);
}

/// Moves a choice one step (wrapping); `None` keeps it.
fn step(a: &AtomicUsize, len: usize, right: Option<bool>) -> usize {
    let cur = a.load(Ordering::Relaxed).min(len - 1);
    let next = match right {
        Some(true) => (cur + 1) % len,
        Some(false) => (cur + len - 1) % len,
        None => cur,
    };
    a.store(next, Ordering::Relaxed);
    next
}

fn show_detail(menu: &mut Menu, row: usize, text: &str) {
    if let Some(r) = menu.page_mut().and_then(|p| p.rows.get_mut(row)) {
        r.detail = text.into();
    }
}

fn apply_damage(g: &Game<'_>, mult: f32) -> Result<()> {
    let me = g.player()?;
    apply_damage_to(me.handle()?, mult, one_hit())
}

fn apply_damage_to(h: zrox::ScriptHandle, mult: f32, one_hit: bool) -> Result<()> {
    for t in 0..DAMAGE_TYPES {
        let mut a = Args::new();
        let scale = if one_hit && matches!(t, 2 | 4) { 100.0 } else { mult };
        a.handle(h).i32(t).f32(scale);
        run(SET_DAMAGE_MODIFIER_FOR_DAMAGE_TYPE, &a)?;
    }
    Ok(())
}

/// Sets how many long guns the player's inventory holds; the inventory it went on.
fn apply_longarms(g: &Game<'_>, limit: u32) -> Result<i32> {
    let mut a = Args::new();
    a.handle(g.player()?.handle()?);
    let inventory = run(GET_INVENTORY_ID_FROM_PED, &a)?.i32();
    if inventory == 0 || inventory == -1 {
        return Err(Error::Refused("this character has no weapon inventory"));
    }
    let mut a = Args::new();
    a.i32(inventory).u32(limit.min(50));
    run(SET_LONGARM_CARRY_LIMIT, &a)?;
    Ok(inventory)
}

/// Moves the player, or the vehicle they're in, to `to` (facing `heading` when given).
fn move_to(g: &Game<'_>, to: Vec3, heading: Option<f32>) -> Result<()> {
    let me = g.player()?;
    match me.vehicle()? {
        Some(v) => {
            v.set_position(to)?;
            if let Some(h) = heading {
                v.set_heading(h)?;
            }
            Ok(())
        }
        None => {
            me.teleport(to)?;
            if let Some(h) = heading {
                me.set_heading(h)?;
            }
            Ok(())
        }
    }
}

fn nearest_road(g: &Game<'_>) -> Result<()> {
    #[repr(C, align(16))]
    struct Out([f32; 4]);
    let me = g.player()?;
    let at = me.position()?;
    let mut node = Out([0.0; 4]);
    let mut heading = 0.0f32;
    let mut a = Args::new();
    a.vec3(at).ptr(node.0.as_mut_ptr()).ptr(&mut heading as *mut f32).i32(1);
    if !run(GET_CLOSEST_VEHICLE_NODE_WITH_HEADING, &a)?.bool() {
        return Err(Error::Refused("no road nearby"));
    }
    let to = Vec3::new(node.0[0], node.0[1], node.0[2] + 0.75);
    if !to.is_finite() || to.z < -100.0 {
        return Err(Error::Refused("no road nearby"));
    }
    let heading = if heading.is_finite() { Some(heading) } else { None };
    move_to(g, to, heading)
}

/// Pulls the people and cars within reach toward a point ahead of the player, for a few seconds.
fn black_hole(g: &Game<'_>) -> Result<()> {
    let me = g.player()?;
    let centre = me.ahead(BLACK_HOLE_AHEAD_M)? + Vec3::new(0.0, 0.0, 2.0);
    let until = g.now_ms() + BLACK_HOLE_MS;
    g.every(0, move |g| {
        if g.now_ms() >= until {
            return Ok(Flow::Stop);
        }
        let me = g.player().ok().map(|p| p.address());
        let player = g.player().ok();
        let mine = player.as_ref().and_then(|p| p.vehicle().ok().flatten().map(|v| v.address()));
        let pull = |p: Vec3| {
            let d = centre - p;
            let l = libm::sqrtf(d.x * d.x + d.y * d.y + d.z * d.z).max(0.5);
            let speed = (40.0 / l).clamp(6.0, 25.0);
            Vec3::new(d.x / l * speed, d.y / l * speed, d.z / l * speed)
        };
        for p in g.nearby_peds(BLACK_HOLE_RADIUS_M).unwrap_or_default() {
            if Some(p.address()) != me {
                if let Ok(pos) = p.position() {
                    let _ = p.set_velocity(pull(pos));
                }
            }
        }
        for v in g.nearby_vehicles(BLACK_HOLE_RADIUS_M).unwrap_or_default() {
            if Some(v.address()) != mine {
                if let Ok(pos) = v.position() {
                    let _ = v.set_velocity(pull(pos));
                }
            }
        }
        Ok(Flow::Continue)
    });
    Ok(())
}

// ------------------------------------------------------------------------------------------------
// The old menu's saved spots
// ------------------------------------------------------------------------------------------------

/// Where the installer leaves the VISE menu's settings (it renames `vise-menu-settings.json`).
const OLD_SETTINGS: &str = "plugins\\vitrainer-menu-settings.json";
const OLD_SETTINGS_MAX: usize = 1024 * 1024;
const IMPORTED_KEY: &str = "vise.spots_imported";

/// Brings the VISE menu's saved teleport spots into My saved spots, once.
pub fn import_old_spots(g: &Game<'_>) {
    if g.store().get_bool(IMPORTED_KEY).unwrap_or(false) {
        return;
    }
    let Some(dir) = zrox::core_plugin::core_dir() else { return };
    let Some(text) = zrox::host::read_host_file(&format!("{dir}{OLD_SETTINGS}"), OLD_SETTINGS_MAX) else { return };
    let spots = old_spots(&text);
    for (name, at, heading) in &spots {
        if crate::extras::add_bookmark(g, name, *at, *heading).is_err() {
            return;
        }
    }
    let _ = g.store().set(IMPORTED_KEY, true);
    if !spots.is_empty() {
        zrox::log!("VISE menu: {} saved teleport spot(s) added to My saved spots", spots.len());
    }
}

/// The saved spots of the VISE menu's settings file: `{"bookmarks":[{"name","x","y","z","heading_rad"}]}`.
fn old_spots(text: &[u8]) -> Vec<(alloc::string::String, Vec3, f32)> {
    use crate::scripts_mods::{parse_json, Json};
    let Some(root) = parse_json(text) else { return Vec::new() };
    let num = |o: &Json, k: &str| match o.get(k) {
        Some(Json::Num(n)) if n.is_finite() => Some(*n as f32),
        _ => None,
    };
    let Some(list) = root.get("bookmarks") else { return Vec::new() };
    list.arr()
        .iter()
        .take(64)
        .enumerate()
        .filter_map(|(i, b)| {
            let at = Vec3::new(num(b, "x")?, num(b, "y")?, num(b, "z")?);
            let heading = num(b, "heading_rad").or_else(|| num(b, "heading")).unwrap_or(0.0);
            let name = b.get("name").and_then(Json::str).map(alloc::string::String::from).filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| format!("VISE spot {}", i + 1));
            Some((name, at, heading))
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------
// Keeping things on
// ------------------------------------------------------------------------------------------------

/// Starts the background upkeep once: the burnout is held, and the damage multiplier follows the
/// character you play.
fn start(g: &Game<'_>) {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let mut last_burnout: Option<zrox::ScriptHandle> = None;
    let mut damage_on: Option<(zrox::ScriptHandle, usize, bool)> = None;
    let mut longarms_on: Option<(i32, usize)> = None;
    g.every(750, move |g| {
        // Burnout: the game lets go of it by itself, so it's asked for again.
        if flag(&BURNOUT) {
            let veh = g.player().ok().and_then(|p| p.vehicle().ok().flatten().and_then(|v| v.handle().ok()));
            if let Some(h) = veh {
                let mut a = Args::new();
                a.handle(h).bool(true);
                let _ = run(SET_VEHICLE_BURNOUT, &a);
                last_burnout = Some(h);
            }
        } else if let Some(h) = last_burnout.take() {
            if g.entity_from_handle(h).is_ok() {
                let mut a = Args::new();
                a.handle(h).bool(false);
                let _ = run(SET_VEHICLE_BURNOUT, &a);
            }
        }
        // Damage multiplier: on the character played now (a model change makes a new one).
        let want = DAMAGE_PICK.load(Ordering::Relaxed);
        let lethal = one_hit();
        if want != 0 || lethal || damage_on.is_some() {
            if let Ok(h) = g.player().and_then(|p| p.handle()) {
                if let Some((previous, _, _)) = damage_on.filter(|&(previous, _, _)| previous != h) {
                    if g.entity_from_handle(previous).is_ok() {
                        let _ = apply_damage_to(previous, 1.0, false);
                    }
                }
                if damage_on != Some((h, want, lethal)) && apply_damage_to(h, DAMAGE_MULT[want].1, lethal).is_ok() {
                    damage_on = (want != 0 || lethal).then_some((h, want, lethal));
                }
            }
        }
        // Long guns: on the inventory of the character played now.
        let want = LONGARM_PICK.load(Ordering::Relaxed);
        if want != 0 || longarms_on.is_some() {
            let mut a = Args::new();
            if let Ok(h) = g.player().and_then(|p| p.handle()) {
                a.handle(h);
                if let Ok(r) = run(GET_INVENTORY_ID_FROM_PED, &a) {
                    let inventory = r.i32();
                    if inventory != 0 && inventory != -1 && longarms_on != Some((inventory, want)) && apply_longarms(g, LONGARMS[want].1).is_ok() {
                        longarms_on = (want != 0).then_some((inventory, want));
                    }
                }
            }
        }
        Ok(Flow::Continue)
    });
}

/// Puts back what the game keeps on its own when VITrainer unloads.
pub fn unload(g: &Game<'_>) {
    if flag(&PAUSED) {
        let _ = set_game_paused(false);
        PAUSED.store(false, Ordering::Relaxed);
    }
    if flag(&HUD_HIDDEN) {
        let mut a = Args::new();
        a.bool(true);
        let _ = run(SET_HUD_ENABLED, &a);
        HUD_HIDDEN.store(false, Ordering::Relaxed);
    }
    if flag(&MINIMAP_HIDDEN) {
        let mut a = Args::new();
        a.bool(true);
        let _ = run(SET_SHOW_MINIMAP_OVERRIDE, &a);
        MINIMAP_HIDDEN.store(false, Ordering::Relaxed);
    }
    if ONE_HIT.swap(false, Ordering::Relaxed) || DAMAGE_PICK.load(Ordering::Relaxed) != 0 {
        let _ = apply_damage(g, 1.0);
        DAMAGE_PICK.store(0, Ordering::Relaxed);
    }
    if LONGARM_PICK.load(Ordering::Relaxed) != 0 {
        let _ = apply_longarms(g, LONGARMS[0].1);
        LONGARM_PICK.store(0, Ordering::Relaxed);
    }
    BURNOUT.store(false, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_go_at_the_end_and_are_found_again() {
        set_pages(Pages { doors: 9001, vehicle_tools: 9002, weapon_tools: 9003, world: 9004, teleport: 9005, chaos: 9006 });
        let mut rows = alloc::vec![Row::action("a"), Row::action("b")];
        append(9005, &mut rows);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].label, "Nearest road");
        assert_eq!(FIRST[TELEPORT].load(Ordering::Relaxed), 2);
        let mut other = alloc::vec![Row::action("x")];
        append(4242, &mut other);
        assert_eq!(other.len(), 1, "pages that aren't ours are left alone");
    }

    #[test]
    fn the_old_menus_spots_are_read() {
        let text = br#"{"theme":3,"bookmarks":[{"name":"Beach","x":1.5,"y":-2,"z":30,"heading_rad":1.25},{"x":4,"y":5,"z":6},{"name":"broken","x":1}]}"#;
        let spots = old_spots(text);
        assert_eq!(spots.len(), 2);
        assert_eq!(spots[0].0, "Beach");
        assert_eq!((spots[0].1.x, spots[0].1.y, spots[0].1.z, spots[0].2), (1.5, -2.0, 30.0, 1.25));
        assert_eq!(spots[1].0, "VISE spot 2");
        assert!(old_spots(b"not json").is_empty());
    }

    #[test]
    fn choices_wrap_both_ways() {
        let a = AtomicUsize::new(0);
        assert_eq!(step(&a, 3, Some(false)), 2);
        assert_eq!(step(&a, 3, Some(true)), 0);
        assert_eq!(step(&a, 3, None), 0);
    }
}
