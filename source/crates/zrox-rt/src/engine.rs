//! Raw calls into the game, at the addresses in [`zrox_layout::game`].
//!
//! Entities are plain addresses here (`usize`); the `zrox` SDK wraps them in typed handles that
//! check liveness before every use. Everything in this module must run inside the hook, on the
//! runtime's home thread, of a patched, verified game, which is what makes the `unsafe` blocks sound:
//! the patcher checked the bytes at every address used.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::mem::size_of;
use core::sync::atomic::{AtomicU64, Ordering};

use zrox_layout::game::{self as g, archetype, entity, inventory as inv, pool, vehicle_params as vp};
use zrox_layout::Site;

use crate::link::game_addr;
use crate::math::{self, Vec3};

/// Unaligned read from game memory.
///
/// # Safety
/// `a` must be readable for `size_of::<T>()` bytes.
#[inline]
pub unsafe fn rd<T: Copy>(a: usize) -> T {
    core::ptr::read_unaligned(a as *const T)
}

/// Unaligned write to game memory.
///
/// # Safety
/// `a` must be writable for `size_of::<T>()` bytes.
#[inline]
pub unsafe fn wr<T: Copy>(a: usize, v: T) {
    core::ptr::write_unaligned(a as *mut T, v)
}

/// A pointer that could be a live heap or image object (user space, 8-aligned).
pub fn plausible(p: usize) -> bool {
    (0x1_0000..0x7FFF_FFFF_0000).contains(&p) && p & 7 == 0
}

/// The game function at a verified site, as a typed pointer.
macro_rules! game_fn {
    ($site:expr, fn($($a:ty),*) $(-> $r:ty)?) => {{
        let s: Site = $site;
        debug_assert!(s.is_known());
        // SAFETY: the patcher verified the function's bytes for this build.
        // Also used inside unsafe blocks, where this inner block is redundant.
        #[allow(unused_unsafe)]
        let f = unsafe { core::mem::transmute::<usize, extern "C" fn($($a),*) $(-> $r)?>(game_addr(s.rva)) };
        f
    }};
}

/// A 16-aligned, zeroed scratch block for the game's request structs.
#[repr(C, align(16))]
struct Block<const N: usize>([u8; N]);

impl<const N: usize> Block<N> {
    fn new() -> Self {
        Self([0; N])
    }
    fn put<T: Copy>(&mut self, off: usize, v: T) {
        assert!(off + core::mem::size_of::<T>() <= N);
        unsafe { core::ptr::write_unaligned(self.0.as_mut_ptr().add(off) as *mut T, v) }
    }
    fn ptr(&mut self) -> *mut u8 {
        self.0.as_mut_ptr()
    }
}

// --- Entities ------------------------------------------------------------------------------------------

/// The local player's `CPed*`, or 0 while there is none (loading, menus).
pub fn local_ped() -> usize {
    unsafe { rd::<usize>(game_addr(g::LOCAL_PLAYER_PED)) }
}

/// An entity's ECS id.
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn entity_id(ent: usize) -> u32 {
    rd::<u32>(ent + entity::ID)
}

/// World position of an entity.
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn position(ent: usize) -> Vec3 {
    let b = ent + entity::POSITION;
    let (x, y, z) = (rd::<f32>(b), rd::<f32>(b + 4), rd::<f32>(b + 8));
    let (cx, cy) = (rd::<i16>(b + 12), rd::<i16>(b + 14));
    Vec3::new(x + entity::POSITION_CELL * cx as f32, y + entity::POSITION_CELL * cy as f32, z)
}

/// Heading of an entity (radians, see [`crate::math`]).
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn heading(ent: usize) -> f32 {
    let f = ent + entity::FORWARD;
    math::heading_of(Vec3::new(rd::<f32>(f), rd::<f32>(f + 4), 0.0))
}

/// The 64-bit model hash of an entity (0 if it has no archetype).
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn model_of(ent: usize) -> u64 {
    let arch = rd::<usize>(ent + entity::ARCHETYPE);
    if arch == 0 {
        0
    } else {
        rd::<u64>(arch + archetype::MODEL_HASH)
    }
}

#[repr(C, align(16))]
struct Float4([f32; 4]);

/// Moves a ped through its own `SetPosition` virtual. `warp` places it without a transition.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn set_ped_position(ped: usize, p: Vec3, warp: bool) {
    let vt = rd::<usize>(ped);
    let f: extern "C" fn(usize, *const Float4, u8, u8, u8) = core::mem::transmute(rd::<usize>(vt + g::VT_SET_POSITION as usize));
    let v = Float4([p.x, p.y, p.z, 0.0]);
    f(ped, &v, 1, 1, warp as u8);
}

/// Moves any entity through its own `SetPosition` virtual, if that virtual is one Z-ROX knows
/// (the base entity's or the vehicles'). Returns `false` (nothing done) otherwise.
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn set_entity_position(ent: usize, p: Vec3, warp: bool) -> bool {
    let slot = rd::<usize>(rd::<usize>(ent) + g::VT_SET_POSITION as usize);
    if slot != game_addr(g::ENTITY_SET_POSITION.rva) && slot != game_addr(g::VEHICLE_SET_POSITION.rva) {
        return false;
    }
    let f: extern "C" fn(usize, *const Float4, u8, u8, u8) = core::mem::transmute(slot);
    let v = Float4([p.x, p.y, p.z, 0.0]);
    f(ent, &v, 1, 1, warp as u8);
    true
}

/// Turns any entity through its own `SetHeading` virtual, if that virtual is one Z-ROX knows.
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn set_entity_heading(ent: usize, h: f32) -> bool {
    let slot = rd::<usize>(rd::<usize>(ent) + g::VT_SET_HEADING as usize);
    let known = [g::ENTITY_SET_HEADING.rva, g::CPED_SET_HEADING, g::CVEHICLE_SET_HEADING.rva];
    if !known.iter().any(|&r| slot == game_addr(r)) {
        return false;
    }
    let f: extern "C" fn(usize, f32) = core::mem::transmute(slot);
    f(ent, h);
    true
}

/// Turns a ped through its own `SetHeading` virtual.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn set_ped_heading(ped: usize, h: f32) {
    let vt = rd::<usize>(ped);
    let f: extern "C" fn(usize, f32) = core::mem::transmute(rd::<usize>(vt + g::VT_SET_HEADING as usize));
    f(ped, h);
}

/// Which entity pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    Peds,
    Vehicles,
    /// Props and other objects (pickups' objects included).
    Objects,
    /// Static map pieces.
    Buildings,
    /// Vehicle model infos (not entities: slots hold no generation that matters).
    VehicleModels,
}

/// The most slots a pool walk looks at (every pool the game makes is smaller).
const MAX_SLOTS: usize = 1 << 17;

impl Pool {
    fn global(self) -> u32 {
        match self {
            Pool::Peds => g::PED_POOL,
            Pool::Vehicles => g::VEHICLE_POOL,
            Pool::Objects => g::OBJECT_POOL,
            Pool::Buildings => g::BUILDING_POOL,
            Pool::VehicleModels => g::VEHICLE_MODEL_POOL,
        }
    }

    /// The pool holding entities of type `t` ([`g::entity_type`]), if Z-ROX knows it.
    pub fn of_type(t: u8) -> Option<Pool> {
        use g::entity_type as et;
        match t {
            et::PED => Some(Pool::Peds),
            et::VEHICLE => Some(Pool::Vehicles),
            et::OBJECT => Some(Pool::Objects),
            et::BUILDING => Some(Pool::Buildings),
            _ => None,
        }
    }

    /// The pool object's address (0 while the pool doesn't exist).
    pub fn object(self) -> usize {
        // SAFETY: the global is pinned by a verified read site.
        unsafe { rd::<usize>(game_addr(self.global())) }
    }

    /// `(pool object, storage, stride, capacity)` if the pool exists.
    fn parts(self) -> Option<(usize, usize, usize, usize)> {
        unsafe {
            let p = self.object();
            if !plausible(p) {
                return None;
            }
            let storage = rd::<usize>(p + pool::STORAGE);
            let stride = rd::<u32>(p + pool::STRIDE) as usize;
            let cap = rd::<u32>(p + pool::CAPACITY) as usize;
            (plausible(storage) && stride != 0).then_some((p, storage, stride, cap.min(MAX_SLOTS)))
        }
    }

    /// How many slots the pool has (0 while it doesn't exist).
    pub fn capacity(self) -> usize {
        self.parts().map_or(0, |(_, _, _, cap)| cap)
    }

    /// The size of one slot in bytes (0 while the pool doesn't exist).
    pub fn stride(self) -> usize {
        self.parts().map_or(0, |(_, _, stride, _)| stride)
    }

    /// The slot index and generation of a live object, or `None` if `ptr` is not one. Comparing it
    /// with an earlier value tells whether the object is still the same one.
    pub fn slot_of(self, ptr: usize) -> Option<u32> {
        let (p, storage, stride, cap) = self.parts()?;
        if ptr < storage || !(ptr - storage).is_multiple_of(stride) {
            return None;
        }
        let idx = (ptr - storage) / stride;
        if idx >= cap {
            return None;
        }
        unsafe {
            let flags = rd::<usize>(p + pool::FLAGS);
            if flags == 0 {
                return None;
            }
            let f = rd::<u32>(flags + 4 * idx);
            let mask = rd::<u32>(p + pool::LIVE_MASK);
            ((mask & !f) == 0).then_some(idx as u32 | (f & pool::GENERATION_MASK))
        }
    }

    /// The pool handle (`idx | (flags[idx] & 0xFFFE_0000)`) of a live object, as stored in
    /// subsystems like the fire pool.
    pub fn raw_handle_of(self, ptr: usize) -> Option<u32> {
        let (p, storage, stride, cap) = self.parts()?;
        if ptr < storage || !(ptr - storage).is_multiple_of(stride) {
            return None;
        }
        let idx = (ptr - storage) / stride;
        if idx >= cap {
            return None;
        }
        unsafe {
            let flags = rd::<usize>(p + pool::FLAGS);
            if flags == 0 {
                return None;
            }
            let f = rd::<u32>(flags + 4 * idx);
            let mask = rd::<u32>(p + pool::LIVE_MASK);
            ((mask & !f) == 0).then_some((idx as u32 & g::fire_slot::HANDLE_INDEX_MASK) | (f & g::fire_slot::HANDLE_FLAGS_MASK))
        }
    }

    /// Every live object in the pool.
    pub fn live(self) -> Vec<usize> {
        let Some((p, storage, stride, cap)) = self.parts() else {
            return Vec::new();
        };
        unsafe {
            let flags = rd::<usize>(p + pool::FLAGS);
            if flags == 0 {
                return Vec::new();
            }
            let mask = rd::<u32>(p + pool::LIVE_MASK);
            (0..cap)
                .filter(|&i| mask & !rd::<u32>(flags + 4 * i) == 0)
                .map(|i| storage + stride * i)
                .collect()
        }
    }

    /// How many live objects the pool holds.
    pub fn count(self) -> usize {
        let Some((p, _, _, cap)) = self.parts() else { return 0 };
        unsafe {
            let flags = rd::<usize>(p + pool::FLAGS);
            if flags == 0 {
                return 0;
            }
            let mask = rd::<u32>(p + pool::LIVE_MASK);
            (0..cap).filter(|&i| mask & !rd::<u32>(flags + 4 * i) == 0).count()
        }
    }
}

/// The pool the game files an entity of type `t` under ([`g::ENTITY_TYPE_POOLS`]), or 0.
pub fn type_pool(t: u8) -> usize {
    if t as usize >= g::entity_type::COUNT {
        return 0;
    }
    // SAFETY: a fixed table pinned by a verified read site.
    unsafe { rd::<usize>(game_addr(g::ENTITY_TYPE_POOLS) + 8 * t as usize) }
}

/// Which pool a live entity is in and its slot (index | generation), from any entity pointer:
/// checks the pointer against the pool of its own type. `None` if `ptr` is not a live entity of a
/// type Z-ROX knows.
pub fn entity_slot(ptr: usize) -> Option<(Pool, u32)> {
    if !plausible(ptr) {
        return None;
    }
    // Try every pool first: only a pointer inside one is dereferenced.
    for pool in [Pool::Peds, Pool::Vehicles, Pool::Objects, Pool::Buildings] {
        if let Some(slot) = pool.slot_of(ptr) {
            return Some((pool, slot));
        }
    }
    None
}

/// An entity's type byte ([`g::entity_type`]).
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn entity_type(ent: usize) -> u8 {
    rd::<u8>(ent + entity::TYPE)
}

/// The entity behind a 16-byte script handle, as script commands resolve it (0 if stale).
pub fn entity_from_script_handle(h: [u64; 2]) -> usize {
    if h[0] == 0 {
        return 0;
    }
    game_fn!(g::SCRIPT_HANDLE_TO_ENTITY, fn(*const [u64; 2]) -> usize)(&h)
}

/// The entity's matrix rows: right, forward, up (unit vectors, world axes).
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn basis(ent: usize) -> [Vec3; 3] {
    let row = |off: usize| Vec3::new(rd::<f32>(ent + off), rd::<f32>(ent + off + 4), rd::<f32>(ent + off + 8));
    [row(entity::RIGHT), row(entity::FORWARD), row(entity::UP)]
}

/// The entity's health and maximum health, as the entity-health script command reads them.
///
/// # Safety
/// `ent` must be a live ped, vehicle or object.
pub unsafe fn health_and_max(ent: usize) -> (f32, f32) {
    let (mut h, mut m) = (0.0f32, 0.0f32);
    game_fn!(g::ENTITY_HEALTH_AND_MAX, fn(usize, *mut f32, *mut f32))(ent, &mut h, &mut m);
    (h, m)
}

/// The entity's velocity (m/s, world axes), or `None` if it has no physics.
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn velocity(ent: usize) -> Option<Vec3> {
    let phys = game_fn!(g::PHYSICS_COMPONENT, fn(u32) -> usize)(entity_id(ent));
    if phys == 0 {
        return None;
    }
    let mut v = Float4([0.0; 4]);
    game_fn!(g::PHYSICS_GET_VELOCITY, fn(usize, *mut Float4))(phys, &mut v);
    Some(Vec3::new(v.0[0], v.0[1], v.0[2]))
}

/// Sets the entity's velocity (m/s, world axes). `false` if it has no physics.
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn set_velocity(ent: usize, v: Vec3) -> bool {
    let phys = game_fn!(g::PHYSICS_COMPONENT, fn(u32) -> usize)(entity_id(ent));
    if phys == 0 {
        return false;
    }
    let f = Float4([v.x, v.y, v.z, 0.0]);
    game_fn!(g::PHYSICS_SET_VELOCITY, fn(usize, *const Float4))(phys, &f);
    true
}

/// Queues a vehicle for deletion if the game would let its own population code remove it: not owned
/// by a mission script and without a non-random occupant. Returns whether it was queued.
///
/// # Safety
/// `veh` must be a live vehicle.
pub unsafe fn delete_vehicle(veh: usize) -> bool {
    if has_script_owner(veh) || game_fn!(g::VEHICLE_NONRANDOM_OCCUPANT, fn(u32) -> bool)(entity_id(veh)) {
        return false;
    }
    game_fn!(g::VEHICLE_DELETE, fn(usize, u32))(veh, 0);
    true
}

/// Queues an ambient ped for deletion (not one a mission owns, not in the player's group). Returns
/// whether it was queued.
///
/// # Safety
/// `ped` must be a live ped other than the player.
pub unsafe fn delete_ambient_ped(ped: usize) -> bool {
    if !is_ambient(ped) || !game_fn!(g::PED_CAN_BE_DELETED, fn(usize, u8, u8, u8, u8, u8, u8) -> bool)(ped, 0, 0, 0, 0, 0, 0) {
        return false;
    }
    delete_ped(ped);
    true
}

/// Whether an object is a pickup (it has a pickup component).
///
/// # Safety
/// `obj` must be a live object.
pub unsafe fn is_pickup(obj: usize) -> bool {
    game_fn!(g::PICKUP_COMPONENT, fn(u32) -> usize)(entity_id(obj)) != 0
}

// --- World -------------------------------------------------------------------------------------------------

/// The game clock's hour and minute.
pub fn clock() -> (u32, u32) {
    // SAFETY: the clock struct is pinned by a verified site.
    unsafe {
        let c = game_addr(g::GAME_CLOCK);
        (rd::<u32>(c + g::CLOCK_HOUR), rd::<u32>(c + g::CLOCK_MINUTE))
    }
}

/// Sets the game clock (`hour` < 24, `minute` < 60).
pub fn set_clock(hour: u32, minute: u32) {
    game_fn!(g::CLOCK_SET_TIME, fn(i32, i32, i32))(hour as i32, minute as i32, 0);
}

/// Whether the clock is stopped by the script flag.
pub fn clock_frozen() -> bool {
    // SAFETY: pinned by a verified site.
    unsafe { rd::<u8>(game_addr(g::CLOCK_PAUSED_BY_SCRIPT)) & 1 != 0 }
}

/// Stops (or restarts) the game clock.
pub fn set_clock_frozen(frozen: bool) {
    // SAFETY: pinned by a verified site; a flag byte the game reads each frame.
    unsafe { *(game_addr(g::CLOCK_PAUSED_BY_SCRIPT) as *mut u8) = frozen as u8 };
}

/// The weather types the game has, by name hash, in its own order.
pub fn weather_types() -> Vec<u32> {
    // SAFETY: pinned by verified sites; entries are game data.
    unsafe {
        let count = rd::<u32>(game_addr(g::WEATHER_COUNT)) as usize;
        let types = rd::<usize>(game_addr(g::WEATHER_TYPES));
        if types == 0 {
            return Vec::new();
        }
        (0..count.min(512)).map(|i| rd::<u32>(types + g::WEATHER_TYPE_SIZE * i)).collect()
    }
}

/// The game's index for weather `hash` (types can stand in for others), if it has one.
pub fn weather_index(hash: u32) -> Option<u32> {
    let idx = game_fn!(g::WEATHER_INDEX, fn(u32) -> i32)(hash);
    u32::try_from(idx).ok().filter(|&i| (i as usize) < weather_types().len())
}

/// The index of the weather held with [`set_weather`], if any.
pub fn persisting_weather_index() -> Option<u32> {
    // SAFETY: pinned by a verified site.
    u32::try_from(unsafe { rd::<i32>(game_addr(g::WEATHER_PERSIST)) }).ok()
}

/// The weather type held with [`set_weather`], if any.
pub fn persisting_weather() -> Option<u32> {
    // SAFETY: pinned by verified sites.
    unsafe {
        let i = rd::<i32>(game_addr(g::WEATHER_PERSIST));
        let types = weather_types();
        usize::try_from(i).ok().and_then(|i| types.get(i).copied())
    }
}

/// Changes the weather to `hash` now and holds it, against anything else that changes it.
/// `false` if the game has no such type.
pub fn set_weather(hash: u32) -> bool {
    let Some(idx) = weather_index(hash) else { return false };
    game_fn!(g::WEATHER_RESET_FORCED, fn(u8))(1);
    game_fn!(g::WEATHER_SET_NOW_PERSIST, fn(u32, u8))(idx, 0);
    crate::weather_hold::ready();
    crate::weather_hold::hold(Some(idx));
    true
}

/// Lets the weather follow its natural cycle again.
pub fn clear_weather() {
    crate::weather_hold::hold(None);
    game_fn!(g::WEATHER_CLEAR_PERSIST, fn())();
}

/// Sets the game's time scale (1.0 normal, smaller is slower). `false` while another system owns
/// time warping.
pub fn set_time_scale(scale: f32) -> bool {
    // SAFETY: pinned by a verified site.
    if unsafe { rd::<u8>(game_addr(g::TIME_WARP_BLOCKED)) } != 0 {
        return false;
    }
    game_fn!(g::TIME_SCALE_SET, fn(f32))(scale.clamp(0.05, 1.0));
    true
}

/// The player's map waypoint (x, y), if one is set.
pub fn waypoint() -> Option<(f32, f32)> {
    // SAFETY: pinned by a verified site; plain reads of the waypoint slot.
    unsafe {
        let m = rd::<usize>(game_addr(g::WAYPOINT_MGR));
        if m == 0 || (rd::<usize>(m + g::waypoint::BLIP) == 0 && rd::<u8>(m + g::waypoint::SET_FLAG) == 0) {
            return None;
        }
        let (x, y) = (rd::<f32>(m + g::waypoint::X), rd::<f32>(m + g::waypoint::Y));
        (x.is_finite() && y.is_finite()).then_some((x, y))
    }
}

/// The terrain height at (x, y) from the height map (`None` while it isn't loaded).
pub fn terrain_height(x: f32, y: f32) -> Option<f32> {
    let h = game_fn!(g::HEIGHTMAP_HEIGHT, fn(f32, f32) -> f32)(x, y);
    (h != 0.0 && h.is_finite()).then_some(h)
}

/// The ground height below `from`, if its collision is loaded.
pub fn ground_z(from: Vec3) -> Option<f32> {
    #[repr(C, align(16))]
    struct Float4([f32; 4]);
    let pos = Float4([from.x, from.y, from.z, 0.0]);
    let mut z = 0.0f32;
    let mut normal = Float4([0.0; 4]);
    let found = game_fn!(g::GROUND_Z, fn(*const Float4, *mut f32, *mut Float4) -> bool)(&pos, &mut z, &mut normal);
    (found && z.is_finite()).then_some(z)
}

/// Whether an entity is ambient (spawned by the world, not by a mission or for the player).
///
/// # Safety
/// `ent` must be a live ped or vehicle.
pub unsafe fn is_ambient(ent: usize) -> bool {
    let population = (rd::<u32>(ent + g::ENTITY_POPULATION) >> 18) & 0xF;
    (1..=5).contains(&population) && !has_script_owner(ent)
}

/// Whether a script owns this live entity.
///
/// # Safety
/// The caller must check that the entity is live.
pub unsafe fn has_script_owner(ent: usize) -> bool {
    game_fn!(g::ENTITY_SCRIPT_OWNER, fn(usize) -> usize)(ent) != 0
}

/// Queues the ambient vehicles and peds within `radius` m of `center` for deletion, skipping the
/// player, `keep` (e.g. the player's vehicle), and anything a mission owns. Returns (vehicles, peds).
///
/// # Safety
/// `keep` may be 0; otherwise a live vehicle.
pub unsafe fn clear_area(center: Vec3, radius: f32, player: usize, keep: usize, clear_vehicles: bool, clear_peds: bool) -> (u32, u32) {
    // Ped deletion does some cleanup at once, alongside the game's own thread: a few per call.
    const MAX_VEHICLES: u32 = 30;
    const MAX_PEDS: u32 = 10;
    let r2 = radius * radius;
    let near = |e: usize| {
        let p = position(e);
        let (dx, dy, dz) = (p.x - center.x, p.y - center.y, p.z - center.z);
        dx * dx + dy * dy + dz * dz <= r2
    };
    let (mut vehicles, mut peds) = (0, 0);
    let delete_vehicle = game_fn!(g::VEHICLE_DELETE, fn(usize, u32));
    let occupied = game_fn!(g::VEHICLE_NONRANDOM_OCCUPANT, fn(u32) -> bool);
    if clear_vehicles {
        for v in Pool::Vehicles.live() {
            if vehicles >= MAX_VEHICLES {
                break;
            }
            if v != keep && near(v) && is_ambient(v) && !occupied(entity_id(v)) {
                delete_vehicle(v, 0);
                vehicles += 1;
            }
        }
    }
    let deletable = game_fn!(g::PED_CAN_BE_DELETED, fn(usize, u8, u8, u8, u8, u8, u8) -> bool);
    // (ped, 0): the second argument picks a cleanup variant; the game's callers pass 0.
    let delete_ped = game_fn!(g::PED_DELETE, fn(usize, u8));
    if clear_peds {
        for p in Pool::Peds.live() {
            if peds >= MAX_PEDS {
                break;
            }
            if p != player && near(p) && is_ambient(p) && deletable(p, 0, 0, 0, 0, 0, 0) {
                delete_ped(p, 0);
                peds += 1;
            }
        }
    }
    (vehicles, peds)
}

// --- Vehicles ----------------------------------------------------------------------------------------------

/// Repairs the vehicle fully (the game applies it on the next frame), restores every part and
/// cleans it.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn repair_vehicle(veh: usize) {
    game_fn!(g::VEHICLE_REQUEST_FIX, fn(usize))(veh);
    let parts = game_fn!(g::VEHICLE_PART_HEALTH, fn(u32) -> usize)(entity_id(veh));
    if parts != 0 {
        let count = rd::<u32>(parts + g::VEH_PARTS_COUNT) as usize;
        let list = rd::<usize>(parts + g::VEH_PARTS);
        if list != 0 {
            let restore = game_fn!(g::VEHICLE_PART_RESTORE, fn(usize));
            for i in 0..count.min(256) {
                restore(list + g::VEH_PART_SIZE * i);
            }
        }
    }
    let drawable = rd::<usize>(veh + g::ENTITY_DRAWABLE);
    if drawable != 0 {
        let params = game_fn!(g::ENTITY_SHADER_PARAMS, fn(usize) -> usize)(drawable);
        if params != 0 {
            game_fn!(g::SHADER_SET_DIRT, fn(usize, f32, u8))(params, 0.0, 0);
        }
    }
}

/// Repairs how the vehicle looks (dents, glass, loose parts) the way the game's own repair does,
/// without its health part: the vehicle's health stays as it is. `false` if the repair systems
/// aren't there yet.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn fix_vehicle_looks(veh: usize) -> bool {
    fix_vehicle_looks_with(veh, true)
}

/// [`fix_vehicle_looks`]; `parts`: also restore the vehicle's parts (doors, bumpers, ...).
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn fix_vehicle_looks_with(veh: usize, parts: bool) -> bool {
    let world = rd::<usize>(game_addr(g::VEHICLE_FIX_WORLD));
    if !plausible(world) {
        return false;
    }
    let systems = rd::<usize>(world + g::VEHICLE_FIX_SYSTEMS);
    if !plausible(systems) {
        return false;
    }
    let id = entity_id(veh);
    let damage = game_fn!(g::VEHICLE_DAMAGE_COMPONENT, fn(u32) -> usize)(id);
    if damage != 0 {
        game_fn!(g::VEHICLE_FIX_DAMAGE, fn(usize, usize))(world, damage);
    }
    let look = game_fn!(g::VEHICLE_LOOK_COMPONENT, fn(u32) -> usize)(id);
    let system = rd::<usize>(systems + g::VEHICLE_FIX_LOOK_SYSTEM);
    if look != 0 && plausible(system) {
        game_fn!(g::VEHICLE_FIX_QUEUE, fn(usize, usize))(system, look);
    }
    let list_of_parts = if parts { game_fn!(g::VEHICLE_PART_HEALTH, fn(u32) -> usize)(id) } else { 0 };
    if list_of_parts != 0 {
        let count = rd::<u32>(list_of_parts + g::VEH_PARTS_COUNT) as usize;
        let list = rd::<usize>(list_of_parts + g::VEH_PARTS);
        if list != 0 {
            let restore = game_fn!(g::VEHICLE_PART_RESTORE, fn(usize));
            for i in 0..count.min(256) {
                restore(list + g::VEH_PART_SIZE * i);
            }
        }
    }
    true
}

/// The collision deformation multiplier, if the vehicle has a damage component.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_deformation_scale(veh: usize) -> Option<f32> {
    let damage = game_fn!(g::VEHICLE_DAMAGE_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    if !plausible(damage) {
        return None;
    }
    let scale = rd::<f32>(damage + g::VEHICLE_DEFORMATION_SCALE);
    (scale.is_finite() && scale >= 0.0).then_some(scale)
}

