//! Features brought over from the VISE mod menu that VITrainer didn't have yet. Each one sits at the
//! end of the VITrainer page it belongs on (no page of its own, nothing twice):
//!
//! * Vehicle > Doors: Lock doors.
//! * Weapon tools: Damage multiplier, Long guns you can carry.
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
/// `(Ped, i32 damage type 0..18, f32)`: how much damage the ped deals of that type.
const SET_DAMAGE_MODIFIER_FOR_DAMAGE_TYPE: u64 = 0x3820_10F8_E2E7_29CB;
/// `(Ped) -> i32`: the ped's weapon inventory (0 or -1: none).
const GET_INVENTORY_ID_FROM_PED: u64 = 0x5C09_919C_EC2D_CB5D;
/// `(i32 inventory, u32 limit 0..50) -> bool`: how many long guns the inventory holds (2 normally).
const SET_LONGARM_CARRY_LIMIT: u64 = 0x8534_B36C_6846_E0EF;
/// `(Vec3, AlignedVec3* out position, f32* out heading in radians, i32 flags) -> bool`.
const GET_CLOSEST_VEHICLE_NODE_WITH_HEADING: u64 = 0x34DB_CCAB_DC30_02B3;

const DAMAGE_TYPES: i32 = 19;

fn run(hash: u64, args: &Args) -> Result<Results> {
    zrox::core_plugin::call_native_hash(hash, args).ok_or(Error::Refused("the VITrainer core couldn't run that game command"))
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
    pub weapon_tools: u32,
    pub teleport: u32,
    pub chaos: u32,
}

static PAGES: [AtomicU32; 4] = [const { AtomicU32::new(u32::MAX) }; 4];
static FIRST: [AtomicUsize; 4] = [const { AtomicUsize::new(usize::MAX) }; 4];

const DOORS: usize = 0;
const WEAPONS: usize = 1;
const TELEPORT: usize = 2;
const CHAOS: usize = 3;

/// Tells the module which pages are which (once, at start).
pub fn set_pages(p: Pages) {
    for (i, id) in [p.doors, p.weapon_tools, p.teleport, p.chaos].into_iter().enumerate() {
        PAGES[i].store(id, Ordering::Relaxed);
    }
}

fn slot_of(page: u32) -> Option<usize> {
    PAGES.iter().position(|p| p.load(Ordering::Relaxed) == page)
}

// ------------------------------------------------------------------------------------------------
// State
// ------------------------------------------------------------------------------------------------

static DOORS_LOCKED: AtomicBool = AtomicBool::new(false);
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

static STARTED: AtomicBool = AtomicBool::new(false);

const DAMAGE_MULT: [(&str, f32); 7] = [("Normal", 1.0), ("1.5x", 1.5), ("2x", 2.0), ("3x", 3.0), ("5x", 5.0), ("10x", 10.0), ("0.5x", 0.5)];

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

fn rows_for(slot: usize) -> Vec<Row> {
    match slot {
        DOORS => alloc::vec![Row::toggle("Lock doors", flag(&DOORS_LOCKED)).description("Locks or unlocks the doors of the vehicle you're in.")],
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
        (WEAPONS, 0) => {
            let i = step(&DAMAGE_PICK, DAMAGE_MULT.len(), right.or(Some(true)));
            show_detail(menu, row, DAMAGE_MULT[i].0);
            apply_damage(g, DAMAGE_MULT[i].1)?;
            crate::say(g, &format!("Damage multiplier: {}", DAMAGE_MULT[i].0));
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
    if (slot, i) == (DOORS, 0) {
        DOORS_LOCKED.store(!v, Ordering::Relaxed);
    }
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

/// Finds the closest vehicle road node near `at`, returning `(position, heading)`.
pub fn closest_road_point(at: Vec3) -> Option<(Vec3, Option<f32>)> {
    #[repr(C, align(16))]
    struct Out([f32; 4]);
    let mut node = Out([0.0; 4]);
    let mut heading = 0.0f32;
    let mut a = Args::new();
    a.vec3(at).ptr(node.0.as_mut_ptr()).ptr(&mut heading as *mut f32).i32(1);
    if !run(GET_CLOSEST_VEHICLE_NODE_WITH_HEADING, &a).ok()?.bool() {
        return None;
    }
    let pos = Vec3::new(node.0[0], node.0[1], node.0[2]);
    if !pos.is_finite() || pos.z < -100.0 {
        return None;
    }
    Some((pos, heading.is_finite().then_some(heading)))
}

fn nearest_road(g: &Game<'_>) -> Result<()> {
    let me = g.player()?;
    let at = me.position()?;
    let (pos, heading) = closest_road_point(at).ok_or(Error::Refused("no road nearby"))?;
    move_to(g, Vec3::new(pos.x, pos.y, pos.z + 0.75), heading)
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

/// Starts the background upkeep once: the damage multiplier follows the character you play.
fn start(g: &Game<'_>) {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let mut damage_on: Option<(zrox::ScriptHandle, usize, bool)> = None;
    g.every(750, move |g| {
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
        Ok(Flow::Continue)
    });
}

/// Puts back what the game keeps on its own when VITrainer unloads.
pub fn unload(g: &Game<'_>) {
    if ONE_HIT.swap(false, Ordering::Relaxed) || DAMAGE_PICK.load(Ordering::Relaxed) != 0 {
        let _ = apply_damage(g, 1.0);
        DAMAGE_PICK.store(0, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_go_at_the_end_and_are_found_again() {
        set_pages(Pages { doors: 9001, weapon_tools: 9003, teleport: 9005, chaos: 9006 });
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
