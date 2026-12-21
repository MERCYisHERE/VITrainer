//! Steering Hands: while you drive a car, your character's hands stay on the steering wheel's rim
//! as it turns. Each hand holds its place on the rim and goes round with it. When a hand has gone
//! as far round as it comfortably can, it lets go, lifts, and takes a new grip further back while
//! the other hand keeps hold (hand over hand). Once the wheel settles, the hands go back to its
//! sides one at a time.
//!
//! The arms are moved only in the copy of the pose each frame is drawn from (see jiggle_pose);
//! animation, physics and the game's own pose are left alone. For each hand, the game's animated
//! hand is turned about the wheel's axis to its place on the rim, so its grip on the rim is the
//! animation's own. The elbow is solved from the shoulder to that hand, keeping the arm's lengths
//! and the animation's elbow direction, and everything below each joint (forearm twist, fingers)
//! moves with it.
//!
//! Where things are:
//! - A skeleton's pose (crSkeleton + 0, laid out per bone slot): local transforms, one spare
//!   slot, then object-space transforms (rotation quaternion, position, scale: 48 bytes each),
//!   then each bone's slot (i16) and each bone's parent bone (i16, -1 for the root), read by the
//!   game at 0x4da4e20. Bone counts are at +0x1d4 (bones) and +0x1d8 (slots).
//! - A vehicle's skeleton is behind its virtual at vtable + 0x98 (0x4da4a20), as the game's part
//!   rotation reads it (0x528a93f). Its steering wheel bone is the part map entry 0x80
//!   (model info + 0xf8).
//! - The wheel turns about one axis of its own (the game turns it about its local Y, 0x528ab96).
//!   That axis is measured from two of the wheel's poses the first time it turns, not assumed.
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use alloc::vec::Vec;

use zrox::{Flow, Game};
use zrox::__private::rt::{engine, link};
use crate::jiggle_pose as pose;

static ON: AtomicBool = AtomicBool::new(true);
const KEY: &str = "cam_steering_hands";

const STRIDE: usize = 48;
const BONES: usize = 0x1d4;
const SLOTS: usize = 0x1d8;
const MAX_BONES: usize = 1536;
/// The part map entry of a car's steering wheel, and where a vehicle's part map is.
const WHEEL_PART: usize = 0x80;
const PART_MAP: usize = 0xf8;
const VEHICLE_TYPE: usize = 0xfa;
const GET_SKELETON_SLOT: usize = 0x98;
const ENTITY_MATRIX: usize = 0x40;

/// Each hand's comfortable reach round the rim (degrees from the top, clockwise as the driver
/// sees it; the left hand's range mirrors the right's): past it the hand regrips, and past it by
/// HARD_PAST it regrips even if the other hand hasn't finished regripping.
const REACH_OUT: f32 = 165.0;
const REACH_IN: f32 = 35.0;
const HARD_PAST: f32 = 30.0;
/// A regrip lands this far back from the hand's resting place, against the way the wheel turns.
const REGRIP_BACK: f32 = 40.0;
/// The hands keep at least this far apart round the rim.
const APART: f32 = 60.0;
/// A regrip's speed round the rim (degrees a second) and its time limits (ms).
const REGRIP_SPEED: f32 = 700.0;
const REGRIP_MIN_MS: f32 = 140.0;
const REGRIP_MAX_MS: f32 = 300.0;
/// How far a regripping hand lifts off the rim toward the driver (m).
const LIFT: f32 = 0.05;
/// After the wheel has been this still (degrees a second) for SETTLE_MS, a hand this far
/// (degrees) from its resting place goes back to it.
const STILL: f32 = 25.0;
const SETTLE_MS: u64 = 400;
const SETTLE_FAR: f32 = 25.0;
/// How quickly the hands take over from the animation and give it back (per second).
const BLEND_IN: f32 = 6.0;
const BLEND_OUT: f32 = 8.0;
/// A hand counts as on the rim within these distances (m) of the rim the animation holds.
const ON_RIM_RADIUS: f32 = 0.06;
const ON_RIM_DEPTH: f32 = 0.07;
/// The wheel must turn this far (degrees) between two poses to measure its axis.
const AXIS_SAMPLE: f32 = 25.0;

pub fn on() -> bool { ON.load(Ordering::Relaxed) }

pub fn set(g: &Game<'_>, on: bool) {
    ON.store(on, Ordering::Relaxed);
    let _ = g.store().set(KEY, on);
}

// --- Vector and quaternion maths (x, y, z, w quaternions, as the game stores them) -------------

type V = [f32; 3];
type Q = [f32; 4];