/// The byte containing the vehicle breakage override.
unsafe fn vehicle_break_flags(veh: usize) -> Option<usize> {
    let component = game_fn!(g::VEHICLE_BREAK_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    if !plausible(component) {
        return None;
    }
    let state = rd::<usize>(component + g::VEHICLE_BREAK_STATE);
    plausible(state).then(|| state + g::VEHICLE_BREAK_FLAGS)
}

/// Reads the original breakage override, including its default/explicit state.
///
/// # Safety
/// `veh` must be a live vehicle.
pub unsafe fn vehicle_break_override(veh: usize) -> Option<u8> {
    let address = vehicle_break_flags(veh)?;
    Some(rd::<u8>(address) & g::VEHICLE_BREAK_OVERRIDE_MASK)
}

/// Sets only the two bits owned by the game's breakage override.
///
/// # Safety
/// `veh` must be a live vehicle.
pub unsafe fn set_vehicle_break_override(veh: usize, value: u8) -> bool {
    let Some(address) = vehicle_break_flags(veh) else { return false };
    let old = rd::<u8>(address);
    let updated = (old & !g::VEHICLE_BREAK_OVERRIDE_MASK) | (value & g::VEHICLE_BREAK_OVERRIDE_MASK);
    if updated != old {
        wr(address, updated);
    }
    true
}

/// Reads the flag controlled by SET_VEHICLE_CAN_BE_VISIBLY_DAMAGED.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_allows_visible_damage(veh: usize) -> bool {
    let c = game_fn!(g::VEHICLE_VISUAL_FLAGS, fn(u32) -> usize)(entity_id(veh));
    c == 0 || rd::<u32>(c + g::VEHICLE_VISUAL_FLAGS_WORD) & g::VEHICLE_ALLOW_VISIBLE_DAMAGE != 0
}

/// A fingerprint of the vehicle's body health and its parts' state.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_damage_mark(veh: usize) -> u64 {
    let id = entity_id(veh);
    let mut mark: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: u32| mark = (mark ^ v as u64).wrapping_mul(0x100_0000_01b3);
    // The engine reads body health for vehicles; health_values requires a CPed.
    let (body_health, _) = health_and_max(veh);
    mix(body_health.to_bits());
    let parts = game_fn!(g::VEHICLE_PART_HEALTH, fn(u32) -> usize)(id);
    if parts != 0 {
        let count = rd::<u32>(parts + g::VEH_PARTS_COUNT) as usize;
        let list = rd::<usize>(parts + g::VEH_PARTS);
        if plausible(list) {
            for i in 0..count.min(256) {
                for w in 0..g::VEH_PART_SIZE / 4 {
                    mix(rd::<u32>(list + g::VEH_PART_SIZE * i + 4 * w));
                }
            }
        }
    }
    mark
}

unsafe fn vehicle_shader_params(veh: usize) -> Option<usize> {
    let drawable = rd::<usize>(veh + g::ENTITY_DRAWABLE);
    if !plausible(drawable) {
        return None;
    }
    let params = game_fn!(g::ENTITY_SHADER_PARAMS, fn(usize) -> usize)(drawable);
    plausible(params).then_some(params)
}

/// The two body paint colors, in the game's 0..1 color space.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_body_paint(veh: usize) -> Option<[[f32; 3]; 2]> {
    let params = vehicle_shader_params(veh)?;
    let colors = g::VEHICLE_BODY_PAINT.map(|offset| rd::<[f32; 3]>(params + offset));
    colors.iter().flatten().all(|channel| channel.is_finite()).then_some(colors)
}

/// Writes the body paint colors and invalidates the material parameters.
///
/// # Safety
/// `veh` must be a live `CVehicle` and colors must be normalized.
pub unsafe fn set_vehicle_body_paint(veh: usize, colors: [[f32; 3]; 2]) -> bool {
    let Some(params) = vehicle_shader_params(veh) else { return false };
    for (offset, color) in g::VEHICLE_BODY_PAINT.into_iter().zip(colors) {
        wr(params + offset, color);
    }
    game_fn!(g::VEHICLE_APPEARANCE_DIRTY, fn(usize))(params);
    g::VEHICLE_BODY_PAINT.map(|offset| rd::<[f32; 3]>(params + offset)) == colors
}

unsafe fn vehicle_environment(veh: usize) -> Option<usize> {
    let component = game_fn!(g::VEHICLE_ENVIRONMENT_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    plausible(component).then_some(component)
}

/// How dirty the vehicle looks: the higher of its two kinds of dirt, the world's (dust and mud
/// from where it drives, in the environment component) and its own dirt level (what the game's
/// scripts set, in its shader parameters).
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_dirt(veh: usize) -> Option<f32> {
    let world = vehicle_environment(veh).map(|component| {
        ENV_BUILD_UP.into_iter().map(|offset| rd::<f32>(component + offset)).filter(|v| v.is_finite()).fold(0.0, f32::max)
    });
    let own = vehicle_shader_params(veh)
        .map(|params| rd::<f32>(params + g::SHADER_DIRT).max(rd(params + g::SHADER_DIRT_SECOND)))
        .filter(|d| d.is_finite());
    match (world, own) {
        (None, None) => None,
        (world, own) => Some(world.unwrap_or(0.0).max(own.unwrap_or(0.0))),
    }
}

/// The build-up layers of the vehicle's environment component (f32 0..1 each): the dirt (+0xA4,
/// +0xAC) and the other layers the world piles on as it drives (mud and the like, +0xB0..+0xBC).
/// The game's car wash ([`g::MY_VEH_WASH`]) clears exactly these (and lets go of their holds,
/// `+0x3F..+0x42`); the layer at +0xA8 isn't build-up and is left alone.
const ENV_BUILD_UP: [usize; 6] = [0xA4, 0xAC, 0xB0, 0xB4, 0xB8, 0xBC];

/// Sets how dirty the vehicle is. First the game's own car wash takes everything the world built
/// up off it (dirt, mud and the rest); then, above 0, the world's two body dirt layers are set
/// with the routine the wash uses. The vehicle's own dirt level (the routine
/// `SET_VEHICLE_DIRT_LEVEL` uses) is set too: a vehicle the world system doesn't dress (a spawned
/// one) shows only that, so both are needed for every vehicle to change. Returns whether every
/// one it has took the value.
///
/// # Safety
/// `veh` must be a live `CVehicle`; `dirt` must be in 0..=1.
pub unsafe fn set_vehicle_dirt(veh: usize, dirt: f32) -> bool {
    let world = vehicle_environment(veh);
    let own = vehicle_shader_params(veh);
    if world.is_none() && own.is_none() {
        return false;
    }
    let mut ok = true;
    if let Some(component) = world {
        extra::wash(veh);
        if dirt > 0.0 {
            let set = game_fn!(g::VEHICLE_SET_ENVIRONMENT_DIRT, fn(usize, f32, u32, u32, u8, usize));
            for layer in [0, 2] {
                set(component, dirt, layer, 0, 1, 0);
            }
        }
        ok &= ENV_BUILD_UP.into_iter().all(|offset| {
            let want = if offset == 0xA4 || offset == 0xAC { dirt } else { 0.0 };
            (rd::<f32>(component + offset) - want).abs() <= 0.02
        });
    }
    if let Some(params) = own {
        // Both values the shader takes the higher of: the vehicle's own level and the second one
        // the game raises for some vehicles, so the chosen level is what shows.
        let set = game_fn!(g::SHADER_SET_DIRT, fn(usize, f32, u8));
        set(params, dirt, 0);
        set(params, dirt, 1);
        ok &= [g::SHADER_DIRT, g::SHADER_DIRT_SECOND].into_iter().all(|offset| (rd::<f32>(params + offset) - dirt).abs() <= 0.02);
    }
    ok
}

/// The vehicle's top-speed modifier in percent, if it has the damage component.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_top_speed_pct(veh: usize) -> Option<f32> {
    let c = game_fn!(g::VEHICLE_DAMAGE_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    (c != 0).then(|| rd::<f32>(c + g::VEH_TOP_SPEED_PCT))
}

/// Puts the vehicle back on its wheels, keeping its heading. `false` if this vehicle class doesn't
/// use the expected heading setter.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn flip_upright(veh: usize) -> bool {
    let vt = rd::<usize>(veh);
    let slot = rd::<usize>(vt + g::VT_SET_HEADING as usize);
    if slot != game_addr(g::CVEHICLE_SET_HEADING.rva) {
        return false;
    }
    let heading = heading(veh);
    let set_heading: extern "C" fn(usize, f32) = core::mem::transmute(slot);
    set_heading(veh, heading);
    game_fn!(g::VEHICLE_PLACE_ON_GROUND, fn(usize))(veh);
    true
}

/// Sets the vehicle moving at `speed` m/s along its forward direction.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn set_forward_speed(veh: usize, speed: f32) -> bool {
    #[repr(C, align(16))]
    struct Float4([f32; 4]);
    let phys = game_fn!(g::PHYSICS_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    if phys == 0 {
        return false;
    }
    let f = rd::<[f32; 4]>(veh + entity::FORWARD);
    let v = Float4([f[0] * speed, f[1] * speed, f[2] * speed, 0.0]);
    game_fn!(g::PHYSICS_SET_VELOCITY, fn(usize, *const Float4))(phys, &v);
    true
}

/// The vehicle's damage-proof bits, or `None` if it has no health component.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_damage_proof(veh: usize) -> Option<u8> {
    let hc = game_fn!(g::HEALTH_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    (hc != 0).then(|| rd::<u8>(hc + g::VEH_DAMAGE_PROOF))
}

/// Sets the vehicle's damage-proof bits (all of [`g::VEH_DAMAGE_PROOF_ALL`]: no damage at all).
/// `false` if it has no health component.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn set_vehicle_damage_proof(veh: usize, bits: u8) -> bool {
    let world = rd::<usize>(game_addr(g::ECS_WORLD));
    if world == 0 {
        return false;
    }
    let hc = game_fn!(g::HEALTH_COMPONENT_CREATE, fn(usize, usize) -> usize)(world, veh);
    if hc == 0 {
        return false;
    }
    let b = (hc + g::VEH_DAMAGE_PROOF) as *mut u8;
    *b = (*b & !g::VEH_DAMAGE_PROOF_ALL) | (bits & g::VEH_DAMAGE_PROOF_ALL);
    true
}

// --- Player abilities ------------------------------------------------------------------------------------

/// The ped's death state ([`g::death_state`]).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn death_state(ped: usize) -> u8 {
    game_fn!(g::PED_DEATH_STATE, fn(u32) -> u8)(entity_id(ped))
}

/// Heals the ped to full health, getting it up first if it is downed. `false` if it is dying or
/// dead (a heal doesn't bring it back).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn heal(ped: usize) -> bool {
    match death_state(ped) {
        s if s >= g::death_state::DYING => return false,
        g::death_state::DOWNED => {
            game_fn!(g::PED_REVIVE_DOWNED, fn(usize))(ped);
            game_fn!(g::PED_SET_DOWNED, fn(usize, u32))(ped, 0);
        }
        _ => {}
    }
    let max = game_fn!(g::PED_GET_MAX_HEALTH, fn(usize) -> f32)(ped);
    game_fn!(g::PED_SET_HEALTH, fn(usize, f32, u8))(ped, max, 1);
    true
}

/// Infinite ammo: shots use no ammo (so weapons never reload) and reserve ammo never runs out.
/// `false` if the ped has no inventory.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn set_infinite_ammo(ped: usize, on: bool) -> bool {
    let inv = inventory(ped);
    if inv == 0 {
        return false;
    }
    game_fn!(g::INV_SET_INFINITE_CLIP, fn(usize, u8))(inv + inv::QUERY, on as u8);
    game_fn!(g::INV_SET_INFINITE_AMMO, fn(usize, u8))(inv + inv::QUERY, on as u8);
    let comp = game_fn!(g::PED_COMPONENT_15, fn(usize) -> usize)(ped);
    if comp != 0 {
        let flags = (comp + g::PED_COMP15_FLAGS) as *mut u32;
        let bit = g::PED_COMP15_INFINITE_CLIP;
        *flags = if on { *flags | bit } else { *flags & !bit };
    }
    true
}

/// Whether the ped's stamina never drains.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn infinite_stamina(ped: usize) -> bool {
    game_fn!(g::PED_INFINITE_STAMINA, fn(usize) -> bool)(ped)
}

/// Makes the ped's stamina never drain (or drain normally again).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn set_infinite_stamina(ped: usize, on: bool) {
    game_fn!(g::PED_SET_CONFIG_FLAG, fn(usize, u32, u8))(ped, g::CONFIG_FLAG_INFINITE_STAMINA, on as u8);
}

// Do not use CPedPlayerControlComponent + 0x1C0 for movement:
// this field is PLAYER::_SET_PLAYER_SHOT_INACCURACY_MODIFIER.
// The trainer uses the scripted movement-speed native and its reset instead.

/// Whether the ped is blocked from ragdolling, or `None` if it has no ragdoll component.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn ragdoll_blocked(ped: usize) -> Option<bool> {
    let comp = game_fn!(g::RAGDOLL_COMPONENT, fn(u32) -> usize)(entity_id(ped));
    (comp != 0).then(|| rd::<u32>(comp + g::RAGDOLL_BLOCK_FLAGS) & g::RAGDOLL_BLOCKED != 0)
}

/// A ped's health as the game keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HealthValues {
    /// Max health before the ped's multipliers and caps.
    pub base_max: f32,
    pub max: f32,
    pub current: f32,
}

/// The ped's health values, or `None` if it has no health component yet (it then has its model's
/// full health).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn health_values(ped: usize) -> Option<HealthValues> {
    let hc = game_fn!(g::HEALTH_COMPONENT, fn(u32) -> usize)(entity_id(ped));
    if hc == 0 {
        return None;
    }
    let obj = rd::<usize>(hc + g::HEALTH_OBJECT);
    if !plausible(obj) {
        return None;
    }
    let attr = rd::<usize>(obj + g::HEALTH_ATTRIBUTE);
    if !plausible(attr) {
        return None;
    }
    Some(HealthValues {
        base_max: rd(attr + g::HEALTH_BASE_MAX),
        max: rd(attr + g::HEALTH_MAX),
        current: rd(attr + g::HEALTH_CURRENT),
    })
}

/// Sets the ped's base max health (its max health before multipliers and caps).
///
/// # Safety
/// `ped` must be a live `CPed`; `base` finite and positive.
pub unsafe fn set_base_max_health(ped: usize, base: f32) {
    game_fn!(g::PED_SET_BASE_MAX_HEALTH, fn(usize, f32))(ped, base);
}

/// The ped's combat attribute bits, or `None` if it has no combat component.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn combat_attributes(ped: usize) -> Option<[u32; g::COMBAT_ATTRIBUTE_WORDS]> {
    let comp = game_fn!(g::PED_COMPONENT_15, fn(usize) -> usize)(ped);
    if comp == 0 {
        return None;
    }
    Some(rd(comp + g::PED_COMP15_COMBAT_ATTRIBUTES))
}

/// The vehicle's tint colour as stored in its shader parameters (`f32` 0..1 each), or `None` if
/// it has no drawable yet.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_tint(veh: usize) -> Option<[f32; 3]> {
    let drawable = rd::<usize>(veh + g::ENTITY_DRAWABLE);
    if !plausible(drawable) {
        return None;
    }
    let params = game_fn!(g::ENTITY_SHADER_PARAMS, fn(usize) -> usize)(drawable);
    if !plausible(params) {
        return None;
    }
    Some(rd(params + g::VEHICLE_TINT))
}

/// The part hashes of the vehicle's part state component (empty if it has none).
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_parts(veh: usize) -> Vec<u32> {
    let comp = game_fn!(g::VEHICLE_PARTS_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    if !plausible(comp) {
        return Vec::new();
    }
    let n = rd::<u32>(comp + g::PARTS_COUNT);
    let list = rd::<usize>(comp + g::PARTS_LIST);
    if n == 0 || n > g::PARTS_MAX || !plausible(list) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..n as usize {
        let def = rd::<usize>(list + g::PART_ENTRY_SIZE * i + g::PART_ENTRY_DEF);
        if plausible(def) {
            out.push(rd::<u32>(def + g::PART_DEF_HASH));
        }
    }
    out
}

/// The configuration a vehicle was created with: `(configuration id, second choice)` from its
/// creation-info component, when it was created with variation data (`None` otherwise, e.g. a
/// vehicle Z-ROX created directly).
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_creation_config(veh: usize) -> Option<(u32, u32)> {
    let c = game_fn!(g::VEHICLE_CREATION_INFO, fn(usize) -> usize)(veh);
    if !plausible(c) || rd::<u8>(c + 0x149) != 1 {
        return None;
    }
    let config = rd::<u32>(c + 0x140);
    (config != 0).then(|| (config, rd::<u32>(c + 0x100)))
}

/// Whether factory variation data was installed when the vehicle was created.
///
/// # Safety
/// `veh` must be a live vehicle.
pub unsafe fn vehicle_has_factory_setup(veh: usize) -> bool {
    let info = game_fn!(g::VEHICLE_CREATION_INFO, fn(usize) -> usize)(veh);
    plausible(info) && rd::<u8>(info + 0x149) == 1
}

/// The vehicle's components, `(name, address)` (0 where it has none): for memory snapshots.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_components(veh: usize) -> [(&'static str, usize); 6] {
    let id = entity_id(veh);
    [
        ("creation", game_fn!(g::VEHICLE_CREATION_INFO, fn(usize) -> usize)(veh)),
        ("appearance", game_fn!(g::VEHICLE_APPEARANCE_COMPONENT, fn(u32) -> usize)(id)),
        ("parts", game_fn!(g::VEHICLE_PARTS_COMPONENT, fn(u32) -> usize)(id)),
        ("damage", game_fn!(g::VEHICLE_DAMAGE_COMPONENT, fn(u32) -> usize)(id)),
        ("physics", game_fn!(g::PHYSICS_COMPONENT, fn(u32) -> usize)(id)),
        ("health", game_fn!(g::HEALTH_COMPONENT, fn(u32) -> usize)(id)),
    ]
}

/// Whether the vehicle has an appearance component ([`g::VEHICLE_APPEARANCE_COMPONENT`]).
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn has_vehicle_appearance(veh: usize) -> bool {
    plausible(game_fn!(g::VEHICLE_APPEARANCE_COMPONENT, fn(u32) -> usize)(entity_id(veh)))
}

