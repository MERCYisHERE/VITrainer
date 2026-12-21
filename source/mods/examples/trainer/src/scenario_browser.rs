use alloc::{format, rc::Rc, vec, vec::Vec};
use core::cell::Cell;
use zrox::{Error, Game, Ped, Result, ScriptHandle};
use zrox::menu::{Event, Menu, Page, Row};
use zrox::__private::rt::command::Args;

pub const LIST: u32 = 500;
const TARGET: usize = 3;
const FIRST: usize = 11;
const FIRST_GROUP: usize = FIRST + 5;
const GROUPS: &[&str] = &[
    "Stand", "Sit", "Lean", "Lying Down", "Dance", "Smoke & Drink", "Phone & Camera", "Workout",
    "Work & Chores", "Jason", "Lucia", "Buddies", "Kneel & Squat", "Cower", "Props & Items",
    "Vehicles", "Swim", "Animals", "Other", "Strip & Pole", "Hands Up & Surrender",
    "Emotes & Gestures", "Greetings & Social", "Zombie & Horror",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Scenario(u32),
    Clip(usize),
}

#[derive(Clone, Copy)]
struct Animation {
    kind: Kind,
    name: &'static str,
    group: &'static str,
}

fn catalog() -> impl Iterator<Item = Animation> {
    let scenarios = include_str!("scenario-animations.txt").lines().filter_map(|line| {
        let mut row = line.splitn(3, '|');
        let id = u32::from_str_radix(row.next()?, 16).ok()?;
        let group = row.next()?;
        Some(Animation { kind: Kind::Scenario(id), name: row.next()?, group })
    });
    let clips = crate::catalog_data::ANIMS.iter().enumerate().filter_map(|(index, &(group, name, ..))| {
        let group = *["Dance", "Strip & Pole", "Hands Up & Surrender", "Emotes & Gestures",
            "Greetings & Social", "Smoke & Drink", "Phone & Camera", "Sit", "Workout", "Zombie & Horror"]
            .get(group as usize)?;
        Some(Animation { kind: Kind::Clip(index), name, group })
    });
    scenarios.chain(clips)
}

fn clear(ped: ScriptHandle) -> bool {
    let mut args = Args::new();
    args.handle(ped).bool(true).bool(false);
    zrox::core_plugin::call_native_hash(0xE950_0D32_1E10_C3ED, &args).is_some()
}

fn playing(ped: ScriptHandle, scenario: u32) -> bool {
    let mut args = Args::new();
    args.handle(ped).u32(scenario);
    zrox::core_plugin::call_native_hash(0xA837_DD93_CB29_53EE, &args).is_some_and(|r| r.bool())
}

#[derive(Default)]
pub struct Browser {
    target: usize,
    at_position: bool,
    skip_intro: bool,
    last: Option<Animation>,
    group: Option<&'static str>,
    shown: Vec<Animation>,
    active: Vec<ScriptHandle>,
    playing: Option<(Kind, u64)>,
    confirmed: bool,
    next_check: u64,
    generation: Rc<Cell<u32>>,
}

impl Browser {
    pub fn target(&self) -> usize { self.target }

    pub fn target_row(&self) -> Row {
        Row::action("Play On").detail(["You", "Nearest NPC", "Nearby NPCs"][self.target])
            .with_horizontal_adjustment(true).description("Choose who performs the selected animation.")
    }

    pub fn append_rows(&self, rows: &mut Vec<Row>) {
        debug_assert_eq!(rows.len(), FIRST);
        rows.extend([
            Row::action("Scenario Method").detail(if self.at_position { "At Starting Position" } else { "In Place" })
                .with_horizontal_adjustment(true),
            Row::toggle("Intro Animation", !self.skip_intro),
            Row::action("Replay Last").detail(self.last.map_or("None", |anim| anim.name)),
            Row::action("Random Animation"),
            Row::submenu("Search All Animations"),
        ]);
        let mut counts = [0usize; 24];
        for animation in catalog() {
            if let Some(i) = GROUPS.iter().position(|&name| name == animation.group) {
                counts[i] += 1;
            }
        }
        rows.extend(GROUPS.iter().zip(counts).map(|(&group, count)| Row::submenu(group).detail(format!("{count}"))));
    }

