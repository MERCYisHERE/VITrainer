use alloc::rc::Rc;
use core::cell::RefCell;
use zrox::__private::rt::command::{Args, Results};
use zrox::__private::rt::keys::KeyState;
use zrox::controls::{self, Control};
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Error, Flow, Game, Key, Result, ScriptHandle, Vec3};

pub const PAGE: u32 = 9821;

#[derive(Clone, Copy)]
struct Protection {
    handle: ScriptHandle,
    invincible: bool,
    alpha: i32,
}

#[derive(Clone, Copy)]
struct Held {
    entity: Protection,
    passenger: Option<Protection>,
    collision_disabled: bool,
    position: Vec3,
    last_position: Vec3,
}

#[derive(Default)]
struct State {
    on: bool,
    running: bool,
    held: Option<Held>,
    landing: Option<(Protection, Option<Protection>, u64)>,
    last: u64,
    next_alpha: u64,
    speed: i64,
    transparency: i64,
}

#[derive(Clone, Default)]
pub struct Fly(Rc<RefCell<State>>);

fn call(hash: u64, args: &Args) -> Option<Results> {
    zrox::core_plugin::call_native_hash(hash, args)
}

fn query(handle: ScriptHandle, hash: u64) -> Option<Results> {
    let mut a = Args::new();
    a.handle(handle);
    call(hash, &a)
}

fn flag(handle: ScriptHandle, hash: u64, value: bool) {
    let mut a = Args::new();
    a.handle(handle).bool(value);
    let _ = call(hash, &a);
}

fn collision(handle: ScriptHandle, value: bool) {
    let mut a = Args::new();
    a.handle(handle).bool(value).bool(value).bool(false);
    let _ = call(0xF6BAC47309907DF6, &a);
}

fn alpha(handle: ScriptHandle, value: i32) {
    let mut a = Args::new();
    a.handle(handle).i32(value).bool(false);
    let _ = call(0xE2618458F20896D4, &a);
}

impl Protection {
    fn capture(handle: ScriptHandle) -> Result<Self> {
        let invincible = !query(handle, 0x0D0FFA028A20618C)
            .ok_or(Error::Refused("entity damage state unavailable"))?
            .bool();
        let alpha = query(handle, 0xB050D415E44AFE9D)
            .ok_or(Error::Refused("entity opacity unavailable"))?
            .i32();
        Ok(Self { handle, invincible, alpha })
    }
    fn protect(self, transparency: i64) {
        flag(self.handle, 0x3BD903475A3C78C9, true);
        alpha(self.handle, (255 * (100 - transparency) / 100) as i32);
    }
    fn restore(self, g: &Game<'_>) {
        if g.entity_from_handle(self.handle).is_ok() {
            let player = g.player().ok().and_then(|p| p.handle().ok()) == Some(self.handle);
            let restore = if player {
                g.store().get_bool("pref.player.invincible").unwrap_or(self.invincible)
            } else {
                self.invincible
            };
            flag(self.handle, 0x3BD903475A3C78C9, restore);
        }
    }
}

impl State {
    fn release(&mut self, g: &Game<'_>, land: bool) {
        if let Some(held) = self.held.take() {
            if let Ok(entity) = g.entity_from_handle(held.entity.handle) {
                collision(held.entity.handle, !held.collision_disabled);
                let _ = entity.freeze(false);
                let _ = entity.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                alpha(held.entity.handle, held.entity.alpha);
            }
            if let Some(ped) = held.passenger {
                if g.entity_from_handle(ped.handle).is_ok() {
                    alpha(ped.handle, ped.alpha);
                }
            }
            if land {
                self.finish_landing(g);
                self.landing = Some((held.entity, held.passenger, g.now_ms() + 8000));
            } else {
                held.entity.restore(g);
                if let Some(ped) = held.passenger {
                    ped.restore(g);
                }
            }
        }
    }

    fn finish_landing(&mut self, g: &Game<'_>) {
        if let Some((entity, ped, _)) = self.landing.take() {
            entity.restore(g);
            if let Some(ped) = ped {
                ped.restore(g);
            }
        }
    }