/// The current physical customisation items as `(item_hash, shop_slot)` pairs.
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_custom_items(veh: usize) -> Vec<(u32, u32)> {
    let comp = game_fn!(g::VEHICLE_APPEARANCE_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    if !plausible(comp) {
        return Vec::new();
    }
    let n = rd::<u32>(comp + g::APPEARANCE_ACTIVE_COUNT);
    let list = rd::<usize>(comp + g::APPEARANCE_ACTIVE_LIST);
    if n == 0 || n > g::APPEARANCE_ITEMS_MAX || !plausible(list) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..n as usize {
        let def = rd::<usize>(list + 8 * i);
        if !plausible(def) {
            continue;
        }
        if let Some(slot) = vehicle_part_slot(def) {
            out.push((
                rd::<u32>(def + g::APPEARANCE_ITEM_DEF_HASH),
                slot,
            ));
        }
    }
    out
}

/// The category used by both the game's installer and its equipped-item query.
unsafe fn vehicle_part_slot(def: usize) -> Option<u32> {
    let category = unsafe { rd::<usize>(def + g::APPEARANCE_ITEM_DEF_CATEGORY) };
    plausible(category).then(|| unsafe { rd::<u32>(category + g::APPEARANCE_ITEM_CATEGORY_SLOT) })
}

#[repr(C)]
#[derive(Default)]
struct ShopArray {
    capacity: u32,
    count: u32,
    data: usize,
}

impl ShopArray {
    unsafe fn take(self) -> Vec<u32> {
        if !plausible(self.data) {
            return Vec::new();
        }
        let count = self.count.min(self.capacity).min(2048) as usize;
        let values = core::slice::from_raw_parts(self.data as *const u32, count).to_vec();
        game_fn!(g::GAME_FREE, fn(usize))(self.data);
        values
    }
}

/// Enumerates vehicle-specific options using the same slot queries as the mod shop.
/// The caller must supply a live vehicle on the game thread.
pub unsafe fn vehicle_shop_items(veh: usize) -> Vec<(u32, u32, bool)> {
    let id = entity_id(veh);
    let slots = game_fn!(g::VEHICLE_SHOP_SLOTS, fn(u32, *mut ShopArray));
    let mut categories = ShopArray::default();
    slots(id, &mut categories);
    let mut categories = categories.take();
    if !categories.is_empty() {
        // Some models expose these shop paint channels through the per-category query only.
        categories.extend([0xfdb5_08cb, 0x9685_3611, 0x5a3d_8325, 0x32a8_7bf6]);
        // And front and rear camber: a shop that lists one combined Camber may still have them.
        categories.extend([0xf75a_745a, 0x96c9_2330]);
    }
    categories.sort_unstable();
    categories.dedup();
    let mut items = Vec::new();
    for slot in categories.into_iter().filter(|&slot| slot != 0) {
        let equipped = vehicle_shop_equipped(veh, slot);
        for hash in vehicle_shop_options(veh, slot) {
            items.push((hash, slot, hash == equipped));
        }
    }
    items
}

/// Reads the options for one mod-shop category on a live vehicle on the game thread.
pub unsafe fn vehicle_shop_options(veh: usize, slot: u32) -> Vec<u32> {
    let mut choices = ShopArray::default();
    game_fn!(g::VEHICLE_SHOP_OPTIONS, fn(u32, u32, *mut ShopArray))(entity_id(veh), slot, &mut choices);
    let mut options = choices.take();
    // The shop native at 0x04a84430 calls 0x03817a10 with the model, category,
    // a list of shop-type IDs, and a small inline array of definition pointers.
    // Its type filter is a 48-bit mask. Take every shop type, then use the
    // model-specific definitions returned by the game, including occupied slots.
    let address = game_addr(0x0381_7a10);
    const SIGNATURE: &[u8] = &[0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x28, 0x4c, 0x89, 0xce];
    if crate::link::game_timestamp() == 0x6af7_83d4
        && crate::sys::read_readable(address, SIGNATURE.len()) == SIGNATURE {
        #[repr(C)]
        struct Definitions {
            capacity: u32,
            count: u32,
            data: usize,
            inline: [usize; 50],
        }
        let types: [u32; 48] = core::array::from_fn(|i| i as u32);
        let filter = ShopArray { capacity: 48, count: 48, data: types.as_ptr() as usize };
        let mut defs = Definitions { capacity: 50, count: 0, data: 0, inline: [0; 50] };
        defs.data = defs.inline.as_mut_ptr() as usize;
        let query: unsafe extern "C" fn(u32, u32, *const ShopArray, *mut Definitions) =
            core::mem::transmute(address);
        query(entity_id(veh), slot, &filter, &mut defs);
        if plausible(defs.data) {
            for i in 0..defs.count.min(defs.capacity).min(2048) as usize {
                let def = rd::<usize>(defs.data + i * 8);
                if plausible(def) {
                    let hash = rd::<u32>(def + g::APPEARANCE_ITEM_DEF_HASH);
                    if hash != 0 && !options.contains(&hash) {
                        options.push(hash);
                    }
                }
            }
            if defs.data != defs.inline.as_ptr() as usize {
                game_fn!(g::GAME_FREE, fn(usize))(defs.data);
            }
        }
    }
    options.retain(|&hash| hash != 0);
    options
}

/// Reads the shop's current item for a live vehicle and category on the game thread.
pub unsafe fn vehicle_shop_equipped(veh: usize, slot: u32) -> u32 {
    let mut item = 0;
    game_fn!(g::VEHICLE_SHOP_EQUIPPED, fn(*mut u32, u32, u32) -> usize)(&mut item, entity_id(veh), slot);
    item
}

/// Nominal tire and rim radii, in meters, indexed by the game's wheel IDs.
pub struct WheelRadii {
    pub tire: f32,
    pub rim: f32,
}

/// Reads the wheel physics records used by the game's wheel radius and wheel count handlers.
///
/// # Safety
/// The caller must supply a live vehicle on the game thread.
pub unsafe fn vehicle_wheel_radii(veh: usize) -> [Option<WheelRadii>; 6] {
    let mut radii = [const { None }; 6];
    if crate::link::game_timestamp() != 0x6af7_83d4 {
        return radii;
    }
    // Both native handlers resolve the vehicle's physics ID through this function.
    let lookup = game_addr(0x0515_d910);
    const SIGNATURE: &[u8] = &[0x89, 0xc8, 0x25, 0x00, 0x00, 0x3e, 0x00, 0x3d, 0x00, 0x00, 0x04, 0x00];
    if crate::sys::read_readable(lookup, SIGNATURE.len()) != SIGNATURE {
        return radii;
    }
    let read = |address, size| crate::sys::read_readable(address, size);
    let read_id = |bytes: &[u8]| u32::from_le_bytes(bytes[..4].try_into().unwrap());
    let entity = read(veh + 0x9c, 4);
    if entity.len() != 4 {
        return radii;
    }
    // SAFETY: the game build and function prologue were checked above.
    let physics: extern "C" fn(u32) -> usize = unsafe { core::mem::transmute(lookup) };
    let physics = physics(read_id(&entity));
    if !plausible(physics) {
        return radii;
    }
    let list = read(physics + 0x94, 12);
    if list.len() != 12 {
        return radii;
    }
    let count = read_id(&list) as usize;
    let pointers = usize::from_le_bytes(list[4..].try_into().unwrap());
    if count > 16 || !plausible(pointers) {
        return radii;
    }
    let wheels = read(pointers, count * size_of::<usize>());
    for pointer in wheels.as_chunks::<{ size_of::<usize>() }>().0 {
        let wheel = usize::from_le_bytes(*pointer);
        if !plausible(wheel) {
            continue;
        }
        let values = read(wheel + 0x11a4, 0x1298 - 0x11a4);
        if values.len() != 0x1298 - 0x11a4 {
            continue;
        }
        let Some(out) = radii.get_mut(read_id(&values) as usize) else { continue };
        let tire = f32::from_bits(read_id(&values[0x1290 - 0x11a4..]));
        let rim = f32::from_bits(read_id(&values[0x1294 - 0x11a4..]));
        if (0.04..=3.0).contains(&rim) && (rim..=3.0).contains(&tire) {
            *out = Some(WheelRadii { tire, rim });
        }
    }
    radii
}

/// The hashes of customisation items currently installed on the vehicle's appearance component
/// (empty if it has none).
///
/// # Safety
/// `veh` must be a live `CVehicle`.
pub unsafe fn vehicle_installed_custom_items(veh: usize) -> Vec<u32> {
    let comp = game_fn!(g::VEHICLE_APPEARANCE_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    if !plausible(comp) {
        return Vec::new();
    }
    let n = rd::<u32>(comp + g::APPEARANCE_ACTIVE_COUNT);
    let list = rd::<usize>(comp + g::APPEARANCE_ACTIVE_LIST);
    if n == 0 || n > g::APPEARANCE_ITEMS_MAX || !plausible(list) {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(n as usize);
    for i in 0..n as usize {
        let def = rd::<usize>(list + 8 * i);
        if plausible(def) {
            out.push(rd::<u32>(def + g::APPEARANCE_ITEM_DEF_HASH));
        }
    }
    out
}

/// Expands a shop selection into the real model-specific parts the game's add handler fits.
/// SAFETY: `veh` must be a live vehicle on the game thread.
pub unsafe fn vehicle_shop_part_hashes(veh: usize, hash: u32) -> Vec<u32> {
    // The ADD handler finds the definition in these two resource globals, then calls the
    // resolver and keeps the first returned definition for each physical slot.
    let function = game_addr(0x0381_2a30);
    const RESOLVER: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xec, 0xb8];
    static VERIFIED: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
    use core::sync::atomic::Ordering::Relaxed;
    let checked = VERIFIED.load(Relaxed);
    if checked == 0 {
        let valid = crate::link::game_timestamp() == 0x6af7_83d4 &&
            crate::sys::read_readable(function, RESOLVER.len()) == RESOLVER;
        VERIFIED.store(if valid { 1 } else { 2 }, Relaxed);
        if !valid { return Vec::new(); }
    } else if checked == 2 {
        return Vec::new();
    }
    let comp = game_fn!(g::VEHICLE_APPEARANCE_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    let table = rd::<usize>(game_addr(0x0ab8_3eb8));
    let base = rd::<usize>(game_addr(0x0ab8_3ec0));
    if !plausible(comp) || !plausible(table) || !plausible(base) || hash == 0 {
        return Vec::new();
    }
    let count = rd::<u32>(table + 0x14) as usize;
    let list = rd::<usize>(table + 0x18);
    if count == 0 || count > 32768 || !plausible(list) {
        return Vec::new();
    }
    let definition = |index| -> usize {
        let offset = rd::<u32>(list + 4 * index) as usize;
        if offset == 0 { 0 } else { base + offset }
    };
    let key = |ptr| if ptr == 0 { 0 } else { rd::<u32>(ptr + g::APPEARANCE_ITEM_DEF_HASH) };
    let def = if rd::<u16>(table + 0x20) == 0x0101 {
        let indices = core::slice::from_raw_parts(list as *const u32, count);
        indices.binary_search_by_key(&hash, |&offset| key(if offset == 0 { 0 } else { base + offset as usize }))
            .ok().map(definition)
    } else {
        (0..count).map(definition).find(|&def| key(def) == hash)
    };
    let Some(def) = def.filter(|&def| plausible(def) && rd::<u8>(def + g::APPEARANCE_ITEM_DEF_USABLE) == 1) else {
        return Vec::new();
    };

    #[repr(C)]
    #[derive(Default)]
    struct Definitions { capacity: u32, count: u32, list: usize }
    let mut out = Definitions::default();
    let mut visited = [0u32; 258];
    visited[0] = 256;
    let resolve: unsafe extern "C" fn(*mut Definitions, *mut u32, usize, usize) = core::mem::transmute(function);
    resolve(&mut out, visited.as_mut_ptr(), def, comp);
    if !plausible(out.list) { return Vec::new(); }
    // The resolver returns both physical definitions and categories reserved by the selection.
    // The installer starts with those categories and skips definitions that would overwrite them.
    let slots = &visited[2..2 + (visited[1] as usize).min(256)];
    let candidates = (0..out.count.min(out.capacity).min(256) as usize).filter_map(|index| {
        let part = rd::<usize>(out.list + 8 * index);
        let slot = plausible(part).then(|| vehicle_part_slot(part)).flatten()?;
        Some((slot, key(part)))
    });
    let parts = select_vehicle_shop_parts(slots, candidates);
    game_fn!(g::GAME_FREE, fn(usize))(out.list);
    parts
}

/// Installs a customisation item directly onto the vehicle's `CVehicleModComponent` via `AddPart`
/// (`0x03D1E560`), bypassing shop-category filters so cross-kit, emergency, marine, military,
/// aircraft and universal stance/suspension items can be fitted on any vehicle.
///
/// # Safety
/// `veh` must be a live `CVehicle` on the game thread.
pub unsafe fn vehicle_add_custom_item_direct(veh: usize, hash: u32) -> bool {
    const ADD_PART_RVA: u32 = 0x03d1_e560;
    const ADD_PART_SIG: &[u8] = &[
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54,
        0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xec, 0x58,
    ];
    static VERIFIED: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
    use core::sync::atomic::Ordering::Relaxed;
    let func = game_addr(ADD_PART_RVA);
    let checked = VERIFIED.load(Relaxed);
    if checked == 0 {
        let valid = crate::link::game_timestamp() == 0x6af7_83d4
            && crate::sys::read_readable(func, ADD_PART_SIG.len()) == ADD_PART_SIG;
        VERIFIED.store(if valid { 1 } else { 2 }, Relaxed);
        if !valid {
            return false;
        }
    } else if checked == 2 {
        return false;
    }
    let comp = game_fn!(g::VEHICLE_APPEARANCE_COMPONENT, fn(u32) -> usize)(entity_id(veh));
    let table = rd::<usize>(game_addr(0x0ab8_3eb8));
    let base = rd::<usize>(game_addr(0x0ab8_3ec0));
    if !plausible(comp) || !plausible(table) || !plausible(base) || hash == 0 {
        return false;
    }
    let count = rd::<u32>(table + 0x14) as usize;
    let list = rd::<usize>(table + 0x18);
    if count == 0 || count > 32768 || !plausible(list) {
        return false;
    }
    let definition = |index| -> usize {
        let offset = rd::<u32>(list + 4 * index) as usize;
        if offset == 0 { 0 } else { base + offset }
    };
    let key = |ptr| if ptr == 0 { 0 } else { rd::<u32>(ptr + g::APPEARANCE_ITEM_DEF_HASH) };
    let def = if rd::<u16>(table + 0x20) == 0x0101 {
        let indices = core::slice::from_raw_parts(list as *const u32, count);
        indices
            .binary_search_by_key(&hash, |&offset| key(if offset == 0 { 0 } else { base + offset as usize }))
            .ok()
            .map(definition)
    } else {
        (0..count).map(definition).find(|&def| key(def) == hash)
    };
    let Some(def) = def.filter(|&def| plausible(def) && rd::<u8>(def + g::APPEARANCE_ITEM_DEF_USABLE) == 1) else {
        return false;
    };
    let add_part: unsafe extern "C" fn(usize, usize, u32, u8) = core::mem::transmute(func);
    add_part(comp, def, 0, 1);
    true
}

/// Applies a vehicle kit/preset hash directly to a live vehicle (`VEHICLE::_APPLY_VEHICLE_PRESET_BY_HASH`
/// implementation at `0x03815BE0`).
///
/// # Safety
/// `veh` must be a live `CVehicle` on the game thread.
pub unsafe fn vehicle_apply_preset(veh: usize, preset_hash: u32) -> bool {
    const APPLY_PRESET_RVA: u32 = 0x0381_5be0;
    const APPLY_PRESET_SIG: &[u8] = &[
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54,
        0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x78,
    ];
    static VERIFIED: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
    use core::sync::atomic::Ordering::Relaxed;
    if !plausible(veh) || preset_hash == 0 {
        return false;
    }
    let func = game_addr(APPLY_PRESET_RVA);
    let checked = VERIFIED.load(Relaxed);
    if checked == 0 {
        let valid = crate::link::game_timestamp() == 0x6af7_83d4
            && crate::sys::read_readable(func, APPLY_PRESET_SIG.len()) == APPLY_PRESET_SIG;
        VERIFIED.store(if valid { 1 } else { 2 }, Relaxed);
        if !valid {
            return false;
        }
    } else if checked == 2 {
        return false;
    }
    let apply: unsafe extern "C" fn(usize, u32, u32, u32) = core::mem::transmute(func);
    apply(veh, 0, preset_hash, 0);
    true
}

/// One owned personal vehicle stored in the player's Scooterbros / garage storage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnedGarageVehicle {
    /// 64-bit vehicle model hash resolved from `item_hash`.
    pub model: u64,
    /// Vehicle inventory item hash (kit/base vehicle item).
    pub item_hash: u32,
    /// Optional saved vehicle preset hash from `CVehicleStoredState + 0x1C`.
    pub preset_hash: u32,
    /// Garage/estate hash resolved from `CVehicleItemMetadata + 0x28` or ancestor estate slot.
    pub estate_hash: u32,
    /// Storage slot index stored in `CVehicleItemMetadata + 0x0C`.
    pub slot_id: u32,
    /// Unique vehicle id stored in `CVehicleItemMetadata + 0x14` or `CVehicleStoredState + 0x10`.
    pub vehicle_uid: u32,
    /// Owning `CInventory` id (for `INVENTORY::_SET_ITEM_FOR_ENTITY`, e.g. `0xC0000001`/`0xC0000002`).
    pub inventory_id: u32,
    /// Inventory item GUID (`[item + 0x20]`, `[item + 0x28]`).
    pub guid: [u64; 2],
    /// Installed mod/paint/livery/wheel item hashes stored as child `CInventoryItem`s or in `CVehicleStoredState`.
    pub mod_items: Vec<u32>,
    /// Raw `(slot_hash, item_hash)` pairs of all descendant inventory items under this vehicle.
    pub child_slots: Vec<(u32, u32)>,
    /// Diagnostic breakdown of child mod resolution: `[mod28, mod08, inv08_to_mod, inv28_to_mod, skipped]`.
    pub mod_resolve_stats: [u16; 5],
    /// Raw `CVehicleItemMetadata` words (`+0x08..+0x38`) for diagnostic snapshot inspection.
    pub meta_words: [u32; 12],
    /// Whether Scooterbros marks this vehicle as deliverable (`0x02AD1940(item_hash)`).
    pub deliverable: bool,
}

/// Lookup table over the game's live vehicle mod definitions (`0x0AB83EB8` / `0x0AB83EC0`,
/// verified from `0x03817BC0` / `GET_VEHICLE_MOD_ITEM_SLOT` and `0x04AB1E65` / `GET_INVENTORY_ITEMS_OF_VEHICLE`).
/// Every usable entry (`[def + 0x19] == 1`) exposes:
/// - `[def + 0x20]`: vehicle mod item hash (`APPEARANCE_ITEM_DEF_HASH`), used by `ADD_VEHICLE_CUSTOM_ITEM`
///   and `v.shop_items()` / `v.installed_custom_hashes()`.
/// - `[[def + 0x10] + 0x10]`: inventory item hash, used by `GET_INVENTORY_ITEMS_OF_VEHICLE`.
struct VehicleModTable {
    /// Sorted list of `(mod_hash)` for O(log N) direct lookup.
    mod_hashes: Vec<u32>,
    /// Sorted list of `(inv_hash, mod_hash)` for mapping inventory item hashes to vehicle mod hashes.
    inv_to_mod: Vec<(u32, u32)>,
}

impl VehicleModTable {
    unsafe fn load() -> Self {
        let table = rd::<usize>(game_addr(0x0ab8_3eb8));
        let base = rd::<usize>(game_addr(0x0ab8_3ec0));
        if !plausible(table) || !plausible(base) {
            return Self { mod_hashes: Vec::new(), inv_to_mod: Vec::new() };
        }
        let count = rd::<u32>(table + 0x14) as usize;
        let list = rd::<usize>(table + 0x18);
        if count == 0 || count > 65_536 || !plausible_at(list, 4) {
            return Self { mod_hashes: Vec::new(), inv_to_mod: Vec::new() };
        }
        let mut mod_hashes = Vec::with_capacity(count);
        let mut inv_to_mod = Vec::with_capacity(count);
        for i in 0..count {
            let off = rd::<u32>(list + i * 4) as usize;
            if off == 0 {
                continue;
            }
            let def = base + off;
            if !plausible(def) || rd::<u8>(def + g::APPEARANCE_ITEM_DEF_USABLE) != 1 {
                continue;
            }
            let mod_hash = rd::<u32>(def + g::APPEARANCE_ITEM_DEF_HASH);
            if mod_hash == 0 {
                continue;
            }
            mod_hashes.push(mod_hash);
            let cat_info = rd::<usize>(def + g::APPEARANCE_ITEM_DEF_CATEGORY);
            if plausible(cat_info) {
                let inv_hash = rd::<u32>(cat_info + 0x10);
                if inv_hash != 0 && inv_hash != mod_hash {
                    inv_to_mod.push((inv_hash, mod_hash));
                }
            }
        }
        mod_hashes.sort_unstable();
        mod_hashes.dedup();
        inv_to_mod.sort_unstable_by_key(|&(inv, _)| inv);
        Self { mod_hashes, inv_to_mod }
    }

    fn contains_mod(&self, h: u32) -> bool {
        h != 0 && self.mod_hashes.binary_search(&h).is_ok()
    }

    fn map_inv_to_mod(&self, h: u32) -> Option<u32> {
        if h == 0 {
            return None;
        }
        self.inv_to_mod
            .binary_search_by_key(&h, |&(inv, _)| inv)
            .ok()
            .map(|idx| self.inv_to_mod[idx].1)
    }

    /// Resolves `(hash_28, hash_08)` from a child `CInventoryItem` into a verified, usable
    /// vehicle mod hash (`[def + 0x20]`), returning `(mod_hash, stat_bucket)`:
    /// `0` = direct `hash_28`, `1` = direct `hash_08`, `2` = mapped `hash_08 -> mod`,
    /// `3` = mapped `hash_28 -> mod`. Returns `None` for non-mod items (trunk guns, wardrobe, containers).
    fn resolve(&self, hash_28: u32, hash_08: u32) -> Option<(u32, usize)> {
        if self.mod_hashes.is_empty() {
            return (hash_28 != 0).then_some((hash_28, 0));
        }
        if self.contains_mod(hash_28) {
            return Some((hash_28, 0));
        }
        if hash_08 != hash_28 && self.contains_mod(hash_08) {
            return Some((hash_08, 1));
        }
        if let Some(mapped) = self.map_inv_to_mod(hash_08) {
            return Some((mapped, 2));
        }
        if hash_28 != hash_08 {
            if let Some(mapped) = self.map_inv_to_mod(hash_28) {
                return Some((mapped, 3));
            }
        }
        None
    }
}

unsafe fn collect_inventory_children(
    node: usize,
    root_item: u32,
    depth: u8,
    mod_table: &VehicleModTable,
    mod_items: &mut Vec<u32>,
    child_slots: &mut Vec<(u32, u32)>,
    stats: &mut [u16; 5],
) {
    if depth == 0 || !plausible(node) || mod_items.len() >= 256 {
        return;
    }
    let count = rd::<u16>(node + 0x10) as usize;
    let children = rd::<usize>(node + 0x08);
    if count == 0 || count > 512 || !plausible(children) {
        return;
    }
    for i in 0..count {
        let child = rd::<usize>(children + i * 8);
        if !plausible(child) {
            continue;
        }
        let slot_hash = rd::<u32>(child + 0x40);
        let mut hash_28 = 0u32;
        let vtbl = rd::<usize>(child);
        if plausible(vtbl) {
            let get_hash_addr = rd::<usize>(vtbl + 0x30);
            if plausible_at(get_hash_addr, 1) {
                let get_hash: unsafe extern "C" fn(usize, *mut u32) = core::mem::transmute(get_hash_addr);
                get_hash(child, &mut hash_28);
            }
        }
        let info = rd::<usize>(child + 0x38);
        let hash_08 = if plausible(info) { rd::<u32>(info + 0x08) } else { 0 };
        if hash_28 == 0 && plausible(info) {
            hash_28 = rd::<u32>(info + 0x28);
        }
        if hash_28 != 0 || hash_08 != 0 {
            if let Some((resolved, bucket)) = mod_table.resolve(hash_28, hash_08) {
                if resolved != 0 && resolved != root_item {
                    stats[bucket] = stats[bucket].saturating_add(1);
                    if !mod_items.contains(&resolved) {
                        mod_items.push(resolved);
                    }
                    if child_slots.len() < 256 {
                        child_slots.push((slot_hash, resolved));
                    }
                }
            } else if hash_28 != root_item && hash_08 != root_item {
                stats[4] = stats[4].saturating_add(1);
            }
        }
        collect_inventory_children(child, root_item, depth - 1, mod_table, mod_items, child_slots, stats);
    }
}

/// Walks up the `CInventoryItem` parent chain (`+0x30`) to resolve the owning estate hash when
/// `CVehicleItemMetadata + 0x28` is 0 (the normal case for vehicles parked in estate garage bays,
/// matching `0x01BD6180`: `SLOTID_GARAGE (0x48C26615)` -> `0x8D67A626 / 0xBBAA729F` -> `0xE99F1E83`).
unsafe fn resolve_estate_from_parents(item: usize) -> u32 {
    const SLOT_ESTATE: u32 = 0xe99f_1e83;
    let mut cur = rd::<usize>(item + 0x30);
    for _ in 0..6 {
        if !plausible(cur) {
            break;
        }
        if rd::<u32>(cur + 0x40) == SLOT_ESTATE {
            let info = rd::<usize>(cur + 0x38);
            if plausible(info) {
                let h = rd::<u32>(info + 0x08);
                if h != 0 {
                    return h;
                }
            }
        }
        cur = rd::<usize>(cur + 0x30);
    }
    0
}

/// Resolves a 64-bit vehicle model hash from `item_hash` using the game's `CItemInfoManager` table
/// (`0x0A922F20` + `0x0AB83EC0`), allowing any non-zero item kind (`[entry + 0x19] != 0`) the way
/// the game's own garage enumeration (`0x02B22150`) does when `MODEL_FROM_ITEM` (`kind == 1`) returns 0.
unsafe fn resolve_vehicle_model_any_kind(item_hash: u32) -> u64 {
    const ITEM_TABLE_PTR_RVA: u32 = 0x0a92_2f20;
    const ITEM_POOL_BASE_RVA: u32 = 0x0ab8_3ec0;
    if item_hash == 0 {
        return 0;
    }
    let table = rd::<usize>(game_addr(ITEM_TABLE_PTR_RVA));
    let pool_base = rd::<usize>(game_addr(ITEM_POOL_BASE_RVA));
    if !plausible(table) || !plausible(pool_base) {
        return 0;
    }
    let count = rd::<u32>(table + 0x14) as usize;
    let offsets = rd::<usize>(table + 0x18);
    if count == 0 || count > 262_144 || !plausible_at(offsets, 4) {
        return 0;
    }
    let sorted = rd::<u8>(table + 0x20) == 1 && rd::<u8>(table + 0x21) != 1;
    let entry_ptr = if sorted {
        let mut lo = 0isize;
        let mut hi = (count as isize) - 1;
        let mut found = 0usize;
        while lo <= hi {
            let mid = ((lo + hi) >> 1) as usize;
            let off = rd::<u32>(offsets + mid * 4) as usize;
            let cand = if off != 0 { pool_base + off } else { 0 };
            if !plausible(cand) {
                break;
            }
            let key = rd::<u32>(cand + 0x20);
            if key == item_hash {
                found = cand;
                break;
            } else if key < item_hash {
                lo = mid as isize + 1;
            } else {
                hi = mid as isize - 1;
            }
        }
        found
    } else {
        let mut found = 0usize;
        for i in 0..count {
            let off = rd::<u32>(offsets + i * 4) as usize;
            let cand = if off != 0 { pool_base + off } else { 0 };
            if plausible(cand) && rd::<u32>(cand + 0x20) == item_hash {
                found = cand;
                break;
            }
        }
        found
    };
    if !plausible(entry_ptr) || rd::<u8>(entry_ptr + 0x19) == 0 {
        return 0;
    }
    let info = rd::<usize>(entry_ptr + 0x10);
    if !plausible(info) {
        return 0;
    }
    rd::<u64>(info + 0x18)
}

/// Reads all owned personal vehicles shown in the Scooterbros app across every live storage source:
/// 1. All protagonist garage managers in `0x07BD56D8` (active character first, then all others):
///    - live owned-vehicle SwissTable (`mgr + 0x70 / 0x78`),
///    - every owned estate in `mgr + 0x60 / 0x68` -> indoor (`0xBBAA729F`) & outdoor (`0x8D67A626`)
///      garage containers via `0x02B22760`,
///    - overflow storage (`SLOTID_VEHICLE_STORAGE` `0x54952067` -> `0x6B5ED08C`) via `0x02B22B20`.
/// 2. Flat SwissTable scan (`inv_tree + 0x60 / 0x68`) of EVERY live `CInventory` in `inv_mgr`
///    (`0x0A922BD8 + 0x77C8 / 0x77D0`) plus all 23 `g::INVENTORY_IDS` (Jason, Lucia, shared, stashes).
/// 3. Live `CVehicleStoredState` pool (`0x0A4B9C2C` / `0x0A4B9C30`, verified via `0x04AB5700`) to
///    enrich matching inventory vehicles with `preset_hash`/`mod_items` and include persistent
///    (`(flags >> 32) & 1 != 0`) stored personal/garage vehicles.
///
/// # Safety
/// Must be called on the game thread while the world and player inventories are live.
pub unsafe fn owned_garage_vehicles() -> Vec<OwnedGarageVehicle> {
    const GET_MGR_RVA: u32 = 0x02b2_2440;
    const GET_MGR_SIG: &[u8] = &[
        0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x05,
    ];
    const GET_LIST_RVA: u32 = 0x02b2_2b20;
    const GET_LIST_SIG: &[u8] = &[
        0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0x35,
    ];
    const GET_ESTATE_LIST_RVA: u32 = 0x02b2_2760;
    const GET_ESTATE_LIST_SIG: &[u8] = &[
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x30, 0x48, 0x8d, 0x7c, 0x24, 0x20, 0x44, 0x89, 0xc3,
    ];
    const GET_INV_ID_RVA: u32 = 0x0181_c570;
    const GET_INV_ID_SIG: &[u8] = &[
        0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8d, 0x71, 0x10, 0x48, 0x89, 0xcf, 0x48, 0x89, 0xf1,
    ];
    const GET_INV_RVA: u32 = 0x00b4_4d50;
    const GET_INV_SIG: &[u8] = &[
        0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8d, 0xb1, 0x00, 0x78, 0x00, 0x00, 0x48,
    ];
    const FIND_ITEM_BY_GUID_RVA: u32 = 0x0541_6470;
    const FIND_ITEM_BY_GUID_SIG: &[u8] = &[
        0x48, 0x83, 0x3a, 0x00, 0x74, 0x18, 0x48, 0x83, 0x7a, 0x08, 0x00, 0x49, 0x89, 0xd0, 0x74, 0x0e,
    ];
    const IS_DELIVERABLE_RVA: u32 = 0x02ad_1940;
    const IS_DELIVERABLE_SIG: &[u8] = &[
        0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x3d,
    ];
    const MODEL_FROM_ITEM_RVA: u32 = 0x04aa_ad00;
    const MODEL_FROM_ITEM_SIG: &[u8] = &[
        0x56, 0x57, 0x48, 0x83, 0xec, 0x28, 0x4c, 0x8b, 0x05,
    ];
    const GET_ALL_STORED_STATES_RVA: u32 = 0x04ab_5700;
    const GET_ALL_STORED_STATES_SIG: &[u8] = &[
        0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x38,
    ];
    const INV_MGR_PTR_RVA: u32 = 0x0a92_2bd8;
    const INV_MGR_GROUP_COUNT: usize = 0x77c8;
    const INV_MGR_GROUPS: usize = 0x77d0;
    const INV_MGR_GROUP_STRIDE: usize = 0x110;
    const GARAGE_MGR_COUNT_RVA: u32 = 0x07bd_56d4;
    const GARAGE_MGR_ARRAY_RVA: u32 = 0x07bd_56d8;
    const GARAGE_MGR_STRIDE: usize = 0xa0;
    const STORED_VEH_COUNT_RVA: u32 = 0x0a4b_9c2c;
    const STORED_VEH_ARRAY_RVA: u32 = 0x0a4b_9c30;
    const VEHICLE_METADATA_CLASS: u32 = 0xdd24_5b9c;

    static VERIFIED: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
    use core::sync::atomic::Ordering::Relaxed;
    let fn_mgr = game_addr(GET_MGR_RVA);
    let fn_list = game_addr(GET_LIST_RVA);
    let fn_estate_list = game_addr(GET_ESTATE_LIST_RVA);
    let fn_inv_id = game_addr(GET_INV_ID_RVA);
    let fn_inv = game_addr(GET_INV_RVA);
    let fn_find_guid = game_addr(FIND_ITEM_BY_GUID_RVA);
    let fn_deliv = game_addr(IS_DELIVERABLE_RVA);
    let fn_model = game_addr(MODEL_FROM_ITEM_RVA);
    let fn_stored = game_addr(GET_ALL_STORED_STATES_RVA);
    let checked = VERIFIED.load(Relaxed);
    if checked == 0 {
        let checks = [
            ("timestamp", crate::link::game_timestamp() == 0x6af7_83d4),
            ("GET_MGR", crate::sys::read_readable(fn_mgr, GET_MGR_SIG.len()) == GET_MGR_SIG),
            ("GET_LIST", crate::sys::read_readable(fn_list, GET_LIST_SIG.len()) == GET_LIST_SIG),
            ("GET_ESTATE_LIST", crate::sys::read_readable(fn_estate_list, GET_ESTATE_LIST_SIG.len()) == GET_ESTATE_LIST_SIG),
            ("GET_INV_ID", crate::sys::read_readable(fn_inv_id, GET_INV_ID_SIG.len()) == GET_INV_ID_SIG),
            ("GET_INV", crate::sys::read_readable(fn_inv, GET_INV_SIG.len()) == GET_INV_SIG),
            ("FIND_ITEM_BY_GUID", crate::sys::read_readable(fn_find_guid, FIND_ITEM_BY_GUID_SIG.len()) == FIND_ITEM_BY_GUID_SIG),
            ("IS_DELIVERABLE", crate::sys::read_readable(fn_deliv, IS_DELIVERABLE_SIG.len()) == IS_DELIVERABLE_SIG),
            ("MODEL_FROM_ITEM", crate::sys::read_readable(fn_model, MODEL_FROM_ITEM_SIG.len()) == MODEL_FROM_ITEM_SIG),
            ("GET_ALL_STORED_STATES", crate::sys::read_readable(fn_stored, GET_ALL_STORED_STATES_SIG.len()) == GET_ALL_STORED_STATES_SIG),
        ];
        let valid = checks.iter().all(|(_, ok)| *ok);
        VERIFIED.store(if valid { 1 } else { 2 }, Relaxed);
        if !valid {
            for (name, ok) in checks {
                if !ok {
                    crate::log!("garage: signature check failed for {name}");
                }
            }
            return Vec::new();
        }
    } else if checked == 2 {
        return Vec::new();
    }

    let get_mgr: unsafe extern "C" fn() -> usize = core::mem::transmute(fn_mgr);
    let get_list: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(fn_list);
    let get_estate_list: unsafe extern "C" fn(usize, u32, u8) -> usize = core::mem::transmute(fn_estate_list);
    let get_inv_id: unsafe extern "C" fn(usize) -> u32 = core::mem::transmute(fn_inv_id);
    let get_inv: unsafe extern "C" fn(usize, u32) -> usize = core::mem::transmute(fn_inv);
    let find_item_by_guid: unsafe extern "C" fn(usize, *const [u64; 2]) -> usize = core::mem::transmute(fn_find_guid);
    let is_deliverable: unsafe extern "C" fn(u32) -> u8 = core::mem::transmute(fn_deliv);
    let model_from_item: unsafe extern "C" fn(u32) -> u64 = core::mem::transmute(fn_model);

    // Collect EVERY protagonist garage manager (active protagonist first so their vehicles lead the list).
    let mut mgrs: Vec<usize> = Vec::new();
    let active_mgr = get_mgr();
    if plausible(active_mgr) {
        mgrs.push(active_mgr);
    }
    let mgr_count = rd::<u32>(game_addr(GARAGE_MGR_COUNT_RVA)) as usize;
    if mgr_count > 0 && mgr_count <= 8 {
        let base = game_addr(GARAGE_MGR_ARRAY_RVA);
        for i in 0..mgr_count {
            let candidate = base + i * GARAGE_MGR_STRIDE;
            if plausible(candidate) && !mgrs.contains(&candidate) {
                mgrs.push(candidate);
            }
        }
    }

    let inv_mgr = rd::<usize>(game_addr(INV_MGR_PTR_RVA));
    let mod_table = VehicleModTable::load();
    let mut out: Vec<OwnedGarageVehicle> = Vec::new();
    let mut seen_ptrs: Vec<usize> = Vec::new();
    let mut meta_no_model = 0usize;

    // Helper: inspect one candidate `CInventoryItem*`. Accepts items with `CVehicleItemMetadata`
    // (`0xDD245B9C`) from any inventory, OR any strict `kind == 1` vehicle item (`model_from_item != 0`)
    // when `allow_without_meta` is true (player/shared/stash inventories).
    let mut try_push_item = |item: usize, inv_id: u32, estate_hint: u32, allow_without_meta: bool| -> bool {
        if !plausible(item) || seen_ptrs.contains(&item) || out.len() >= 128 {
            return false;
        }
        seen_ptrs.push(item);

        let vtbl = rd::<usize>(item);
        if !plausible(vtbl) {
            return false;
        }

        // Read both hashes from `CItemInfo` (`*(item + 0x38)`):
        // - `def_hash` (`[info + 0x08]`): inventory item definition hash (passed to `IS_DELIVERABLE`, `0x02B23F5D`).
        // - `veh_item_hash` (`vtbl[0x30]` = `[info + 0x28]`): vehicle kit/item hash (passed to `0x0A922F20` / `MODEL_FROM_ITEM`, `0x02B2208A`).
        let info = rd::<usize>(item + 0x38);
        let def_hash = if plausible(info) { rd::<u32>(info + 0x08) } else { 0 };
        let mut veh_item_hash = 0u32;
        let get_veh_hash_addr = rd::<usize>(vtbl + 0x30);
        if plausible_at(get_veh_hash_addr, 1) {
            let get_veh_hash: unsafe extern "C" fn(usize, *mut u32) = core::mem::transmute(get_veh_hash_addr);
            get_veh_hash(item, &mut veh_item_hash);
        }
        if veh_item_hash == 0 && plausible(info) {
            veh_item_hash = rd::<u32>(info + 0x28);
        }
        if def_hash == 0 && veh_item_hash == 0 {
            return false;
        }

        // Check `CVehicleItemMetadata` via `vtbl[0x38]` -> `meta->vtbl[0x10] == 0xDD245B9C`
        // (code pointers use 1-byte alignment validation so valid thunks are never rejected).
        let mut veh_meta = 0usize;
        let get_meta_addr = rd::<usize>(vtbl + 0x38);
        if plausible_at(get_meta_addr, 1) {
            let get_meta: unsafe extern "C" fn(usize) -> usize = core::mem::transmute(get_meta_addr);
            let meta = get_meta(item);
            if plausible(meta) {
                let meta_vtbl = rd::<usize>(meta);
                if plausible(meta_vtbl) {
                    let get_class_addr = rd::<usize>(meta_vtbl + 0x10);
                    if plausible_at(get_class_addr, 1) {
                        let get_class: unsafe extern "C" fn(usize) -> u32 = core::mem::transmute(get_class_addr);
                        if get_class(meta) == VEHICLE_METADATA_CLASS {
                            veh_meta = meta;
                        }
                    }
                }
            }
        }

        let mut model = if veh_item_hash != 0 {
            model_from_item(veh_item_hash)
        } else {
            0
        };
        if model == 0 && def_hash != 0 && def_hash != veh_item_hash {
            model = model_from_item(def_hash);
        }
        if veh_meta != 0 {
            if model == 0 && veh_item_hash != 0 {
                model = resolve_vehicle_model_any_kind(veh_item_hash);
            }
            if model == 0 && def_hash != 0 && def_hash != veh_item_hash {
                model = resolve_vehicle_model_any_kind(def_hash);
            }
            if model == 0 {
                let mut direct = 0u64;
                let get_model_addr = rd::<usize>(vtbl + 0x28);
                if plausible_at(get_model_addr, 1) {
                    let get_model: unsafe extern "C" fn(usize, *mut u64) = core::mem::transmute(get_model_addr);
                    get_model(item, &mut direct);
                }
                if direct == 0 && plausible(info) {
                    direct = rd::<u64>(info + 0x20);
                }
                if direct != 0 && lookup_model(direct).is_some_and(|m| m.kind == g::archetype::TYPE_VEHICLE) {
                    model = direct;
                }
            }
            if model == 0 {
                meta_no_model += 1;
                if meta_no_model <= 6 {
                    crate::log!(
                        "garage: vehicle metadata def={:08x} veh={:08x} in inv 0x{:08x} had no resolved model (uid={})",
                        def_hash,
                        veh_item_hash,
                        inv_id,
                        rd::<u32>(veh_meta + 0x14),
                    );
                }
                return false;
            }
        } else if !allow_without_meta || model == 0 {
            return false;
        }

        let item_hash = if veh_item_hash != 0 { veh_item_hash } else { def_hash };
        let guid = [rd::<u64>(item + 0x20), rd::<u64>(item + 0x28)];
        let vehicle_uid = if veh_meta != 0 { rd::<u32>(veh_meta + 0x14) } else { 0 };
        if out.iter().any(|existing| {
            (guid != [0, 0] && existing.guid == guid)
                || (vehicle_uid != 0 && existing.vehicle_uid == vehicle_uid && existing.model == model)
        }) {
            return false;
        }

        let mut estate_hash = if veh_meta != 0 { rd::<u32>(veh_meta + 0x28) } else { 0 };
        if estate_hash == 0 {
            estate_hash = resolve_estate_from_parents(item);
        }
        if estate_hash == 0 {
            estate_hash = estate_hint;
        }
        let slot_id = if veh_meta != 0 { rd::<u32>(veh_meta + 0x0c) } else { 0 };
        let deliverable = (def_hash != 0 && is_deliverable(def_hash) != 0)
            || (veh_item_hash != 0 && veh_item_hash != def_hash && is_deliverable(veh_item_hash) != 0);

        let mut mod_items = Vec::new();
        let mut child_slots = Vec::new();
        let mut mod_resolve_stats = [0u16; 5];
        collect_inventory_children(
            item,
            item_hash,
            6,
            &mod_table,
            &mut mod_items,
            &mut child_slots,
            &mut mod_resolve_stats,
        );
        let mut meta_words = [0u32; 12];
        if veh_meta != 0 {
            for (idx, w) in meta_words.iter_mut().enumerate() {
                *w = rd::<u32>(veh_meta + 0x08 + idx * 4);
            }
        }

        out.push(OwnedGarageVehicle {
            model,
            item_hash,
            preset_hash: 0,
            estate_hash,
            slot_id,
            vehicle_uid,
            inventory_id: inv_id,
            guid,
            mod_items,
            child_slots,
            mod_resolve_stats,
            meta_words,
            deliverable,
        });
        true
    };

    // Source 1: all protagonist garage managers (`mgr + 0x70/0x78`, estates, overflow).
    let mut mgr_inv_ids: Vec<u32> = Vec::new();
    let mut mgr_swiss_added = 0usize;
    let mut mgr_estates_added = 0usize;
    let mut mgr_overflow_added = 0usize;
    for &mgr in &mgrs {
        let inv_id = get_inv_id(mgr);
        if inv_id != u32::MAX && !mgr_inv_ids.contains(&inv_id) {
            mgr_inv_ids.push(inv_id);
        }
        let inv = if inv_id != u32::MAX && plausible(inv_mgr) {
            get_inv(inv_mgr, inv_id)
        } else {
            0
        };
        let inv_tree = if plausible(inv) { rd::<usize>(inv + 0x10) } else { 0 };

        // 1a. `mgr + 0x70 / 0x78` live owned-vehicle SwissTable (`guid -> estate_hash`).
        if plausible(inv_tree) {
            let groups = rd::<u32>(mgr + 0x70) as usize;
            let table = rd::<usize>(mgr + 0x78);
            if groups > 0 && groups <= 4096 && plausible(table) {
                for g in 0..groups {
                    let grp = table + g * 0x190;
                    for slot in 0..16usize {
                        let ctrl = rd::<u8>(grp + slot) as i8;
                        if ctrl >= 0 {
                            let entry = grp + 0x10 + slot * 24;
                            let guid = [rd::<u64>(entry), rd::<u64>(entry + 8)];
                            let estate_hint = rd::<u32>(entry + 16);
                            if guid[0] != 0 || guid[1] != 0 {
                                let item = find_item_by_guid(inv_tree, &guid);
                                if plausible(item) && try_push_item(item, inv_id, estate_hint, true) {
                                    mgr_swiss_added += 1;
                                }
                            }
                        }
                    }
                }
            }
        }

        // 1b. Every owned estate in `mgr + 0x60 / 0x68` -> indoor (1) & outdoor (0) garage containers.
        let mut estates: Vec<u32> = Vec::new();
        {
            let groups = rd::<u32>(mgr + 0x60) as usize;
            let table = rd::<usize>(mgr + 0x68);
            if groups > 0 && groups <= 4096 && plausible(table) {
                for g in 0..groups {
                    let grp = table + g * 0x190;
                    for slot in 0..16usize {
                        let ctrl = rd::<u8>(grp + slot) as i8;
                        if ctrl >= 0 {
                            let entry = grp + 0x10 + slot * 24;
                            let estate_hash = rd::<u32>(entry);
                            if estate_hash != 0 && !estates.contains(&estate_hash) {
                                estates.push(estate_hash);
                            }
                        }
                    }
                }
            }
        }
        for &estate_hash in &estates {
            for indoor in [1u8, 0u8] {
                let container = get_estate_list(mgr, estate_hash, indoor);
                if !plausible(container) {
                    continue;
                }
                let bay_count = rd::<u16>(container + 0x10) as usize;
                let bays = rd::<usize>(container + 0x08);
                if bay_count == 0 || bay_count > 256 || !plausible(bays) {
                    continue;
                }
                for i in 0..bay_count {
                    let bay = rd::<usize>(bays + i * 8);
                    if !plausible(bay) {
                        continue;
                    }
                    if try_push_item(bay, inv_id, estate_hash, true) {
                        mgr_estates_added += 1;
                    }
                    let sub_count = rd::<u16>(bay + 0x10) as usize;
                    let sub_children = rd::<usize>(bay + 0x08);
                    if sub_count > 0 && sub_count <= 256 && plausible(sub_children) {
                        for j in 0..sub_count {
                            let item = rd::<usize>(sub_children + j * 8);
                            if plausible(item) && try_push_item(item, inv_id, estate_hash, true) {
                                mgr_estates_added += 1;
                            }
                        }
                    }
                }
            }
        }

        // 1c. Overflow vehicle storage (`SLOTID_VEHICLE_STORAGE -> 0x6B5ED08C`).
        let overflow = get_list(mgr);
        if plausible(overflow) {
            let count = rd::<u16>(overflow + 0x10) as usize;
            let children = rd::<usize>(overflow + 0x08);
            if count > 0 && count <= 256 && plausible(children) {
                for i in 0..count {
                    let item = rd::<usize>(children + i * 8);
                    if plausible(item) && try_push_item(item, inv_id, 0, true) {
                        mgr_overflow_added += 1;
                    }
                }
            }
        }
    }

    // Source 2: flat SwissTable scan (`inv_tree + 0x60 / 0x68`) of EVERY live `CInventory`
    // (manager inventories first, then all `g::INVENTORY_IDS`, then every entry in `inv_mgr + 0x77C8/0x77D0`).
    let mut live_invs: Vec<(u32, usize, bool)> = Vec::new();
    if plausible(inv_mgr) {
        let mut push_inv = |inv_id: u32, inv_ptr: usize, is_player_inv: bool| {
            if inv_id == u32::MAX || !plausible(inv_ptr) {
                return;
            }
            if let Some(existing) = live_invs.iter_mut().find(|(_, p, _)| *p == inv_ptr) {
                existing.2 |= is_player_inv;
                return;
            }
            live_invs.push((inv_id, inv_ptr, is_player_inv));
        };
        for &inv_id in &mgr_inv_ids {
            push_inv(inv_id, get_inv(inv_mgr, inv_id), true);
        }
        for inv_id in g::INVENTORY_IDS {
            push_inv(inv_id, get_inv(inv_mgr, inv_id), true);
        }
        let inv_groups = rd::<u32>(inv_mgr + INV_MGR_GROUP_COUNT) as usize;
        let inv_table = rd::<usize>(inv_mgr + INV_MGR_GROUPS);
        if inv_groups > 0 && inv_groups <= 4096 && plausible(inv_table) {
            for gi in 0..inv_groups {
                let grp = inv_table + gi * INV_MGR_GROUP_STRIDE;
                for slot in 0..16usize {
                    if (rd::<u8>(grp + slot) as i8) < 0 {
                        continue;
                    }
                    let inv_id = rd::<u32>(grp + 0x10 + slot * 16);
                    let inv_ptr = rd::<usize>(grp + 0x18 + slot * 16);
                    let is_player = mgr_inv_ids.contains(&inv_id) || g::INVENTORY_IDS.contains(&inv_id);
                    push_inv(inv_id, inv_ptr, is_player);
                }
            }
        }
    }

    let mut inv_rows_scanned = 0usize;
    let mut inv_flat_added = 0usize;
    for &(inv_id, inv_ptr, is_player_inv) in &live_invs {
        let inv_tree = rd::<usize>(inv_ptr + inv::CONTAINER);
        if !plausible(inv_tree) {
            continue;
        }
        let n = rd::<u32>(inv_tree + inv::MAP_GROUP_COUNT) as usize;
        let groups = rd::<usize>(inv_tree + inv::MAP_GROUPS);
        if !(1..=4096).contains(&n) || !plausible(groups) {
            continue;
        }
        for gi in 0..n {
            let grp = groups + gi * inv::MAP_GROUP_SIZE;
            for j in 0..16usize {
                if rd::<u8>(grp + j) >= 0x80 {
                    continue;
                }
                let row = rd::<usize>(grp + 16 + j * 24 + 16);
                if !plausible(row) {
                    continue;
                }
                inv_rows_scanned += 1;
                if try_push_item(row, inv_id, 0, is_player_inv) {
                    inv_flat_added += 1;
                }
            }
        }
    }

    // Source 3: live `CVehicleStoredState` pool (`0x0A4B9C2C` / `0x0A4B9C30`).
    // Per `0x024EF4C0` / `0x04AB5700`, `((flags >> 32) & 1) != 0` marks persistent (owned/saved)
    // vehicle states protected from eviction, while `bit 32 == 0` marks temporary states.
    let stored_count = rd::<u32>(game_addr(STORED_VEH_COUNT_RVA)) as usize;
    let stored_arr = rd::<usize>(game_addr(STORED_VEH_ARRAY_RVA));
    let mut stored_persistent_total = 0usize;
    let mut stored_temp_total = 0usize;
    let mut stored_enriched = 0usize;
    let mut stored_added = 0usize;
    let mut temp_fallback: Vec<OwnedGarageVehicle> = Vec::new();
    let default_inv_id = mgr_inv_ids.first().copied().unwrap_or(0);
    if stored_count > 0 && stored_count <= 512 && plausible(stored_arr) {
        for i in 0..stored_count {
            let state = rd::<usize>(stored_arr + i * 8);
            if !plausible(state) {
                continue;
            }
            let flags = rd::<u64>(state);
            let is_persistent = ((flags >> 32) & 1) != 0;
            let is_detailed = (rd::<u8>(state + 0x08) & 4) != 0;
            if is_persistent {
                stored_persistent_total += 1;
            } else {
                stored_temp_total += 1;
            }
            let vehicle_uid = rd::<u32>(state + 0x10);
            let item_hash = rd::<u32>(state + 0x18);
            let preset_hash = rd::<u32>(state + 0x1c);
            if vehicle_uid == 0 || item_hash == 0 {
                continue;
            }
            let mut model = model_from_item(item_hash);
            if model == 0 {
                model = resolve_vehicle_model_any_kind(item_hash);
            }
            if model == 0 {
                continue;
            }

            // Enrich any existing inventory vehicle matching this stored state.
            if let Some(existing) = out.iter_mut().find(|v| {
                (v.vehicle_uid != 0 && v.vehicle_uid == vehicle_uid)
                    || (v.vehicle_uid == 0 && v.item_hash == item_hash && v.preset_hash == 0)
            }) {
                if existing.vehicle_uid == 0 {
                    existing.vehicle_uid = vehicle_uid;
                }
                if existing.preset_hash == 0 {
                    existing.preset_hash = preset_hash;
                }
                stored_enriched += 1;
                continue;
            }

            if out.len() >= 128 {
                continue;
            }
            let entry = OwnedGarageVehicle {
                model,
                item_hash,
                preset_hash,
                estate_hash: 0,
                slot_id: 0,
                vehicle_uid,
                inventory_id: default_inv_id,
                guid: [0, 0],
                mod_items: Vec::new(),
                child_slots: Vec::new(),
                mod_resolve_stats: [0; 5],
                meta_words: [0; 12],
                deliverable: is_deliverable(item_hash) != 0,
            };
            if is_persistent {
                out.push(entry);
                stored_added += 1;
            } else if is_detailed && temp_fallback.len() < 64 {
                temp_fallback.push(entry);
            }
        }
    }
    if out.is_empty() && !temp_fallback.is_empty() {
        stored_added += temp_fallback.len();
        out.extend(temp_fallback);
    }

    crate::log!(
        "garage: scan mgrs={} live_invs={} inv_rows={} added=(mgr_swiss:{mgr_swiss_added}, mgr_estates:{mgr_estates_added}, mgr_overflow:{mgr_overflow_added}, inv_flat:{inv_flat_added}, stored_add:{stored_added}) enriched={stored_enriched} stored_pool=(persist:{stored_persistent_total}, temp:{stored_temp_total}) meta_no_model={meta_no_model} total={}",
        mgrs.len(),
        live_invs.len(),
        inv_rows_scanned,
        out.len(),
    );

    // Put Scooterbros-deliverable vehicles first while keeping stable order within each group.
    out.sort_by_key(|v| !v.deliverable);
    out
}

/// Bakes a `CVehicleSetup` handle from a base vehicle kit item hash and its installed customization
/// part hashes using the game's internal `BakeVehicleSetup` (`0x032E8450`, called by
/// `BAKE_VEHICLE_SETUP_FROM_ITEMS` at `0x04ABCD10` and `0x0261A318`). Pass the returned non-zero
/// handle to `EQUIP_VEHICLE_SETUP_FORCED`, then release it with `CLEANUP_BAKED_VEHICLE_SETUP`.
///
/// # Safety
/// Must be called on the game thread while the world is live.
pub unsafe fn bake_vehicle_setup_from_items(base_item: u32, mod_items: &[u32], preset_hash: u32) -> u32 {
    const BAKE_RVA: u32 = 0x032e_8450;
    const BAKE_SIG: &[u8] = &[
        0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28, 0x44, 0x8b, 0x15, 0x65, 0x7f, 0x1b, 0x07, 0x31,
    ];
    static VERIFIED: core::sync::atomic::AtomicU8 = core::sync::atomic::AtomicU8::new(0);
    use core::sync::atomic::Ordering::Relaxed;
    if base_item == 0 {
        return 0;
    }
    let fn_addr = game_addr(BAKE_RVA);
    let checked = VERIFIED.load(Relaxed);
    if checked == 0 {
        let ok = crate::link::game_timestamp() == 0x6af7_83d4
            && crate::sys::read_readable(fn_addr, BAKE_SIG.len()) == BAKE_SIG;
        VERIFIED.store(if ok { 1 } else { 2 }, Relaxed);
        if !ok {
            crate::log!("garage: signature check failed for BAKE_VEHICLE_SETUP (0x032E8450)");
            return 0;
        }
    } else if checked == 2 {
        return 0;
    }

    #[repr(C)]
    struct AtArrayU32 {
        cap: u32,
        count: u32,
        ptr: *const u32,
    }
    let count = mod_items.len().min(256) as u32;
    let arr = AtArrayU32 {
        cap: count,
        count,
        ptr: if count == 0 { core::ptr::null() } else { mod_items.as_ptr() },
    };
    let mut out_id = 0u32;
    let bake: unsafe extern "C" fn(*mut u32, u32, *const AtArrayU32, u32) = core::mem::transmute(fn_addr);
    bake(&mut out_id, base_item, &arr, preset_hash);
    out_id
}

fn select_vehicle_shop_parts(reserved: &[u32], candidates: impl Iterator<Item = (u32, u32)>) -> Vec<u32> {
    let mut parts = Vec::new();
    let mut slots = reserved.to_vec();
    for (slot, hash) in candidates {
        if hash != 0 && !slots.contains(&slot) {
            slots.push(slot);
            parts.push(hash);
        }
    }
    parts
}

#[cfg(test)]
#[test]
fn vehicle_shop_respects_reserved_categories_and_first_physical_part() {
    let parts = select_vehicle_shop_parts(&[1, 3], [(1, 10), (2, 20), (2, 21), (3, 30), (4, 40)].into_iter());
    assert_eq!(parts, [20, 40]);
}

// --- Damage ----------------------------------------------------------------------------------------------

/// The ped's damage multipliers, or `None` if it has none set (all 1.0).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn damage_multipliers(ped: usize) -> Option<[f32; g::damage::TYPES]> {
    let comp = game_fn!(g::PED_COMPONENT_32, fn(u32) -> usize)(entity_id(ped));
    if comp == 0 {
        return None;
    }
    let block = rd::<usize>(comp + g::damage::MULTIPLIERS);
    if block == 0 {
        return None;
    }
    let mut out = [1.0; g::damage::TYPES];
    for (t, v) in out.iter_mut().enumerate() {
        *v = rd::<f32>(block + g::damage::FIRST + g::damage::STRIDE * t);
    }
    Some(out)
}

/// Sets the ped's damage multiplier for each damage type.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn set_damage_multipliers(ped: usize, values: &[f32; g::damage::TYPES]) {
    let set = game_fn!(g::PED_SET_DAMAGE_MULTIPLIER, fn(usize, i32, f32));
    for (t, &v) in values.iter().enumerate() {
        set(ped, t as i32, v);
    }
}