    fn list(&mut self, query: &str) -> Page {
        let filter = query.trim().to_ascii_lowercase();
        let mut names = alloc::collections::BTreeSet::new();
        self.shown = catalog().filter(|animation| {
            self.group.is_none_or(|group| animation.group == group)
                && (filter.is_empty() || animation.name.to_ascii_lowercase().contains(&filter)
                    || animation.group.to_ascii_lowercase().contains(&filter))
                && names.insert((animation.group, animation.name.to_ascii_lowercase()))
        }).collect();
        self.shown.sort_by(|a, b| crate::garage::natural_cmp(a.name, b.name));
        let mut rows: Vec<_> = self.shown.iter().map(|animation| Row::action(animation.name)
            .detail(self.detail(animation.kind))
            .description("Select to play. Select the same animation again to stop it.")).collect();
        if rows.is_empty() {
            rows.push(Row::action("No Matching Animations"));
        }
        let mut page = Page::new(LIST, self.group.unwrap_or("Search All Animations"), rows)
            .with_verbatim_text().with_search();
        page.search = Some(filter);
        page
    }

    pub fn stop(&mut self, g: &Game<'_>) {
        self.generation.set(self.generation.get().wrapping_add(1));
        self.playing = None;
        self.confirmed = false;
        for handle in self.active.drain(..) {
            if g.ped_from_handle(handle).is_some() {
                let _ = clear(handle);
            }
        }
    }