fn add(a: V, b: V) -> V { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn sub(a: V, b: V) -> V { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn mul(a: V, s: f32) -> V { [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn len(a: V) -> f32 { libm::sqrtf(dot(a, a)) }
fn unit(a: V) -> Option<V> {
    let l = len(a);
    (l > 1e-6 && l.is_finite()).then(|| mul(a, 1.0 / l))
}
fn finite(a: &[f32]) -> bool { a.iter().all(|v| v.is_finite()) }

fn qmul(a: Q, b: Q) -> Q {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
fn qconj(q: Q) -> Q { [-q[0], -q[1], -q[2], q[3]] }
fn qnorm(q: Q) -> Q {
    let l = libm::sqrtf(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    if l > 1e-6 { [q[0] / l, q[1] / l, q[2] / l, q[3] / l] } else { [0.0, 0.0, 0.0, 1.0] }
}
fn qrot(q: Q, v: V) -> V {
    let u = [q[0], q[1], q[2]];
    let t = mul(cross(u, v), 2.0);
    add(add(v, mul(t, q[3])), cross(u, t))
}
fn qaxis(axis: V, angle: f32) -> Q {
    let (s, c) = (libm::sinf(angle * 0.5), libm::cosf(angle * 0.5));
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}
/// The shortest rotation taking unit vector `a` to unit vector `b`.
fn qfromto(a: V, b: V) -> Q {
    let c = dot(a, b);
    if c < -0.9999 {
        let side = if a[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let axis = unit(cross(a, side)).unwrap_or([0.0, 0.0, 1.0]);
        return [axis[0], axis[1], axis[2], 0.0];
    }
    let x = cross(a, b);
    qnorm([x[0], x[1], x[2], 1.0 + c])
}
/// Halfway between two rotations.
fn qhalf(a: Q, b: Q) -> Q {
    let s = if a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3] < 0.0 { -1.0 } else { 1.0 };
    qnorm([a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s, a[3] + b[3] * s])
}
/// The angle (radians) of `v` round `axis` from `up`, positive turning right-handed about the axis.
fn angle_round(axis: V, up: V, v: V) -> f32 {
    libm::atan2f(dot(axis, cross(up, v)), dot(up, v))
}
fn wrap(a: f32) -> f32 {
    let tau = core::f32::consts::TAU;
    a - tau * libm::floorf((a + core::f32::consts::PI) / tau)
}

// --- Reading skeleton poses ----------------------------------------------------------------------

/// One bone's object-space rotation and position.
#[derive(Clone, Copy)]
struct Joint { q: Q, p: V }

/// Where a bone's object-space transform is in a pose (None if this level of detail leaves the
/// bone out).
unsafe fn slot(pose: *const u8, slots: usize, bones: usize, bone: u16) -> Option<usize> {
    let bone = bone as usize;
    if bone >= bones { return None; }
    let at = pose.add(STRIDE * (2 * slots + 1)).cast::<i16>().add(bone).read() as u16 as usize;
    (at < slots).then_some(STRIDE * (slots + 1 + at))
}

unsafe fn read_joint(pose: *const u8, at: usize) -> Option<Joint> {
    let f = pose.add(at).cast::<f32>();
    let q = [f.read(), f.add(1).read(), f.add(2).read(), f.add(3).read()];
    let p = [f.add(4).read(), f.add(5).read(), f.add(6).read()];
    let n = q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3];
    (finite(&q) && finite(&p) && (n - 1.0).abs() < 0.05).then_some(Joint { q, p })
}

unsafe fn write_joint(pose: *mut u8, at: usize, j: Joint) {
    let f = pose.add(at).cast::<f32>();
    for (i, v) in j.q.iter().chain(j.p.iter()).enumerate() {
        f.add(i).write(*v);
    }
}

/// A live skeleton's pose: (pose, slots, bones), when readable.
unsafe fn live_pose(skeleton: usize) -> Option<(*const u8, usize, usize)> {
    if !pose::readable(skeleton, 0x1e0) { return None; }
    let bones = engine::rd::<u32>(skeleton + BONES) as usize;
    let slots = engine::rd::<u32>(skeleton + SLOTS) as usize;
    let data = engine::rd::<usize>(skeleton);
    if bones == 0 || bones > MAX_BONES || slots == 0 || slots > bones || data & 15 != 0
        || !pose::readable(data, STRIDE * (2 * slots + 1) + bones * 4) {
        return None;
    }
    Some((data as *const u8, slots, bones))
}

unsafe fn live_joint(skeleton: usize, bone: u16) -> Option<Joint> {
    let (data, slots, bones) = live_pose(skeleton)?;
    read_joint(data, slot(data, slots, bones, bone)?)
}

/// A live bone's object-space transform worked out from its local transform and its parent's
/// object-space one (as the game's skeleton update does, 0x4da4e20), so it's current as soon as
/// the bone's local transform is, whenever the object-space ones are brought up to date.
unsafe fn live_composed(skeleton: usize, bone: u16) -> Option<Joint> {
    let (data, slots, bones) = live_pose(skeleton)?;
    let object = slot(data, slots, bones, bone)?;
    let local = read_joint(data, object - STRIDE * (slots + 1))?;
    let parent = data.add(STRIDE * (2 * slots + 1) + 2 * bones).cast::<i16>().add(bone as usize).read();
    if parent < 0 { return Some(local); }
    let Some(up) = slot(data, slots, bones, parent as u16).and_then(|at| read_joint(data, at)) else { return read_joint(data, object) };
    Some(Joint { q: qnorm(qmul(up.q, local.q)), p: add(up.p, qrot(up.q, local.p)) })
}

/// How far apart two rotations are (radians).
fn apart(a: Q, b: Q) -> f32 {
    let d = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).abs().min(1.0);
    2.0 * libm::acosf(d)
}

// --- What the script tick hands the renderer ------------------------------------------------------

/// The bones below the arm joints that move with them: up to this many per arm.
const MAX_LINKED: usize = 96;
/// What a linked bone moves with: the upper arm, the forearm, the hand, or halfway between the
/// forearm and the hand (forearm twist bones).
const WITH_UPPER: u8 = 0;
const WITH_FOREARM: u8 = 1;
const WITH_HAND: u8 = 2;
const WITH_TWIST: u8 = 3;

#[derive(Clone, Copy)]
struct Arm {
    /// Upper arm, forearm and hand.
    chain: [u16; 3],
    linked: [(u16, u8); MAX_LINKED],
    count: usize,
}

#[derive(Clone, Copy)]
struct HandRig {
    definition: usize,
    bones: u32,
    arms: [Arm; 2],
}

impl HandRig {
    const EMPTY: Self = Self {
        definition: 0,
        bones: 0,
        arms: [Arm { chain: [0; 3], linked: [(0, 0); MAX_LINKED], count: 0 }; 2],
    };
}

/// Where each hand should be: holding the rim at an angle from the wheel's own reference
/// (radians), or off it at an angle from the top (radians), lifted by `lift` (m).
#[derive(Clone, Copy, Default)]
struct Grip {
    weight: f32,
    hold: bool,
    angle: f32,
    lift: f32,
}

#[derive(Clone, Copy)]
struct Frame {
    ped_matrix: usize,
    wheel_skeleton: usize,
    wheel_bone: u16,
    /// Vehicle space to the ped's space: where the vehicle's x, y and z axes and origin are.
    to_ped: [V; 4],
    /// The wheel's turning axis and a reference across it, in the wheel's own frame.
    axis: V,
    across: V,
    hands: [Grip; 2],
    rigs: [HandRig; 3],
}

impl Frame {
    const EMPTY: Self = Self {
        ped_matrix: 0,
        wheel_skeleton: 0,
        wheel_bone: 0,
        to_ped: [[0.0; 3]; 4],
        axis: [0.0; 3],
        across: [0.0; 3],
        hands: [Grip { weight: 0.0, hold: false, angle: 0.0, lift: 0.0 }; 2],
        rigs: [HandRig::EMPTY; 3],
    };
}

/// What the renderer needs for one rig.
#[derive(Clone, Copy)]
pub(crate) struct Work {
    wheel_skeleton: usize,
    wheel_bone: u16,
    to_ped: [V; 4],
    axis: V,
    across: V,
    hands: [Grip; 2],
    rig: HandRig,
}

/// Three frames in turn: the tick writes the one after the current, then makes it current, so a
/// renderer copying the current one is never written under (that would take two ticks).
struct Shared {
    frames: [UnsafeCell<Frame>; 3],
    current: AtomicUsize,
}

unsafe impl Sync for Shared {}

static SHARED: Shared = Shared {
    frames: [const { UnsafeCell::new(Frame::EMPTY) }; 3],
    current: AtomicUsize::new(0),
};
static ENABLED: AtomicBool = AtomicBool::new(false);
static PED_MATRIX: AtomicUsize = AtomicUsize::new(0);
static EDITED: AtomicUsize = AtomicUsize::new(0);
/// Drawn rigs of the player that aren't ones with arms found, and the last one's definition and
/// bone count; and arm rigs drawn against another matrix than the player's, and that matrix.
static UNMATCHED: AtomicUsize = AtomicUsize::new(0);
static UNMATCHED_RIG: AtomicUsize = AtomicUsize::new(0);
static ELSEWHERE: AtomicUsize = AtomicUsize::new(0);
static ELSEWHERE_PARENT: AtomicUsize = AtomicUsize::new(0);

fn publish(frame: &Frame) {
    let next = (SHARED.current.load(Ordering::Relaxed) + 1) % 3;
    unsafe { *SHARED.frames[next].get() = *frame; }
    SHARED.current.store(next, Ordering::Release);
    PED_MATRIX.store(frame.ped_matrix, Ordering::Release);
    ENABLED.store(true, Ordering::Release);
}

fn withdraw() {
    ENABLED.store(false, Ordering::Release);
    PED_MATRIX.store(0, Ordering::Release);
}

pub fn active() -> bool { ENABLED.load(Ordering::Acquire) }

/// The work for a render input, if it's one of the player's rigs with arms to move.
pub(crate) unsafe fn work_for(parent: usize, definition: usize, bones: u32) -> Option<Work> {
    let ped = PED_MATRIX.load(Ordering::Acquire);
    if parent == 0 || ped == 0 { return None; }
    let frame = &*SHARED.frames[SHARED.current.load(Ordering::Acquire)].get();
    let Some(rig) = frame.rigs.iter().find(|rig| rig.definition == definition && rig.bones == bones && rig.definition != 0).copied() else {
        if parent == ped {
            UNMATCHED.fetch_add(1, Ordering::Relaxed);
            UNMATCHED_RIG.store(definition ^ (bones as usize) << 48, Ordering::Relaxed);
        }
        return None;
    };
    if parent != ped {
        ELSEWHERE.fetch_add(1, Ordering::Relaxed);
        ELSEWHERE_PARENT.store(parent, Ordering::Relaxed);
        return None;
    }
    frame.hands.iter().any(|h| h.weight > 0.001).then_some(Work {
        wheel_skeleton: frame.wheel_skeleton,
        wheel_bone: frame.wheel_bone,
        to_ped: frame.to_ped,
        axis: frame.axis,
        across: frame.across,
        hands: frame.hands,
        rig,
    })
}

/// Whether this level of detail draws an arm to move.
pub(crate) unsafe fn present(pose: *const u8, slots: usize, bones: usize, work: &Work) -> bool {
    work.rig.arms.iter().zip(&work.hands).any(|(arm, hand)| {
        hand.weight > 0.001 && arm.chain.iter().all(|&b| slot(pose, slots, bones, b).is_some())
    })
}

fn to_ped(m: &[V; 4], p: V) -> V { add(add(add(mul(m[0], p[0]), mul(m[1], p[1])), mul(m[2], p[2])), m[3]) }
fn dir_to_ped(m: &[V; 4], v: V) -> V { add(add(mul(m[0], v[0]), mul(m[1], v[1])), mul(m[2], v[2])) }

/// The wheel in the ped's space: centre, turning axis (pointing away from the driver), the up
/// direction across it, and its turn (radians from that up direction).
#[derive(Clone, Copy)]
struct Wheel { centre: V, axis: V, up: V, turn: f32 }

fn wheel_in_ped(joint: Joint, to: &[V; 4], axis: V, across: V, right: V) -> Option<Wheel> {
    // The top is the rim's highest point (the far side of a flat wheel). The axis points away
    // from the driver, which is the way that puts the driver's right shoulder (`right`, from the
    // left shoulder) on the right of the wheel: angles then run clockwise as the driver sees it.
    let mut a = unit(dir_to_ped(to, qrot(joint.q, axis)))?;
    let lifted = sub([0.0, 0.0, 1.0], mul(a, a[2]));
    let up = if len(lifted) > 0.2 { unit(lifted)? } else { unit(sub([0.0, 1.0, 0.0], mul(a, a[1])))? };
    if dot(cross(a, up), right) < 0.0 { a = mul(a, -1.0); }
    let reference = dir_to_ped(to, qrot(joint.q, across));
    Some(Wheel { centre: to_ped(to, joint.p), axis: a, up, turn: angle_round(a, up, reference) })
}

/// Moves the arms in a private copy of a pose.
pub(crate) unsafe fn apply(pose: *mut u8, slots: usize, bones: usize, work: &Work) {
    let shoulder = |side: usize| slot(pose, slots, bones, work.rig.arms[side].chain[0]).and_then(|at| read_joint(pose, at)).map(|j| j.p);
    let (Some(left), Some(right)) = (shoulder(0), shoulder(1)) else { return };
    let Some(wheel) = live_composed(work.wheel_skeleton, work.wheel_bone)
        .and_then(|joint| wheel_in_ped(joint, &work.to_ped, work.axis, work.across, sub(right, left))) else { return };
    let mut moved = false;
    for (arm, hand) in work.rig.arms.iter().zip(&work.hands) {
        if hand.weight > 0.001 && move_arm(pose, slots, bones, arm, hand, &wheel) { moved = true; }
    }
    if moved { EDITED.fetch_add(1, Ordering::Relaxed); }
}

unsafe fn move_arm(pose: *mut u8, slots: usize, bones: usize, arm: &Arm, hand: &Grip, wheel: &Wheel) -> bool {
    let [Some(a0), Some(a1), Some(a2)] = arm.chain.map(|b| slot(pose, slots, bones, b)) else { return false };
    let at = [a0, a1, a2];
    if at[0] == at[1] || at[1] == at[2] || at[0] == at[2] { return false; }
    let (Some(upper), Some(fore), Some(palm)) = (read_joint(pose, at[0]), read_joint(pose, at[1]), read_joint(pose, at[2])) else { return false };
    let (s, e, w) = (upper.p, fore.p, palm.p);
    // Turn the animated hand round the wheel to its place on the rim.
    let now = angle_round(wheel.axis, wheel.up, sub(w, wheel.centre));
    let wanted = if hand.hold { wheel.turn + hand.angle } else { hand.angle };
    let turn = qaxis(wheel.axis, wrap(wanted - now) * hand.weight);
    let target = sub(add(wheel.centre, qrot(turn, sub(w, wheel.centre))), mul(wheel.axis, hand.lift * hand.weight));
    let Some((e2, w2)) = reach(s, e, w, target) else { return false };
    let bend = [bend_turn(sub(e, s), sub(w, e), sub(e2, s), sub(w2, e2)), bend_turn(sub(w, e), sub(e, s), sub(w2, e2), sub(e2, s))];
    let (d1, d2) = (bend[0], bend[1]);
    let joints = [
        Joint { q: qnorm(qmul(d1, upper.q)), p: s },
        Joint { q: qnorm(qmul(d2, fore.q)), p: e2 },
        Joint { q: qnorm(qmul(turn, palm.q)), p: w2 },
    ];
    let twist = qhalf(d2, turn);
    let mut linked = [None; MAX_LINKED];
    for (i, &(bone, with)) in arm.linked[..arm.count].iter().enumerate() {
        let Some(at) = slot(pose, slots, bones, bone) else { continue };
        let Some(j) = read_joint(pose, at) else { continue };
        let next = match with {
            WITH_UPPER => Joint { q: qmul(d1, j.q), p: add(s, qrot(d1, sub(j.p, s))) },
            WITH_FOREARM => Joint { q: qmul(d2, j.q), p: add(e2, qrot(d2, sub(j.p, e))) },
            WITH_HAND => Joint { q: qmul(turn, j.q), p: add(w2, qrot(turn, sub(j.p, w))) },
            _ => Joint { q: qmul(twist, j.q), p: add(e2, qrot(d2, sub(j.p, e))) },
        };
        if finite(&next.q) && finite(&next.p) { linked[i] = Some((at, Joint { q: qnorm(next.q), p: next.p })); }
    }
    for (at, j) in at.iter().zip(joints) { write_joint(pose, *at, j); }
    for (at, j) in linked.iter().flatten() { write_joint(pose, *at, *j); }
    true
}

/// Solves the elbow for the hand at `target`: the arm keeps its lengths and the animation's
/// elbow direction, swung with the shoulder-to-hand line. Returns the elbow and where the hand
/// gets to (short of the target if it's out of reach).
fn reach(s: V, e: V, w: V, target: V) -> Option<(V, V)> {
    let (l1, l2) = (len(sub(e, s)), len(sub(w, e)));
    if l1 < 0.05 || l2 < 0.05 { return None; }
    let old = unit(sub(w, s))?;
    let to = sub(target, s);
    let dir = unit(to).unwrap_or(old);
    let dist = len(to).clamp((l1 - l2).abs() + 0.002, l1 + l2 - 0.002);
    let hint = qrot(qfromto(old, dir), sub(e, s));
    let side = unit(sub(hint, mul(dir, dot(hint, dir))))?;
    let cos = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist)).clamp(-1.0, 1.0);
    let sin = libm::sqrtf((1.0 - cos * cos).max(0.0));
    let e2 = add(s, add(mul(dir, l1 * cos), mul(side, l1 * sin)));
    let w2 = add(s, mul(dir, dist));
    (finite(&e2) && finite(&w2)).then_some((e2, w2))
}

/// The rotation taking a bone along `bone` (bent toward `other` at its joint) to `bone2` (bent
/// toward `other2`): the swing between the bone directions, then the twist that keeps the
/// arm's bend on the same side.
fn bend_turn(bone: V, other: V, bone2: V, other2: V) -> Q {
    let (Some(u), Some(u2)) = (unit(bone), unit(bone2)) else { return [0.0, 0.0, 0.0, 1.0] };
    let swing = qfromto(u, u2);
    let (Some(n), Some(n2)) = (unit(cross(bone, other)), unit(cross(bone2, other2))) else { return swing };
    let n1 = qrot(swing, n);
    let (Some(a), Some(b)) = (unit(sub(n1, mul(u2, dot(n1, u2)))), unit(sub(n2, mul(u2, dot(n2, u2))))) else { return swing };
    let spin = libm::atan2f(dot(u2, cross(a, b)), dot(a, b));
    qnorm(qmul(qaxis(u2, spin), swing))
}

// --- The script tick: finding the wheel and arms, and gripping ---------------------------------

#[derive(Clone, Copy)]
enum Mode {
    /// On the rim at this angle from the wheel's reference (radians).
    Hold(f32),
    /// Regripping: from and to angles from the top (radians), start time and length (ms).
    Move { from: f32, to: f32, start: u64, ms: u64 },
}

#[derive(Clone, Copy)]
struct Hand { mode: Mode, weight: f32, rest: f32 }

/// A wheel axis measured for a vehicle model.
#[derive(Clone, Copy)]
struct Axis { model: u64, axis: V, across: V }

struct State {
    frame: Frame,
    hands: [Hand; 2],
    axes: Vec<Axis>,
    /// The wheel pose the axis is measured from, and the vehicle it was in.
    sample: Option<(usize, Q)>,
    rig_for: usize,
    rig_at: u64,
    rig_logged: bool,
    rim: Option<(f32, f32)>,
    last_turn: Option<f32>,
    still_since: u64,
    last_ms: u64,
    shown: bool,
    active_since: u64,
    counted: bool,
    regrips_logged: u32,
    vehicle_logged: usize,
    hooked: bool,
    broken: bool,
    unturned: Option<(u64, Q, Q, f32, f32, f32)>,
    unturned_logged: bool,
    oriented: bool,
}

const NAMES: [[&str; 4]; 2] = [
    ["SKEL_L_UpperArm", "SKEL_L_Forearm", "SKEL_L_Hand", "RB_L_ForeArmRoll"],
    ["SKEL_R_UpperArm", "SKEL_R_Forearm", "SKEL_R_Hand", "RB_R_ForeArmRoll"],
];

/// Finds a rig's arm bones and every bone that moves with each arm joint.
unsafe fn arm_rig(address: usize, definition: usize, bones: u32, log: bool) -> Option<HandRig> {
    let mut rig = HandRig { definition, bones, ..HandRig::EMPTY };
    let (data, slots, count) = live_pose(address)?;
    if count != bones as usize { return None; }
    let parents = data.add(STRIDE * (2 * slots + 1) + 2 * count).cast::<i16>();
    let parent = |b: usize| -> Option<usize> { let p = parents.add(b).read(); (p >= 0 && (p as usize) < count).then_some(p as usize) };
    let mut found = [[None; 4]; 2];
    for (side, names) in NAMES.iter().enumerate() {
        for (i, name) in names.iter().enumerate() {
            found[side][i] = pose::find_bone(address, zrox::hash::joaat(name), bones);
        }
    }
    for side in 0..2 {
        let [Some(u), Some(f), Some(h)] = [found[side][0], found[side][1], found[side][2]] else {
            if log { zrox::log!("steering hands: rig {definition:#x} ({bones} bones) has no {} arm", if side == 0 { "left" } else { "right" }); }
            return None;
        };
        if parent(f as usize) != Some(u as usize) || parent(h as usize) != Some(f as usize) {
            if log { zrox::log!("steering hands: rig {definition:#x}: the {} arm's bones aren't parent to child", if side == 0 { "left" } else { "right" }); }
            return None;
        }
        rig.arms[side].chain = [u, f, h];
    }
    // Every bone gets what it moves with from its nearest arm joint (or twist bone) above it.
    for b in 0..count {
        let mut at = b;
        let mut hit = None;
        for _ in 0..64 {
            for side in 0..2 {
                let names = &found[side];
                if Some(at as u16) == names[3] { hit = Some((side, WITH_TWIST)); }
                else if Some(at as u16) == names[2] { hit = Some((side, WITH_HAND)); }
                else if Some(at as u16) == names[1] { hit = Some((side, WITH_FOREARM)); }
                else if Some(at as u16) == names[0] { hit = Some((side, WITH_UPPER)); }
            }
            if hit.is_some() { break; }
            match parent(at) { Some(p) => at = p, None => break }
        }
        let Some((side, with)) = hit else { continue };
        if rig.arms[side].chain.contains(&(b as u16)) { continue; }
        let arm = &mut rig.arms[side];
        if arm.count == MAX_LINKED {
            if log { zrox::log!("steering hands: rig {definition:#x}: more than {MAX_LINKED} bones on one arm"); }
            return None;
        }
        arm.linked[arm.count] = (b as u16, with);
        arm.count += 1;
    }
    if log {
        zrox::log!("steering hands: arms found in rig {definition:#x} ({bones} bones): left {:?} with {} more, right {:?} with {} more",
            rig.arms[0].chain, rig.arms[0].count, rig.arms[1].chain, rig.arms[1].count);
    }
    Some(rig)
}

/// A vehicle's skeleton and steering wheel bone.
unsafe fn wheel_of(vehicle: usize) -> Option<(usize, u16)> {
    if !pose::readable(vehicle, 0x100) || engine::rd::<u8>(vehicle + VEHICLE_TYPE) != 0 { return None; }
    let table = engine::rd::<usize>(vehicle);
    if !pose::readable(table, GET_SKELETON_SLOT + 8) { return None; }
    let get: extern "C" fn(usize) -> usize = core::mem::transmute(engine::rd::<usize>(table + GET_SKELETON_SLOT));
    let holder = get(vehicle);
    if holder == 0 || !pose::readable(holder, 8) { return None; }
    let skeleton = engine::rd::<usize>(holder);
    if !pose::readable(skeleton, 0x1e0) || engine::rd::<usize>(skeleton + 8) != vehicle + ENTITY_MATRIX { return None; }
    let info = engine::rd::<usize>(vehicle + 0x20);
    if !pose::readable(info, PART_MAP + 8) { return None; }
    let map = engine::rd::<usize>(info + PART_MAP);
    if !pose::readable(map, 8) { return None; }
    let parts = engine::rd::<usize>(map);
    if !pose::readable(parts, WHEEL_PART * 2 + 2) { return None; }
    let bone = engine::rd::<i16>(parts + WHEEL_PART * 2);
    let (_, _, bones) = live_pose(skeleton)?;
    (bone >= 0 && (bone as usize) < bones).then_some((skeleton, bone as u16))
}

fn basis(e: zrox::Entity<'_>) -> Option<[V; 4]> {
    let [r, f, u] = e.basis().ok()?;
    let p = e.position().ok()?;
    Some([[r.x, r.y, r.z], [f.x, f.y, f.z], [u.x, u.y, u.z], [p.x, p.y, p.z]])
}

/// Vehicle space to ped space, from both world matrices (rows: right, forward, up, position).
fn vehicle_to_ped(ped: &[V; 4], veh: &[V; 4]) -> [V; 4] {
    let into = |v: V| [dot(ped[0], v), dot(ped[1], v), dot(ped[2], v)];
    [into(veh[0]), into(veh[1]), into(veh[2]), into(sub(veh[3], ped[3]))]
}

fn deg(r: f32) -> f32 { r.to_degrees() }

impl State {
    fn new() -> Self {
        let hand = |rest: f32| Hand { mode: Mode::Hold(0.0), weight: 0.0, rest: rest.to_radians() };
        Self {
            frame: Frame::EMPTY,
            hands: [hand(-80.0), hand(80.0)],
            axes: Vec::new(),
            sample: None,
            rig_for: 0,
            rig_at: 0,
            rig_logged: false,
            rim: None,
            last_turn: None,
            still_since: 0,
            last_ms: 0,
            shown: false,
            active_since: 0,
            counted: false,
            regrips_logged: 0,
            vehicle_logged: 0,
            hooked: false,
            broken: false,
            unturned: None,
            unturned_logged: false,
            oriented: false,
        }
    }

    fn fade(&mut self, dt: f32) {
        let mut any = false;
        for h in &mut self.hands {
            h.weight = (h.weight - BLEND_OUT * dt).max(0.0);
            any |= h.weight > 0.0;
        }
        self.last_turn = None;
        self.active_since = 0;
        if any { self.send(); } else { withdraw(); }
    }

    /// Publishes the hands, hooking the render path the first time.
    fn send(&mut self) {
        if !self.hooked {
            if self.broken { return; }
            if let Err(error) = pose::install_for(pose::HANDS) {
                zrox::log!("steering hands: the render path couldn't be hooked: {error}");
                self.broken = true;
                return;
            }
            self.hooked = true;
        }
        for (grip, hand) in self.frame.hands.iter_mut().zip(&self.hands) {
            *grip = match hand.mode {
                Mode::Hold(at) => Grip { weight: hand.weight, hold: true, angle: at, lift: 0.0 },
                Mode::Move { from, to, start, ms } => {
                    let t = if ms == 0 { 1.0 } else { ((self.last_ms.saturating_sub(start)) as f32 / ms as f32).clamp(0.0, 1.0) };
                    let ease = t * t * (3.0 - 2.0 * t);
                    let lift = LIFT * libm::sinf(core::f32::consts::PI * t);
                    Grip { weight: hand.weight, hold: false, angle: from + (to - from) * ease, lift }
                }
            };
        }
        publish(&self.frame);
    }

    fn tick(&mut self, g: &Game<'_>) {
        let now = g.now_ms();
        let dt = if self.last_ms == 0 { 0.0 } else { ((now - self.last_ms) as f32 / 1000.0).min(0.1) };
        self.last_ms = now;
        if !on() { self.fade(dt); return; }
        let Ok(player) = g.player() else { self.fade(dt); return };
        let Some(vehicle) = player.vehicle().ok().flatten() else { self.fade(dt); return };
        let ped_entity = player.entity();
        let veh_entity = vehicle.entity();
        let is_driver = vehicle.driver().ok().flatten().is_some_and(|d| d.entity().address() == ped_entity.address());
        let Some(actor) = pose::Actor::from_entity(ped_entity) else { self.fade(dt); return };
        let veh = veh_entity.address();
        let Some((skeleton, bone)) = (if is_driver { unsafe { wheel_of(veh) } } else { None }) else { self.fade(dt); return };
        let (Some(ped_m), Some(veh_m)) = (basis(ped_entity), basis(veh_entity)) else { self.fade(dt); return };
        let to = vehicle_to_ped(&ped_m, &veh_m);
        let Some(joint) = (unsafe { live_composed(skeleton, bone) }) else { self.fade(dt); return };
        if self.vehicle_logged != veh {
            self.vehicle_logged = veh;
            zrox::log!("steering hands: driving; steering wheel is bone {bone} of the car's skeleton");
        }
        // Arms: refresh the player's rigs now and then (outfits and models change them).
        if self.rig_for != actor.address || now >= self.rig_at {
            self.rig_for = actor.address;
            self.rig_at = now + 1_000;
            let log = !self.rig_logged;
            let mut rigs = [HandRig::EMPTY; 3];
            for (i, found) in pose::player_rigs(actor).into_iter().enumerate() {
                if let Some((address, definition, bones)) = found {
                    let known = |r: &&HandRig| r.definition == definition && r.bones == bones && r.definition != 0;
                    let out = if let Some(rig) = self.frame.rigs.iter().find(known).or_else(|| rigs[..i].iter().find(known)) { Some(*rig) } else { None };
                    if let Some(rig) = out {
                        rigs[i] = rig;
                    } else if let Some(rig) = unsafe { arm_rig(address, definition, bones, log) } {
                        rigs[i] = rig;
                    }
                }
            }
            self.rig_logged = true;
            self.frame.rigs = rigs;
        }
        self.frame.ped_matrix = ped_entity.address() + ENTITY_MATRIX;
        // The wheel's axis, measured once per car model from two of its poses.
        let model = veh_entity.model().map(|m| m.hash()).unwrap_or(0);
        let Some(axis) = self.axis_for(model, veh, joint.q) else {
            // Say once if the wheel doesn't seem to turn: in its local pose, worked out object
            // pose, and the game's object pose.
            if let (Some((_, first)), Some(raw)) = (self.sample, unsafe { live_joint(skeleton, bone) }) {
                let (data, slots, bones) = unsafe { live_pose(skeleton) }.unwrap_or((core::ptr::null(), 0, 0));
                let local = unsafe { slot(data, slots, bones, bone).and_then(|at| read_joint(data, at - STRIDE * (slots + 1))) };
                if self.unturned.is_none() { self.unturned = Some((now, raw.q, local.map_or([0.0; 4], |l| l.q), 0.0, 0.0, 0.0)); }
                if let Some((since, raw0, local0, a, b, c)) = self.unturned.as_mut() {
                    *a = a.max(apart(first, joint.q));
                    *b = b.max(apart(*raw0, raw.q));
                    if let Some(l) = local { *c = c.max(apart(*local0, l.q)); }
                    if now - *since > 10_000 && !self.unturned_logged {
                        self.unturned_logged = true;
                        zrox::log!("steering hands: the wheel hasn't turned {AXIS_SAMPLE:.0} degrees in 10 s: worked out {:.1}, object {:.1}, local {:.1} degrees at most (game angle now {:.1})",
                            deg(*a), deg(*b), deg(*c), crate::steering_wheel::raw_angle(veh).map_or(f32::NAN, deg));
                    }
                }
            }
            self.fade(dt);
            return;
        };
        self.frame.wheel_skeleton = skeleton;
        self.frame.wheel_bone = bone;
        self.frame.to_ped = to;
        self.frame.axis = axis.axis;
        self.frame.across = axis.across;
        // Where the animation has each hand (from the animation rig, else another with arms),
        // and whether that's on the rim.
        let found = pose::player_rigs(actor);
        let animated = [1, 0, 2].into_iter().find_map(|i| {
            let (address, definition, bones) = found[i]?;
            let rig = self.frame.rigs.iter().find(|r| r.definition == definition && r.bones == bones && r.definition != 0)?;
            let mut out = [None; 2];
            let mut shoulders = [[0.0; 3]; 2];
            for side in 0..2 {
                out[side] = unsafe { live_joint(address, rig.arms[side].chain[2]) }.map(|j| j.p);
                shoulders[side] = unsafe { live_joint(address, rig.arms[side].chain[0]) }?.p;
            }
            out.iter().any(Option::is_some).then_some((out, sub(shoulders[1], shoulders[0])))
        });
        let Some((animated, right)) = animated else { self.fade(dt); return };
        let Some(wheel) = wheel_in_ped(joint, &to, axis.axis, axis.across, right) else { self.fade(dt); return };
        if !self.oriented {
            self.oriented = true;
            zrox::log!("steering hands: in the character's space the wheel is at ({:.2}, {:.2}, {:.2}), its axis away from you ({:.2}, {:.2}, {:.2}), your right ({:.2}, {:.2}, {:.2})",
                wheel.centre[0], wheel.centre[1], wheel.centre[2], wheel.axis[0], wheel.axis[1], wheel.axis[2], right[0], right[1], right[2]);
        }
        let mut placed = [None; 2];
        for side in 0..2 {
            if let Some(p) = animated[side] {
                let v = sub(p, wheel.centre);
                let depth = dot(v, wheel.axis);
                let radius = len(sub(v, mul(wheel.axis, depth)));
                placed[side] = Some((angle_round(wheel.axis, wheel.up, v), radius, depth));
            }
        }
        // The rim the animation holds: learnt while both hands hold it alike.
        if let [Some((_, r0, d0)), Some((_, r1, d1))] = placed {
            if (r0 - r1).abs() < 0.04 && (d0 - d1).abs() < 0.05 && (0.08..0.3).contains(&((r0 + r1) * 0.5)) {
                let (r, d) = ((r0 + r1) * 0.5, (d0 + d1) * 0.5);
                self.rim = Some(match self.rim { Some((pr, pd)) => (pr + (r - pr) * 0.1, pd + (d - pd) * 0.1), None => (r, d) });
            }
        }
        let Some((rim_r, rim_d)) = self.rim else { self.fade(dt); return };
        let raw = crate::steering_wheel::raw_angle(veh);
        // The wheel's speed round (radians a second) and how long it's been still.
        let speed = match self.last_turn { Some(t) if dt > 0.0 => wrap(wheel.turn - t) / dt, _ => 0.0 };
        self.last_turn = Some(wheel.turn);
        if deg(speed).abs() > STILL { self.still_since = now; } else if self.still_since == 0 { self.still_since = now; }
        if self.active_since == 0 { self.active_since = now; }
        for side in 0..2 {
            let on_rim = placed[side].is_some_and(|(_, r, d)| (r - rim_r).abs() < ON_RIM_RADIUS && (d - rim_d).abs() < ON_RIM_DEPTH);
            let hand = &mut self.hands[side];
            if on_rim {
                let (at, _, _) = placed[side].unwrap();
                // Resting places: where the animation holds the wheel when it's straight.
                if raw.is_some_and(|a| a.abs() < 0.03) { hand.rest += wrap(at - hand.rest) * 0.1; }
                if hand.weight == 0.0 { hand.mode = Mode::Hold(wrap(at - wheel.turn)); }
                hand.weight = (hand.weight + BLEND_IN * dt).min(1.0);
            } else {
                hand.weight = (hand.weight - BLEND_OUT * dt).max(0.0);
                if let Some((at, _, _)) = placed[side] { if hand.weight == 0.0 { hand.mode = Mode::Hold(wrap(at - wheel.turn)); } }
            }
        }
        self.grip(now, wheel.turn, speed);
        if !self.shown && self.hands.iter().all(|h| h.weight >= 1.0) {
            self.shown = true;
            zrox::log!("steering hands: holding the wheel (rim {:.0} cm across, hands rest at {:.0} and {:.0} degrees)",
                rim_r * 200.0, deg(self.hands[0].rest), deg(self.hands[1].rest));
        }
        if !self.counted && now - self.active_since > 5_000 {
            self.counted = true;
            zrox::log!("steering hands: {} drawn poses with the hands moved in the first 5 seconds", EDITED.load(Ordering::Relaxed));
            let unmatched = UNMATCHED.load(Ordering::Relaxed);
            if unmatched > 0 {
                let rig = UNMATCHED_RIG.load(Ordering::Relaxed);
                zrox::log!("steering hands: {unmatched} drawn poses of the player from a rig without arms found (last: rig {:#x}, {} bones)", rig & 0xffff_ffff_ffff, rig >> 48);
            }
            let elsewhere = ELSEWHERE.load(Ordering::Relaxed);
            if elsewhere > 0 {
                zrox::log!("steering hands: {elsewhere} drawn poses of the player's arm rigs placed by another matrix ({:#x}, the player's is {:#x})",
                    ELSEWHERE_PARENT.load(Ordering::Relaxed), self.frame.ped_matrix);
            }
        }
        self.send();
    }

    /// Hand over hand: regrips past each hand's reach, then back to the sides once settled.
    fn grip(&mut self, now: u64, turn: f32, speed: f32) {
        // Finish regrips.
        for side in 0..2 {
            if let Mode::Move { to, start, ms, .. } = self.hands[side].mode {
                if now >= start + ms { self.hands[side].mode = Mode::Hold(wrap(to - turn)); }
            }
        }
        // Where each hand is now (radians from the top; the left hand's measured so its range
        // runs -REACH_OUT..REACH_IN with no wrap in between, the right's the mirror).
        let at = |hand: &Hand, side: usize| -> f32 {
            let a = match hand.mode { Mode::Hold(psi) => wrap(turn + psi), Mode::Move { to, .. } => to };
            let mid = if side == 0 { (REACH_IN - REACH_OUT).to_radians() * 0.5 } else { (REACH_OUT - REACH_IN).to_radians() * 0.5 };
            mid + wrap(a - mid)
        };
        let places = [at(&self.hands[0], 0), at(&self.hands[1], 1)];
        let moving = |h: &Hand| matches!(h.mode, Mode::Move { .. });
        let range = |side: usize| if side == 0 { (-REACH_OUT.to_radians(), REACH_IN.to_radians()) } else { (-REACH_IN.to_radians(), REACH_OUT.to_radians()) };
        let way = if deg(speed).abs() > STILL { speed.signum() } else { 0.0 };
        // Past its reach: regrip, or while the other hand is regripping, hold on a little
        // further and then slide along the rim until it's done.
        let mut worst: Option<(usize, f32)> = None;
        for side in 0..2 {
            let hand = &self.hands[side];
            if hand.weight < 1.0 || moving(hand) { continue; }
            let (lo, hi) = range(side);
            let past = (lo - places[side]).max(places[side] - hi);
            if past <= 0.0 { continue; }
            let other_busy = moving(&self.hands[1 - side]) || self.hands[1 - side].weight < 1.0;
            if !other_busy {
                if worst.is_none_or(|(_, p)| past > p) { worst = Some((side, past)); }
            } else if past > HARD_PAST.to_radians() {
                let edge = if places[side] > hi { hi + HARD_PAST.to_radians() } else { lo - HARD_PAST.to_radians() };
                self.hands[side].mode = Mode::Hold(wrap(edge - turn));
            }
        }
        if let Some((side, _)) = worst {
            let rest = self.hands[side].rest;
            self.regrip(side, now, places, rest - way * REGRIP_BACK.to_radians(), turn, "reach");
            return;
        }
        // Settled: back to the resting places, one hand at a time.
        if now - self.still_since >= SETTLE_MS && !self.hands.iter().any(|h| moving(h) || h.weight < 1.0) {
            let far = |side: usize| (places[side] - self.hands[side].rest).abs();
            let side = if far(0) >= far(1) { 0 } else { 1 };
            if deg(far(side)) > SETTLE_FAR {
                let rest = self.hands[side].rest;
                self.regrip(side, now, places, rest, turn, "settle");
            }
        }
    }

    fn regrip(&mut self, side: usize, now: u64, places: [f32; 2], wanted: f32, turn: f32, why: &str) {
        let (lo, hi) = if side == 0 { (-REACH_OUT.to_radians(), REACH_IN.to_radians()) } else { (-REACH_IN.to_radians(), REACH_OUT.to_radians()) };
        let margin = 15f32.to_radians();
        let mut to = wanted.clamp(lo + margin, hi - margin);
        // Keep the hands apart: the left stays anticlockwise of the right.
        let other = places[1 - side];
        if side == 0 { to = to.min(other - APART.to_radians()); } else { to = to.max(other + APART.to_radians()); }
        let to = to.clamp(lo, hi);
        let from = places[side];
        let ms = (deg((to - from).abs()) / REGRIP_SPEED * 1000.0).clamp(REGRIP_MIN_MS, REGRIP_MAX_MS) as u64;
        if (to - from).abs() < 2f32.to_radians() {
            self.hands[side].mode = Mode::Hold(wrap(to - turn));
            return;
        }
        self.hands[side].mode = Mode::Move { from, to, start: now, ms };
        if self.regrips_logged < 8 {
            self.regrips_logged += 1;
            zrox::log!("steering hands: {} hand regrips ({why}) from {:.0} to {:.0} degrees", if side == 0 { "left" } else { "right" }, deg(from), deg(to));
        }
    }

    /// The wheel's axis for this car model, measuring it when the wheel has turned far enough
    /// between two of its poses.
    fn axis_for(&mut self, model: u64, vehicle: usize, q: Q) -> Option<Axis> {
        if let Some(a) = self.axes.iter().find(|a| a.model == model) { return Some(*a); }
        let Some((_, first)) = self.sample.filter(|(v, _)| *v == vehicle) else {
            self.sample = Some((vehicle, q));
            return None;
        };
        let (angle, axis, across) = measure_axis(first, q)?;
        let measured = Axis { model, axis, across };
        self.axes.push(measured);
        self.sample = None;
        zrox::log!("steering hands: wheel axis for model {model:#x} measured over {:.0} degrees: ({:.2}, {:.2}, {:.2}) in the wheel's frame",
            deg(angle), axis[0], axis[1], axis[2]);
        Some(measured)
    }
}

/// The wheel's turning axis in its own frame (and a direction across it) from two of its poses
/// far enough apart: the turn between them, in vehicle space, is about that axis.
fn measure_axis(first: Q, q: Q) -> Option<(f32, V, V)> {
    let mut rel = qnorm(qmul(q, qconj(first)));
    if rel[3] < 0.0 { rel = [-rel[0], -rel[1], -rel[2], -rel[3]]; }
    let angle = 2.0 * libm::acosf(rel[3].clamp(-1.0, 1.0));
    if deg(angle) < AXIS_SAMPLE { return None; }
    let world = unit([rel[0], rel[1], rel[2]])?;
    let axis = unit(qrot(qconj(q), world))?;
    let side = if axis[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
    Some((angle, axis, unit(cross(axis, side))?))
}

static TASK: AtomicBool = AtomicBool::new(false);

/// On by default.
pub fn start(g: &Game<'_>) {
    ON.store(g.store().get_bool(KEY).unwrap_or(true), Ordering::Relaxed);
    if link::game_timestamp() != 0x6af7_83d4 || TASK.swap(true, Ordering::AcqRel) { return; }
    let mut state = State::new();
    g.every(0, move |g| {
        state.tick(g);
        Ok(Flow::Continue)
    });
}

pub fn unload() {
    withdraw();
    pose::unload_for(pose::HANDS);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: V, b: V) -> bool { len(sub(a, b)) < 1e-3 }

    #[test]
    fn angles_run_clockwise_from_the_top_as_the_driver_sees_it() {
        // Axis pointing away from the driver (forward), up is +z, the driver's right is +x.
        let (axis, up) = ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        assert!((angle_round(axis, up, [1.0, 0.0, 0.0]).to_degrees() - 90.0).abs() < 1e-3);
        assert!((angle_round(axis, up, [-1.0, 0.0, 0.0]).to_degrees() + 90.0).abs() < 1e-3);
        // Turning by +90 about that axis takes the top to the right.
        assert!(close(qrot(qaxis(axis, 90f32.to_radians()), up), [1.0, 0.0, 0.0]));
    }

    #[test]
    fn the_drivers_right_shoulder_decides_which_way_the_axis_points() {
        // A wheel bone whose own y points either way: the axis is turned round so the driver's
        // right (+x here) is at +90 degrees.
        let identity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.4, 0.3]];
        let joint = Joint { q: [0.0, 0.0, 0.0, 1.0], p: [0.0, 0.0, 0.0] };
        for axis in [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]] {
            let w = wheel_in_ped(joint, &identity, axis, [0.0, 0.0, 1.0], [0.4, 0.0, 0.0]).unwrap();
            assert!((angle_round(w.axis, w.up, [1.0, 0.0, 0.0]).to_degrees() - 90.0).abs() < 1e-3);
            assert!(w.turn.abs() < 1e-3);
        }
        // With the right shoulder at -x, -x is the right.
        let w = wheel_in_ped(joint, &identity, [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [-0.4, 0.0, 0.0]).unwrap();
        assert!((angle_round(w.axis, w.up, [-1.0, 0.0, 0.0]).to_degrees() - 90.0).abs() < 1e-3);
    }

    #[test]
    fn angles_wrap_into_a_half_turn_either_way() {
        for (a, b) in [(190.0f32, -170.0f32), (-190.0, 170.0), (370.0, 10.0), (45.0, 45.0), (-720.0, 0.0)] {
            assert!((wrap(a.to_radians()).to_degrees() - b).abs() < 1e-3, "{a}");
        }
    }

    #[test]
    fn the_arm_reaches_the_target_and_keeps_its_lengths() {
        let (s, e, w) = ([0.0, 0.0, 0.0], [0.05, 0.2, -0.2], [0.1, 0.45, -0.05]);
        let target = [0.0, 0.42, 0.05];
        let (e2, w2) = reach(s, e, w, target).unwrap();
        assert!(close(w2, target));
        assert!((len(sub(e2, s)) - len(sub(e, s))).abs() < 1e-4);
        assert!((len(sub(w2, e2)) - len(sub(w, e))).abs() < 1e-4);
        // The bend rotations take each bone onto its new direction.
        let d1 = bend_turn(sub(e, s), sub(w, e), sub(e2, s), sub(w2, e2));
        let d2 = bend_turn(sub(w, e), sub(e, s), sub(w2, e2), sub(e2, s));
        assert!(close(add(s, qrot(d1, sub(e, s))), e2));
        assert!(close(add(e2, qrot(d2, sub(w, e))), w2));
    }

    #[test]
    fn an_unchanged_target_leaves_the_arm_alone() {
        let (s, e, w) = ([0.0, 0.0, 0.0], [0.05, 0.2, -0.2], [0.1, 0.45, -0.05]);
        let (e2, w2) = reach(s, e, w, w).unwrap();
        assert!(close(e2, e) && close(w2, w));
        let d1 = bend_turn(sub(e, s), sub(w, e), sub(e2, s), sub(w2, e2));
        assert!((d1[3].abs() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn an_out_of_reach_target_stops_short_on_the_line() {
        let (s, e, w) = ([0.0, 0.0, 0.0], [0.0, 0.3, 0.0], [0.0, 0.3, 0.3]);
        let (_, w2) = reach(s, e, w, [0.0, 2.0, 0.0]).unwrap();
        assert!(len(w2) < 0.6 && w2[1] > 0.58);
    }

    #[test]
    fn the_wheel_axis_comes_out_of_two_poses() {
        // A wheel tilted 20 degrees, turned about its own y by 10 then 50 degrees.
        let tilt = qaxis([1.0, 0.0, 0.0], 20f32.to_radians());
        let pose = |deg: f32| qmul(tilt, qaxis([0.0, 1.0, 0.0], deg.to_radians()));
        assert!(measure_axis(pose(10.0), pose(20.0)).is_none());
        let (angle, axis, across) = measure_axis(pose(10.0), pose(50.0)).unwrap();
        assert!((angle.to_degrees() - 40.0).abs() < 0.01);
        assert!(close(axis, [0.0, 1.0, 0.0]) || close(axis, [0.0, -1.0, 0.0]));
        assert!(dot(axis, across).abs() < 1e-4);
        // The other order of turning (about y first, then the tilt) gives the tilted axis back
        // in the wheel's own frame just the same.
        let other = |deg: f32| qmul(qaxis([0.0, 1.0, 0.0], deg.to_radians()), tilt);
        let (_, axis2, _) = measure_axis(other(10.0), other(50.0)).unwrap();
        let expected = qrot(qconj(tilt), [0.0, 1.0, 0.0]);
        assert!(close(axis2, expected) || close(axis2, mul(expected, -1.0)));
    }
}