// --- Models ----------------------------------------------------------------------------------------------

/// A vehicle model the game defines: its hash and the text labels of its name and make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VehicleModelEntry {
    pub hash: u64,
    pub name_label: u32,
    pub make_label: u32,
}

/// Every vehicle model the game defines, whether or not it is streamed in. Walk it on the thread
/// that runs actions (the pool has no lock; it only changes while content loads).
pub fn vehicle_models() -> Vec<VehicleModelEntry> {
    Pool::VehicleModels
        .live()
        .into_iter()
        .filter_map(|mi| unsafe {
            if rd::<u8>(mi + archetype::MODEL_TYPE) & archetype::MODEL_TYPE_MASK != archetype::TYPE_VEHICLE {
                return None;
            }
            Some(VehicleModelEntry {
                hash: rd::<u64>(mi + archetype::MODEL_HASH),
                name_label: rd::<u32>(mi + g::vehicle_model::NAME_LABEL),
                make_label: rd::<u32>(mi + g::vehicle_model::MAKE_LABEL),
            })
        })
        .collect()
}

/// The vehicle type in a vehicle model (0 car, 1 plane, 2 quad, 5 helicopter, 6 blimp, 7 bike,
/// 8 bicycle, 9 boat, 10 canoe, 11 rowing boat, 12-14 train; Menyoo DX12's `model_info_veh_type`).
pub const VEHICLE_MODEL_TYPE: usize = 0x1DC;

/// Every vehicle model's hash, type ([`VEHICLE_MODEL_TYPE`]) and class (the game's `VC_*` order:
/// 0 compact, 1 sedan, 2 SUV, 3 coupe, 4 muscle, 5 sports classic, 6 sports, 7 super,
/// 8 motorcycle, 9 off-road, 10 industrial, 11 utility, 12 van, 13 cycle, 14 boat,
/// 15 helicopter, 16 plane, 17 service, 18 emergency, 19 military, 20 commercial, 21 rail,
/// 23 cart, 29 pickup; others unnamed), and where the class was found (`None`: not found, every
/// class is then 255).
///
/// The class's place in the model isn't known for this build, so it is found the first time: the
/// byte that reads 15 for every helicopter, 16 for every plane, 14 for boats and 13 for bicycles
/// (their classes), and varies across cars.
pub fn vehicle_kinds() -> (Option<usize>, Vec<(u64, u8, u8)>) {
    let mis: Vec<usize> = Pool::VehicleModels
        .live()
        .into_iter()
        .filter(|&mi| unsafe { rd::<u8>(mi + archetype::MODEL_TYPE) & archetype::MODEL_TYPE_MASK == archetype::TYPE_VEHICLE })
        .collect();
    let list = mis
        .iter()
        .map(|&mi| unsafe {
            (
                rd::<u64>(mi + archetype::MODEL_HASH),
                rd::<u8>(mi + VEHICLE_MODEL_TYPE),
                rd::<u8>(mi + g::VEHICLE_MODEL_CLASS) & g::VEHICLE_MODEL_CLASS_MASK,
            )
        })
        .collect();
    (Some(g::VEHICLE_MODEL_CLASS), list)
}

/// The text for a label in the player's language, or `None` if no loaded text block has it.
pub fn text(label: u32) -> Option<alloc::string::String> {
    const MAX: usize = 512;
    let p = game_fn!(g::TEXT_GET_STRING, fn(u32, u8) -> *const u8)(label, 1);
    if p.is_null() {
        return None;
    }
    // SAFETY: a NUL-terminated string in a loaded text block; copied at once, bounded.
    let bytes = unsafe {
        let mut n = 0;
        while n < MAX && *p.add(n) != 0 {
            n += 1;
        }
        core::slice::from_raw_parts(p, n)
    };
    (!bytes.is_empty()).then(|| alloc::string::String::from_utf8_lossy(bytes).into_owned())
}

/// What a model hash resolves to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: u32,
    pub kind: u8,
}

/// Looks a 64-bit model hash up. `None` if the game has no such model.
pub fn lookup_model(hash: u64) -> Option<ModelInfo> {
    let f = game_fn!(g::GET_ARCHETYPE_FROM_HASH, fn(u64, *mut u32, u8) -> usize);
    let mut id = archetype::INVALID_MODEL_ID;
    let arch = f(hash, &mut id, 0);
    if arch == 0 || id & archetype::INVALID_MODEL_ID == archetype::INVALID_MODEL_ID {
        return None;
    }
    let kind = unsafe { rd::<u8>(arch + archetype::MODEL_TYPE) } & archetype::MODEL_TYPE_MASK;
    Some(ModelInfo { id, kind })
}

/// Checks an archived factory preset against the model's runtime variation data.
pub fn vehicle_supports_variation(hash: u64, variation: u32) -> bool {
    let Some(info) = lookup_model(hash).filter(|info| info.kind == archetype::TYPE_VEHICLE) else {
        return false;
    };
    let descriptor = game_fn!(g::VEHICLE_VARIATION_MODEL, fn(u32) -> usize)(info.id);
    if !plausible(descriptor) || variation == 0 {
        return false;
    }
    let variation_model = unsafe { rd::<usize>(descriptor + 0x60) };
    plausible(variation_model)
        && game_fn!(g::VEHICLE_VARIATION_MATCH, fn(u32, u32, u32, usize) -> bool)(0, 0, variation, variation_model)
}

/// Every model the game defines, as `(hash, kind)` (kind: [`archetype::MODEL_TYPE_MASK`] bits; ped
/// and vehicle values are in [`archetype`]), whether or not it is loaded. Read from the game's own
/// archetype map; each hash is checked through the game's lookup.
pub fn all_models() -> Vec<(u64, u8)> {
    use g::archetype_map as am;
    let mut out = Vec::new();
    // SAFETY: the map is a game global pinned by a verified site; counts and pointers are checked.
    unsafe {
        let map = game_addr(g::ARCHETYPE_MAP);
        let buckets = rd::<u32>(map + am::BUCKETS) as usize;
        if buckets == 0 || buckets > 1 << 20 {
            return out;
        }
        for b in 0..buckets {
            let bucket = map + am::FIRST + am::BUCKET_SIZE * b;
            let n = rd::<u32>(bucket + am::KEY_COUNT) as usize;
            let keys = rd::<usize>(bucket + am::KEYS);
            if n == 0 || n > 1 << 16 || !plausible(keys) {
                continue;
            }
            for k in 0..n {
                let hash = rd::<u64>(keys + 8 * k);
                if let Some(info) = lookup_model(hash) {
                    out.push((hash, info.kind));
                }
            }
        }
    }
    out
}

/// Whether a model's data is streamed in.
pub fn model_loaded(id: u32) -> bool {
    game_fn!(g::HAS_MODEL_LOADED, fn(u32) -> u8)(id) != 0
}

