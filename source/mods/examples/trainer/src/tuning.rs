//! Remembers Tire Grip (front and rear) and Wheel Angle for each exact vehicle.
//!
//! The runtime keeps the multipliers by the vehicle's address, which the game gives to another
//! vehicle once this one is gone. Here they belong to the vehicle itself: its model and license
//! plate (see [`engine_swap::car_id`]), which personal and saved vehicles keep across restarts.
//! They are written to the store when the menu changes them and put back when you get in.
use alloc::{format, string::String, vec::Vec};
use zrox::{host, Flow, Game, ScriptHandle, Vehicle};
use zrox::__private::rt::{tire_grip, wheel_angle};

use super::engine_swap;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Tuning {
    front: f32,
    rear: f32,
    angle: f32,
}

const STOCK: Tuning = Tuning { front: 1.0, rear: 1.0, angle: 1.0 };

impl Tuning {
    fn of(v: &Vehicle<'_>) -> Option<Self> {
        let (front, rear) = v.axle_grip().ok()?;
        Some(Tuning { front, rear, angle: v.wheel_angle().ok()? })
    }

    fn same(&self, other: &Self) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        near(self.front, other.front) && near(self.rear, other.rear) && near(self.angle, other.angle)
    }

    fn apply(&self, v: &Vehicle<'_>) -> bool {
        let front = v.set_front_grip(self.front).unwrap_or(false);
        let rear = v.set_rear_grip(self.rear).unwrap_or(false);
        let angle = v.set_wheel_angle(self.angle).unwrap_or(false);
        front && rear && angle
    }

    fn encode(&self) -> String {
        format!("{:.2},{:.2},{:.2}", self.front, self.rear, self.angle)
    }

    /// The menu's own limits apply to what is read back. `None` for anything that isn't three numbers.
    fn decode(text: &str) -> Option<Self> {
        let mut values = text.split(',').map(|value| value.trim().parse::<f32>().ok().filter(|value| value.is_finite()));
        let mut next = || values.next().flatten();
        let tuning = Tuning {
            front: next()?.clamp(0.2, 3.0),
            rear: next()?.clamp(0.2, 3.0),
            angle: next()?.clamp(wheel_angle::MIN_MULT, wheel_angle::MAX_MULT),
        };
        values.next().is_none().then_some(tuning)
    }
}

/// A vehicle met this session that you have sat in and that is tuned, or the one you are in.
struct Known {
    handle: ScriptHandle,
    address: usize,
    /// Its store key, once its plate has loaded. Vehicles without a plate stay `None`.
    key: Option<String>,
    tuning: Tuning,
    /// The game refused the values: not asked again until you change them or get back in.
    refused: bool,
}

struct State {
    current: Option<ScriptHandle>,
    known: Vec<Known>,
}

static STATE: host::Mutex<State> = host::Mutex::new(State { current: None, known: Vec::new() });

fn key(v: &Vehicle<'_>) -> Option<String> {
    engine_swap::car_id(v).map(|car| format!("tuning.{car}"))
}

fn load(g: &Game<'_>, key: Option<&str>) -> Option<Tuning> {
    g.store().get(key?).as_deref().and_then(Tuning::decode)
}

/// Stock values are not kept: a vehicle that isn't in the store is stock.
fn save(g: &Game<'_>, key: &str, tuning: &Tuning) {
    let store = g.store();
    if tuning.same(&STOCK) {
        store.remove(key);
        return;
    }
    let text = tuning.encode();
    if store.get(key).as_deref() != Some(text.as_str()) {
        if let Err(error) = store.set(key, &text) {
            zrox::log!("tuning: couldn't save {key}: {error}");
        }
    }
}

/// Call after the menu changed `v`'s grip or wheel angle. Returns whether it can be saved: a
/// vehicle without a license plate has nothing to recognize it by later.
pub fn changed(g: &Game<'_>, v: &Vehicle<'_>) -> bool {
    let (Ok(handle), Some(tuning)) = (v.handle(), Tuning::of(v)) else { return false };
    let key = key(v);
    if let Some(key) = &key {
        save(g, key, &tuning);
    }
    let can_save = key.is_some();
    let entry = Known { handle, address: v.entity().address(), key, tuning, refused: false };
    let mut state = STATE.lock();
    state.current = Some(handle);
    match state.known.iter_mut().find(|known| known.handle == handle) {
        Some(known) => *known = entry,
        None => state.known.push(entry),
    }
    can_save
}

/// Gives the vehicle you are in its own values, and frees those of vehicles that are gone.
fn tick(g: &Game<'_>) {
    let mut state = STATE.lock();
    let state = &mut *state;
    let mut gone = Vec::new();
    state.known.retain(|known| {
        let here = g.vehicle_from_handle(known.handle).is_some_and(|v| v.entity().address() == known.address);
        if !here {
            gone.push(known.address);
        }
        here
    });
    for address in gone {
        // The address may already be another tuned vehicle's.
        if !state.known.iter().any(|known| known.address == address) {
            tire_grip::forget(address);
            wheel_angle::forget(address);
        }
    }

    let me = g.player().ok();
    let vehicle = me.as_ref().and_then(|me| me.vehicle().ok().flatten());
    let Some((v, handle)) = vehicle.and_then(|v| v.handle().ok().map(|handle| (v, handle))) else {
        state.current = None;
        return;
    };
    let entered = state.current.replace(handle) != Some(handle);
    let plate = key(&v);
    let index = match state.known.iter().position(|known| known.handle == handle) {
        Some(index) => index,
        None => {
            let tuning = load(g, plate.as_deref()).unwrap_or(STOCK);
            if !tuning.same(&STOCK) {
                zrox::log!("tuning: putting back {} on {}", tuning.encode(), plate.as_deref().unwrap_or("?"));
            }
            state.known.push(Known { handle, address: v.entity().address(), key: plate.clone(), tuning, refused: false });
            state.known.len() - 1
        }
    };
    let known = &mut state.known[index];
    if entered {
        known.refused = false;
    }
    // The plate loaded late, a saved vehicle just got its own plate, or you changed it.
    if plate.is_some() && plate != known.key {
        if known.tuning.same(&STOCK) {
            known.tuning = load(g, plate.as_deref()).unwrap_or(STOCK);
            known.refused = false;
            if !known.tuning.same(&STOCK) {
                zrox::log!("tuning: putting back {} on {}", known.tuning.encode(), plate.as_deref().unwrap_or("?"));
            }
        } else if let Some(key) = &plate {
            save(g, key, &known.tuning);
        }
        known.key = plate;
    }
    if !known.refused && Tuning::of(&v).is_some_and(|now| !now.same(&known.tuning)) && !known.tuning.apply(&v) {
        known.refused = true;
        zrox::log!("tuning: this game build refused {}", known.tuning.encode());
    }
}

pub fn start(g: &Game<'_>) {
    g.every(100, |g| {
        tick(g);
        Ok(Flow::Continue)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let tuning = Tuning { front: 1.35, rear: 0.2, angle: 1.95 };
        assert_eq!(tuning.encode(), "1.35,0.20,1.95");
        assert!(Tuning::decode(&tuning.encode()).unwrap().same(&tuning));
        for bad in ["", "1", "1,2", "1,x,1", "NaN,1,1", "1,1,1,1"] {
            assert!(Tuning::decode(bad).is_none(), "{bad}");
        }
        assert_eq!(Tuning::decode("99,-4,9"), Some(Tuning { front: 3.0, rear: 0.2, angle: 2.0 }));
    }
}