    fn tick(&mut self, g: &Game<'_>) -> Result<Flow> {
        let now = g.now_ms();
        if let Some((e, _, until)) = self.landing {
            if now >= until || g.entity_from_handle(e.handle).is_err() || !query(e.handle, 0xB68DFF497791C813).is_some_and(|v| v.bool()) {
                self.finish_landing(g);
            }
        }
        if crate::extras::free_camera_on() {
            self.on = false;
        }
        if !self.on {
            self.release(g, true);
            if self.landing.is_none() {
                self.running = false;
                return Ok(Flow::Stop);
            }
            return Ok(Flow::Continue);
        }
        let dt = (now.saturating_sub(self.last) as f32 * 0.001).min(0.075);
        self.last = now;
        let player = g.player()?;
        let vehicle = player.vehicle()?;
        let entity = vehicle.as_ref().map_or_else(|| player.entity(), |v| v.entity());
        let handle = entity.handle()?;
        let ped = player.entity().handle()?;
        if self.held.is_none_or(|h| h.entity.handle != handle) {
            self.release(g, false);
            self.finish_landing(g);
            let protection = Protection::capture(handle)?;
            let passenger = if ped != handle { Some(Protection::capture(ped)?) } else { None };
            let at = entity.position()?;
            let collision_disabled = query(handle, 0xF0BA562555D0522C)
                .ok_or(Error::Refused("entity collision unavailable"))?
                .bool();
            entity.freeze(true)?;
            collision(handle, false);
            protection.protect(self.transparency);
            if let Some(passenger) = passenger {
                passenger.protect(self.transparency);
            }
            self.held = Some(Held {
                entity: protection,
                passenger,
                collision_disabled,
                position: at,
                last_position: at,
            });
            self.next_alpha = now + 500;
        }
        let h = self.held.as_mut().unwrap();
        let at = entity.position()?;
        if (at - h.last_position).length() > 3.0 {
            h.position = at;
        }
        let axes = |foot, driving| {
            let value = controls::raw_value(g, foot);
            let alt = controls::raw_value(g, Control::named(driving));
            let v = if vehicle.is_some() && alt.abs() > value.abs() { alt } else { value };
            if v.abs() > 0.18 {
                v.clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        let keys = zrox::__private::rt::keys::read_keyboard();
        let key = |k| !g.text_prompt_open() && keys.is_down(k);
        let keyboard = |a: bool, b: bool| i32::from(a) as f32 - i32::from(b) as f32;
        let pad = if g.text_prompt_open() { None } else { controls::host_pad_axes() };
        let pad_fwd = pad.map_or(0.0, |p| p.ly);
        let pad_side = pad.map_or(0.0, |p| p.lx);
        let pad_rt = pad.map_or(0.0, |p| p.rt);
        let pad_lt = pad.map_or(0.0, |p| p.lt);
        let pad_boost = pad.is_some_and(|p| p.buttons & 0x0040 != 0); // Left Stick click (LS)
        let game_fwd = -axes(controls::MOVE_UD, "INPUT_VEH_MOVE_UD");
        let game_side = axes(controls::MOVE_LR, "INPUT_VEH_MOVE_LR");
        let fwd = if pad_fwd.abs() > game_fwd.abs() { pad_fwd } else { game_fwd };
        let side = if pad_side.abs() > game_side.abs() { pad_side } else { game_side };
        let kf = keyboard(key(Key::W) || key(Key::Z), key(Key::S));
        let ks = keyboard(key(Key::D), key(Key::A) || key(Key::Q));
        let fwd = if kf != 0.0 { kf } else { fwd };
        let side = if ks != 0.0 { ks } else { side };
        let ku = keyboard(key(Key::Space) || key(Key::E), key(Key::Ctrl));
        let rt = pad_rt
            .max(controls::raw_value(g, Control::named("INPUT_VEH_ACCELERATE")))
            .max(controls::raw_value(g, Control::named("INPUT_ATTACK")))
            .clamp(0.0, 1.0);
        let lt = pad_lt
            .max(controls::raw_value(g, Control::named("INPUT_VEH_BRAKE")))
            .max(controls::raw_value(g, Control::named("INPUT_AIM")))
            .clamp(0.0, 1.0);
        let up = (ku + rt - lt).clamp(-1.0, 1.0);
        let camera = g.gameplay_camera().rotation;
        let (yaw, pitch) = (camera.yaw, camera.pitch);
        let forward = Vec3::new(
            -libm::sinf(yaw) * libm::cosf(pitch),
            libm::cosf(yaw) * libm::cosf(pitch),
            libm::sinf(pitch),
        );
        let right = Vec3::new(libm::cosf(yaw), libm::sinf(yaw), 0.0);
        let speed = self.speed as f32
            * if key(Key::Shift) || pad_boost { 4.0 } else { 1.0 }
            * if key(Key::Alt) { 0.25 } else { 1.0 };
        h.position = h.position + (forward * fwd + right * side + Vec3::new(0.0, 0.0, up)) * (speed * dt);
        for name in [
            "INPUT_MOVE_LR",
            "INPUT_MOVE_UD",
            "INPUT_VEH_ACCELERATE",
            "INPUT_VEH_BRAKE",
            "INPUT_ATTACK",
            "INPUT_AIM",
            "INPUT_VEH_HANDBRAKE",
            "INPUT_VEH_EXIT",
        ] {
            controls::disable(g, Control::named(name));
        }
        entity.freeze(true)?;
        collision(handle, false);
        let mut a = Args::new();
        a.handle(handle)
            .vec3(h.position)
            .bool(false)
            .bool(false)
            .bool(false)
            .bool(false)
            .f32(-1.0);
        call(0xF9F5FD94F97BC258, &a).ok_or(Error::Refused("Fly position native unavailable"))?;
        let _ = entity.set_heading(yaw);
        h.last_position = entity.position()?;
        if now >= self.next_alpha {
            h.entity.protect(self.transparency);
            if let Some(ped) = h.passenger {
                ped.protect(self.transparency);
            }
            self.next_alpha = now + 500;
        }
        Ok(Flow::Continue)
    }
}

impl Fly {
    pub fn on(&self) -> bool {
        self.0.borrow().on
    }
    pub fn stop(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        s.on = false;
        s.release(g, false);
        s.finish_landing(g);
    }
    fn page(&self, g: &Game<'_>) -> Page {
        let speed = g.store().get_i64("pref.fly.speed").unwrap_or(10).clamp(1, 100);
        let alpha = g.store().get_i64("pref.fly.transparency").unwrap_or(60).clamp(0, 100);
        Page::new(
            PAGE,
            "Fly",
            alloc::vec![
                Row::toggle("Fly", self.on())
                    .description("Fly on foot or in the current vehicle. Left stick follows the camera. RT/LT ascend and descend."),
                Row::action("Fly Speed")
                    .detail(alloc::format!("{:.1}x", speed as f32 / 10.0))
                    .with_slider(((speed - 1) * 100 / 99) as u8),
                Row::action("Transparency")
                    .detail(alloc::format!("{alpha}%"))
                    .with_slider(alpha as u8),
            ],
        )
    }
    pub fn open(&self, g: &Game<'_>, menu: &mut Menu) {
        menu.push(self.page(g));
    }
    pub fn refresh(&self, menu: &mut Menu) {
        if let Some(page) = menu.open_page_mut(PAGE) {
            if let Some(row) = page.rows.get_mut(0) {
                row.kind = zrox::menu::RowKind::Toggle(self.on());
            }
        }
        if let Some(page) = menu.open_page_mut(crate::PLAYER) {
            if let Some(row) = page.rows.get_mut(crate::PLAYER_FLY) {
                let wanted = if self.on() { "On" } else { "Off" };
                if row.detail != wanted {
                    row.detail = wanted.into();
                }
            }
        }
    }
    pub fn event(&self, g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
        match *event {
            Event::Toggled { page: PAGE, row: 0, on } => {
                if on && crate::extras::free_camera_on() {
                    menu.page_mut().unwrap().set_rows(self.page(g).rows);
                    return Err(Error::Refused("turn off Free Camera first"));
                }
                let mut s = self.0.borrow_mut();
                s.on = on;
                if on {
                    s.speed = g.store().get_i64("pref.fly.speed").unwrap_or(10).clamp(1, 100);
                    s.transparency = g.store().get_i64("pref.fly.transparency").unwrap_or(60).clamp(0, 100);
                    s.last = g.now_ms();
                    if !s.running {
                        s.running = true;
                        let state = self.0.clone();
                        g.every(1, move |g| {
                            let mut s = state.borrow_mut();
                            match s.tick(g) {
                                Ok(flow) => Ok(flow),
                                Err(e) => {
                                    s.on = false;
                                    s.release(g, false);
                                    s.finish_landing(g);
                                    s.running = false;
                                    zrox::log!("Fly: {e}");
                                    Ok(Flow::Stop)
                                }
                            }
                        });
                    }
                }
            }
            Event::Adjust { page: PAGE, right } => {
                let row = menu.page().unwrap().selected();
                let (key, base, lo, hi, step) = match row {
                    1 => ("pref.fly.speed", 10, 1, 100, 1),
                    2 => ("pref.fly.transparency", 60, 0, 100, 10),
                    _ => return Ok(true),
                };
                let value = (g.store().get_i64(key).unwrap_or(base) + if right { step } else { -step }).clamp(lo, hi);
                g.store().set(key, value)?;
                let mut s = self.0.borrow_mut();
                if row == 1 {
                    s.speed = value;
                } else {
                    s.transparency = value;
                    s.next_alpha = 0;
                }
            }
            Event::Selected { page: PAGE, .. } => return Ok(true),
            _ => return Ok(false),
        }
        menu.page_mut().unwrap().set_rows(self.page(g).rows);
        Ok(true)
    }
}