/// Asks the streaming system for a model, the way the script request-model command does. Returns
/// the request word (0 if the game refused); the request holds the model in memory until
/// [`release_model_request`]. Non-blocking: poll [`model_request_loaded`] or [`model_loaded`].
pub fn request_model(id: u32) -> u16 {
    request_model_inner(id, game_addr(g::MODEL_REQUEST_DEFAULTS), false)
}

fn request_model_inner(id: u32, outfit: usize, with_outfit: bool) -> u16 {
    #[repr(C, align(16))]
    struct Zero16([u8; 16]);
    let f = game_fn!(g::MODEL_REQUEST, fn(*mut u16, *const u32, usize, *const u32, u8, u8, u8, *const Zero16));
    let mut word = 0u16;
    let zero = 0u32;
    let extra = Zero16([0; 16]);
    f(&mut word, &id, outfit, &zero, g::model_request::FLAGS_SCRIPT, 1, u8::from(with_outfit), &extra);
    word
}

#[repr(C, align(16))]
struct PedOutfitId([u32; 4]);

/// A streaming hold for one model and outfit. The game owns the streamed assets.
pub struct PedOutfitRequest {
    id: u32,
    outfit: PedOutfitId,
    word: u16,
}

impl PedOutfitRequest {
    pub fn ready(&self) -> bool {
        game_fn!(g::PED_OUTFIT_LOADED, fn(u32, *const PedOutfitId, u32) -> u8)(self.id, &self.outfit, 0) != 0
    }

    pub fn create(&self, at: Vec3, heading: f32) -> usize {
        let [a, b, c, _] = self.outfit.0;
        create_ped_impl(self.id, at, heading, Some([a, b, c]))
    }
}

impl Drop for PedOutfitRequest {
    fn drop(&mut self) {
        release_model_request(self.word);
    }
}

/// Asks for the files of the look at `look` for model `id`, without waiting. The word holds them
/// until [`release_model_request`].
///
/// # Safety
/// `look` points at the 16 bytes of a look.
pub unsafe fn request_look(id: u32, look: usize) -> Option<u16> {
    let word = request_model_inner(id, look, true);
    (word & g::model_request::INDEX_MASK != 0).then_some(word)
}

pub fn request_population_outfit(id: u32) -> Option<PedOutfitRequest> {
    let mut outfit = PedOutfitId([0; 4]);
    game_fn!(g::PED_POPULATION_OUTFIT, fn(*mut PedOutfitId, u32, usize) -> usize)(&mut outfit, id, 0);
    if outfit.0[0] == 0 {
        return None;
    }
    let word = request_model_inner(id, &outfit as *const PedOutfitId as usize, true);
    (word & g::model_request::INDEX_MASK != 0).then(|| PedOutfitRequest { id, outfit, word })
}

/// The ped models by the hash their outfits are filed under, sorted: `(hash, model number)`.
static PEDS_BY_WARDROBE: crate::sys::Mutex<Vec<(u32, u32)>> = crate::sys::Mutex::new(Vec::new());

fn ped_of_wardrobe(filed: u32) -> Option<u32> {
    let mut peds = PEDS_BY_WARDROBE.lock();
    if peds.is_empty() {
        let find = game_fn!(g::GET_ARCHETYPE_FROM_HASH, fn(u64, *mut u32, u8) -> usize);
        for (hash, _) in all_models().into_iter().filter(|(_, kind)| *kind == archetype::TYPE_PED) {
            let mut id = archetype::INVALID_MODEL_ID;
            let record = find(hash, &mut id, 0);
            if plausible(record) {
                // SAFETY: a ped model's record, as Character Swap reads it.
                peds.push((unsafe { rd::<u32>(record + g::MODEL_RECORD_WARDROBE) }, id & archetype::INVALID_MODEL_ID));
            }
        }
        peds.sort_unstable();
    }
    peds.binary_search_by_key(&filed, |&(hash, _)| hash).ok().map(|at| peds[at].1)
}

/// Has the game load one outfit of a ped model: `filed` is the hash the model's outfits are filed
/// under, `outfit` the outfit's own.
pub fn request_wardrobe_outfit(filed: u32, outfit: u32) -> Option<PedOutfitRequest> {
    let id = ped_of_wardrobe(filed)?;
    let mut look = PedOutfitId([0; 4]);
    game_fn!(g::MY_LOOKUP_OUTFIT, fn(*mut PedOutfitId, u32, u32) -> usize)(&mut look, id, outfit);
    if look.0[0] != outfit {
        return None;
    }
    let word = request_model_inner(id, &look as *const PedOutfitId as usize, true);
    (word & g::model_request::INDEX_MASK != 0).then(|| PedOutfitRequest { id, outfit: look, word })
}

/// Whether a content tag is currently enabled. Only called from a live action.
pub fn outfit_tag_enabled(tag: u64) -> Option<bool> {
    let set = game_addr(g::OUTFIT_TAG_SET);
    // SAFETY: the enabled-tag list and its layout are pinned by the two tag functions.
    unsafe {
        let count = rd::<u32>(set + 4) as usize;
        let data = rd::<usize>(set + 8);
        (count <= 4096 && (count == 0 || plausible(data))).then(|| {
            (0..count).any(|index| rd::<u64>(data + index * 8) == tag)
        })
    }
}

pub fn set_outfit_tag(tag: u64, enabled: bool) {
    let site = if enabled { g::OUTFIT_TAG_ENABLE } else { g::OUTFIT_TAG_DISABLE };
    game_fn!(site, fn(u64))(tag);
}

/// Whether the model a request word holds is in memory.
pub fn model_request_loaded(word: u16) -> bool {
    if word & g::model_request::INDEX_MASK == 0 {
        return false;
    }
    let w = word;
    game_fn!(g::MODEL_REQUEST_LOADED, fn(*const u16) -> u8)(&w) != 0
}

/// Drops a model request.
pub fn release_model_request(word: u16) {
    let mut w = word;
    game_fn!(g::MODEL_REQUEST_RELEASE, fn(*mut u16))(&mut w);
}

// --- Streaming focus and collision ----------------------------------------------------------------------

/// Makes the world stream around `at` (moving at `velocity`) instead of around the player, until
/// [`clear_streaming_focus`].
pub fn set_streaming_focus(at: Vec3, velocity: Vec3) {
    let p = Float4([at.x, at.y, at.z, 0.0]);
    let v = Float4([velocity.x, velocity.y, velocity.z, 0.0]);
    game_fn!(g::FOCUS_SET_POS, fn(*const Float4, *const Float4))(&p, &v);
}

/// The raw focus state (to put back later with [`restore_streaming_focus`]).
pub fn streaming_focus_state() -> [u8; g::FOCUS_STATE_SIZE] {
    // SAFETY: a game global pinned by a verified site.
    unsafe { rd(game_addr(g::FOCUS_STATE)) }
}

/// Puts back a focus state read with [`streaming_focus_state`].
pub fn restore_streaming_focus(state: [u8; g::FOCUS_STATE_SIZE]) {
    // SAFETY: as above; plain data the game reads each frame.
    unsafe { wr(game_addr(g::FOCUS_STATE), state) }
}

/// Streaming follows the player again.
pub fn clear_streaming_focus() {
    game_fn!(g::FOCUS_CLEAR, fn())();
}

/// Asks the collision streaming to load the collision at `at` (one-shot; repeat while waiting).
pub fn request_collision_at(at: Vec3) {
    let p = Float4([at.x, at.y, at.z, 0.0]);
    game_fn!(g::COLLISION_REQUEST_AT, fn(*const Float4))(&p);
}

// --- Named asset stores --------------------------------------------------------------------------------

/// A named asset store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetStore {
    /// Animation (clip) dictionaries (32-bit name hashes).
    AnimDicts,
    /// Particle effect assets (32-bit name hashes).
    ParticleAssets,
    /// Texture dictionaries (64-bit name hashes).
    TextureDicts,
}

impl AssetStore {
    fn addr(self) -> usize {
        game_addr(match self {
            AssetStore::AnimDicts => g::CLIP_STORE,
            AssetStore::ParticleAssets => g::PTFX_ASSET_STORE,
            AssetStore::TextureDicts => g::TXD_STORE,
        })
    }

    fn wide(self) -> bool {
        self == AssetStore::TextureDicts
    }

    /// `(entry size, offset of slot, offset of next)`.
    fn entry(self) -> (usize, usize, usize) {
        use g::asset_store as s;
        if self.wide() {
            (s::WIDE_ENTRY_SIZE, 8, 12)
        } else {
            (s::ENTRY_SIZE, 4, 8)
        }
    }

    /// The store's key for a name hash (animation dictionaries resolve aliases first).
    fn key(self, hash: u64) -> u64 {
        if self == AssetStore::AnimDicts && hash != 0 {
            let mut out = hash as u32;
            game_fn!(g::CLIP_DICT_ALIAS, fn(*mut u32, u32))(&mut out, hash as u32);
            out as u64
        } else if self.wide() {
            hash
        } else {
            hash & 0xFFFF_FFFF
        }
    }

    /// # Safety
    /// `e` must be an entry of this store.
    unsafe fn entry_key(self, e: usize) -> u64 {
        if self.wide() {
            rd::<u64>(e)
        } else {
            rd::<u32>(e) as u64
        }
    }

    /// `(buckets, bucket count, entries)` if the map is up.
    fn map(self) -> Option<(usize, u32, usize)> {
        use g::asset_store as s;
        let store = self.addr();
        // SAFETY: a game global pinned by a verified site.
        unsafe {
            let buckets = rd::<usize>(store + s::BUCKETS);
            let n = rd::<u32>(store + s::BUCKET_COUNT);
            let entries = rd::<usize>(store + s::ENTRIES);
            (n != 0 && n <= 1 << 20 && plausible(buckets) && plausible(entries)).then_some((buckets, n, entries))
        }
    }

    /// The streaming object of the asset named `hash`, or `None` if the store has no such asset.
    pub fn object(self, hash: u64) -> Option<u32> {
        use g::asset_store as s;
        let key = self.key(hash);
        let (buckets, n, entries) = self.map()?;
        if key == 0 {
            return None;
        }
        let (size, slot_at, next_at) = self.entry();
        // SAFETY: indexes come from the game's own map; chains are bounded.
        unsafe {
            let mut i = rd::<u32>(buckets + 4 * (key % n as u64) as usize);
            for _ in 0..4096 {
                if i == u32::MAX {
                    return None;
                }
                let e = entries + size * i as usize;
                if self.entry_key(e) == key {
                    let slot = rd::<u32>(e + slot_at);
                    if slot == u32::MAX || slot & s::SLOT_MASK == s::SLOT_MASK {
                        return None;
                    }
                    return Some(rd::<u32>(self.addr() + s::BASE).wrapping_add(slot & s::SLOT_MASK));
                }
                i = rd::<u32>(e + next_at);
            }
            None
        }
    }

    /// The name hashes of every asset in the store.
    pub fn names(self) -> Vec<u64> {
        let mut out = Vec::new();
        let Some((buckets, n, entries)) = self.map() else { return out };
        let (size, _, next_at) = self.entry();
        // SAFETY: as in `object`.
        unsafe {
            for b in 0..n as usize {
                let mut i = rd::<u32>(buckets + 4 * b);
                for _ in 0..4096 {
                    if i == u32::MAX {
                        break;
                    }
                    let e = entries + size * i as usize;
                    out.push(self.entry_key(e));
                    i = rd::<u32>(e + next_at);
                }
            }
        }
        out
    }
}

/// Asks the streaming engine for an object and marks it held, as the script asset requests do.
pub fn request_streaming_object(object: u32) {
    game_fn!(g::STREAMING_REQUEST, fn(u32, u16, u32))(object, g::STREAMING_PRIORITY_SCRIPT, g::STREAMING_FLAG_SCRIPT);
    game_fn!(g::STREAMING_SET_FLAGS, fn(u32, u32))(object, g::STREAMING_FLAG_SCRIPT);
}

/// Whether a streaming object is in memory.
pub fn streaming_object_loaded(object: u32) -> bool {
    let o = object;
    game_fn!(g::STREAMING_HAS_LOADED, fn(*const u32) -> u8)(&o) != 0
}

/// Drops the hold [`request_streaming_object`] put on an object.
pub fn release_streaming_object(object: u32) {
    game_fn!(g::STREAMING_CLEAR_FLAGS, fn(u32, u32))(object, g::STREAMING_FLAG_SCRIPT);
}

/// Whether an entity has a render drawable loaded.
pub unsafe fn entity_drawable_ready(entity: usize) -> bool {
    plausible(rd::<usize>(entity + g::ENTITY_DRAWABLE))
}

// --- Peds ------------------------------------------------------------------------------------------------

/// Creates a ped synchronously, with the params filled like the game's create-ped-inside-vehicle
/// command. Returns the `CPed*`, or 0 if the game refused (pool full, model not loaded).
///
/// The model must be a loaded ped model (see [`lookup_model`], [`model_loaded`]).
pub fn create_ped(model_id: u32, at: Vec3, heading: f32) -> usize {
    create_ped_impl(model_id, at, heading, None)
}

fn create_ped_impl(model_id: u32, at: Vec3, heading: f32, outfit: Option<[u32; 3]>) -> usize {
    use g::ped_params as pp;
    let init = game_fn!(g::PED_PARAMS_INIT, fn(*mut u8, *const u32, *const [f32; 16]));
    let create = game_fn!(g::CREATE_PED_FROM_PARAMS, fn(*mut u8) -> usize);
    let post = game_fn!(g::PED_POST_CREATE, fn(usize, i32, u8));
    let release_ref = game_fn!(g::STREAMING_REF_RELEASE, fn(usize, usize));
    #[repr(C, align(32))]
    struct Mtx([f32; 16]);
    let [r, f, u] = math::basis(heading);
    let m = Mtx([r.x, r.y, r.z, 0.0, f.x, f.y, f.z, 0.0, u.x, u.y, u.z, 0.0, at.x, at.y, at.z, 0.0]);
    let mut params = Block::<{ pp::SIZE }>::new();
    let id = model_id;
    init(params.ptr(), &id, &m.0);
    params.put(pp::KIND, pp::KIND_VALUE);
    params.put(pp::SOURCE, pp::SOURCE_VALUE);
    params.put(pp::ENTITY_TYPE, pp::ENTITY_TYPE_VALUE);
    if let Some(outfit) = outfit {
        params.put(pp::OUTFIT, outfit);
    }
    params.put(pp::FLAG_60, 0u8);
    params.put(pp::FLAG_64, 1u8);
    params.put(pp::FLAG_69, 1u8);
    crate::character_swap::set_our_build(outfit.is_some());
    let ped = create(params.ptr());
    crate::character_swap::set_our_build(false);
    if ped != 0 {
        post(ped, 0, 0);
    }
    // SAFETY: fields of our own block, filled in by the game.
    unsafe {
        let base = params.ptr() as usize;
        let r = rd::<usize>(base + pp::REF);
        if r != 0 {
            release_ref(r, base + pp::REF);
        }
        wr::<usize>(base + pp::REF, 0);
        let obj = rd::<usize>(base + pp::RELEASE_OBJ);
        if plausible(obj) {
            let vt = rd::<usize>(obj);
            let rel: extern "C" fn(usize) = core::mem::transmute(rd::<usize>(vt + pp::RELEASE_OBJ_VT_SLOT));
            rel(obj);
        }
    }
    ped
}

// --- Objects ---------------------------------------------------------------------------------------------

/// Creates an object (a prop) of a loaded model at `at`, facing `heading`, the way the game's own
/// object spawners do. Returns the `CObject*`, or 0 if the game refused (pool full, unknown model).
pub fn create_object(model_hash: u64, at: Vec3, heading: f32) -> usize {
    #[repr(C, align(32))]
    struct Mtx([[f32; 4]; 4]);
    let [r, f, u] = math::basis(heading);
    let m = Mtx([[r.x, r.y, r.z, 0.0], [f.x, f.y, f.z, 0.0], [u.x, u.y, u.z, 0.0], [at.x, at.y, at.z, 0.0]]);
    // SAFETY: a game global pinned by a verified site.
    let owner = unsafe { rd::<u32>(game_addr(g::SCRIPT_OWNER_DEFAULT)) };
    game_fn!(g::OBJECT_CREATE_AT, fn(u64, *const Mtx, u32, u32) -> usize)(model_hash, &m, 1, owner)
}

/// A live object of this model that has its drawable: proof that the model's data is in memory.
/// The model store only tracks models with a streaming request (peds and vehicles), so props in the
/// world read as "not loaded" there; this is the check for them.
pub fn object_model_in_use(model_hash: u64) -> Option<usize> {
    Pool::Objects.live().into_iter().find(|&o| {
        // SAFETY: `live` only lists live pool slots.
        unsafe { model_of(o) == model_hash && rd::<usize>(o + g::ENTITY_DRAWABLE) != 0 }
    })
}

/// Removes an object (the game finishes it shortly after).
///
/// # Safety
/// `obj` must be a live `CObject`.
pub unsafe fn delete_object(obj: usize) {
    game_fn!(g::OBJECT_DESTROY, fn(usize))(obj);
}

/// Queues a ped for deletion (the game removes it shortly after).
///
/// # Safety
/// `ped` must be a live `CPed` that is not the player.
pub unsafe fn delete_ped(ped: usize) {
    game_fn!(g::PED_DELETE, fn(usize, u8))(ped, 0);
}

// --- Vehicles --------------------------------------------------------------------------------------------

/// The params block of a created vehicle. The world entity manager keeps a pointer to it for a
/// while, so it must live [`vp::KEEP_MS`] before [`VehicleParams::cleanup`].
#[repr(C, align(32))]
pub struct VehicleParams([u8; vp::SIZE]);

impl VehicleParams {
    fn addr(&mut self) -> usize {
        self.0.as_mut_ptr() as usize
    }

    /// Releases what the game put in the block, in the order the game's own creator does.
    pub fn cleanup(mut self: Box<Self>) {
        let p = self.addr();
        let sub_dtor = game_fn!(g::VEH_PARAMS_SUB_DTOR, fn(usize));
        let release = game_fn!(g::VEH_PARAMS_RELEASE, fn(usize));
        let free = game_fn!(g::GAME_FREE, fn(usize));
        unsafe {
            let q = p + vp::SUB_OBJECT;
            wr::<u64>(q + vp::SUB_OBJECT_TAG, vp::SUB_OBJECT_TAG_VALUE);
            sub_dtor(q);
            wr::<u64>(p + vp::BUFFER_A_TAG, vp::BUFFER_A_TAG_VALUE);
            wr::<u32>(p + vp::BUFFER_A_LEN, 0);
            let a = rd::<usize>(p + vp::BUFFER_A);
            if a != 0 {
                free(a);
            }
            wr::<u32>(p + vp::BUFFER_A_CAP, 0);
            wr::<u64>(p + vp::BUFFER_A, 0);
            release(rd::<usize>(p + vp::RESOURCE));
            wr::<u32>(p + vp::BUFFER_B_LEN, 0);
            let b = rd::<usize>(p + vp::BUFFER_B);
            if b != 0 {
                free(b);
            }
        }
    }
}

/// Creates a vehicle synchronously, the way vehicle population does, with the params filled like
/// the game's script vehicle creator. Returns the `CVehicle*` and, when the world kept a pointer to
/// them, the params (to clean up later). `None` if the game refused (pool full, model not loaded).
///
/// The model must be a loaded vehicle model (see [`lookup_model`], [`model_loaded`]).
pub fn create_vehicle(model_id: u32, at: Vec3, heading: f32) -> Option<(usize, Option<Box<VehicleParams>>)> {
    let ctor = game_fn!(g::VEH_PARAMS_CTOR, fn(usize));
    let create = game_fn!(g::CREATE_VEHICLE_FROM_PARAMS, fn(usize) -> usize);
    let register = game_fn!(g::WORLD_REGISTER_NEW_ENTITY, fn(usize, usize, usize, i32) -> u8);
    // On the heap: the world manager keeps a pointer to the params after registration.
    let mut params = Box::new(VehicleParams([0; vp::SIZE]));
    let p = params.addr();
    ctor(p);
    let [r, f, u] = math::basis(heading);
    unsafe {
        for &(off, v) in vp::DEFAULTS {
            match v {
                vp::Value::U8(x) => wr(p + off, x),
                vp::Value::U16(x) => wr(p + off, x),
                vp::Value::U32(x) => wr(p + off, x),
                vp::Value::F32(x) => wr(p + off, x),
            }
        }
        wr::<u32>(p + vp::MODEL_ID, model_id);
        wr::<u64>(p + vp::KIND, vp::KIND_VALUE);
        wr::<u16>(p + vp::ENTITY_TYPE, vp::ENTITY_TYPE_VALUE);
        for (i, row) in [r, f, u, at].into_iter().enumerate() {
            wr::<[f32; 4]>(p + vp::MATRIX + 16 * i, [row.x, row.y, row.z, 0.0]);
        }
        let counter = game_addr(g::VEHICLE_COUNTER);
        let c = rd::<u32>(counter).wrapping_add(1);
        wr::<u32>(counter, c);
        wr::<u32>(p + vp::COUNTER, c);
        wr::<u8>(p + vp::HAS_VARIATION, 0);
    }
    let veh = create(p);
    if veh == 0 {
        params.cleanup();
        return None;
    }
    // As vehicle population does next: hand the vehicle (and its params) to the world entity
    // manager, which finishes setting it up.
    let world = unsafe { rd::<usize>(game_addr(g::WORLD_ENTITY_MANAGER)) };
    if world != 0 && register(world, veh, p, -1) != 0 {
        Some((veh, Some(params)))
    } else {
        params.cleanup();
        Some((veh, None))
    }
}

/// Data for the game's do-nothing functors (never read: every slot is [`g::FUNCTOR_NOOP`]).
static FUNCTOR_DATA: u8 = 0;

static NEXT_FACTORY_VEHICLE: AtomicU64 = AtomicU64::new(1);
static FACTORY_VEHICLES: crate::sys::Mutex<BTreeMap<u64, Option<usize>>> =
    crate::sys::Mutex::new(BTreeMap::new());

/// Tracks one asynchronous factory request. The game copies the token into its callback storage.
pub struct FactoryVehicle(u64);

impl FactoryVehicle {
    pub fn result(&self) -> Option<usize> {
        FACTORY_VEHICLES.lock().get(&self.0).copied().flatten()
    }
}

impl Drop for FactoryVehicle {
    fn drop(&mut self) {
        FACTORY_VEHICLES.lock().remove(&self.0);
    }
}

extern "C" fn copy_factory_token(dst: *mut u64, src: *const u64) {
    // The factory passes the destination for an inline context and our original context.
    if plausible(dst as usize) && plausible(src as usize) {
        unsafe { dst.write_unaligned(src.read_unaligned()) };
    }
}

extern "C" fn factory_vehicle_ready(ctx: *const u64, _: usize, vehicle: usize) {
    record_factory_result(ctx, if plausible(vehicle) { vehicle } else { 0 });
}

extern "C" fn factory_vehicle_failed(ctx: *const u64, _: usize, _: usize) {
    record_factory_result(ctx, 0);
}

fn record_factory_result(ctx: *const u64, vehicle: usize) {
    if plausible(ctx as usize) {
        let token = unsafe { ctx.read_unaligned() };
        if let Some(result) = FACTORY_VEHICLES.lock().get_mut(&token) {
            *result = Some(vehicle);
        }
    }
}

/// Queues a complete factory spawn, with the model's default setup or a specific saved setup.
pub fn request_factory_vehicle(
    model_id: u32, config: Option<(u32, u32)>, at: Vec3, heading: f32,
) -> Option<FactoryVehicle> {
    let token = FactoryVehicle(NEXT_FACTORY_VEHICLE.fetch_add(1, Ordering::Relaxed));
    FACTORY_VEHICLES.lock().insert(token.0, None);
    let ctx = &token.0 as *const u64 as usize;
    let copy = copy_factory_token as *const () as usize;
    let noop = game_addr(g::FUNCTOR_NOOP.rva);
    let ready = [ctx, factory_vehicle_ready as *const () as usize, copy, noop];
    let failed = [ctx, factory_vehicle_failed as *const () as usize, copy, noop];
    let request = queue_vehicle(model_id, config, at, heading, &ready, &failed);
    (request != -1).then_some(token)
}

/// Asks the game to create a vehicle of model `model_id` in configuration `config` (second choice
/// `second`, 0 for none) at `at`, facing `heading` (radians), the way the built-in vehicle cheats
/// queue theirs: no running script needed. The game streams the configuration's look in and
/// creates the vehicle a moment later, fully dressed (livery, parts, wheels). Returns the request
/// id, or -1 if the game refused. The model must be loaded.
pub fn request_vehicle_configured(model_id: u32, config: u32, second: u32, at: Vec3, heading: f32) -> i32 {
    let noop = game_addr(g::FUNCTOR_NOOP.rva);
    let functor = [&FUNCTOR_DATA as *const u8 as usize, noop, noop, noop];
    queue_vehicle(model_id, Some((config, second)), at, heading, &functor, &functor)
}

fn queue_vehicle(
    model_id: u32, config: Option<(u32, u32)>, at: Vec3, heading: f32,
    ready: &[usize; 4], failed: &[usize; 4],
) -> i32 {
    let ctor = game_fn!(g::VEH_PARAMS_CTOR, fn(usize));
    let request = game_fn!(g::VEHICLE_REQUEST_CREATE, fn(*const [usize; 4], *const [usize; 4], usize, *const [usize; 4]) -> i32);
    let mut params = Box::new(VehicleParams([0; vp::SIZE]));
    let p = params.addr();
    ctor(p);
    let [r, f, u] = math::basis(heading);
    // SAFETY: our own params block, laid out as the script creator fills it.
    unsafe {
        for &(off, v) in vp::DEFAULTS {
            match v {
                vp::Value::U8(x) => wr(p + off, x),
                vp::Value::U16(x) => wr(p + off, x),
                vp::Value::U32(x) => wr(p + off, x),
                vp::Value::F32(x) => wr(p + off, x),
            }
        }
        wr::<u32>(p + vp::MODEL_ID, model_id);
        wr::<u64>(p + vp::KIND, vp::FACTORY_KIND_VALUE);
        wr::<u8>(p + vp::FACTORY_REASON, 9);
        wr::<u8>(p + 0x693, 1);
        wr::<u8>(p + 0x694, 1);
        wr::<u16>(p + vp::ENTITY_TYPE, vp::ENTITY_TYPE_VALUE);
        for (i, row) in [r, f, u, at].into_iter().enumerate() {
            wr::<[f32; 4]>(p + vp::MATRIX + 16 * i, [row.x, row.y, row.z, 0.0]);
        }
        let counter = game_addr(g::VEHICLE_COUNTER);
        let c = rd::<u32>(counter).wrapping_add(1);
        wr::<u32>(counter, c);
        wr::<u32>(p + vp::COUNTER, c);
        // The configuration, as the script creator writes it (its "by configuration" form); the
        // has-variation flag keeps the constructor's value: the game fills the variation data in.
        if let Some((config, second)) = config {
            wr::<u32>(p + vp::CONFIG, config);
            wr::<u32>(p + vp::CONFIG_C, u32::MAX);
            wr::<u32>(p + vp::SECOND, second);
        }
    }
    let zero = [0usize; 4];
    let id = request(ready, failed, p, &zero);
    // The request holds its own copy (the cheats free theirs at once too).
    params.cleanup();
    id
}

/// Whether the game defines item `hash` (clothing, hair, a body part...).
pub fn item_exists(hash: u32) -> bool {
    game_fn!(g::ITEMDEF_LOOKUP, fn(u32, u32) -> usize)(0, hash) != 0
}

/// An item's wardrobe category hash (0 if none).
pub fn item_category(hash: u32) -> u32 {
    let mut out = 0u32;
    game_fn!(g::ITEM_GET_CATEGORY, fn(*mut u32, u32, u32))(&mut out, 0, hash);
    out
}

