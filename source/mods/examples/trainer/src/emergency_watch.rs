//! Emergency versions the game itself puts on the street.
//!
//! The game builds most police, sheriff, SWAT, fire and EMS vehicles from ordinary models in
//! configurations of their own (a police Buffalo is a Buffalo in its police configuration), and
//! the vehicle tables name few of those configurations. The game's own vehicles carry them,
//! though: every vehicle near the player that one of the game's police, fire, EMS, coast guard,
//! park ranger or prison officers drives is noted with the configuration it was made in, kept
//! between sessions, and listed under Emergency, where it spawns as exactly that version.

use alloc::string::String;
use alloc::vec::Vec;

use zrox::{Game, Model};

/// How often nearby vehicles are looked at.
pub const EVERY_MS: u64 = 2000;
/// How far around the player, in metres.
const RADIUS_M: f32 = 150.0;
/// The most vehicles looked at each time (closest first).
const MOST: usize = 40;
const KEY: &str = "emergency.seen";
/// The most versions kept.
const MOST_KEPT: usize = 400;

/// Who the game puts in an emergency vehicle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Police,
    Swat,
    Fire,
    Ems,
    CoastGuard,
    ParkRanger,
    Prison,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Role::Police => "Police",
            Role::Swat => "SWAT",
            Role::Fire => "Fire",
            Role::Ems => "EMS",
            Role::CoastGuard => "Coast Guard",
            Role::ParkRanger => "Park Ranger",
            Role::Prison => "Prison",
        }
    }

    fn code(self) -> &'static str {
        match self {
            Role::Police => "police",
            Role::Swat => "swat",
            Role::Fire => "fire",
            Role::Ems => "ems",
            Role::CoastGuard => "coastguard",
            Role::ParkRanger => "parkranger",
            Role::Prison => "prison",
        }
    }

    fn from_code(code: &str) -> Option<Role> {
        [Role::Police, Role::Swat, Role::Fire, Role::Ems, Role::CoastGuard, Role::ParkRanger, Role::Prison]
            .into_iter()
            .find(|r| r.code() == code)
    }
}

/// The emergency service a person model works for, by its asset name (the game's police,
/// SWAT, firefighters, medical staff, coast guard, park rangers and prison guards; private and
/// shop security aren't one).
pub fn role_of(asset: &str) -> Option<Role> {
    let a = asset.to_ascii_lowercase();
    // Service people only: "s_" models, and the dirty cops some missions use.
    if !a.starts_with("s_") {
        return None;
    }
    if a.contains("swat") {
        Some(Role::Swat)
    } else if a.contains("police") || a.contains("dirtycop") {
        Some(Role::Police)
    } else if a.contains("firefighter") {
        Some(Role::Fire)
    } else if a.contains("paramedic") || a.contains("medicalstaff") {
        Some(Role::Ems)
    } else if a.contains("coastguard") {
        Some(Role::CoastGuard)
    } else if a.contains("parkranger") || a.contains("wildernessranger") {
        Some(Role::ParkRanger)
    } else if a.contains("prison_guard") || a.contains("guard_prison") || a.contains("securityguardprison") {
        Some(Role::Prison)
    } else {
        None
    }
}

/// One emergency version seen on the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub model: u64,
    pub config: u32,
    pub role: Role,
}

/// The versions in their stored form (`model,config,role;...`).
pub fn parse(stored: &str) -> Vec<Seen> {
    let mut out: Vec<Seen> = Vec::new();
    for entry in stored.split(';') {
        let mut f = entry.trim().split(',');
        let (Some(m), Some(c), Some(r)) = (f.next(), f.next(), f.next()) else { continue };
        let (Ok(model), Ok(config), Some(role)) = (u64::from_str_radix(m, 16), u32::from_str_radix(c, 16), Role::from_code(r)) else {
            continue;
        };
        if config != 0 && !out.iter().any(|s| s.model == model && s.config == config) {
            out.push(Seen { model, config, role });
        }
    }
    out
}

pub fn format(seen: &[Seen]) -> String {
    let parts: Vec<String> = seen.iter().map(|s| alloc::format!("{:016x},{:08x},{}", s.model, s.config, s.role.code())).collect();
    parts.join(";")
}

