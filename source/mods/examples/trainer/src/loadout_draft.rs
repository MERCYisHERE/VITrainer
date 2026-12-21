use alloc::{collections::VecDeque, format, string::String, vec::Vec};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

use zrox::{Error, Flow, Game, Ped, Result, Weapon, WeaponModel};
use zrox::__private::rt::diagnostics;

static PENDING: AtomicBool = AtomicBool::new(false);
const WAIT_MS: u64 = 3_500;

#[derive(Clone, Copy)]
struct Previous {
    weapon: Weapon,
    ammo: u32,
    equipped: bool,
}

#[derive(Clone, Copy, Debug)]
enum Edit {
    Holster,
    Remove(Weapon),
    Add(Weapon, u32),
    Equip(Weapon),
    Draw(Weapon),
}

impl Edit {
    fn label(self) -> String {
        match self {
            Self::Holster => "holster weapon".into(),
            Self::Remove(w) => format!("remove {w}"),
            Self::Add(w, _) => format!("add {w}"),
            Self::Equip(w) => format!("equip {w}"),
            Self::Draw(w) => format!("draw {w}"),
        }
    }

    fn held(self, p: &Ped<'_>) -> Result<bool> {
        match self {
            Self::Holster => Ok(p.weapon_in_hand()?.is_none()),
            Self::Remove(w) => Ok(!p.has_weapon(w)?),
            Self::Add(w, _) => p.has_weapon(w),
            Self::Equip(w) => p.is_weapon_equipped(w),
            Self::Draw(w) => Ok(p.weapon_in_hand()? == Some(w)),
        }
    }

    fn submit(self, p: &Ped<'_>) -> Result<()> {
        match self {
            Self::Holster => p.holster_weapon(),
            Self::Remove(w) => p.remove_weapon(w),
            Self::Add(w, rounds) => p.put_weapon_in_inventory(w, rounds),
            Self::Equip(w) => p.equip_weapon_item(w),
            Self::Draw(w) => p.select_weapon(w),
        }
    }
}

fn rollback(
    before: &[Previous], added: &[Weapon], held: Option<Weapon>,
) -> VecDeque<Edit> {
    let mut edits = VecDeque::from([Edit::Holster]);
    edits.extend(added.iter().copied().map(Edit::Remove));
    for &Previous { weapon, ammo, equipped } in before {
        edits.push_back(Edit::Add(weapon, ammo));
        if equipped { edits.push_back(Edit::Equip(weapon)); }
    }
    if let Some(held) = held { edits.push_back(Edit::Draw(held)); }
    edits
}

pub fn apply(g: &Game<'_>, draft: &[Option<WeaponModel>]) -> Result<()> {
    if PENDING.load(Relaxed) { return Err(Error::Refused("a loadout change is already in progress")); }
    let wanted: Vec<_> = draft.iter().enumerate().filter_map(|(slot, model)| {
        let model = model.as_ref()?;
        let ammo = match slot { 4 => 0, 5 => 1, _ => crate::MENU_AMMO };
        Some((model.weapon, ammo))
    }).collect();
    let Some(&(active, _)) = wanted.first() else { return Err(Error::Refused("choose at least one weapon")); };
    let p = g.player()?;
    let player = p.handle()?;
    let held = p.weapon_in_hand()?;
    let mut before = Vec::new();
    for model in g.weapons().into_iter().filter(|model| model.group != "Unarmed") {
        let weapon = model.weapon;
        if p.has_weapon(weapon)? && !before.iter().any(|item: &Previous| item.weapon == weapon) {
            before.push(Previous { weapon, ammo: p.ammo(weapon).unwrap_or(0),
                equipped: p.is_weapon_equipped(weapon)? || held == Some(weapon) });
        }
    }
    let mut edits = VecDeque::new();
    if held.is_some() { edits.push_back(Edit::Holster); }
    for old in before.iter().filter(|old| old.equipped) {
        if !wanted.iter().any(|(weapon, _)| *weapon == old.weapon) {
            edits.push_back(Edit::Remove(old.weapon));
        }
    }
    for &(weapon, ammo) in &wanted {
        edits.push_back(Edit::Add(weapon, ammo));
        edits.push_back(Edit::Equip(weapon));
    }
    edits.push_back(Edit::Draw(active));

    PENDING.store(true, Relaxed);
    crate::say(g, "Applying Weapon Loadout");
    let mut attempted = None;
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut failure = None;
    let mut restore_errors = Vec::new();
    g.every(65, move |g| {
        let Some(ped) = g.ped_from_handle(player) else {
            PENDING.store(false, Relaxed);
            crate::say(g, "Loadout cancelled because the character is no longer available");
            return Ok(Flow::Stop);
        };
        let active_player = g.player().is_ok_and(|p| p.handle().ok() == Some(player));
        if !active_player && failure.is_none() {
            failure = Some(String::from("the player changed"));
            edits = rollback(&before, &added, held);
            attempted = None;
        }
        let Some(edit) = edits.front().copied() else {
            PENDING.store(false, Relaxed);
            if let Some(reason) = &failure {
                for old in before.iter().filter(|old| removed.contains(&old.weapon)) {
                    if ped.ammo_type(old.weapon).ok().flatten().is_some() {
                        if let Err(error) = ped.set_ammo(old.weapon, old.ammo) {
                            restore_errors.push(format!("ammo for {}: {error}", old.weapon));
                        }
                    }
                }
                let result = if restore_errors.is_empty() { String::from("previous weapons restored") }
                    else { format!("restoration failed for {}", restore_errors.join(", ")) };
                crate::say(g, &format!("Couldn't apply loadout ({reason}). {result}"));
            } else {
                crate::say(g, "Weapon loadout applied");
            }
            return Ok(Flow::Stop);
        };
        let now = g.now_ms();
        let status = edit.held(&ped);
        let error = match (status, attempted) {
            (Ok(true), _) => {
                diagnostics::record(2, format_args!("loadout verified {edit:?} rollback={}", failure.is_some()));
                edits.pop_front();
                attempted = None;
                return Ok(Flow::Continue);
            }
            (Ok(false), None) => {
                if let Edit::Add(weapon, _) = edit {
                    if failure.is_none() && !before.iter().any(|item| item.weapon == weapon) { added.push(weapon); }
                }
                match edit.submit(&ped) {
                    Ok(()) => {
                        if let Edit::Remove(weapon) = edit {
                            if failure.is_none() { removed.push(weapon); }
                        }
                        diagnostics::record(2, format_args!("loadout queued {edit:?} rollback={}", failure.is_some()));
                        attempted = Some(now);
                        return Ok(Flow::Continue);
                    }
                    Err(error) => format!("{error}"),
                }
            }
            (Ok(false), Some(at)) if now < at + WAIT_MS => return Ok(Flow::Continue),
            (Ok(false), _) => String::from("inventory readback did not change"),
            (Err(error), _) => format!("{error}"),
        };
        let reason = format!("{}: {error}", edit.label());
        diagnostics::record(1, format_args!("loadout failed {edit:?}: {error} rollback={}", failure.is_some()));
        if failure.is_none() {
            failure = Some(reason);
            edits = rollback(&before, &added, held);
        } else {
            restore_errors.push(reason);
            edits.pop_front();
        }
        attempted = None;
        Ok(Flow::Continue)
    });
    Ok(())
}