/// The value of tag `key` of item `hash` (0 if none).
pub fn item_tag(hash: u32, key: u32) -> u32 {
    let mut out = 0u32;
    game_fn!(g::ITEM_GET_TAG, fn(*mut u32, u32, u32, u32))(&mut out, 0, hash, key);
    out
}

/// Whether item `hash` has variant `variant`.
pub fn item_has_variant(hash: u32, variant: u32) -> bool {
    game_fn!(g::ITEM_HAS_VARIANT, fn(u32, u32, u32) -> u8)(0, hash, variant) != 0
}

/// The body-asset record an item variant is tied to (0: none). Not necessarily 8-aligned.
pub fn item_variant_asset_record(hash: u32, variant: u32) -> usize {
    let a = game_fn!(g::ITEM_VARIANT_ASSET, fn(u32, u32, u32) -> usize)(hash, variant, 0);
    if (0x1_0000..0x7FFF_FFFF_0000).contains(&a) { a } else { 0 }
}

/// Lets the outfit system take item variant `hash`/`variant` when it is tied to a body asset
/// (as the game does for the story character's own): adds that asset to the allowed list.
/// Returns whether the variant is tied to one (false: the game takes it anyway).
///
/// # Safety
/// Inside the hook, in a verified game.
pub unsafe fn outfit_allow_variant(hash: u32, variant: u32) -> bool {
    let a = item_variant_asset_record(hash, variant);
    if a == 0 {
        return false;
    }
    let asset = rd::<u64>(a + 8);
    if asset == 0 {
        return true;
    }
    let lock = game_addr(g::OUTFIT_LOCK);
    game_fn!(g::LOCK_ENTER, fn(usize))(lock);
    game_fn!(g::OUTFIT_ALLOW_ASSET, fn(u64))(asset);
    game_fn!(g::LOCK_LEAVE, fn(usize))(lock);
    true
}

/// Inserts a newly registered entity into the world scene and wakes its physics body once the
/// world entity manager has attached its physics instance (`entity + 0x38`). Returns `false` if
/// the physics instance isn't ready yet (try again on a later hook call).
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn add_entity_to_world_and_wake(ent: usize) -> bool {
    if rd::<usize>(ent + entity::PHYSICS_INST) == 0 {
        return false;
    }
    let loc = rd::<u32>(game_addr(g::WORLD_DEFAULT_LOCATION));
    game_fn!(g::WORLD_ADD, fn(usize, u32, u8, u8) -> u64)(ent, loc, 0, 0);
    game_fn!(g::PHYS_WAKE, fn(usize, usize))(ent, game_addr(g::PHYSICS_WORLD));
    true
}

/// The vehicle a ped is in, if any.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn ped_vehicle(ped: usize) -> Option<usize> {
    let id = entity_id(ped);
    let info_comp = game_fn!(g::PED_COMPONENT_51, fn(u32) -> usize);
    let veh_of = game_fn!(g::VEHICLE_FROM_ID, fn(u32) -> usize);
    let c = info_comp(id);
    if c != 0 {
        let info = rd::<usize>(c + g::PED_VEHICLE_INFO);
        if info != 0 && rd::<u8>(info + g::VEHICLE_INFO_FLAGS) & g::VEHICLE_INFO_IN_VEHICLE != 0 {
            let v = veh_of(rd::<u32>(info + g::VEHICLE_INFO_VEHICLE_ID));
            if v != 0 {
                return Some(v);
            }
        }
    }
    // The ped vehicle component is set at once by a seat change, before the info above.
    let vc = game_fn!(g::PED_COMPONENT_71, fn(u32) -> usize)(id);
    if vc != 0 && rd::<u32>(vc + g::PED_VEHCOMP_FLAGS) & g::PED_VEHCOMP_IN_VEHICLE != 0 {
        let v = rd::<usize>(vc + g::PED_VEHCOMP_VEHICLE) & !0xF;
        if v != 0 && Pool::Vehicles.slot_of(v).is_some() {
            return Some(v);
        }
    }
    None
}

/// Seats a ped in a vehicle at once. Returns `false` if the ped has no vehicle component.
///
/// # Safety
/// `ped` and `veh` must be a live `CPed` and `CVehicle`.
pub unsafe fn seat_ped(ped: usize, veh: usize, seat: u32) -> bool {
    // The game's own command: clears the ped's tasks first, which a direct seat call doesn't.
    game_fn!(g::PED_INTO_VEHICLE, fn(usize, usize, u8, u32))(ped, veh, 0, seat);
    ped_vehicle(ped) == Some(veh)
}

// --- Weapons -------------------------------------------------------------------------------------------

/// A weapon item the game defines: its hash, display-name label and group hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeaponEntry {
    pub hash: u32,
    pub name_label: u32,
    pub group: u32,
}

/// The wheel group lives in the weapon shared by variants, with the variant's own group as a fallback.
unsafe fn weapon_info_group(info: usize) -> u32 {
    let group_at = |w: usize| -> u32 {
        if w == 0 {
            return 0;
        }
        let data = rd::<usize>(w + g::WEAPON_INFO_DATA);
        if data == 0 { 0 } else { rd::<u32>(data + g::WEAPON_DATA_GROUP) }
    };
    let known = |h: u32| g::WEAPON_GROUPS.iter().any(|&(k, _)| k == h);
    let shared = group_at(rd::<usize>(info + g::WEAPON_INFO_WEAPON));
    if known(shared) {
        shared
    } else {
        let own = group_at(info);
        if known(own) { own } else { shared }
    }
}

/// Every weapon item the game defines (weapons that are items, so they can be in an inventory).
pub fn weapon_items() -> Vec<WeaponEntry> {
    // SAFETY: the registry is pinned by a verified read site; entries are game data, read in place.
    unsafe {
        let registry = rd::<usize>(game_addr(g::ITEMDEF_REGISTRY));
        if registry == 0 {
            return Vec::new();
        }
        let entries = rd::<usize>(registry + g::ITEMDEF_ENTRIES);
        let count = rd::<u16>(registry + g::ITEMDEF_COUNT) as usize;
        if entries == 0 {
            return Vec::new();
        }
        let find = game_fn!(g::WEAPON_INFO_FIND, fn(u32) -> usize);
        let label = game_fn!(g::ITEMDEF_NAME_LABEL, fn(u32, *mut u32, u8) -> bool);
        let mut out = Vec::new();
        for i in 0..count {
            let rec = entries + g::ITEMDEF_ENTRY_SIZE * i + g::ITEMDEF_ENTRY_REC;
            if rd::<u32>(rec + g::ITEMDEF_REC_TYPE) != g::ITEM_TYPE_WEAPON {
                continue;
            }
            let hash = rd::<u32>(rec + g::ITEMDEF_REC_HASH);
            if g::HIDDEN_WEAPONS.contains(&hash) {
                continue;
            }
            let info = find(hash);
            if info == 0 {
                continue;
            }
            let group = weapon_info_group(info);
            let mut name_label = hash;
            label(hash, &mut name_label, 0);
            out.push(WeaponEntry { hash, name_label, group });
        }
        out
    }
}

/// Whether the ped can take the weapon now (it fits, and it doesn't have it already).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn can_take_weapon(ped: usize, hash: u32) -> bool {
    let inv = inventory(ped);
    let info = game_fn!(g::WEAPON_INFO_FIND, fn(u32) -> usize)(hash);
    inv != 0 && info != 0 && game_fn!(g::INV_CAN_ADD_WEAPON, fn(usize, usize, u8) -> bool)(inv + inv::QUERY, info, 0)
}

/// What a lifted carry-limit field holds above its own value. The game's limits are a few weapons
/// (and there are fewer weapons of any kind than this), so a lifted limit is never reached, and
/// a field in `CARRY_LIFT..2 * CARRY_LIFT` is known to be lifted by whoever finds it: any copy of
/// any mod can put the game's value back, even if the one that lifted it is gone.
pub const CARRY_LIFT: i32 = 0x100;

/// Every carry-limit field of an inventory's query object: the limits, the kind-2/3 defaults the
/// inventory's reset puts back, and their maxima. All are lifted together, so a reset (which
/// clamps to the maximum and drops the weapons beyond the new limit) keeps the limit lifted.
const CARRY_FIELDS: [usize; 7] = [
    inv::CARRY_LIMITS[0],
    inv::CARRY_LIMITS[1],
    inv::CARRY_LIMITS[2],
    inv::CARRY_DEFAULTS[0],
    inv::CARRY_DEFAULTS[1],
    inv::CARRY_MAXIMA[0],
    inv::CARRY_MAXIMA[1],
];

/// `v` with the lift taken off (the game's own value), or `None` for a value that isn't a limit
/// Z-ROX knows (negative or far above any lift).
pub const fn carry_unlifted(v: i32) -> Option<i32> {
    match v {
        0..CARRY_LIFT => Some(v),
        CARRY_LIFT..0x200 => Some(v - CARRY_LIFT),
        _ => None,
    }
}

/// Whether the ped's weapon carry limits are lifted (`None` without an inventory).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn carry_limits_lifted(ped: usize) -> Option<bool> {
    let inventory = inventory(ped);
    if !plausible(inventory) {
        return None;
    }
    let q = inventory + inv::QUERY;
    Some(inv::CARRY_LIMITS.iter().any(|&f| rd::<i32>(q + f) >= CARRY_LIFT && carry_unlifted(rd(q + f)).is_some()))
}

/// Lifts (`true`) or restores (`false`) the ped's weapon carry limits: how many weapons of each
/// carry kind it may hold (the "one per wheel slot" rule). Idempotent; `false` without an
/// inventory.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn set_carry_limits_lifted(ped: usize, lifted: bool) -> bool {
    let inventory = inventory(ped);
    if !plausible(inventory) {
        return false;
    }
    let q = inventory + inv::QUERY;
    for f in CARRY_FIELDS {
        if let Some(v) = carry_unlifted(rd::<i32>(q + f)) {
            wr(q + f, if lifted { v + CARRY_LIFT } else { v });
        }
    }
    true
}

/// Shows a short message on screen. `false` if the game's message queue isn't up.
pub fn show_text(text: &str) -> bool {
    // SAFETY: the queue global is pinned by a verified read site.
    let queue = unsafe { rd::<usize>(game_addr(g::UI_MSG_QUEUE)) };
    if queue == 0 {
        return false;
    }
    let mut s: Vec<u8> = text.bytes().filter(|&b| b != 0).take(250).collect();
    s.push(0);
    game_fn!(g::UI_SHOW_TEXT, fn(usize, *const u8))(queue, s.as_ptr());
    true
}

/// Whether the game defines a weapon (by its joaat name hash), whether or not its data is loaded.
pub fn weapon_exists(hash: u32) -> bool {
    // SAFETY: the registry global is pinned by a verified read site.
    let registry = unsafe { rd::<usize>(game_addr(g::ITEMDEF_REGISTRY)) };
    if registry == 0 {
        return false;
    }
    let rec = game_fn!(g::ITEMDEF_FIND, fn(usize, u32) -> usize)(registry, hash);
    // SAFETY: a record the game returned.
    rec != 0 && unsafe { rd::<u32>(rec + g::ITEMDEF_REC_TYPE) } == g::ITEM_TYPE_WEAPON
}

/// The 16-byte handle the game's script functions take for an entity.
///
/// # Safety
/// `ent` must be a live entity.
pub unsafe fn script_handle(ent: usize) -> [u64; 2] {
    let mut h = [0u64; 2];
    game_fn!(g::ENTITY_TO_SCRIPT_HANDLE, fn(usize, *mut [u64; 2], i32))(ent, &mut h, 2);
    h
}

/// The inventory with save id `id` (see `INVENTORY_IDS`), or 0: the same kind of object
/// [`inventory`] returns for a ped.
/// A ped's handle in the ped pool (`slot | generation`), the form a story-character record
/// names its ped in (resolved as `0x04FDEC90` does).
///
/// # Safety
/// `ped` must be a live ped.
pub unsafe fn ped_pool_handle(ped: usize) -> Option<u32> {
    let slot = entity_id(ped) & 0x1_FFFF;
    let pool_ptr = rd::<usize>(game_addr(g::PED_POOL));
    if !plausible(pool_ptr) || slot >= rd::<u32>(pool_ptr + pool::CAPACITY) {
        return None;
    }
    let flags = rd::<usize>(pool_ptr + pool::FLAGS);
    if !plausible_at(flags, 4) {
        return None;
    }
    Some(slot | (rd::<u32>(flags + slot as usize * 4) & pool::GENERATION_MASK))
}

/// The story-character record a persistent character script handle names, or 0.
pub fn perschar_record(handle: [u64; 2]) -> usize {
    #[repr(C, align(16))]
    struct Handle16([u64; 2]);
    let handle = Handle16(handle);
    // SAFETY: a verified site, given a 16-byte aligned handle it only reads.
    let record = game_fn!(g::PERSCHAR_FROM_HANDLE, fn(*const Handle16) -> usize)(&handle);
    if plausible(record) { record } else { 0 }
}

/// The ped entity id a story-character record's ped reference holds, and where (or `None`).
///
/// # Safety
/// `record` must be a record [`perschar_record`] returned this frame.
pub unsafe fn perschar_ped_id(record: usize) -> Option<(usize, u32)> {
    let holder = rd::<usize>(record + g::perschar::PED_REF);
    plausible(holder).then(|| (holder + g::perschar::PED_REF_ID, rd::<u32>(holder + g::perschar::PED_REF_ID)))
}

pub fn inventory_by_id(id: u32) -> usize {
    // SAFETY: the manager global is pinned by a verified read site; the lookup takes its lock.
    unsafe {
        let mgr = rd::<usize>(game_addr(g::INV_MANAGER));
        if !plausible(mgr) {
            return 0;
        }
        game_fn!(g::INV_BY_ID, fn(usize, u32) -> usize)(mgr, id)
    }
}

/// The ids of every inventory the game holds now: the fixed ones (`INVENTORY_IDS`) and the rest
/// of the manager's map. Only ids are read here; [`inventory_by_id`] checks each under the lock.
pub fn inventory_ids() -> Vec<u32> {
    use g::inventory_manager as im;
    let mut out: Vec<u32> = g::INVENTORY_IDS.to_vec();
    // SAFETY: the manager global is pinned by a verified read site; sizes and pointers checked.
    unsafe {
        let mgr = rd::<usize>(game_addr(g::INV_MANAGER));
        if !plausible(mgr) {
            return out;
        }
        let count = rd::<u32>(mgr + im::MAP_GROUP_COUNT) as usize;
        let groups = rd::<usize>(mgr + im::MAP_GROUPS);
        if !(1..=4096).contains(&count) || !plausible(groups) {
            return out;
        }
        for group in 0..count {
            let at = groups + group * im::MAP_GROUP_SIZE;
            for slot in 0..16 {
                if rd::<u8>(at + slot) & 0x80 == 0 {
                    let id = rd::<u32>(at + 0x10 + 16 * slot);
                    if id != 0 && !out.contains(&id) {
                        out.push(id);
                    }
                }
            }
        }
    }
    out
}

/// A ped's inventory, or 0.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn inventory(ped: usize) -> usize {
    game_fn!(g::INVENTORY_GET, fn(u32) -> usize)(entity_id(ped))
}

/// The inventory item for a weapon hash, or 0.
///
/// # Safety
/// `inv` must be a live inventory.
pub unsafe fn find_item(inventory: usize, hash: u32) -> usize {
    let mut found = 0;
    if !for_each_item(inventory, |item, h| {
        if h == hash {
            found = item;
            false
        } else {
            true
        }
    }) {
        return found;
    }
    // No readable map: ask the game.
    let (mut slot, mut mode) = (-1i32, -1i32);
    game_fn!(g::INV_FIND_ITEM_BY_DEF, fn(usize, *const u32, *mut i32, *mut i32) -> usize)(
        inventory + inv::QUERY,
        &hash,
        &mut slot,
        &mut mode,
    )
}

/// Every inventory item with definition `hash` (a ped can hold more than one of a weapon).
///
/// # Safety
/// `inv` must be a live inventory.
pub unsafe fn find_items(inventory: usize, hash: u32) -> Vec<usize> {
    let mut out = Vec::new();
    if !for_each_item(inventory, |item, h| {
        if h == hash {
            out.push(item);
        }
        true
    }) {
        let one = find_item(inventory, hash);
        if one != 0 {
            out.push(one);
        }
    }
    out
}

/// Calls `f(item, def hash)` for each item in the inventory's map until it returns `false`.
/// Returns whether the map was readable (`true` also when `f` stopped the walk).
unsafe fn for_each_item(inventory: usize, mut f: impl FnMut(usize, u32) -> bool) -> bool {
    let c = rd::<usize>(inventory + inv::CONTAINER);
    if !plausible(c) {
        return false;
    }
    let n = rd::<u32>(c + inv::MAP_GROUP_COUNT) as usize;
    let groups = rd::<usize>(c + inv::MAP_GROUPS);
    if !(1..=4096).contains(&n) || !plausible(groups) {
        return false;
    }
    for gi in 0..n {
        let grp = groups + gi * inv::MAP_GROUP_SIZE;
        for j in 0..16 {
            if rd::<u8>(grp + j) >= 0x80 {
                continue;
            }
            let item = rd::<usize>(grp + 16 + j * 24 + 16);
            if !plausible(item) {
                continue;
            }
            let def = rd::<usize>(item + inv::ITEM_DEF);
            if plausible(def) && !f(item, rd::<u32>(def + inv::DEF_HASH)) {
                return true;
            }
        }
    }
    true
}

/// Queues a weapon item with `ammo` into an inventory, the way pickups do. Returns whether the
/// inventory accepted the request; the item appears shortly after.
///
/// # Safety
/// `inv` must be a live inventory and `hash` a weapon the game knows.
pub unsafe fn add_weapon_item(inventory: usize, hash: u32, ammo: u32) -> bool {
    let add = game_fn!(g::INV_ADD_WEAPON, fn(usize, *mut u32, *const u8, *const u8));
    let info = game_fn!(g::WEAPON_INFO_FIND, fn(u32) -> usize)(hash);
    if info == 0 {
        return false;
    }
    // The transaction rejects positive ammo when the weapon has no ammo type.
    let ammo = match weapon_info_group(info) {
        g::WEAPON_GROUP_MELEE | g::WEAPON_GROUP_UNARMED => 0,
        _ => ammo,
    };
    let mut req = Block::<{ inv::GIVE_REQ_SIZE }>::new();
    req.put(inv::GIVE_WEAPON_HASH, hash);
    req.put(inv::GIVE_REASON, inv::REASON_PICKUP);
    req.put(inv::GIVE_AMMO, ammo.min(i32::MAX as u32) as i32);
    req.put(inv::GIVE_SLOT_HINT, inv::SLOT_NONE);
    let mut cb = Block::<{ inv::CALLBACK_SIZE }>::new();
    let mut txn = 0u32;
    add(inventory + inv::QUERY, &mut txn, req.ptr(), cb.ptr());
    txn != 0
}

/// Queues `count` more of a stackable item (an ammo type, by hash) into an inventory.
///
/// # Safety
/// `inventory` must be a live inventory.
pub unsafe fn add_items(inventory: usize, hash: u32, count: u32, reason: u32) -> bool {
    let obj = rd::<usize>(inventory + inv::TXN_OBJECT);
    if !plausible(obj) || count == 0 {
        return false;
    }
    let (mut id, flags) = (0u32, 0u8);
    game_fn!(g::INV_ADD_ITEMS, fn(usize, *mut u32, u32, i64, u32, *const u8))(obj, &mut id, hash, count as i64, reason, &flags);
    true
}

/// Queues the removal of one inventory item (by its key) through an inventory transaction, the way
/// the game removes items. Returns whether the transaction was queued.
///
/// # Safety
/// `inventory` must be a live inventory and `item` one of its items.
pub unsafe fn remove_item(inventory: usize, item: usize, reason: u32) -> bool {
    let obj = rd::<usize>(inventory + inv::TXN_OBJECT);
    let def = rd::<usize>(item + inv::ITEM_DEF);
    if !plausible(obj) || !plausible(def) {
        return false;
    }
    let mut txn = game_fn!(g::INV_BEGIN_TXN, fn(usize, u32, u8) -> usize)(obj, reason, 0);
    if txn == 0 {
        return false;
    }
    let mut op = Block::<{ inv::REMOVE_OP_SIZE }>::new();
    op.put(inv::REMOVE_OP_REASON, reason);
    op.put(inv::REMOVE_OP_KEY, rd::<[u64; 2]>(item + inv::ITEM_KEY));
    op.put(inv::REMOVE_OP_COUNT, 1i64);
    op.put(inv::REMOVE_OP_HASH, rd::<u32>(def + inv::DEF_HASH));
    game_fn!(g::INV_TXN_REMOVE, fn(usize, *mut u8, u8) -> bool)(txn, op.ptr(), 0);
    let mut id = 0u32;
    game_fn!(g::INV_SUBMIT_TXN, fn(usize, *mut u32, *mut usize))(obj, &mut id, &mut txn);
    txn != 0
}

/// How many items of definition `hash` an inventory holds.
///
/// # Safety
/// `inv` must be a live inventory.
pub unsafe fn item_count(inventory: usize, hash: u32) -> u32 {
    game_fn!(g::INV_ITEM_COUNT, fn(usize, u32) -> i32)(inventory + inv::QUERY, hash).max(0) as u32
}

/// Queues `count` items of definition `hash` into an inventory (any item, the way pickups add
/// one). Returns whether the inventory accepted the transaction.
///
/// # Safety
/// `inv` must be a live inventory and `hash` an item the game defines.
pub unsafe fn give_items(inventory: usize, hash: u32, count: u32) -> bool {
    let query2 = rd::<usize>(inventory + inv::QUERY + 8);
    if count == 0 || !plausible(query2) {
        return false;
    }
    let none = rd::<u32>(game_addr(g::INV_TXN_NONE));
    let mut txn = none;
    let flag = 0u8;
    game_fn!(g::INV_ADD_ITEMS_CHECKED, fn(usize, *mut u32, u32, i64, u32, *const u8))(query2, &mut txn, hash, count as i64, g::ITEM_ADD_REASON, &flag);
    txn != none
}

/// Queues the removal of `count` items of definition `hash` (fewer if it holds fewer). Returns
/// whether the inventory accepted the transaction.
///
/// # Safety
/// `inv` must be a live inventory.
pub unsafe fn take_items(inventory: usize, hash: u32, count: u32) -> bool {
    if count == 0 {
        return false;
    }
    let none = rd::<u32>(game_addr(g::INV_TXN_NONE));
    let mut txn = none;
    game_fn!(g::INV_REMOVE_ITEMS, fn(usize, *mut u32, u32, i64, u32, i32))(
        inventory + inv::QUERY,
        &mut txn,
        hash,
        count as i64,
        g::ITEM_REMOVE_REASON,
        0,
    );
    txn != none
}

/// The definition hashes of every item in an inventory (each once), read from its item map.
///
/// # Safety
/// `inv` must be a live inventory.
pub unsafe fn item_hashes(inventory: usize) -> Vec<u32> {
    let mut out = Vec::new();
    let c = rd::<usize>(inventory + inv::CONTAINER);
    if !plausible(c) {
        return out;
    }
    let n = rd::<u32>(c + inv::MAP_GROUP_COUNT) as usize;
    let groups = rd::<usize>(c + inv::MAP_GROUPS);
    if !(1..=4096).contains(&n) || !plausible(groups) {
        return out;
    }
    for gi in 0..n {
        let grp = groups + gi * inv::MAP_GROUP_SIZE;
        for j in 0..16 {
            if rd::<u8>(grp + j) >= 0x80 {
                continue;
            }
            let item = rd::<usize>(grp + 16 + j * 24 + 16);
            if !plausible(item) {
                continue;
            }
            let def = rd::<usize>(item + inv::ITEM_DEF);
            if plausible(def) {
                let h = rd::<u32>(def + inv::DEF_HASH);
                if h != 0 && !out.contains(&h) {
                    out.push(h);
                }
            }
        }
    }
    out
}

/// An item definition: `(type hash, name label)`, or `None` if the game defines no such item.
pub fn item_def(hash: u32) -> Option<(u32, u32)> {
    // SAFETY: the registry global is pinned by a verified read site; the record is the game's.
    unsafe {
        let registry = rd::<usize>(game_addr(g::ITEMDEF_REGISTRY));
        if registry == 0 {
            return None;
        }
        let rec = game_fn!(g::ITEMDEF_FIND, fn(usize, u32) -> usize)(registry, hash);
        if rec == 0 {
            return None;
        }
        let mut label = hash;
        game_fn!(g::ITEMDEF_NAME_LABEL, fn(u32, *mut u32, u8) -> bool)(hash, &mut label, 0);
        Some((rd::<u32>(rec + g::ITEMDEF_REC_TYPE), label))
    }
}

/// Every item definition of kind `kind` (the type hash at `ITEMDEF_REC_TYPE`), as `(hash, name
/// label)`, in the registry's (hash) order.
pub fn item_defs_of_kind(kind: u32) -> Vec<(u32, u32)> {
    // SAFETY: the registry is pinned by a verified read site; entries are game data, read in place.
    unsafe {
        let registry = rd::<usize>(game_addr(g::ITEMDEF_REGISTRY));
        if registry == 0 {
            return Vec::new();
        }
        let entries = rd::<usize>(registry + g::ITEMDEF_ENTRIES);
        let count = rd::<u16>(registry + g::ITEMDEF_COUNT) as usize;
        if entries == 0 {
            return Vec::new();
        }
        let label = game_fn!(g::ITEMDEF_NAME_LABEL, fn(u32, *mut u32, u8) -> bool);
        let mut out = Vec::new();
        for i in 0..count {
            let rec = entries + g::ITEMDEF_ENTRY_SIZE * i + g::ITEMDEF_ENTRY_REC;
            if rd::<u32>(rec + g::ITEMDEF_REC_TYPE) != kind {
                continue;
            }
            let hash = rd::<u32>(rec + g::ITEMDEF_REC_HASH);
            let mut name_label = hash;
            label(hash, &mut name_label, 0);
            out.push((hash, name_label));
        }
        out
    }
}

/// The text label of an item's display name: the one its definition names, else the item's own
/// hash (the game's default). Works for any item hash, defined or not.
pub fn item_label(hash: u32) -> u32 {
    let mut label = hash;
    game_fn!(g::ITEMDEF_NAME_LABEL, fn(u32, *mut u32, u8) -> bool)(hash, &mut label, 0);
    label
}

/// One row of an inventory: an item it holds (a weapon, a bank account, a box, a stack of cash ...),
/// read from the inventory's row map.
#[derive(Clone, Debug)]
pub struct InvRow {
    /// The row's address (valid this frame only).
    pub row: usize,
    /// Its item definition's hash (0 if it has none).
    pub item: u32,
    /// How many it holds (a stack of cash: the dollars).
    pub count: i64,
    /// Its 16-byte id (what placements and transactions name it by).
    pub id: [u64; 2],
    /// The slot it sits in under its parent.
    pub slot: u32,
    /// The index of its parent row in the list (`None` for a top row).
    pub parent: Option<usize>,
}

/// The row of the story character whose part of the inventory is current, or 0.
///
/// # Safety
/// `inventory` must be a live inventory.
pub unsafe fn character_row(inventory: usize) -> usize {
    let row = rd::<usize>(inventory + inv::CHARACTER_ROW);
    if plausible(row) { row } else { 0 }
}

/// An address that could hold a `T` (user space, aligned to `align`).
fn plausible_at(p: usize, align: usize) -> bool {
    (0x1_0000..0x7FFF_FFFF_0000).contains(&p) && p % align == 0
}