    fn detail(&self, kind: Kind) -> &'static str {
        if self.playing.is_some_and(|(current, _)| current == kind) {
            if self.confirmed { "Active" } else { "Starting…" }
        } else {
            ""
        }
    }

    fn update_details(&self, menu: &mut Menu) {
        if let Some(page) = menu.open_page_mut(LIST) {
            for (row, animation) in page.rows.iter_mut().zip(&self.shown) {
                let detail = self.detail(animation.kind);
                if row.detail != detail {
                    row.detail = detail.into();
                }
            }
        }
    }

    pub fn refresh(&mut self, g: &Game<'_>, menu: &mut Menu) {
        let Some((kind, deadline)) = self.playing else { return };
        let now = g.now_ms();
        if now < self.next_check {
            return;
        }
        self.next_check = now + 200;
        let confirmed = self.active.iter().copied().any(|handle| match kind {
            Kind::Scenario(id) => playing(handle, id),
            Kind::Clip(index) => {
                let (_, _, dictionary, clip, _, _) = crate::catalog_data::ANIMS[index];
                let mut args = Args::new();
                args.handle(handle).u32(dictionary).u32(clip).i32(3);
                zrox::core_plugin::call_native_hash(0x593B_6EB7_211B_62A3, &args).is_some_and(|r| r.bool())
            }
        });
        if confirmed {
            self.confirmed = true;
        } else if self.confirmed || now >= deadline {
            if !self.confirmed && matches!(kind, Kind::Clip(_)) {
                if let Some(last) = self.last {
                    super::say(g, &format!("The game did not start {}", last.name));
                }
            }
            self.playing = None;
            self.confirmed = false;
            self.active.clear();
        }
        self.update_details(menu);
    }

    fn targets<'g>(&self, g: &'g Game<'_>, animals: bool) -> Result<Vec<Ped<'g>>> {
        let me = g.player()?;
        if self.target == 0 {
            return Ok(vec![me.entity().as_ped().ok_or(Error::Refused("player ped is unavailable"))?]);
        }
        Ok(g.nearby_peds(25.0)?.into_iter().filter(|ped| {
            ped.address() != me.address() && !ped.death_state().is_ok_and(|s| s.is_dead())
                && ped.is_human().is_ok_and(|human| human != animals)
        }).take(if self.target == 1 { 1 } else { 32 }).collect())
    }

    fn play(&mut self, g: &Game<'_>, animation: Animation) -> Result<()> {
        self.stop(g);
        let mut handles = Vec::new();
        let targets = self.targets(g, animation.group == "Animals")?;
        let token = self.generation.get().wrapping_add(1);
        self.generation.set(token);
        match animation.kind {
            Kind::Scenario(id) => {
                for ped in targets {
                    let Ok(handle) = ped.handle() else { continue };
                    if !clear(handle) {
                        continue;
                    }
                    let mut args = Args::new();
                    args.handle(handle).u32(id);
                    let native = if self.at_position {
                        let mut entity_args = Args::new();
                        entity_args.handle(handle);
                        let Some(heading) = zrox::core_plugin::call_native_hash(0x91D0_AAF8_3DCF_226A, &entity_args) else {
                            continue;
                        };
                        entity_args.bool(false);
                        let Some(position) = zrox::core_plugin::call_native_hash(0x6C66_0BB2_5792_A0F9, &entity_args) else {
                            continue;
                        };
                        args.vec3(position.vec3()).f32(heading.f32()).i32(-1).bool(false)
                            .bool(true).i32(0).f32(-1.0).bool(false);
                        0xCB50_C32E_B2E0_9E03
                    } else {
                        args.i32(-1).bool(!self.skip_intro).u32(0).f32(-1.0).bool(false);
                        0xEDD6_EAB0_ADB4_ABC9
                    };
                    if zrox::core_plugin::call_native_hash(native, &args).is_some() {
                        handles.push(handle);
                    }
                }
                if handles.is_empty() {
                    return Err(Error::Refused("no eligible ped could start that animation"));
                }
                let confirmation = handles.clone();
                let pending = self.generation.clone();
                let playback = pending.clone();
                g.when(3500, move |g| pending.get() != token || confirmation.iter().any(|&handle| {
                    g.ped_from_handle(handle).is_some() && playing(handle, id)
                }), move |g, started| {
                    if playback.get() != token {
                        return Ok(());
                    }
                    if started {
                        super::say(g, animation.name);
                    } else {
                        super::say(g, &format!("The game did not start {}", animation.name));
                        zrox::log!("animation: the scenario {:08x} did not start", id);
                    }
                    Ok(())
                });
            }
            Kind::Clip(index) => {
                let (_, _, dictionary, clip, looped, upper) = crate::catalog_data::ANIMS[index];
                let (upper_only, hold) = crate::extras::clip_flags();
                let anim = zrox::extra::PlayAnim::new(dictionary, clip, looped, upper || upper_only, hold).instant();
                g.preload_anim(dictionary);
                for ped in targets {
                    let Ok(handle) = ped.handle() else { continue };
                    let _ = clear(handle);
                    if !ped.play_anim(&anim).unwrap_or(false) {
                        let pending = self.generation.clone();
                        g.when(3000, move |g| pending.get() != token || g.ped_from_handle(handle)
                            .is_none_or(|ped| ped.play_anim(&anim).unwrap_or(false)), |_, _| Ok(()));
                    }
                    handles.push(handle);
                }
                if handles.is_empty() {
                    return Err(Error::Refused("no eligible ped could play that clip"));
                }
            }
        }
        self.active = handles;
        self.playing = Some((animation.kind, g.now_ms() + 3_500));
        self.next_check = 0;
        self.last = Some(animation);
        Ok(())
    }

    pub fn event(&mut self, root: u32, g: &Game<'_>, menu: &mut Menu, event: &Event) -> Result<bool> {
        match *event {
            Event::Selected { page, row: TARGET } if page == root => self.target = (self.target + 1) % 3,
            Event::Adjust { page, right } if page == root && menu.page().is_some_and(|p| p.selected() == TARGET) => {
                self.target = (self.target + if right { 1 } else { 2 }) % 3;
            }
            Event::Adjust { page, .. } if page == root && menu.page().is_some_and(|p| p.selected() == FIRST) => {
                self.at_position = !self.at_position;
            }
            Event::Selected { page, row } if page == root && row == FIRST => self.at_position = !self.at_position,
            Event::Toggled { page, row, on } if page == root && row == FIRST + 1 => self.skip_intro = !on,
            Event::Selected { page, row } if page == root && row == FIRST + 2 => {
                if let Some(animation) = self.last { self.play(g, animation)?; }
            }
            Event::Selected { page, row } if page == root && row == FIRST + 3 => {
                let candidates = || catalog().filter(|a| a.group != "Animals" && matches!(a.kind, Kind::Scenario(_)));
                let count = candidates().count();
                if let Some(animation) = candidates().nth(g.now_ms() as usize % count.max(1)) {
                    self.play(g, animation)?;
                }
            }
            Event::Selected { page, row } if page == root && row >= FIRST + 4 => {
                self.group = row.checked_sub(FIRST_GROUP).and_then(|i| GROUPS.get(i).copied());
                menu.push(self.list(""));
            }
            Event::Selected { page: LIST, row } => {
                if let Some(&animation) = self.shown.get(row) {
                    if self.playing.is_some_and(|(kind, _)| kind == animation.kind) {
                        self.stop(g);
                    } else {
                        self.play(g, animation)?;
                    }
                    self.update_details(menu);
                }
            }
            Event::Search { page: LIST, ref text } => {
                if let Some(page) = menu.page_mut() {
                    page.set_rows(self.list(text).rows);
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
