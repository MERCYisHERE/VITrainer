use alloc::vec;
use zrox::menu::{Page, Row};
use zrox::{Error, Flow, Game, Result};
use zrox::__private::rt::{engine, layout::game as sites, link, sys};

pub const PAGE: u32 = 381;
const REVEALED: &str = "progression.reveal_map";

pub fn page(g: &Game<'_>) -> Page {
    Page::new(PAGE, "Player Progression", vec![
        Row::action("Unlock All").detail(if crate::cosmetic_unlocks::active() { "Applying" } else { "" })
            .description("Unlocks player and vehicle cosmetics and weapon attachments through the story award system."),
        Row::action("Unlock Map").detail(if g.store().get_bool(REVEALED).unwrap_or(false) { "Saved In VITrainer" } else { "" })
            .description("Reveals the pause map and minimap automatically in future VITrainer sessions."),
    ])
}

pub fn load(g: &Game<'_>) {
    let mut scan = Scan::default();
    let mut next_check = 0;
    g.every(25, move |g| {
        let now = g.now_ms();
        if !scan.has_work() && now < next_check {
            return Ok(Flow::Continue);
        }
        if !g.store().get_bool(REVEALED).unwrap_or(false) {
            scan = Scan::default();
            next_check = now + 1_000;
        } else {
            next_check = now + 1_000;
            g.time("map.reveal", || scan.tick());
        }
        Ok(Flow::Continue)
    });
}

pub fn unlock_map(g: &Game<'_>) -> Result<()> {
    if manager().is_none() {
        return Err(Error::Refused("the map is still loading"));
    }
    g.store().set(REVEALED, true)?;
    g.store().save()
}

fn region_at(address: usize, bytes: usize) -> Option<sys::Region> {
    if !engine::plausible(address) {
        return None;
    }
    let end = address.checked_add(bytes)?;
    sys::query(address).filter(|region| {
        region.readable() && end <= region.base.saturating_add(region.size)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Manager {
    address: usize,
    buckets: usize,
    count: usize,
}

fn manager() -> Option<Manager> {
    let getter: extern "C" fn() -> usize =
        unsafe { core::mem::transmute(link::game_addr(sites::MAP_FOG_MANAGER.rva)) };
    let address = getter();
    // The manager stays where it is: whether it can be written to is asked once per address.
    static WRITABLE: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
    use core::sync::atomic::Ordering::Relaxed;
    if WRITABLE.load(Relaxed) != address || !sys::can_read(address, 0x130) {
        region_at(address, 0x130).filter(|r| r.writable())?;
        WRITABLE.store(address, Relaxed);
    }
    // SAFETY: the pinned manager fields fit in the checked readable range.
    let (buckets, count) = unsafe {
        (engine::rd::<usize>(address + 0x120), engine::rd::<u32>(address + 0x128) as usize)
    };
    (count != 0 && count <= 256 && engine::plausible(buckets)).then_some(Manager { address, buckets, count })
}

#[derive(Default)]
struct Scan {
    target: Option<Manager>,
    bucket: usize,
    node: usize,
    chain: u8,
    complete: bool,
}

impl Scan {
    fn has_work(&self) -> bool {
        self.target.is_some() && !self.complete
    }

    fn tick(&mut self) {
        let Some(target) = manager() else {
            *self = Self::default();
            return;
        };
        // SAFETY: manager() verifies the flags are in the writable manager region.
        let reset = unsafe { engine::rd::<u8>(target.address + 0xf1) == 0 || engine::rd::<u8>(target.address + 0x110) == 0 };
        if self.target != Some(target) || (reset && self.complete) {
            *self = Self { target: Some(target), ..Self::default() };
            unsafe {
                engine::wr::<u8>(target.address + 0xf1, 1);
                engine::wr::<u8>(target.address + 0x110, 1);
            }
        }
        if self.complete {
            return;
        }
        if !sys::can_read(target.buckets, target.count * 8) {
            return;
        }
        // At most two bucket or layer checks per tick, including empty buckets. Page tables can
        // be slow on translated builds, so no single tick walks a full hash table.
        for _ in 0..2 {
            if self.node == 0 || self.chain >= 32 {
                if self.bucket >= target.count {
                    self.complete = true;
                    return;
                }
                self.node = unsafe { engine::rd::<usize>(target.buckets + self.bucket * 8) };
                self.bucket += 1;
                self.chain = 0;
                continue;
            }
            if !engine::plausible(self.node) || !sys::can_read(self.node, 0x18) {
                self.node = 0;
                continue;
            }
            unsafe {
                let layer = engine::rd::<usize>(self.node + 8);
                if region_at(layer, 0xde).is_some_and(|region| region.writable())
                    && engine::rd::<u8>(layer + 0xdd) == 0
                {
                    engine::wr::<u8>(layer + 0xdd, 1);
                }
                self.node = engine::rd::<usize>(self.node + 0x10);
            }
            self.chain += 1;
        }
    }
}