/// Every row of an inventory, each linked to its parent (from the rows' own child lists, the way the
/// game walks from a row into its slots).
///
/// # Safety
/// `inventory` must be a live inventory.
pub unsafe fn inventory_rows(inventory: usize) -> Vec<InvRow> {
    let mut rows: Vec<InvRow> = Vec::new();
    let c = rd::<usize>(inventory + inv::CONTAINER);
    if !plausible(c) {
        return rows;
    }
    let n = rd::<u32>(c + inv::MAP_GROUP_COUNT) as usize;
    let groups = rd::<usize>(c + inv::MAP_GROUPS);
    if !(1..=4096).contains(&n) || !plausible(groups) {
        return rows;
    }
    let mut index: BTreeMap<usize, usize> = BTreeMap::new();
    for gi in 0..n {
        let grp = groups + gi * inv::MAP_GROUP_SIZE;
        for j in 0..16 {
            if rd::<u8>(grp + j) >= 0x80 {
                continue;
            }
            let row = rd::<usize>(grp + 16 + j * 24 + 16);
            if !plausible(row) || index.contains_key(&row) {
                continue;
            }
            let def = rd::<usize>(row + inv::ITEM_DEF);
            let item = if plausible(def) { rd::<u32>(def + inv::DEF_HASH) } else { 0 };
            index.insert(row, rows.len());
            rows.push(InvRow {
                row,
                item,
                count: rd::<i64>(row + inv::ROW_COUNT),
                id: rd::<[u64; 2]>(row + inv::ITEM_KEY),
                slot: rd::<u32>(row + inv::ROW_SLOT),
                parent: None,
            });
        }
    }
    for p in 0..rows.len() {
        let kids = rd::<usize>(rows[p].row + inv::ROW_CHILDREN);
        let len = rd::<u16>(rows[p].row + inv::ROW_CHILD_COUNT) as usize;
        if len == 0 || !plausible(kids) {
            continue;
        }
        for k in 0..len {
            if let Some(&child) = index.get(&rd::<usize>(kids + k * 8)) {
                if child != p && rows[child].parent.is_none() {
                    rows[child].parent = Some(p);
                }
            }
        }
    }
    rows
}

/// A container definition: a named set of places in an inventory (one account's money slots, a
/// character's wallet, ...), and the items its paths go through.
#[derive(Clone, Debug)]
pub struct ContainerDef {
    pub hash: u32,
    /// What [`place_items`] takes (valid while the game runs).
    pub def: usize,
    /// The items its paths name, in order (not "any item"), with duplicates.
    pub items: Vec<u32>,
    /// Whether a path starts in the current character's part of the inventory.
    pub per_character: bool,
}

/// Every container definition the game has loaded.
pub fn inventory_containers() -> Vec<ContainerDef> {
    use g::inventory_data as d;
    let mut out = Vec::new();
    // SAFETY: the registry is pinned by a verified read site; table offsets by the verified lookups;
    // every pointer is checked before it is read.
    unsafe {
        let registry = rd::<usize>(game_addr(g::ITEMDEF_REGISTRY));
        if !plausible(registry) {
            return out;
        }
        let entries = rd::<usize>(registry + d::CONTAINERS);
        let count = rd::<u16>(registry + d::CONTAINER_COUNT) as usize;
        if count == 0 || !plausible(entries) {
            return out;
        }
        let find_path = game_fn!(g::INV_CONTAINER_PATH_FIND, fn(u32) -> usize);
        for i in 0..count {
            let entry = entries + i * d::ENTRY_SIZE;
            let def = entry + d::ENTRY_DEF;
            let mut c = ContainerDef { hash: rd::<u32>(entry), def, items: Vec::new(), per_character: false };
            let paths = rd::<usize>(def + d::DEF_LIST);
            let n = rd::<u16>(def + d::DEF_LEN) as usize;
            if n > 0 && plausible_at(paths, 4) {
                for k in 0..n.min(64) {
                    let path = find_path(rd::<u32>(paths + k * 4));
                    if path == 0 {
                        continue;
                    }
                    let steps = rd::<usize>(path + d::DEF_LIST);
                    let len = rd::<u16>(path + d::DEF_LEN) as usize;
                    if len == 0 || !plausible_at(steps, 4) {
                        continue;
                    }
                    for s in 0..len.min(64) {
                        let item = rd::<u32>(steps + s * d::STEP_SIZE);
                        if s == 0 {
                            c.per_character |= item == d::PATH_FROM_CHARACTER;
                        } else if item != 0 && item != d::PATH_ANY_ITEM {
                            c.items.push(item);
                        }
                    }
                }
            }
            out.push(c);
        }
    }
    out
}

/// Where the game would put items: under the row with id `parent`, in `slot`, `count` of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub parent: [u64; 2],
    pub slot: u32,
    pub count: i64,
}

/// The game's placement list, with room for a few entries in place.
#[repr(C, align(16))]
struct PlacementList {
    capacity: u32,
    len: u32,
    data: usize,
    inline: [u8; inv::PLACEMENT_INLINE * inv::PLACEMENT_SIZE],
}

/// Where `count` items of definition `hash` would go in an inventory: inside the container `def`
/// (from [`inventory_containers`]), or, with `def` 0, wherever the item's default container is.
/// Changes nothing; the game's own placement, which respects every slot's room.
///
/// # Safety
/// `inventory` must be a live inventory and `def` 0 or a container definition the game holds.
pub unsafe fn place_items(inventory: usize, hash: u32, count: i64, def: usize) -> Vec<Placement> {
    let core = rd::<usize>(inventory + inv::TXN_OBJECT);
    let mut out = Vec::new();
    if !plausible(core) || count <= 0 {
        return out;
    }
    let mut list = PlacementList {
        capacity: inv::PLACEMENT_INLINE as u32,
        len: 0,
        data: 0,
        inline: [0; inv::PLACEMENT_INLINE * inv::PLACEMENT_SIZE],
    };
    let lp: *mut PlacementList = &mut list;
    let inline = core::ptr::addr_of!((*lp).inline) as usize;
    (*lp).data = inline;
    game_fn!(g::INV_PLACE_ITEMS, fn(usize, u32, i64, *mut PlacementList, usize, usize) -> bool)(core, hash, count, lp, def, 0);
    let data = core::ptr::read_volatile(core::ptr::addr_of!((*lp).data));
    let len = core::ptr::read_volatile(core::ptr::addr_of!((*lp).len)) as usize;
    if plausible(data) && len <= 4096 {
        for i in 0..len {
            let e = data + i * inv::PLACEMENT_SIZE;
            out.push(Placement {
                parent: rd::<[u64; 2]>(e + inv::PLACEMENT_PARENT),
                slot: rd::<u32>(e + inv::PLACEMENT_SLOT),
                count: rd::<i64>(e + inv::PLACEMENT_COUNT),
            });
        }
    }
    if data != 0 && data != inline {
        game_fn!(g::GAME_FREE, fn(usize))(data);
    }
    out
}

/// Queues one transaction that adds items of definition `hash` at each placement (as
/// `Inventory_AddItemsByHash` does after placing them; placements with no slot, parent or count are
/// skipped). Returns whether the inventory accepted it; the items appear a moment later.
///
/// # Safety
/// `inventory` must be a live inventory, `hash` an item the game defines, and the placements ones
/// [`place_items`] just returned for that inventory and item.
pub unsafe fn add_items_at(inventory: usize, hash: u32, places: &[Placement], reason: u32) -> bool {
    let core = rd::<usize>(inventory + inv::TXN_OBJECT);
    let places: Vec<&Placement> =
        places.iter().filter(|p| p.slot != 0 && p.parent[0] != 0 && p.parent[1] != 0 && p.count > 0).collect();
    if !plausible(core) || places.is_empty() {
        return false;
    }
    let mut txn = game_fn!(g::INV_BEGIN_TXN, fn(usize, u32, u8) -> usize)(core, reason, 0);
    if txn == 0 {
        return false;
    }
    let id = rd::<[u64; 2]>(game_addr(g::INV_ADD_OP_ID));
    let init = game_fn!(g::INV_ADD_OP_INIT, fn(*mut u8, u32, i64, *const [u64; 2], u32, u8, u32, *const [u64; 2], usize, u8) -> usize);
    let push = game_fn!(g::INV_TXN_ADD, fn(usize, *mut u8, u8));
    let drop_op = game_fn!(g::INV_ADD_OP_DROP, fn(*mut u8));
    for p in places {
        // The op points into itself: build it in place, on the heap, and never move it.
        let mut op = Box::new(Block::<{ (inv::ADD_OP_SIZE + 15) & !15 }>::new());
        let parent = p.parent;
        init(op.ptr(), hash, p.count, &parent, p.slot, 0, reason, &id, 0, 1);
        push(txn, op.ptr(), 0);
        drop_op(op.ptr());
    }
    let none = rd::<u32>(game_addr(g::INV_TXN_NONE));
    let mut queued = none;
    game_fn!(g::INV_SUBMIT_TXN, fn(usize, *mut u32, *mut usize))(core, &mut queued, &mut txn);
    queued != none
}

/// Queues one transaction that takes `count` items of definition `hash` out of each row named (by
/// its id). Returns whether the inventory accepted it; the rows change a moment later.
///
/// # Safety
/// `inventory` must be a live inventory and the ids rows of it that hold `hash`.
pub unsafe fn take_from_rows(inventory: usize, hash: u32, takes: &[([u64; 2], i64)], reason: u32) -> bool {
    let obj = rd::<usize>(inventory + inv::TXN_OBJECT);
    if !plausible(obj) || !takes.iter().any(|&(_, n)| n > 0) {
        return false;
    }
    let mut txn = game_fn!(g::INV_BEGIN_TXN, fn(usize, u32, u8) -> usize)(obj, reason, 0);
    if txn == 0 {
        return false;
    }
    let remove = game_fn!(g::INV_TXN_REMOVE, fn(usize, *mut u8, u8) -> bool);
    for &(key, count) in takes.iter().filter(|&&(_, n)| n > 0) {
        let mut op = Block::<{ inv::REMOVE_OP_SIZE }>::new();
        op.put(inv::REMOVE_OP_REASON, reason);
        op.put(inv::REMOVE_OP_KEY, key);
        op.put(inv::REMOVE_OP_COUNT, count);
        op.put(inv::REMOVE_OP_HASH, hash);
        remove(txn, op.ptr(), 0);
    }
    let none = rd::<u32>(game_addr(g::INV_TXN_NONE));
    let mut queued = none;
    game_fn!(g::INV_SUBMIT_TXN, fn(usize, *mut u32, *mut usize))(obj, &mut queued, &mut txn);
    queued != none
}

/// A ped's weapon manager, or 0.
unsafe fn weapon_manager(ped: usize) -> usize {
    game_fn!(g::PED_WEAPON_MGR_COMPONENT, fn(u32) -> usize)(entity_id(ped))
}

/// Whether the ped may hold weapons (`None` if it has no weapon manager).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn weapons_enabled(ped: usize) -> Option<bool> {
    let wm = weapon_manager(ped);
    (wm != 0).then(|| rd::<u8>(wm + g::WEAPON_MGR_ENABLED) & g::WEAPON_MGR_ENABLED_BIT != 0)
}

/// Lets the ped hold weapons, through the game's own setter. Without it no weapon object is created
/// when a weapon is equipped.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn enable_weapons(ped: usize) {
    let h = script_handle(ped);
    if h[0] != 0 {
        game_fn!(g::PED_SET_WEAPONS_ENABLED, fn(*const [u64; 2], u64))(&h, 1);
    }
}

/// Asks the ped to draw an inventory item into its right hand. Tries the equip component's request
/// first (what works for the local player), then the script equip function. Returns whether the
/// direct request was accepted.
///
/// # Safety
/// `ped` must be a live `CPed` and `item` one of its inventory items.
pub unsafe fn draw_item(ped: usize, item: usize) -> bool {
    let id = entity_id(ped);
    let equip = game_fn!(g::EQUIP_COMPONENT, fn(u32) -> usize)(id);
    let wm = weapon_manager(ped);
    let key = (item + inv::ITEM_KEY) as *const u8;
    if equip != 0 && wm != 0 {
        let mut req = Block::<{ inv::EQUIP_REQ_SIZE }>::new();
        req.put(
            0,
            if rd::<u8>(wm + g::WEAPON_MGR_EQUIP_MODE) & 0x10 != 0 {
                1u32
            } else {
                2u32
            },
        );
        req.put(4, 3u32);
        req.put(0x0D, 1u8);
        req.put(0x0E, 1u8);
        if game_fn!(g::EQUIP_REQUEST, fn(usize, *const u8, u32, *mut u8) -> u8)(equip + inv::EQUIP_TARGET, key, 0, req.ptr()) != 0 {
            return true;
        }
    }
    let (k0, k1) = (rd::<u64>(item + inv::ITEM_KEY), rd::<u64>(item + inv::ITEM_KEY + 8));
    let key4: [u32; 4] = [(k0 >> 32) as u32, k0 as u32, (k1 >> 32) as u32, k1 as u32];
    // (ped, key, a3 = 0, slot = 0, instant = false, force = true, mode = 0)
    game_fn!(g::EQUIP_INVENTORY_WEAPON, fn(usize, *const u32, i32, i32, u8, u8, i32))(ped, key4.as_ptr(), 0, 0, 0, 1, 0);
    false
}

/// What the ped holds, as the HUD reads it (0 = nothing). Not always the weapon's own name hash.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn held_weapon(ped: usize) -> u32 {
    let wm = weapon_manager(ped);
    if wm == 0 {
        return 0;
    }
    let get = game_fn!(g::EQUIP_SLOTS_GET_WEAPON_HASH, fn(usize, u32) -> u32);
    let slots = wm + g::WEAPON_MGR_EQUIP_SLOTS;
    let (a, b) = (get(slots, 0), get(slots, 1));
    if a != b {
        a ^ b
    } else {
        a
    }
}

// --- Wanted level ---------------------------------------------------------------------------------------

/// The ped's wanted component, or 0 (only players have one).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn wanted_component(ped: usize) -> usize {
    game_fn!(g::WANTED_COMPONENT, fn(u32) -> usize)(entity_id(ped))
}

/// The ped's wanted level (0 without a wanted component).
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn wanted_level(ped: usize) -> u32 {
    let w = wanted_component(ped);
    if w == 0 {
        0
    } else {
        rd::<i32>(w + g::WANTED_CURRENT_LEVEL).clamp(0, g::WANTED_MAX_LEVEL as i32) as u32
    }
}

/// Clears the player's wanted level the way the clear-wanted script command does.
///
/// # Safety
/// `ped` must be a live player `CPed`.
pub unsafe fn clear_wanted_level(ped: usize) {
    game_fn!(g::WANTED_CLEAR_FOR_PLAYER, fn(usize))(ped);
}

/// Sets the ped's wanted level at once, as the set-wanted script command does:
/// `Wanted_SetLevelForPed(ped, level, 1, 1, 1)`. 0 clears thoroughly.
///
/// # Safety
/// `ped` must be a live player `CPed`.
pub unsafe fn set_wanted_level(ped: usize, level: u32) {
    let level = level.min(g::WANTED_MAX_LEVEL) as i32;
    game_fn!(g::WANTED_SET_LEVEL, fn(usize, i32, u8, u8, u8))(ped, level, 1, 1, 1);
}

/// The highest wanted level the game currently allows.
pub fn max_wanted_level() -> u32 {
    // SAFETY: a game global, pinned by the verified setter.
    let v = unsafe { core::ptr::read_volatile(game_addr(g::WANTED_MAX_LEVEL_GLOBAL) as *const i32) };
    v.clamp(0, g::WANTED_MAX_LEVEL as i32) as u32
}

/// Sets the highest wanted level (clamped to the game's maximum, as the script command does).
/// 0 means the player can't become wanted.
pub fn set_max_wanted_level(max: u32) {
    game_fn!(g::WANTED_SET_MAX_LEVEL, fn(i32))(max.min(g::WANTED_MAX_LEVEL) as i32);
}

/// Whether crimes by the ped are ignored (no wanted points). `None` without a wanted component.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn ignored_by_police(ped: usize) -> Option<bool> {
    let w = wanted_component(ped);
    (w != 0).then(|| rd::<u32>(w + g::WANTED_FLAGS) & g::WANTED_IGNORE_CRIMES != 0)
}

/// Sets or clears the "crimes ignored" flag. Returns `false` without a wanted component.
///
/// # Safety
/// `ped` must be a live `CPed`.
pub unsafe fn set_ignored_by_police(ped: usize, ignored: bool) -> bool {
    let w = wanted_component(ped);
    if w == 0 {
        return false;
    }
    let f = rd::<u32>(w + g::WANTED_FLAGS);
    wr::<u32>(
        w + g::WANTED_FLAGS,
        if ignored {
            f | g::WANTED_IGNORE_CRIMES
        } else {
            f & !g::WANTED_IGNORE_CRIMES
        },
    );
    true
}

// --- The game's vehicle cheat -----------------------------------------------------------------------------

/// Runs the game's vehicle-cheat effect for a model: it loads the model synchronously and queues the
/// vehicle next to the player (it appears shortly after; no handle). It replaces the previous cheat
/// vehicle and marks the profile as having used cheats, like the game's own cheats.
///
/// The model must be a vehicle model the game knows (see [`lookup_model`]).
pub fn cheat_spawn_vehicle(model_hash: u64) {
    game_fn!(g::CHEAT_SPAWN_VEHICLE, fn(u64))(model_hash);
}

pub mod extra;
pub mod files;
pub mod fire;

// --- Relationship groups -------------------------------------------------------------------------------

/// The relationship group object with `hash` (0 if the game has no such group).
pub fn relationship_group(hash: u32) -> usize {
    game_fn!(g::RELATIONSHIP_GROUP_FIND, fn(u32) -> usize)(hash)
}

/// The hashes of every relationship group the game has, read from the sorted table the group
/// lookup searches (its location comes from the lookup's own verified code).
pub fn relationship_groups() -> Vec<u32> {
    use g::relationship_groups as rg;
    let f = game_addr(g::RELATIONSHIP_GROUP_FIND.rva);
    // SAFETY: the patcher verified the lookup's first instructions, so the two displacements are
    // the ones the game itself uses; the table is only read within the count it keeps.
    unsafe {
        let count_at = (f + rg::COUNT_NEXT).wrapping_add_signed(rd::<i32>(f + rg::COUNT_DISP) as isize);
        let table_at = (f + rg::TABLE_NEXT).wrapping_add_signed(rd::<i32>(f + rg::TABLE_DISP) as isize);
        let n = rd::<u16>(count_at) as usize;
        let table = rd::<usize>(table_at);
        if n == 0 || n > 4096 || !plausible(table) {
            return Vec::new();
        }
        (0..n).map(|i| rd::<u32>(table + i * rg::ENTRY)).collect()
    }
}

pub mod gameui;

// ---------------------------------------------------------------------------------------------
// Outfits
// ---------------------------------------------------------------------------------------------

/// The items (`hash, variant`) of outfit handle `h`, or `None` if the handle is stale. Holds the
/// outfit pool's lock while it reads.
///
/// # Safety
/// Inside the hook, in a verified game.
pub unsafe fn outfit_items(h: u32) -> Option<alloc::vec::Vec<[u32; 2]>> {
    use zrox_layout::game::outfit as o;
    let lock = game_addr(g::OUTFIT_LOCK);
    let enter: extern "C" fn(usize) = core::mem::transmute(game_addr(g::LOCK_ENTER.rva));
    let leave: extern "C" fn(usize) = core::mem::transmute(game_addr(g::LOCK_LEAVE.rva));
    let lookup: extern "C" fn(u32) -> usize = core::mem::transmute(game_addr(g::OUTFIT_LOOKUP.rva));
    enter(lock);
    let e = lookup(h);
    let r = (e != 0).then(|| {
        let n = rd::<u32>(e + o::ITEM_COUNT).min(o::MAX_ITEMS) as usize;
        let p = rd::<usize>(e + o::ITEMS);
        if p == 0 {
            return alloc::vec::Vec::new();
        }
        (0..n).map(|i| [rd::<u32>(p + 8 * i), rd::<u32>(p + 8 * i + 4)]).collect()
    });
    leave(lock);
    r
}

/// The pieces drawn on `ped` that its clothes, as the game reads them, leave out, as `[hash,
/// variant]`: those of a wardrobe that is no longer loaded (a helmet of someone who isn't around
/// any more), and scuba hoods and tanks (the [`g::ITEM_TAG_UNLISTED`] tag). `listed`: what the
/// game did read, so a piece that came with a listed set isn't given twice.
///
/// # Safety
/// `ped` must be a live `CPed`, inside the hook, in a verified game.
pub unsafe fn unlisted_pieces(ped: usize, listed: &[[u32; 2]]) -> alloc::vec::Vec<[u32; 2]> {
    use zrox_layout::game::ped_appearance as a;
    let mut out: alloc::vec::Vec<[u32; 2]> = alloc::vec::Vec::new();
    let look = game_fn!(g::PED_APPEARANCE, fn(u32) -> usize)(entity_id(ped));
    if !plausible(look) {
        return out;
    }
    let count = rd::<u32>(look + a::COUNT);
    if count > a::MAX_PIECES {
        return out;
    }
    let managed = game_fn!(g::WARDROBE_SLOT_MANAGED, fn(u32) -> u8);
    let tagged = game_fn!(g::ITEM_HAS_TAG, fn(u32, u32, u32) -> u8);
    for i in 0..count as usize {
        let block = rd::<usize>(look + a::BLOCKS + i / a::PER_BLOCK * 8);
        if !plausible(block) {
            break;
        }
        let piece = block + i % a::PER_BLOCK * a::PIECE_SIZE;
        let (def, record) = (rd::<usize>(piece), rd::<usize>(piece + a::PIECE_RECORD));
        if !plausible_at(def, 4) || !plausible_at(record, 4) {
            continue;
        }
        let known = rd::<u32>(def + a::DEF_ITEM);
        if known == 0 {
            continue;
        }
        if item_exists(known) && (managed(rd::<u32>(def + a::DEF_CATEGORY)) != 0 || tagged(0, known, g::ITEM_TAG_UNLISTED) == 0) {
            continue;
        }
        let (item, set) = (rd::<u32>(record), rd::<u32>(record + a::RECORD_SET));
        let there = |hash: u32| hash != 0 && listed.iter().chain(&out).any(|have| have[0] == hash);
        if item != 0 && !there(item) && !there(set) {
            out.push([item, rd::<u32>(record + a::RECORD_VARIANT)]);
        }
    }
    out
}

/// Starts streaming outfit `h`'s items in (as the script command does, without its script
/// callback). Marks the computed request ID as a VITrainer request *before* enqueuing the MetaPed
/// build job so `outfit_layering` preserves every layered item without any worker-thread race.
///
/// # Safety
/// Inside the hook, in a verified game.
pub unsafe fn outfit_request(h: u32) -> bool {
    crate::outfit_layering::ensure_installed();
    #[repr(C, align(16))]
    struct Zero16([u64; 2]);
    let done = [0u64; 4];
    let failed = [0u64; 4];
    let zero16 = Zero16([0; 2]);
    let lock = game_addr(g::OUTFIT_LOCK);
    let enter: extern "C" fn(usize) = core::mem::transmute(game_addr(g::LOCK_ENTER.rva));
    let leave: extern "C" fn(usize) = core::mem::transmute(game_addr(g::LOCK_LEAVE.rva));
    let lookup: extern "C" fn(u32) -> usize = core::mem::transmute(game_addr(g::OUTFIT_LOOKUP.rva));
    let prepare: extern "C" fn(usize) -> bool = core::mem::transmute(game_addr(g::OUTFIT_PREPARE.rva));
    let submit: extern "C" fn(*mut [u32; 3], usize, i32, *const Zero16, *const [u64; 4], *const [u64; 4]) =
        core::mem::transmute(game_addr(g::OUTFIT_SUBMIT.rva));
    let submit_ok: extern "C" fn(*const [u32; 3], usize) -> bool =
        core::mem::transmute(game_addr(g::OUTFIT_SUBMIT_OK.rva));

    enter(lock);
    let e = lookup(h);
    let mut ok = false;
    if e != 0 && rd::<u8>(e + 0x7b) == 1 && prepare(e) {
        let id_lo = rd::<u64>(e);
        crate::character_swap::mark_trainer_request(id_lo);
        let mut out_id = [0u32; 3];
        submit(&mut out_id, e, g::outfit::OWNER_SCRIPT, &zero16, &done, &failed);
        core::ptr::write((e + 0x7d) as *mut u8, 1);
        ok = submit_ok(&out_id, e);
    }
    leave(lock);
    ok
}

// --- Cutscenes (animated scenes) -----------------------------------------------------------------------

/// One animated scene, as the scene manager holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimSceneInfo {
    pub id: u32,
    pub ptr: usize,
    pub name_hash: u32,
    pub kind: u32,
    pub state: u32,
    pub time: f32,
    pub duration: f32,
    /// The definition's flag byte, and whether it allows skipping (cutscenes do).
    pub def_flags: u8,
    pub def_skippable: bool,
    /// The script let it be skipped.
    pub script_skippable: bool,
    pub was_skipped: bool,
    /// The game would let it be skipped now (the can-skip script command's answer).
    pub can_skip: bool,
}

/// A copy of every scene's fields, read under the scene manager's reader lock (the way the game's
/// own "is a cutscene running" query reads them). No scene lock is taken here.
fn read_scenes() -> Vec<AnimSceneInfo> {
    use g::anim_scene as a;
    let mut out = Vec::new();
    // SAFETY: the manager is a game global pinned by a verified site; its map is read under its
    // reader lock and every pointer is checked.
    unsafe {
        let mgr = rd::<usize>(game_addr(g::ANIM_SCENE_MANAGER));
        if !plausible(mgr) {
            return out;
        }
        let lock = game_addr(g::ANIM_SCENE_MANAGER_LOCK);
        let mut guard = 0usize;
        game_fn!(g::READ_LOCK_ENTER, fn(*mut usize, usize))(&mut guard, lock);
        let groups = rd::<u32>(mgr + a::MGR_GROUP_COUNT) as usize;
        let base = rd::<usize>(mgr + a::MGR_GROUPS);
        if plausible(base) && groups <= 64 {
            for gi in 0..groups {
                let grp = base + a::MGR_GROUP_SIZE * gi;
                for j in 0..16 {
                    if rd::<u8>(grp + j) >= 0x80 {
                        continue;
                    }
                    let e = grp + 16 + 16 * j;
                    let (id, scene) = (rd::<u32>(e), rd::<usize>(e + 8));
                    if !plausible(scene) {
                        continue;
                    }
                    let def = rd::<usize>(scene + a::DEFINITION);
                    let flags = rd::<u8>(scene + a::FLAGS_496);
                    let def_flags = if plausible(def) { rd::<u8>(def + a::DEF_FLAGS) } else { 0 };
                    out.push(AnimSceneInfo {
                        id,
                        ptr: scene,
                        name_hash: rd::<u32>(scene + a::NAME_HASH),
                        kind: rd::<u32>(scene + a::KIND),
                        state: rd::<u32>(scene + a::STATE),
                        time: rd::<f32>(scene + a::TIME),
                        duration: rd::<f32>(scene + a::DURATION),
                        def_flags,
                        def_skippable: def_flags & a::DEF_SKIPPABLE != 0,
                        script_skippable: flags & a::SKIPPABLE_BY_SCRIPT != 0,
                        was_skipped: flags & a::WAS_SKIPPED != 0,
                        can_skip: false,
                    });
                }
            }
        }
        game_fn!(g::READ_LOCK_LEAVE, fn(usize))(lock);
    }
    out
}

// --- Particle effects -----------------------------------------------------------------------------------

