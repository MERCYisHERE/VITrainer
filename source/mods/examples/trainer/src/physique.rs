use alloc::{rc::Rc, vec::Vec};
use core::cell::RefCell;
use zrox::__private::rt::{command::Args, win32};
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Error, Flow, Game, Result, ScriptHandle};

const PAGE: u32 = 9822;
const FINE: u32 = 9823;
pub const ADVANCED: usize = 10;
const REGIONS: [&str; 12] = [
    "Chest Muscle",
    "Chest Fat",
    "Arms Muscle",
    "Arms Fat",
    "Core Muscle",
    "Core Fat",
    "Back Muscle",
    "Back Fat",
    "Hips Muscle",
    "Hips Fat",
    "Legs Muscle",
    "Legs Fat",
];
const BUILDS: [(&str, i64, i64); 5] = [
    ("Lean", 5, -35),
    ("Athletic", 35, -20),
    ("Muscular", 70, -10),
    ("Powerhouse", 85, 25),
    ("Heavy", 10, 65),
];
const RANKS: [(&str, i32); 4] = [("Strength", 19), ("Stamina", 1), ("Melee Stamina", 2), ("Grit", 20)];
// Region, positive DOF, negative DOF; exact Body_Shapes channels.
const CONTROLS: &[(usize, u32, u32)] = &[
    (1, 0xFBC18785, 0x47164EB7),
    (0, 0xF8CA1901, 0),
    (5, 0xEFC858C0, 0x74A5940E),
    (4, 0x860A629A, 0),
    (5, 0xB0C81E7F, 0x9FFEC641),
    (4, 0x3F088CD7, 0),
    (9, 0x0978BF99, 0x596B89F1),
    (8, 0xFC1AAED3, 0),
    (9, 0xB65F7951, 0x1D70BFC2),
    (8, 0x2267FEEB, 0),
    (11, 0x525A6395, 0x7636CA63),
    (10, 0x9E37DC2E, 0),
    (11, 0x4C92B04A, 0xB3925C52),
    (10, 0x798AA11F, 0),
    (3, 0x6D8264CA, 0xFB039566),
    (2, 0xAB82DA7B, 0),
    (3, 0xC8A41369, 0x5A7029E5),
    (2, 0x37657A6B, 0),
    (2, 0xC0FD5915, 0),
    (2, 0xA981E727, 0),
    (3, 0x7E5F130B, 0x49C5AC98),
    (2, 0x33C4E1EA, 0),
    (7, 0x722B3991, 0xE79422CF),
    (6, 0x083E8443, 0),
    (7, 0x334633C1, 0xEFC4DBFF),
    (6, 0x97D111CF, 0),
];

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Dof {
    id: u32,
    value: f32,
    present: u32,
}
type Native = unsafe extern "C" fn(usize, *mut Dof, u32, u32) -> i32;

fn backend(ped: usize, values: &mut [Dof], apply: bool) -> Result<()> {
    let address = unsafe { win32::resolve_proc("vise_core.dll", "vitrainer_core_physique_dofs") }
        .ok_or(Error::Refused("Physique backend unavailable"))?;
    let native: Native = unsafe { core::mem::transmute(address) };
    if unsafe { native(ped, values.as_mut_ptr(), values.len() as u32, apply as u32) } == 1 {
        Ok(())
    } else {
        Err(Error::Refused("body controls are unavailable on this character or build"))
    }
}

fn slot(g: &Game<'_>) -> Option<usize> {
    crate::character_swap::playing(g)
}
fn key(g: &Game<'_>, lead: usize, region: usize) -> alloc::string::String {
    if let Some((_, model)) = crate::character_swap::active_swap(g) {
        alloc::format!("physique.{lead}.{:016x}.{region}", model.hash())
    } else {
        alloc::format!("physique.{lead}.{region}")
    }
}
fn levels(g: &Game<'_>, lead: usize) -> [i64; 12] {
    core::array::from_fn(|i| {
        g.store()
            .get_i64(&key(g, lead, i))
            .unwrap_or(0)
            .clamp(if i % 2 == 0 { -40 } else { -100 }, 120)
    })
}
fn rank(g: &Game<'_>, i: usize) -> Option<i32> {
    let mut a = Args::new();
    a.handle(g.player().ok()?.handle().ok()?).i32(RANKS[i].1);
    zrox::core_plugin::call_native_hash(0xD6FBF21F5B371DC1, &a)
        .map(|r| r.i32())
        .filter(|v| (0..=10).contains(v))
}
fn write_rank(g: &Game<'_>, i: usize, value: i32) -> Result<()> {
    let mut a = Args::new();
    a.handle(g.player()?.handle()?).i32(RANKS[i].1).i32(value);
    zrox::core_plugin::call_native_hash(0xA2B82B1AA25ED1FD, &a).ok_or(Error::Refused("attribute native unavailable"))?;
    if rank(g, i) == Some(value) {
        Ok(())
    } else {
        Err(Error::Refused("the game kept its current attribute rank"))
    }
}
#[derive(Clone, Copy)]
struct RankChange {
    handle: ScriptHandle,
    original: i32,
    last: i32,
}

