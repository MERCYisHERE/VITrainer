use alloc::rc::Rc;
use core::cell::Cell;
use zrox::__private::rt::command::Args;
use zrox::{Flow, Game, TaskId};

#[derive(Clone, Default)]
pub struct Disco(Rc<Cell<Option<TaskId>>>);

impl Disco {
    pub fn on(&self) -> bool {
        self.0.get().is_some()
    }
    pub fn stop(&self, g: &Game<'_>) {
        if let Some(id) = self.0.take() {
            g.cancel(id);
        }
    }
    pub fn set(&self, g: &Game<'_>, on: bool) {
        self.stop(g);
        if !on {
            return;
        }
        self.0.set(Some(g.every(1, |g| {
            if let Ok(player) = g.player() {
                if let Ok(Some(vehicle)) = player.vehicle() {
                    if let Ok(at) = vehicle.entity().position() {
                        let t = (g.now_ms() % 60_000) as f32 * 0.001 * 4.18879;
                        let rgb = |offset| (128.0 + 126.0 * libm::sinf(t + offset)) as i32;
                        let mut a = Args::new();
                        a.vec3(at).i32(rgb(0.0)).i32(rgb(2.0944)).i32(rgb(4.1888)).f32(6.0).f32(4.0);
                        let _ = zrox::core_plugin::call_native_hash(0xF206D80B2D261FB3, &a);
                    }
                }
            }
            Ok(Flow::Continue)
        })));
    }
}