/// The name hashes of every particle effect in the loaded effect lists, with the list's slot.
pub fn particle_effects() -> Vec<(u16, u32)> {
    use g::ptfx_list as l;
    let mut out = Vec::new();
    // SAFETY: game globals pinned by verified sites; read-only walk with bounds and pointer checks.
    unsafe {
        let used = game_addr(g::PTFX_LISTS_USED);
        let disabled = game_addr(g::PTFX_LISTS_DISABLED);
        for i in 0..g::PTFX_LIST_ENTRIES {
            let w = i / 64;
            let bits = rd::<u64>(used + 8 * w) & !rd::<u64>(disabled + 8 * w);
            if bits & (1 << (i % 64)) == 0 {
                continue;
            }
            let slot = rd::<u16>(game_addr(g::PTFX_LIST_SLOTS) + 2 * i);
            let list = rd::<usize>(game_addr(g::PTFX_LISTS) + 8 * slot as usize);
            if !plausible(list) {
                continue;
            }
            let dict = rd::<usize>(list + l::RULES);
            if !plausible(dict) {
                continue;
            }
            let n = rd::<u16>(dict + l::RULE_COUNT) as usize;
            let hashes = rd::<usize>(dict + l::RULE_HASHES);
            if n == 0 || n > 4096 || !plausible(hashes) {
                continue;
            }
            for k in 0..n {
                out.push((slot, rd::<u32>(hashes + 4 * k)));
            }
        }
    }
    out
}

/// A scene reference as the script commands take it.
#[repr(C)]
struct SceneRef([u32; 4]);

fn scene_ref(id: u32) -> SceneRef {
    let mut r = SceneRef([0; 4]);
    r.0[g::anim_scene::REF_ID / 4] = id;
    r
}

/// The can-skip script command for a scene id (it does its own locking).
fn can_skip(id: u32) -> bool {
    game_fn!(g::ANIM_SCENE_CAN_SKIP, fn(*const SceneRef) -> u8)(&scene_ref(id)) != 0
}

/// Every animated scene the game is running. Asks whether each cutscene playing can be skipped now.
pub fn anim_scenes() -> Vec<AnimSceneInfo> {
    let mut v = read_scenes();
    for s in v.iter_mut() {
        if s.def_skippable && s.script_skippable && !s.was_skipped && is_cutscene(s) {
            s.can_skip = can_skip(s.id);
        }
    }
    v
}

/// Whether a scene is a cutscene being played: its definition is a cutscene's or skippable
/// (ambient scenes are neither) and it is starting or playing.
pub fn is_cutscene(s: &AnimSceneInfo) -> bool {
    use g::anim_scene as a;
    s.def_flags & (a::DEF_CUTSCENE | a::DEF_SKIPPABLE) != 0 && (a::STATE_STARTING..=a::STATE_PLAYING).contains(&s.state)
}

/// The render state of each cutscene camera director (`None` if it doesn't exist), see
/// [`g::camera_director`].
pub fn cutscene_camera_states() -> [Option<(u32, bool)>; 3] {
    use g::camera_director as c;
    g::ANIM_SCENE_DIRECTORS.map(|global| {
        // SAFETY: game globals pinned by verified sites.
        unsafe {
            let d = rd::<usize>(game_addr(global));
            plausible(d).then(|| (rd::<u32>(d + c::RENDER_STATE), rd::<u8>(d + c::SUSPENDED) != 0))
        }
    })
}

/// Whether a cutscene camera is showing (an animated scene's camera renders the picture).
pub fn cutscene_camera_active() -> bool {
    cutscene_camera_states().iter().flatten().any(|&(state, suspended)| !suspended && state != g::camera_director::NOT_RENDERING)
}

/// Skips every cutscene that the game lets the player skip now, through the skip script command
/// (what holding the skip button runs). Returns how many were skipped. `force` first marks the
/// cutscenes skippable for the script (for scenes whose script hasn't offered the skip yet).
pub fn skip_cutscenes(force: bool) -> u32 {
    use g::anim_scene as a;
    let mut n = 0;
    for s in read_scenes() {
        // A scene is skipped once, as the button does; skipping a skipped scene again isn't
        // something the game does.
        if !is_cutscene(&s) || s.was_skipped {
            continue;
        }
        if force && !s.script_skippable {
            // SAFETY: a flag byte of a scene that was live a moment ago, set the way the game's
            // own "skip allowed" event sets it; the can-skip command below re-resolves the scene.
            unsafe {
                if read_scenes().iter().any(|t| t.id == s.id && t.ptr == s.ptr) {
                    let f = (s.ptr + a::FLAGS_496) as *mut u8;
                    *f |= a::SKIPPABLE_BY_SCRIPT;
                }
            }
        }
        if can_skip(s.id) {
            game_fn!(g::ANIM_SCENE_SKIP, fn(*const SceneRef))(&scene_ref(s.id));
            n += 1;
        }
    }
    n
}

// --- Texture dictionaries and runtime textures ---------------------------------------------------------

use g::{tex_request as tr, txd, txd_store as ts};

fn txd_store() -> usize {
    game_addr(g::TXD_STORE)
}

/// The 64-bit key the texture dictionary store files a dictionary under.
pub fn txd_key(name: &str) -> u64 {
    let mut s: Vec<u8> = name.bytes().filter(|&b| b != 0).collect();
    s.push(0);
    game_fn!(g::HASH64_NS, fn(u32, *const u8) -> u64)(2, s.as_ptr())
}

/// The store slot of a texture dictionary (loaded or not), by key.
pub fn txd_slot(key: u64) -> Option<u32> {
    // SAFETY: the store's map, read as the game's own lookups do; chains are bounded.
    unsafe {
        let store = txd_store();
        let (entries, buckets) = (rd::<usize>(store + ts::MAP_ENTRIES), rd::<usize>(store + ts::MAP_BUCKETS));
        let n = rd::<u32>(store + ts::MAP_BUCKET_COUNT);
        if !plausible(entries) || !plausible(buckets) || n == 0 {
            return None;
        }
        let mut i = rd::<u32>(buckets + 4 * (key % n as u64) as usize);
        for _ in 0..4096 {
            if i == u32::MAX {
                return None;
            }
            let e = entries + 16 * i as usize;
            if rd::<u64>(e) == key {
                let s = rd::<u32>(e + 8);
                let slot = s & ts::SLOT_MASK;
                return (s != u32::MAX && slot != ts::SLOT_MASK && slot < rd::<u32>(store + ts::SLOT_COUNT)).then_some(slot);
            }
            i = rd::<u32>(e + 12);
        }
        None
    }
}

/// The dictionary in a store slot (0 while it isn't loaded).
pub fn txd_dict(slot: u32) -> usize {
    // SAFETY: a slot below the store's count; the slot array is the game's.
    unsafe {
        let store = txd_store();
        if slot >= rd::<u32>(store + ts::SLOT_COUNT) {
            return 0;
        }
        let slots = rd::<usize>(store + ts::SLOTS);
        let size = rd::<u32>(store + ts::SLOT_SIZE) as usize;
        if !plausible(slots) || size < 8 {
            return 0;
        }
        let d = rd::<usize>(slots + size * slot as usize);
        if plausible(d) {
            d
        } else {
            0
        }
    }
}

/// The texture name hashes and textures of a loaded dictionary.
///
/// # Safety
/// `dict` must be a live dictionary ([`txd_dict`]).
pub unsafe fn txd_entries(dict: usize) -> Vec<(u32, usize)> {
    let (keys, vals) = (rd::<usize>(dict + txd::KEYS), rd::<usize>(dict + txd::VALUES));
    let n = rd::<u16>(dict + txd::KEY_COUNT).min(rd::<u16>(dict + txd::VALUE_COUNT)) as usize;
    if !plausible(keys) || !plausible(vals) {
        return Vec::new();
    }
    (0..n).map(|i| (rd::<u32>(keys + 4 * i), rd::<usize>(vals + 8 * i))).collect()
}

/// Puts `texture` in place `index` of a dictionary; returns the one it replaced.
///
/// # Safety
/// `dict` must be a live dictionary with more than `index` textures and `texture` a live texture.
pub unsafe fn txd_set(dict: usize, index: usize, texture: usize) -> usize {
    let p = rd::<usize>(dict + txd::VALUES) + 8 * index;
    let old = rd::<usize>(p);
    wr(p, texture);
    old
}

/// Keeps a dictionary slot loaded (`true`) or lets it go again.
pub fn txd_hold(slot: u32, hold: bool) {
    // SAFETY: the store's module id; the game's ref calls ignore bad slots.
    let module = unsafe { rd::<u32>(txd_store() + ts::MODULE) };
    if hold {
        game_fn!(g::STORE_ADD_REF, fn(u32, u32, u32))(module, slot, 2);
    } else {
        game_fn!(g::STORE_REMOVE_REF, fn(u32, u32, u32))(module, slot, 2);
    }
}

fn texture_manager() -> usize {
    // SAFETY: a global pinned by a verified read site.
    let m = unsafe { rd::<usize>(game_addr(g::TEXTURE_MANAGER)) };
    if plausible(m) {
        m
    } else {
        0
    }
}

/// Asks the game to make a texture dictionary `name` from an image file in memory (DDS, PNG or
/// JPEG). Returns the request id. `data` must stay valid until [`texture_request_release`].
///
/// # Safety
/// `data`/`len` must be readable for as long as the request lives.
pub unsafe fn texture_request(name: &str, data: *const u8, len: u32) -> Option<i32> {
    let mgr = texture_manager();
    if mgr == 0 || name.is_empty() || len < 16 {
        return None;
    }
    let mut req = Block::<{ tr::SIZE }>::new();
    req.put(tr::KEY, txd_key(name));
    let s = req.ptr().add(tr::NAME);
    game_fn!(g::STRING_ASSIGN, fn(*mut u8, *const u8, u64))(s, name.as_ptr(), name.len() as u64);
    req.put(tr::DATA, data as usize);
    req.put(tr::LEN, len);
    req.put(tr::SCALE, 1u32);
    req.put(tr::FLAG_A, 1u8);
    let mut id = -1i32;
    let r = game_fn!(g::TEXTURE_REQUEST, fn(usize, *mut i32, *mut u8) -> u32)(mgr, &mut id, req.ptr());
    game_fn!(g::STRING_FREE, fn(*mut u8))(s);
    (r == 4 && id >= 0).then_some(id)
}

/// A request's state and, once ready, its dictionary slot.
pub fn texture_request_state(id: i32) -> Option<(u32, u32)> {
    let mgr = texture_manager();
    if mgr == 0 || id < 0 {
        return None;
    }
    // SAFETY: a record index below the manager's count; plain reads of its state.
    unsafe {
        if id as u32 >= rd::<u32>(mgr + tr::RECORD_COUNT) {
            return None;
        }
        let rec = rd::<usize>(mgr + tr::RECORDS) + tr::RECORD_SIZE * id as usize;
        Some((rd::<u32>(rec + tr::STATE), rd::<u32>(rec + tr::SLOT)))
    }
}

/// Frees a request and the dictionary it made.
pub fn texture_request_release(id: i32) {
    let mgr = texture_manager();
    if mgr != 0 && id >= 0 {
        game_fn!(g::TEXTURE_RELEASE, fn(usize, i32))(mgr, id);
    }
}

// --- Script cameras ----------------------------------------------------------------------------------

/// The script camera director (0 before the game has made it).
pub fn cam_director() -> usize {
    let d = game_fn!(g::CAM_SCRIPT_DIRECTOR, fn() -> usize)();
    if plausible(d) {
        d
    } else {
        0
    }
}

/// Enters [`g::CAM_SCRIPT_CREATE`] at its body: the same frame as its prologue, then a jump to
/// `body` (rcx = director, edx = metadata, r8 = body). The body ends with the function's own
/// epilogue, which returns to our caller.
#[cfg(target_arch = "x86_64")]
#[unsafe(naked)]
unsafe extern "C" fn cam_create_entry(_dir: usize, _metadata: u32, _body: usize) -> i32 {
    core::arch::naked_asm!("push rsi", "push rdi", "sub rsp, 0x28", "jmp r8")
}

/// A camera's field of view (degrees), or `None` if there's no such camera.
pub fn cam_fov(handle: i32) -> Option<f32> {
    if handle < 0 {
        return None;
    }
    let cam = game_fn!(g::CAM_FROM_HANDLE, fn(i32) -> usize)(handle);
    // SAFETY: the pool gave a live camera object; a plain field in it.
    plausible(cam).then(|| unsafe { rd::<f32>(cam + g::CAM_FOV) })
}

/// Sets a camera's field of view (1 to 130 degrees) the way the script setter stores it, without
/// the setter's other work, so it can change a little every frame. `false` if there's no such
/// camera or the value is out of range.
pub fn cam_set_fov_quietly(handle: i32, fov: f32) -> bool {
    if handle < 0 || !(1.0..=130.0).contains(&fov) {
        return false;
    }
    let cam = game_fn!(g::CAM_FROM_HANDLE, fn(i32) -> usize)(handle);
    if !plausible(cam) {
        return false;
    }
    // SAFETY: a live camera object; the field the game's setter writes.
    unsafe { wr::<f32>(cam + g::CAM_FOV, fov) };
    true
}

/// The entity a camera rides on (0: none, or no such camera).
pub fn cam_attach_entity(handle: i32) -> usize {
    if handle < 0 {
        return 0;
    }
    let cam = game_fn!(g::CAM_FROM_HANDLE, fn(i32) -> usize)(handle);
    if !plausible(cam) {
        return 0;
    }
    // SAFETY: the pool gave a live camera object; a pointer field in it.
    unsafe { rd::<usize>(cam + g::CAM_ATTACH_ENTITY) }
}

/// Creates a script camera from camera metadata (e.g. [`g::CAM_DEFAULT_SCRIPTED`]): its handle, or
/// `None` if the game refused (unknown metadata, no free camera).
/// Moves an attached, pointing camera's ride offset and look offset (both from the entity it is
/// attached to and points at) without flagging a camera cut, the way a game camera glides: the
/// script commands flag one on every change, which drops motion blur and the upscaler's history
/// for that frame (a jumpy, smeared picture if done every frame). `false` if the camera is gone or
/// rides on nothing.
pub fn cam_set_offsets_quietly(handle: i32, attach: [f32; 3], look: [f32; 3]) -> bool {
    if handle < 0 || attach.iter().chain(look.iter()).any(|v| !v.is_finite()) {
        return false;
    }
    let cam = game_fn!(g::CAM_FROM_HANDLE, fn(i32) -> usize)(handle);
    if !plausible(cam) {
        return false;
    }
    // SAFETY: the pool gave a live camera object; the offsets are plain vectors in it.
    unsafe {
        if rd::<usize>(cam + g::CAM_ATTACH_ENTITY) == 0 {
            return false;
        }
        for (i, v) in attach.iter().enumerate() {
            wr::<f32>(cam + g::CAM_ATTACH_OFFSET + 4 * i, *v);
        }
        if rd::<u32>(cam + g::CAM_LOOK_MODE) != 3 {
            for (i, v) in look.iter().enumerate() {
                wr::<f32>(cam + g::CAM_LOOK_OFFSET + 4 * i, *v);
            }
        }
    }
    true
}

/// Updates a detached scripted camera through the verified setters with camera cuts disabled.
pub fn cam_set_world_pose_quietly(handle: i32, position: [f32; 3], angles: [f32; 3]) -> bool {
    use core::sync::atomic::AtomicU8;
    const COORD: u32 = 0x05da_d4b0;
    const ROT: u32 = 0x05bd_74d0;
    static VERIFIED: AtomicU8 = AtomicU8::new(0);
    if handle < 0 || position.iter().chain(&angles).any(|value| !value.is_finite()) {
        return false;
    }
    let mut verified = VERIFIED.load(Ordering::Acquire);
    if verified == 0 {
        let matches = crate::link::game_timestamp() == 0x6af7_83d4
            && crate::sys::read_readable(game_addr(COORD), 8) == [0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x28]
            && crate::sys::read_readable(game_addr(ROT), 13) == [0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xec, 0xf0, 0, 0, 0];
        verified = if matches { 1 } else { 2 };
        VERIFIED.store(verified, Ordering::Release);
    }
    if verified != 1 {
        return false;
    }
    let cam = game_fn!(g::CAM_FROM_HANDLE, fn(i32) -> usize)(handle);
    if !plausible(cam) || unsafe { rd::<usize>(cam + g::CAM_ATTACH_ENTITY) } != 0 {
        return false;
    }
    #[repr(C, align(16))]
    struct Float4([f32; 4]);
    let position = Float4([position[0], position[1], position[2], 0.0]);
    let angles = Float4([angles[0], angles[1], angles[2], 0.0]);
    // SAFETY: signatures above verify the native helpers and their arguments.
    unsafe {
        let set_coord: extern "C" fn(i32, &Float4, u8) = core::mem::transmute(game_addr(COORD));
        let set_rot: extern "C" fn(i32, &Float4, u32, u8) = core::mem::transmute(game_addr(ROT));
        set_coord(handle, &position, 0);
        set_rot(handle, &angles, 2, 0);
    }
    true
}

/// Applies a detached Free Camera to the matrix consumed by the renderer. Script cameras
/// normally copy their requested pose into a second matrix through their own update cadence.
pub fn publish_free_camera(handle: i32, diagnostic: bool) -> Option<(Vec3, Vec3, Vec3)> {
    use core::sync::atomic::{AtomicU8, Ordering::Relaxed};
    static VERIFIED: AtomicU8 = AtomicU8::new(0);
    let mut checked = VERIFIED.load(Relaxed);
    if checked == 0 {
        let matches = crate::link::game_timestamp() == 0x6af7_83d4
            && crate::sys::read_readable(game_addr(0x00a8_1965), 16)
                == [0xc5, 0xfc, 0x10, 0x05, 0xf3, 0xb5, 0x5a, 0x09, 0xc5, 0xfc, 0x10, 0x0d, 0xcb, 0xb5, 0x5a, 0x09]
            && crate::sys::read_readable(game_addr(0x04f4_a070), 7)
                == [0x48, 0x8d, 0x05, 0x09, 0x75, 0x97, 0x04];
        checked = if matches { 1 } else { 2 };
        VERIFIED.store(checked, Relaxed);
    }
    if checked != 1 || handle < 0 { return None; }
    let camera = game_fn!(g::CAM_FROM_HANDLE, fn(i32) -> usize)(handle);
    // SAFETY: only the verified camera draw hook calls this. The renderer's selected
    // camera must be this exact object, so cutscenes, blends and other cameras keep their own pose.
    unsafe {
        if !plausible(camera) || rd::<usize>(game_addr(g::CAM_RENDERED_CAMERA)) != camera
            || rd::<usize>(camera + g::CAM_ATTACH_ENTITY) != 0
        {
            return None;
        }
        let target = camera + 0x20;
        let frame = game_addr(g::CAM_FINAL_MATRIX);
        let requested = rd::<[u32; 4]>(target + 0x30);
        if !requested[..3].iter().all(|&v| f32::from_bits(v).is_finite()) { return None; }
        let before = if diagnostic { rd::<[u32; 4]>(frame + 0x30) } else { requested };
        let orientation: [[f32; 3]; 3] = core::array::from_fn(|row| rd(target + row * 16));
        if !orientation.iter().flatten().all(|v| v.is_finite()) { return None; }
        for (row, xyz) in orientation.into_iter().enumerate() {
            // Each orientation row's fourth component belongs to the renderer.
            wr(frame + row * 16, xyz);
        }
        wr(frame + 0x30, requested);
        let decode = |value: [u32; 4]| Vec3::new(
            f32::from_bits(value[0]) + f32::from(value[3] as i16) * 32.0,
            f32::from_bits(value[1]) + f32::from((value[3] >> 16) as i16) * 32.0,
            f32::from_bits(value[2]),
        );
        let position = decode(requested);
        let drawn = if diagnostic { rd::<[u32; 4]>(frame + 0x30) } else { requested };
        Some((position, decode(before), decode(drawn)))
    }
}

pub fn cam_create(metadata: u32) -> Option<i32> {
    let dir = cam_director();
    if dir == 0 {
        return None;
    }
    #[cfg(target_arch = "x86_64")]
    {
        let body = game_addr(g::CAM_SCRIPT_CREATE.rva + g::CAM_SCRIPT_CREATE_BODY);
        // SAFETY: the patcher verified the function through its body's first instructions; the entry
        // builds exactly the frame the skipped prologue builds. The director's camera list isn't
        // locked by the game; the script lock keeps the game's own camera commands out meanwhile.
        let h = script_locked(|| unsafe { cam_create_entry(dir, metadata, body) });
        (h >= 0).then_some(h)
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let _ = metadata;
        None
    }
}

/// Deletes a script camera (nothing if the director doesn't own it).
pub fn cam_destroy(handle: i32) {
    let dir = cam_director();
    if dir != 0 {
        script_locked(|| game_fn!(g::CAM_SCRIPT_DESTROY, fn(usize, i32))(dir, handle));
    }
}

/// Script cameras take over the screen, blending in over `blend_ms`.
pub fn cam_start_rendering(blend_ms: u32) -> bool {
    let dir = cam_director();
    if dir != 0 {
        game_fn!(g::CAM_DIRECTOR_START_RENDERING, fn(usize, u32, u8))(dir, blend_ms, 1);
    }
    dir != 0
}

/// Hands the screen back to the gameplay camera, blending out over `blend_ms`.
pub fn cam_stop_rendering(blend_ms: u32) -> bool {
    let dir = cam_director();
    if dir != 0 {
        crate::cam_guard::ours(|| game_fn!(g::CAM_DIRECTOR_STOP_RENDERING, fn(usize, u32, u8))(dir, blend_ms, 1));
    }
    dir != 0
}

/// The script director's render state: 0 blending in, 1 rendering, 2 blending out, 3 off.
pub fn cam_render_state() -> Option<u32> {
    let dir = cam_director();
    // SAFETY: a live director (the game keeps it for its whole run); a field it owns.
    (dir != 0).then(|| unsafe { rd::<u32>(dir + g::CAM_DIRECTOR_RENDER_STATE) })
}

/// Runs `f` holding the script lock, as the game's command handlers do.
pub fn script_locked<R>(f: impl FnOnce() -> R) -> R {
    let lock = game_addr(g::SCRIPT_LOCK);
    game_fn!(g::LOCK_ENTER, fn(usize))(lock);
    let r = f();
    game_fn!(g::LOCK_LEAVE, fn(usize))(lock);
    r
}

/// Whether `entity` has the attachment sub-object (`*(entity+0x28)->+0x08`) that the particle
/// attachment helpers require.
unsafe fn entity_ready_for_ptfx(entity: usize) -> bool {
    if entity == 0 {
        return true;
    }
    if !plausible(entity) {
        return false;
    }
    let ext = rd::<usize>(entity + 40);
    plausible(ext) && rd::<usize>(ext + 8) != 0
}

/// Plays a particle effect once at `at` (rotation in radians), or on `entity` (then `at` and `rot`
/// are an offset from it; `bone` -1 for none), with an optional colour (r, g, b, a in 0..1).
/// Returns `false` if `entity` is not ready for particle attachment.
///
/// # Safety
/// `entity` must be 0 or a live entity.
pub unsafe fn trigger_particle_effect(effect: u32, entity: usize, bone: i32, at: Vec3, rot: Vec3, scale: f32, colour: Option<[f32; 4]>) -> bool {
    if !entity_ready_for_ptfx(entity) {
        return false;
    }
    let p = Float4([at.x, at.y, at.z, 0.0]);
    let r = Float4([rot.x, rot.y, rot.z, 0.0]);
    if let Some([red, green, blue, alpha]) = colour {
        let o = game_addr(g::PTFX_OVERRIDES);
        wr::<[f32; 4]>(o, [red.clamp(0.0, 1.0), green.clamp(0.0, 1.0), blue.clamp(0.0, 1.0), alpha.clamp(0.0, 1.0)]);
    }
    game_fn!(g::PTFX_TRIGGER, fn(u32, usize, i32, *const Float4, *const Float4, f32, u8, u8, u8, u32))(effect, entity, bone, &p, &r, scale, 0, 0, 0, 0);
    true
}

/// Starts a looping particle effect at `at` (rotation in radians), or attached to `entity` (then
/// `at` and `rot` are an offset from it; `bone` -1 for none). Returns the non-zero handle, or `0`
/// on failure.
///
/// # Safety
/// `entity` must be 0 or a live entity.
pub unsafe fn start_looped_particle_effect(effect: u32, entity: usize, bone: i32, at: Vec3, rot: Vec3, scale: f32) -> u32 {
    if !entity_ready_for_ptfx(entity) {
        return 0;
    }
    let p = Float4([at.x, at.y, at.z, 0.0]);
    let r = Float4([rot.x, rot.y, rot.z, 0.0]);
    game_fn!(g::PTFX_LOOPED_START, fn(u32, usize, i32, *const Float4, *const Float4, f32, u8, u8, u8, u32) -> u32)(
        effect, entity, bone, &p, &r, scale, 0, 0, 0, 0,
    )
}

/// Whether a looping particle effect handle is currently active.
pub fn is_looped_particle_active(handle: u32) -> bool {
    if handle == 0 {
        return false;
    }
    game_fn!(g::PTFX_LOOPED_FIND, fn(u32) -> usize)(handle) != 0
}

/// Stops a looping particle effect gracefully (stops emitting; existing particles fade out).
pub fn stop_looped_particle_effect(handle: u32) -> bool {
    if handle == 0 {
        return false;
    }
    game_fn!(g::PTFX_LOOPED_STOP, fn(u32) -> u8)(handle) != 0
}

/// Stops and immediately removes a looping particle effect.
pub fn remove_looped_particle_effect(handle: u32) -> bool {
    if handle == 0 {
        return false;
    }
    game_fn!(g::PTFX_LOOPED_REMOVE, fn(u32) -> u8)(handle) != 0
}

/// Sets the position/offset and rotation (radians) of a looping particle effect.
pub fn set_looped_particle_offsets(handle: u32, pos: Vec3, rot: Vec3) {
    if handle == 0 {
        return;
    }
    let p = Float4([pos.x, pos.y, pos.z, 0.0]);
    let r = Float4([rot.x, rot.y, rot.z, 0.0]);
    game_fn!(g::PTFX_LOOPED_SET_OFFSETS, fn(u32, *const Float4, *const Float4))(handle, &p, &r);
}

/// Sets the RGB colour (0..1) of a looping particle effect.
pub fn set_looped_particle_colour(handle: u32, rgb: [f32; 3]) {
    if handle == 0 {
        return;
    }
    let c = Float4([rgb[0].clamp(0.0, 1.0), rgb[1].clamp(0.0, 1.0), rgb[2].clamp(0.0, 1.0), 0.0]);
    game_fn!(g::PTFX_LOOPED_SET_COLOUR, fn(u32, *const Float4))(handle, &c);
}

/// Sets the alpha (0..1) of a looping particle effect.
pub fn set_looped_particle_alpha(handle: u32, alpha: f32) {
    if handle == 0 {
        return;
    }
    game_fn!(g::PTFX_LOOPED_SET_ALPHA, fn(u32, f32))(handle, alpha.clamp(0.0, 1.0));
}

/// Sets the scale of a looping particle effect (clamped by the game to 0..50).
pub fn set_looped_particle_scale(handle: u32, scale: f32) {
    if handle == 0 {
        return;
    }
    game_fn!(g::PTFX_LOOPED_SET_SCALE, fn(u32, f32))(handle, scale);
}

/// Sets an evolution parameter (by name hash) on a looping particle effect.
pub fn set_looped_particle_evolution(handle: u32, evo_hash: u32, value: f32) {
    if handle == 0 {
        return;
    }
    game_fn!(g::PTFX_LOOPED_SET_EVOLUTION, fn(u32, u32, f32))(handle, evo_hash, value);
}

#[cfg(test)]
mod carry_tests {
    use super::{carry_unlifted, CARRY_LIFT};

    #[test]
    fn a_lift_is_recognised_and_undone() {
        for v in [0, 1, 2, 10, CARRY_LIFT - 1] {
            assert_eq!(carry_unlifted(v), Some(v));
            assert_eq!(carry_unlifted(v + CARRY_LIFT), Some(v));
        }
        assert_eq!(carry_unlifted(-1), None);
        assert_eq!(carry_unlifted(2 * CARRY_LIFT), None);
        assert_eq!(carry_unlifted(i32::MAX), None);
    }
}