struct Binding {
    handle: ScriptHandle,
    lead: usize,
    model: Option<zrox::Model>,
    generation: u32,
    base: Vec<Dof>,
    last: Vec<Dof>,
    fights: Vec<u8>,
    window: u64,
}
struct State {
    build: [usize; 2],
    rank: [[Option<RankChange>; 4]; 2],
    owner: [Option<ScriptHandle>; 2],
    binding: Option<Binding>,
    running: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            build: [1; 2],
            rank: [[None; 4]; 2],
            owner: [None; 2],
            binding: None,
            running: false,
        }
    }
}
#[derive(Clone, Default)]
pub struct Physique(Rc<RefCell<State>>);

fn blank() -> Vec<Dof> {
    CONTROLS
        .iter()
        .flat_map(|&(_, a, b)| [a, b])
        .filter(|&id| id != 0)
        .map(|id| Dof {
            id,
            value: 0.0,
            present: 0,
        })
        .collect()
}

pub(crate) fn capture(ped: &zrox::Ped<'_>) -> Vec<Dof> {
    let mut values = blank();
    if backend(ped.address(), &mut values, false).is_err() { return Vec::new(); }
    values.retain(|d| d.present == 1 && d.value.is_finite());
    values
}

pub(crate) fn apply(ped: &zrox::Ped<'_>, values: &[Dof]) -> Result<()> {
    if values.is_empty() { return Ok(()); }
    let mut actual = values.to_vec();
    backend(ped.address(), &mut actual, true)
}

pub(crate) fn encode(values: &[Dof]) -> alloc::string::String {
    if values.is_empty() { return alloc::string::String::from("none"); }
    values.iter().map(|v| alloc::format!("{:08x}:{:08x}", v.id, v.value.to_bits())).collect::<Vec<_>>().join(",")
}

pub(crate) fn decode(encoded: &str) -> Vec<Dof> {
    let allowed = blank();
    encoded.split(',').filter_map(|part| {
        let (id, bits) = part.split_once(':')?;
        let id = u32::from_str_radix(id, 16).ok()?;
        let value = f32::from_bits(u32::from_str_radix(bits, 16).ok()?);
        (allowed.iter().any(|d| d.id == id) && (-0.5..=1.5).contains(&value)).then_some(Dof { id, value, present: 1 })
    }).take(48).collect()
}