/// The versions noted so far.
pub fn load(g: &Game<'_>) -> Vec<Seen> {
    parse(&g.store().get(KEY).unwrap_or_default())
}

#[derive(Default)]
pub struct Watch {
    /// Person models that work for an emergency service.
    people: Option<Vec<(Model, Role)>>,
    pub seen: Vec<Seen>,
    loaded: bool,
}

impl Watch {
    fn people(&mut self) -> &[(Model, Role)] {
        self.people.get_or_insert_with(|| {
            include_str!("ped-model-names.txt").lines()
                .filter_map(|name| Some((Model::from_asset_name(name.trim())?, role_of(name.trim())?)))
                .collect()
        })
    }

    /// Notes the emergency vehicles around the player. Returns whether a new version was found.
    pub fn tick(&mut self, g: &Game<'_>) -> bool {
        if !self.loaded {
            self.seen = load(g);
            self.loaded = true;
        }
        if self.seen.len() >= MOST_KEPT {
            return false;
        }
        let Ok(vehicles) = g.nearby_vehicles(RADIUS_M) else { return false };
        let mut found = false;
        for v in vehicles.iter().take(MOST) {
            // The driver, or the one beside them (a parked car's officer may have got out).
            let crew = [v.driver(), v.occupant(zrox::Seat::Passenger(0))];
            let role = crew.into_iter().filter_map(|p| p.ok().flatten()).find_map(|ped| {
                let model = ped.model().ok()?;
                self.people().iter().find(|(m, _)| *m == model).map(|(_, r)| *r)
            });
            let Some(role) = role else { continue };
            let (Ok(model), Ok(Some((config, _)))) = (v.model(), v.creation_config()) else { continue };
            let model = model.hash();
            if config == 0 || self.seen.iter().any(|s| s.model == model && s.config == config) {
                continue;
            }
            self.seen.push(Seen { model, config, role });
            zrox::log!("emergency: noted a {} version of {model:016x} (configuration {config:08x})", role.label());
            found = true;
        }
        if found {
            let _ = g.store().set(KEY, format(&self.seen));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_are_told_by_their_people() {
        assert_eq!(role_of("s_m_x_vc_policebike_00"), Some(Role::Police));
        assert_eq!(role_of("s_m_x_aa_armoredswat_00"), Some(Role::Swat));
        assert_eq!(role_of("s_f_x_kc_firefighteruniform_00"), Some(Role::Fire));
        assert_eq!(role_of("s_m_x_aa_medicalstaff_00"), Some(Role::Ems));
        assert_eq!(role_of("s_m_x_aa_coastguardboat_00"), Some(Role::CoastGuard));
        assert_eq!(role_of("s_m_x_aa_parkranger_00"), Some(Role::ParkRanger));
        assert_eq!(role_of("s_m_m_guard_prison_00"), Some(Role::Prison));
        assert_eq!(role_of("s_m_x_aa_securityguardbank_00"), None);
        assert_eq!(role_of("s_m_x_di_privatesecurity_00"), None);
        assert_eq!(role_of("cs_dirtycop_01"), None);
        assert_eq!(role_of("a_m_y_beach_01"), None);
    }

    #[test]
    fn versions_survive_storing() {
        let seen = alloc::vec![
            Seen { model: 0x1226_efaf_ee3c_ce80, config: 0x20ee_bb17, role: Role::Police },
            Seen { model: 7, config: 9, role: Role::CoastGuard },
        ];
        assert_eq!(parse(&format(&seen)), seen);
        assert!(parse("").is_empty());
        assert_eq!(parse("zz,1,police;0000000000000007,00000000,fire;0000000000000007,00000009,ems").len(), 1);
    }

    #[test]
    fn every_service_has_people_in_the_game() {
        let roles: Vec<Role> = include_str!("ped-model-names.txt").lines().filter_map(role_of).collect();
        for role in [Role::Police, Role::Swat, Role::Fire, Role::Ems, Role::CoastGuard, Role::ParkRanger, Role::Prison] {
            assert!(roles.contains(&role), "no {role:?} people");
        }
    }
}