pub(crate) fn reset_for_copy(g: &Game<'_>, lead: usize, model: zrox::Model) -> Result<()> {
    for region in 0..REGIONS.len() {
        g.store().set(&alloc::format!("physique.{lead}.{:016x}.{region}", model.hash()), 0)?;
    }
    Ok(())
}
fn slider(label: &str, value: i64, lo: i64, hi: i64) -> Row {
    Row::action(label)
        .detail(alloc::format!("{value:+}%"))
        .with_slider(((value - lo) * 100 / (hi - lo)).clamp(0, 100) as u8)
}
fn average(values: &[i64; 12], kind: usize) -> i64 {
    (kind..12).step_by(2).map(|i| values[i]).sum::<i64>() / 6
}
impl State {
    fn restore(&mut self, g: &Game<'_>) {
        let Some(binding) = self.binding.take() else { return };
        let Some(ped) = g.ped_from_handle(binding.handle) else { return };
        let mut actual = blank();
        if backend(ped.address(), &mut actual, false).is_err() {
            return;
        }
        for (i, item) in actual.iter_mut().enumerate() {
            if binding.last[i].present == 1 && item.present == 1 && (item.value - binding.last[i].value).abs() < 0.0001 {
                *item = binding.base[i];
            } else {
                item.present = 0;
            }
        }
        let _ = backend(ped.address(), &mut actual, true);
    }
    fn tick(&mut self, g: &Game<'_>) -> Result<Flow> {
        let Some(lead) = slot(g) else {
            self.restore(g);
            return Ok(Flow::Continue);
        };
        let player = g.player()?;
        let handle = player.handle()?;
        let model = crate::character_swap::active_swap(g).map(|(_, model)| model);
        let generation = crate::character_swap::appearance_generation(lead);
        if self.binding.as_ref().is_some_and(|b| b.handle == handle && (b.model != model || b.generation != generation)) {
            // The same protagonist now has another model's body. Its previous
            // binding must not restore the old body's morphs onto the new one.
            self.binding = None;
        }
        if crate::character_swap::is_restoring(g) { return Ok(Flow::Continue); }
        let values = levels(g, lead);
        if self.binding.as_ref().is_some_and(|b| b.handle != handle || b.lead != lead) {
            self.restore(g);
        }
        if values.iter().all(|&v| v == 0) {
            self.restore(g);
            return Ok(Flow::Continue);
        }
        if g.cutscene_active() {
            return Ok(Flow::Continue);
        }
        let mut actual = blank();
        backend(player.address(), &mut actual, false)?;
        if actual.iter().all(|d| d.present == 0) {
            return Err(Error::Refused("no compatible body controls"));
        }
        if self.binding.is_none() {
            self.binding = Some(Binding {
                handle,
                lead,
                model,
                generation,
                base: actual.clone(),
                last: blank(),
                fights: alloc::vec![0;actual.len()],
                window: g.now_ms(),
            });
        }
        let b = self.binding.as_mut().unwrap();
        if g.now_ms().saturating_sub(b.window) > 3000 {
            b.window = g.now_ms();
            for f in &mut b.fights {
                if *f < 45 {
                    *f = 0;
                }
            }
        }
        let mut desired = actual.clone();
        let mut i = 0;
        for &(region, _, negative) in CONTROLS {
            let paired = negative != 0 && actual.get(i + 1).is_some_and(|d| d.present == 1);
            let amount = values[region] as f32 / 100.0;
            let mut apply_one = |index: usize, delta: f32| {
                let original = b.base[index];
                let current = actual[index];
                if current.present == 0 {
                    desired[index].present = 0;
                    return;
                }
                if original.present == 0 {
                    b.base[index] = current;
                }
                if delta == 0.0 && b.last[index].present == 0 {
                    desired[index].present = 0;
                    return;
                }
                let target = (b.base[index].value + delta).clamp(-0.5, 1.5);
                if (current.value - target).abs() > 0.0001 && b.last[index].present == 1 && (b.last[index].value - target).abs() < 0.0001 {
                    b.fights[index] = b.fights[index].saturating_add(1);
                }
                if b.fights[index] >= 45 {
                    desired[index].present = 0;
                    return;
                }
                desired[index].value = target;
                b.last[index] = desired[index];
                if (current.value - target).abs() <= 0.0001 {
                    desired[index].present = 0;
                }
                if delta == 0.0 {
                    b.last[index].present = 0;
                }
            };
            apply_one(i, if paired { amount.max(0.0) } else { amount });
            i += 1;
            if negative != 0 {
                apply_one(i, if paired { (-amount).max(0.0) } else { 0.0 });
                i += 1;
            }
        }
        if desired.iter().any(|d| d.present == 1) {
            backend(player.address(), &mut desired, true)?;
        }
        Ok(Flow::Continue)
    }
}
impl Physique {
    pub fn start(&self, g: &Game<'_>) {
        if self.0.borrow().running || !(0..2).any(|lead| levels(g, lead).iter().any(|&v| v != 0)) {
            return;
        }
        self.0.borrow_mut().running = true;
        let state = self.0.clone();
        g.every(100, move |g| {
            let mut s = state.borrow_mut();
            if slot(g).is_some_and(|lead| levels(g, lead).iter().any(|&v| v != 0)) || s.binding.is_some() {
                let _ = s.tick(g);
            }
            if s.binding.is_none() && !(0..2).any(|lead| levels(g, lead).iter().any(|&v| v != 0)) {
                s.running = false;
                return Ok(Flow::Stop);
            }
            Ok(Flow::Continue)
        });
    }
    pub fn stop(&self, g: &Game<'_>) {
        self.0.borrow_mut().restore(g);
    }
    fn page(&self, g: &Game<'_>, fine: bool) -> Page {
        let id = if fine { FINE } else { PAGE };
        let title = if fine { "Fine Tune" } else { "Physique" };
        let Some(lead) = slot(g) else {
            return Page::new(
                id,
                title,
                alloc::vec![Row::action("Story character required").description("Play as Jason or Lucia to edit physique.")],
            );
        };
        let v = levels(g, lead);
        if fine {
            return Page::new(
                id,
                title,
                REGIONS
                    .iter()
                    .enumerate()
                    .map(|(i, &label)| slider(label, v[i], if i % 2 == 0 { -40 } else { -100 }, 120))
                    .collect(),
            );
        }
        let rank_row = |i| match rank(g, i) {
            Some(r) => Row::action(RANKS[i].0)
                .detail(alloc::format!("{r} / 10"))
                .with_slider((r * 10) as u8),
            None => Row::action(RANKS[i].0).detail("Unavailable"),
        };
        let build = self.0.borrow().build[lead].min(BUILDS.len() - 1);
        Page::new(
            id,
            title,
            alloc::vec![
                rank_row(0),
                slider("Muscle", average(&v, 0), -40, 120),
                slider("Body Fat", average(&v, 1), -100, 120),
                Row::action("Apply Build")
                    .detail(BUILDS[build].0)
                    .with_horizontal_adjustment(true)
                    .description("Choose a build with Left/Right. Select to apply."),
                Row::submenu("Fine Tune"),
                Row::action("Reset Physique").description("Restore muscle and fat while preserving other appearance changes."),
                rank_row(1),
                rank_row(2),
                rank_row(3),
                Row::action("Restore Ranks").description("Undo this session's rank edits where the game has kept them."),
                Row::submenu("Advanced Body Shape").description("Open Body & Face for detailed shape controls."),
            ],
        )
    }
    pub fn event(&self, g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
        if let Event::Selected {
            page: crate::WARDROBE,
            row: 13,
        } = *event
        {
            menu.push(self.page(g, false));
            return Ok(true);
        }
        let (id, row, adjust) = match *event {
            Event::Selected { page, row } if page == PAGE || page == FINE => (page, row, None),
            Event::Adjust { page, right } if page == PAGE || page == FINE => {
                (page, menu.page().unwrap().selected(), Some(if right { 1 } else { -1 }))
            }
            _ => return Ok(false),
        };
        let Some(lead) = slot(g) else { return Ok(true) };
        let mut v = levels(g, lead);
        let mut changed = false;
        let mut set_kind = |kind: usize, value: i64| {
            for i in (kind..12).step_by(2) {
                v[i] = value;
            }
        };
        match (id, row, adjust) {
            (FINE, i, Some(d)) if i < 12 => {
                v[i] = (v[i] + 5 * d).clamp(if i % 2 == 0 { -40 } else { -100 }, 120);
                changed = true;
            }
            (PAGE, 1 | 2, Some(d)) => {
                let kind = row - 1;
                let amount = (average(&levels(g, lead), kind) + 5 * d).clamp(if kind == 0 { -40 } else { -100 }, 120);
                set_kind(kind, amount);
                changed = true;
            }
            (PAGE, 3, Some(d)) => {
                let mut s = self.0.borrow_mut();
                s.build[lead] = (s.build[lead] as i64 + d).rem_euclid(BUILDS.len() as i64) as usize;
            }
            (PAGE, 3, None) => {
                let (_, m, f) = BUILDS[self.0.borrow().build[lead]];
                set_kind(0, m);
                set_kind(1, f);
                changed = true;
            }
            (PAGE, 4, None) => {
                menu.push(self.page(g, true));
                return Ok(true);
            }
            (PAGE, 5, None) => {
                v = [0; 12];
                changed = true;
            }
            (PAGE, 0 | 6 | 7 | 8, Some(d)) => {
                let i = if row == 0 { 0 } else { row - 5 };
                let current = rank(g, i).ok_or(Error::Refused("attribute rank unavailable"))?;
                let target = (current + d as i32).clamp(0, 10);
                if target != current {
                    let handle = g.player()?.handle()?;
                    write_rank(g, i, target)?;
                    let mut s = self.0.borrow_mut();
                    if s.owner[lead] != Some(handle) {
                        s.owner[lead] = Some(handle);
                        s.rank[lead] = [None; 4];
                    }
                    let original = s.rank[lead][i]
                        .filter(|r| r.handle == handle && r.last == current)
                        .map_or(current, |r| r.original);
                    s.rank[lead][i] = if target == original {
                        None
                    } else {
                        Some(RankChange {
                            handle,
                            original,
                            last: target,
                        })
                    };
                }
            }
            (PAGE, 9, None) => {
                let mut s = self.0.borrow_mut();
                let handle = g.player()?.handle()?;
                for i in 0..4 {
                    if let Some(change) = s.rank[lead][i].take() {
                        if change.handle == handle && rank(g, i) == Some(change.last) {
                            write_rank(g, i, change.original)?;
                        }
                    }
                }
            }
            (PAGE, ADVANCED, None) => return Ok(false),
            _ => {}
        }
        if changed {
            let mut actual = blank();
            backend(g.player()?.address(), &mut actual, false)?;
            if actual.iter().all(|d| d.present == 0) {
                return Err(Error::Refused("no compatible body controls"));
            }
            for (i, value) in v.into_iter().enumerate() {
                g.store().set(&key(g, lead, i), value)?;
            }
            let mut s = self.0.borrow_mut();
            if let Some(b) = s.binding.as_mut() {
                b.fights.fill(0);
            }
            s.tick(g)?;
            drop(s);
            self.start(g);
        }
        menu.page_mut().unwrap().set_rows(self.page(g, id == FINE).rows);
        Ok(true)
    }
}
pub fn advanced(event: &Event) -> bool {
    matches!(event, Event::Selected { page: PAGE, row: ADVANCED })
}
