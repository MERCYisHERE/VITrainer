//! Category browsing and full ped creation for the Model Changer and saved characters.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::Cell;

use zrox::appearance::{Item, Outfit};
use zrox::{Error, Flow, Game, Model, Page, Result, Row, ScriptHandle, Vec3};

use crate::{looks, openvi_assets, person_label, say, ward_item_key, wardrobe};

const ARCHIVE_NAMES: &str = include_str!("ped-model-names.txt");
const CATEGORIES: [&str; 9] = [
    "Story Characters", "Player Models", "Ambient Female", "Ambient Male", "Police & Law",
    "Gangs", "Animals", "Service & Workers", "Mission & Other",
];
pub const ANIMAL_CATEGORY: usize = 6;
const SWAP_GROUPS: [&str; 7] = [
    "Story Characters",
    "Ambient NPCs",
    "Police & Law",
    "Gangs",
    "Service & Workers",
    "Mission & Other",
    "Player Models",
];
fn swap_group(category: usize) -> usize {
    match category {
        0 => 0,
        2 | 3 => 1,
        4 => 2,
        5 => 3,
        7 => 4,
        8 => 5,
        1 => 6,
        _ => 5,
    }
}
pub const PERSISTENT: u32 = 376;
pub const STORY: [(&str, u32); 22] = [
    ("Jason", 0x072B_3FF4), ("Lucia", 0xD058_819F), ("Chester", 0x89F3_B0F2),
    ("Shanese", 0xBF10_39AF), ("Vicki", 0xE71C_90BB), ("Vinny", 0x48AF_935A),
    ("DJ BD", 0x0862_229A), ("DJ Tipdollaz", 0x7793_429D),
    ("Story Record 9", 0x262B_0CC1), ("Story Record 10", 0x3075_8620),
    ("Story Record 11", 0x3C9C_B639), ("Story Record 12", 0x02E1_BBB1),
    ("Story Record 13", 0x0DAA_44C8), ("Story Record 14", 0x3B76_7561),
    ("Story Record 15", 0x5DB8_F15E), ("Story Record 16", 0x7E65_27FF),
    ("Story Record 17", 0xD22B_5422), ("Story Record 18", 0x032E_1164),
    ("Story Record 19", 0x187E_483A), ("Story Record 20", 0x2754_65E6),
    ("Story Record 21", 0x5074_56D5), ("Story Record 22", 0x7251_6FA9),
];
/// The Model Changer row that opens Character Swap.
pub const SWAP_ROW: usize = 1;
/// The Model Changer row that opens Animals (human characters live in Character Swap).
pub const ANIMALS_ROW: usize = 7;
/// A model's preset outfits (the looks the game dresses it in), to play as it in one of them.
pub const OUTFITS: u32 = 474;

struct Entry {
    model: Model,
    asset: &'static str,
    label: String,
    category: usize,
    available: bool,
}

#[derive(Default)]
pub struct ModelChanger {
    entries: Vec<Entry>,
    list: Vec<(Model, bool)>,
    category: Option<usize>,
    staged: Rc<Cell<Option<ScriptHandle>>>,
    /// The model whose outfits page is open, and the look index of each preset row.
    outfit_model: Option<Model>,
    outfit_looks: Vec<usize>,
    /// When `Some(lead)`, selecting an outfit on `OUTFITS` applies it via Character Swap for `lead`.
    outfit_swap_lead: Option<usize>,
    /// Each model's complete, distinct preset looks (worked out once).
    presets: BTreeMap<u64, Vec<usize>>,
    /// Character Swap's open "plays as" category picker & list state.
    swap_lead: usize,
    swap_category: Option<usize>,
    swap_category_rows: Vec<Option<usize>>,
    swap_models: Vec<Model>,
}

/// A look piece's slot and mesh, from the model's own archived wardrobe.
fn archived_part(model: Model, item: Item) -> (u32, &'static str) {
    openvi_assets::model(model)
        .and_then(|assets| assets.part(item))
        .map(|part| (part.slot, part.drawable))
        .or_else(|| openvi_assets::wardrobe_item(item).map(|part| (part.slot, part.drawable)))
        .unwrap_or((0, ""))
}

/// The looks the game dresses `model` in that are complete (head, top and bottoms) and
/// distinct, by index.
fn preset_looks(model: Model) -> Vec<usize> {
    let Some(assets) = openvi_assets::model(model) else { return Vec::new() };
    let mut seen: Vec<Vec<(u32, u32)>> = Vec::new();
    let mut looks = Vec::new();
    for look in 0..assets.outfits as usize {
        let items: Vec<Item> = assets.look(look).collect();
        let parts = items.iter().fold(0, |parts, &item| {
            let (slot, mesh) = archived_part(model, item);
            parts | wardrobe::npc_appearance_bits(slot, mesh)
        });
        if items.is_empty() || parts != wardrobe::DRESSED_NPC {
            continue;
        }
        let mut key: Vec<_> = items.iter().copied().map(ward_item_key).collect();
        key.sort_unstable();
        if !seen.contains(&key) {
            seen.push(key);
            looks.push(look);
        }
    }
    looks
}

/// The names of a look's clothing, most visible first ("Tank Top 2", "Denim Shorts 1").
fn look_pieces(model: Model, items: &[Item]) -> Vec<String> {
    let mut pieces: Vec<(u8, String)> = Vec::new();
    for &item in items {
        let (slot, drawable) = archived_part(model, item);
        if !wardrobe::is_clothing(slot, drawable) {
            continue;
        }
        let name = crate::garment_names::catalog_label(item.hash).name.map(String::from)
            .or_else(|| crate::garment_names::mesh_label(drawable));
        let Some(name) = name else { continue };
        // Tops and full outfits first, then legs, then the rest.
        let order = match wardrobe::npc_appearance_bits(slot, drawable) {
            0b110 => 0,
            0b010 => 1,
            0b100 => 2,
            _ => 3,
        };
        if !pieces.iter().any(|(_, have)| *have == name) {
            pieces.push((order, name));
        }
    }
    pieces.sort_by_key(|(order, _)| *order);
    pieces.into_iter().map(|(_, name)| name).collect()
}

fn category(model: Model, name: &str) -> usize {
    if name.starts_with("cs_") || model.hash() == 0x9546_0BFD_B390_7738 {
        0
    } else if name.contains("player") || crate::CHARACTERS[..2].iter().any(|(_, m)| *m == model) {
        1
    } else if name.starts_with("a_c_")
        || (name.starts_with("cr") && name.as_bytes().get(3) == Some(&b'_'))
        || openvi_assets::model(model).is_some_and(|m| m.fit == 0x80)
        || crate::catalog_data::PEDS.iter().any(|&(key, kind, _)| key == model.hash() && kind == 0)
    {
        6
    } else if ["polic", "sheriff", "_cop", "swat", "trooper", "deputy", "marshal", "ranger", "dispatch", "_agents", "mutandis"]
        .iter().any(|key| name.contains(key))
    {
        4
    } else if name.starts_with("g_") {
        5
    } else if name.starts_with("a_f_") {
        2
    } else if name.starts_with("a_m_") {
        3
    } else if name.starts_with("s_") {
        7
    } else {
        8
    }
}

impl ModelChanger {
    fn refresh_catalog(&mut self, g: &Game<'_>) {
        let mut models = g.ped_models();
        if models.is_empty() {
            return;
        }
        models.dedup();
        let aliases: BTreeMap<_, _> = ARCHIVE_NAMES.lines()
            .filter_map(|name| Model::from_asset_name(name).map(|model| (model, name))).collect();
        self.entries = models.iter().copied().map(|model| (model, true))
            .chain(aliases.keys().copied().filter(|model| models.binary_search(model).is_err()).map(|model| (model, false)))
            .map(|(model, available)| {
                let asset = aliases.get(&model).copied().or_else(|| openvi_assets::model_name(model)).unwrap_or("");
                let label = if crate::person_name(model).is_some() || asset.is_empty() {
                    person_label(model)
                } else {
                    asset_label(asset)
                };
                Entry { model, asset, label, category: category(model, asset), available }
            }).collect();
        self.entries.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.model.cmp(&b.model)));
    }

    pub fn page(&mut self, g: &Game<'_>) -> Page {
        if self.entries.is_empty() {
            self.refresh_catalog(g);
        }
        let current = g.player().and_then(|p| p.model()).ok().map(person_label).unwrap_or_default();
        let animal_count = self.entries.iter().filter(|e| e.category == ANIMAL_CATEGORY && e.available).count();
        let rows = alloc::vec![
            Row::action("Restore Original Character").detail(current)
                .description("Return to the character you controlled before the first swap."),
            Row::submenu("Character Swap")
                .detail(if crate::character_swap::use_for_model_changer(g) { "Used Here" } else if g.character_swap_on() { "On" } else { "Off" })
                .description("Jason or Lucia plays as any human character (Story, Ambient NPCs, Police, Gangs, Service & Workers) while keeping their moves, phone, money, missions and cutscenes."),
            Row::action("Play As The Nearest Person").description("Copy the closest person's appearance and current outfit using your Model Changer settings."),
            Row::submenu("People Seen"),
            Row::submenu("Inspect Nearest Person"),
            Row::submenu("Nearby NPC Inspector"),
            Row::submenu("Persistent Story Characters").description("Use the model held by a named story record."),
            Row::submenu("Animals").detail(format!("{animal_count}"))
                .description("Play as an animal model."),
        ];
        Page::new(crate::PEOPLE, "Model Changer", rows)
    }

    /// The archive name of a listed model ("" when not known).
    pub fn asset_of(&self, model: Model) -> &'static str {
        self.entries.iter().find(|e| e.model == model).map_or("", |e| e.asset)
    }

    pub fn is_animal(&self, model: Model) -> bool {
        CATEGORIES[category(model, self.asset_of(model))] == "Animals"
    }

    /// The name a person shows under in the lists (never an id when a name is known anywhere).
    pub fn label_of(&self, model: Model) -> String {
        if let Some(e) = self.entries.iter().find(|e| e.model == model && is_named(e)) {
            return e.label.clone();
        }
        named_label(model).unwrap_or_else(|| person_label(model))
    }

    fn swap_entry_fits(entry: &Entry, lead: usize) -> Option<bool> {
        use crate::character_swap as swap;
        if !entry.available || entry.model == swap::lead_model(lead) || entry.category == ANIMAL_CATEGORY {
            return None;
        }
        let build = swap::build_of(entry.model, entry.asset);
        if !matches!(build, Ok(Some(l)) if l == lead) && build.is_ok() {
            return None;
        }
        // Only people with a name: a model the game lists without one would show as an id.
        // Never a child.
        if !is_named(entry) || swap::named_like_child(&entry.label) {
            return None;
        }
        Some(build.is_err())
    }

    /// Character Swap's categorized "plays as" picker for `lead`:
    /// Herself/Himself, All Characters, and each non-empty category (Story Characters, Ambient NPCs,
    /// Police & Law, Gangs, Service & Workers, Mission & Other, Player Models).
    pub fn swap_categories(&mut self, g: &Game<'_>, lead: usize) -> Page {
        use crate::character_swap as swap;
        if self.entries.is_empty() {
            self.refresh_catalog(g);
        }
        self.swap_lead = lead;
        self.swap_category_rows.clear();
        let mut counts = [0usize; SWAP_GROUPS.len()];
        let mut total = 0usize;
        for e in &self.entries {
            if Self::swap_entry_fits(e, lead).is_some() {
                counts[swap_group(e.category)] += 1;
                total += 1;
            }
        }
        let mut rows = alloc::vec![
            Row::action(if lead == swap::LUCIA_LEAD { "Herself" } else { "Himself" })
                .description(format!("{} as {}.", swap::lead_name(lead), if lead == swap::LUCIA_LEAD { "herself" } else { "himself" })),
            Row::submenu("All Characters").detail(format!("{total}"))
                .description(format!("Browse or search every character {} can play as.", swap::lead_name(lead))),
        ];
        self.swap_category_rows.push(None);
        for (grp, &name) in SWAP_GROUPS.iter().enumerate() {
            if counts[grp] > 0 {
                rows.push(
                    Row::submenu(name)
                        .detail(format!("{}", counts[grp]))
                        .description(format!("{} characters {} can play as.", name, swap::lead_name(lead))),
                );
                self.swap_category_rows.push(Some(grp));
            }
        }
        Page::new(swap::CATEGORIES_PAGE, format!("{} Plays As", swap::lead_name(lead)), rows)
    }

    /// Selection on `CATEGORIES_PAGE`: `Ok(None)` for row 0 (Herself/Himself), or `Ok(Some(group))`
    /// where `group` is `None` for All Characters or `Some(grp)` for a specific category.
    pub fn swap_category_selection(&self, row: usize) -> Option<(usize, Option<Option<usize>>)> {
        match row {
            0 => Some((self.swap_lead, None)),
            n => self.swap_category_rows.get(n - 1).map(|&grp| (self.swap_lead, Some(grp))),
        }
    }

    /// Character Swap's "plays as" list for `lead` (all characters or filtered to `group`), A-Z, searchable.
    pub fn swap_list(&mut self, g: &Game<'_>, lead: usize, group: Option<usize>, query: &str) -> Page {
        use crate::character_swap as swap;
        if self.entries.is_empty() {
            self.refresh_catalog(g);
        }
        let query = query.trim().to_ascii_lowercase();
        self.swap_lead = lead;
        self.swap_category = group;
        self.swap_models.clear();
        let mut rows = alloc::vec![Row::action(if lead == swap::LUCIA_LEAD { "Herself" } else { "Himself" })
            .description(format!("{} as {}.", swap::lead_name(lead), if lead == swap::LUCIA_LEAD { "herself" } else { "himself" }))];
        let mut matches: Vec<(Model, String, &'static str, &'static str)> = Vec::new();
        for e in &self.entries {
            let Some(build_unknown) = Self::swap_entry_fits(e, lead) else {
                continue;
            };
            let grp = swap_group(e.category);
            if group.is_some_and(|want| grp != want) {
                continue;
            }
            if !query.is_empty() && !e.label.to_ascii_lowercase().contains(&query) && !e.asset.contains(&query) {
                continue;
            }
            let kind = if build_unknown { "Build Not Known" } else { SWAP_GROUPS[grp] };
            matches.push((e.model, e.label.clone(), e.asset, kind));
        }
        for (model, label, asset, kind) in matches {
            self.swap_models.push(model);
            let row = match self.preset_count(model) {
                n if n >= 2 => Row::submenu(label).detail(format!("{n} Outfits"))
                    .description(format!("Pick one of this person's {n} outfits for {} to play as. {asset}", swap::lead_name(lead))),
                _ => Row::action(label).detail(kind)
                    .description(format!("{} plays as this person. {asset}", swap::lead_name(lead))),
            };
            rows.push(row);
        }
        let title = match group.and_then(|grp| SWAP_GROUPS.get(grp).copied()) {
            Some(name) => format!("{} — {name}", swap::lead_name(lead)),
            None => format!("{} Plays As", swap::lead_name(lead)),
        };
        Page::new(swap::LIST, title, rows).with_search()
    }

    /// Re-filters the currently open `swap_list` (keeping the active lead and category).
    pub fn swap_list_search(&mut self, g: &Game<'_>, query: &str) -> Page {
        let lead = self.swap_lead;
        let group = self.swap_category;
        self.swap_list(g, lead, group, query)
    }

    /// A row of the "plays as" list: its lead, and the model (`None`: the lead themselves).
    pub fn swap_selection(&self, row: usize) -> Option<(usize, Option<Model>)> {
        match row {
            0 => Some((self.swap_lead, None)),
            n => self.swap_models.get(n - 1).map(|&m| (self.swap_lead, Some(m))),
        }
    }

    pub fn open_list(&mut self, category: Option<usize>) -> Page {
        self.category = category;
        self.list_page("")
    }

    pub fn list_page(&mut self, query: &str) -> Page {
        self.list.clear();
        let query = query.trim().to_ascii_lowercase();
        let hex = query.trim_start_matches("0x");
        let model = Model::from_asset_name(&query);
        let listed: Vec<(Model, bool, String, &'static str)> = self.entries.iter().filter(|entry| {
            entry.available
                && self.category.is_none_or(|category| category == entry.category)
                && (query.is_empty() || entry.label.to_ascii_lowercase().contains(&query)
                    || entry.asset.contains(&query) || Some(entry.model) == model
                    || hex.bytes().all(|b| b.is_ascii_hexdigit()) && format!("{:016x}", entry.model.hash()).starts_with(hex))
        }).map(|entry| (entry.model, entry.available, entry.label.clone(), entry.asset)).collect();
        let rows = listed.into_iter().map(|(model, available, label, asset)| {
            self.list.push((model, available));
            if !available {
                return Row::action(label).detail("Unavailable").description("The current game does not offer this model.");
            }
            // Several outfits: a page of them opens (marked like any other page).
            match self.preset_count(model) {
                n if n >= 2 => Row::submenu(label).detail(format!("{n} Outfits"))
                    .description(format!("Pick one of this model's {n} outfits to play as it. {asset}")),
                _ => Row::action(label).description(format!("Play as this model. {asset}")),
            }
        }).collect();
        let title = self.category.and_then(|c| CATEGORIES.get(c).copied()).unwrap_or("Search All Models");
        Page::new(crate::PEOPLE_ALL, title, rows).with_search()
    }

    /// How many preset outfits a model has (worked out once; 0 for Jason and Lucia, whose own
    /// wardrobe is in Clothes & Customization).
    fn preset_count(&mut self, model: Model) -> usize {
        if crate::CHARACTERS[..2].iter().any(|(_, m)| *m == model) {
            return 0;
        }
        self.presets.entry(model.hash()).or_insert_with(|| preset_looks(model)).len()
    }

    /// The page of a model's preset outfits, when the game dresses it in more than one; `None`
    /// (play as it at once) otherwise.
    pub fn outfits_page(&mut self, _g: &Game<'_>, model: Model) -> Option<Page> {
        self.outfit_swap_lead = None;
        if self.preset_count(model) < 2 {
            return None;
        }
        let assets = openvi_assets::model(model)?;
        let presets: Vec<(usize, Vec<String>)> = self.presets.get(&model.hash())?.iter()
            .map(|&look| (look, look_pieces(model, &assets.look(look).collect::<Vec<_>>())))
            .collect();
        self.outfit_model = Some(model);
        self.outfit_looks = presets.iter().map(|(look, _)| *look).collect();
        let mut rows = alloc::vec![Row::action("Game's Pick")
            .description("Play as this model in an outfit the game picks, as it dresses people on the street.")];
        rows.extend(presets.iter().enumerate().map(|(n, (_, pieces))| {
            let label = match pieces.as_slice() {
                [] => format!("Outfit {}", n + 1),
                [one] => one.clone(),
                [one, two, ..] => format!("{one} & {two}"),
            };
            Row::action(label).detail(format!("Outfit {}", n + 1))
                .description(if pieces.is_empty() { String::from("Play as this model in this outfit.") } else { pieces.join(", ") })
        }));
        Some(Page::new(OUTFITS, person_label(model), rows).with_verbatim_text())
    }

    /// Opens a model's preset outfits page targeting Character Swap for `lead`.
    pub fn swap_outfits_page(&mut self, g: &Game<'_>, lead: usize, model: Model) -> Option<Page> {
        let page = self.outfits_page(g, model)?;
        self.outfit_swap_lead = Some(lead);
        Some(page)
    }

    /// What Character Swap would put on for `row` of the outfits page: the lead, the model and its
    /// look.
    pub fn swap_outfit_at(&self, row: usize) -> Option<(usize, Model, usize)> {
        let look = row.checked_sub(1).map_or(Some(0), |n| self.outfit_looks.get(n).copied())?;
        Some((self.outfit_swap_lead?, self.outfit_model?, look))
    }

    /// Plays as the outfits page's model in the chosen preset (row 0: the game's pick).
    pub fn play_outfit(&self, g: &Game<'_>, row: usize, state: looks::EditState) -> Result<()> {
        let model = self.outfit_model.ok_or(Error::NotFound)?;
        let look = match row.checked_sub(1) {
            None => 0,
            Some(n) => *self.outfit_looks.get(n).ok_or(Error::NotFound)?,
        };
        let saved = match row.checked_sub(1) {
            None => Vec::new(),
            Some(_) => openvi_assets::model(model).ok_or(Error::NotFound)?.look(look).collect(),
        };
        let label = self.label_of(model);
        if let Some(lead) = self.outfit_swap_lead {
            return crate::character_swap::wear_look(g, lead, model, look, &label, &saved, state);
        }
        let name = if row == 0 { label } else { format!("{label} (Outfit {row})") };
        self.load(g, model, name, saved, true, state)
    }

    pub fn selection(&self, row: usize) -> Result<Model> {
        match self.list.get(row) {
            Some(&(model, true)) => Ok(model),
            Some(&(_, false)) => Err(Error::Refused("this model is unavailable in the current game")),
            None => Err(Error::NotFound),
        }
    }

    pub fn cleanup(&self) -> impl Fn(&Game<'_>) + 'static {
        let staged = self.staged.clone();
        move |g| {
            if let Some(ped) = staged.take().and_then(|handle| g.ped_from_handle(handle)) {
                let _ = ped.entity().delete();
            }
        }
    }

    pub fn play_persistent(&self, g: &Game<'_>, row: usize, state: looks::EditState) -> Result<()> {
        let &(name, hash) = STORY.get(row).ok_or(Error::NotFound)?;
        if let Some(ped) = g.story_ped(hash, true) {
            return self.load(g, ped.model()?, String::from(name), Vec::new(), true, state);
        }
        looks::begin(&state)?;
        let staged = self.staged.clone();
        g.when(4_000, move |g| g.story_ped(hash, false).is_some(), move |g, _| {
            let Some(model) = g.story_ped(hash, false).and_then(|p| p.model().ok()) else {
                looks::finish(g, &state, &format!("{name} is unavailable at this point in the story"));
                return Ok(());
            };
            let mut status = state.get();
            status.pending = false;
            state.set(status);
            ModelChanger { staged, ..Self::default() }.load(g, model, String::from(name), Vec::new(), true, state)
        });
        Ok(())
    }

    pub fn load(
        &self, g: &Game<'_>, model: Model, name: String, saved: Vec<Item>, play: bool, state: looks::EditState,
    ) -> Result<()> {
        let me = g.player()?;
        let current = me.handle()?;
        if play && saved.is_empty() && !state.get().pending {
            if g.original_player_model() == Some(model) {
                return g.restore_player_model();
            }
            if me.model()? == model {
                say(g, "This model is already active");
                return Ok(());
            }
        }
        let at = if play { me.position()? + Vec3::new(0.0, 0.0, 0.5) } else { me.ahead(3.0)? };
        let heading = me.heading()?;
        looks::begin(&state)?;
        say(g, &format!("Loading {name}…"));
        let staged = self.staged.clone();
        let loading = state.clone();
        let result = spawn_dressed(g, model, at, heading, move |g, result| {
            let handle = match result {
                Ok(handle) => handle,
                Err(error) => {
                    looks::finish(g, &loading, &format!("Couldn't load {name} ({error})"));
                    return Ok(());
                }
            };
            let Some(ped) = g.ped_from_handle(handle) else {
                looks::finish(g, &loading, &format!("{name} disappeared during creation"));
                return Ok(());
            };
            let owner = play.then_some(current);
            if saved.is_empty() {
                finish(g, &loading, &name, handle, owner, Ok(()));
                return Ok(());
            }
            staged.set(Some(handle));
            let _ = ped.entity().set_visible(false);
            let _ = ped.entity().freeze(true);
            let defaults = ped.worn_items(g).unwrap_or_default();
            let wanted = with_default_body(g, model, saved, &defaults);
            // Pieces of other people's come from their wardrobes; what isn't in by `late` is left out
            // rather than the whole look.
            let donors = looks::hold_donors_of(g, &wanted);
            let late = g.now_ms() + 6_000;
            let deadline = late + 2_000;
            g.every(50, move |g| {
                let Some(ped) = g.ped_from_handle(handle) else {
                    staged.set(None);
                    looks::finish(g, &loading, &format!("{name} disappeared while loading the saved look"));
                    return Ok(Flow::Stop);
                };
                if g.now_ms() >= deadline {
                    staged.set(None);
                    finish(g, &loading, &name, handle, owner, Err(Error::Refused("the saved outfit assets could not be restored")));
                    return Ok(Flow::Stop);
                }
                let is_late = g.now_ms() >= late;
                if !is_late && !looks::donors_ready(&donors) {
                    return Ok(Flow::Continue);
                }
                let Ok(outfit) = Outfit::new(g) else { return Ok(Flow::Continue) };
                let missing: Vec<Item> = wanted.iter().copied().filter(|&item| !looks::add_item(g, outfit, item)).collect();
                if !missing.is_empty() {
                    if !is_late || missing.len() == wanted.len() {
                        outfit.release(g);
                        return Ok(Flow::Continue);
                    }
                    for item in &missing {
                        zrox::log!("saved look: {} ({:08x}:{:08x}) didn't load", crate::item_label(item.hash), item.hash, item.variant);
                    }
                }
                let keys: Vec<_> = wanted.iter().copied()
                    .filter(|item| !missing.contains(item) && !crate::wardrobe_piece::is_non_readback_overlay(item.hash))
                    .map(ward_item_key).collect();
                let (staged, loading, name) = (staged.clone(), loading.clone(), name.clone());
                let callback_state = loading.clone();
                let callback_name = name.clone();
                let callback_stage = staged.clone();
                if let Err(error) = outfit.apply_owned(g, &ped, move |have| {
                    keys.iter().all(|key| have.iter().any(|&item| ward_item_key(item) == *key))
                }, move |g, result| {
                    if result.is_err() {
                        callback_stage.set(None);
                        finish(g, &callback_state, &callback_name, handle, owner, result);
                        return Ok(());
                    }
                    // Look state can update before new drawables finish building.
                    let settle = g.now_ms() + 200;
                    g.when(4_000, move |g| g.now_ms() >= settle
                        && g.ped_from_handle(handle).is_none_or(|p| p.ready_to_render().unwrap_or(false)),
                        move |g, ready| {
                            callback_stage.set(None);
                            let result = if ready { Ok(()) } else { Err(Error::Refused("the saved look did not finish rendering")) };
                            finish(g, &callback_state, &callback_name, handle, owner, result);
                            Ok(())
                        });
                    Ok(())
                }) {
                    staged.set(None);
                    finish(g, &loading, &name, handle, owner, Err(error));
                }
                Ok(Flow::Stop)
            });
            Ok(())
        });
        if let Err(error) = result {
            looks::finish(g, &state, &format!("Couldn't start character creation ({error})"));
        }
        Ok(())
    }
}

/// If the current scene has no script that can run the async factory, use a complete outfit
/// from this exact model. Never take control of a bare synchronous spawn.
pub fn spawn_dressed(
    g: &Game<'_>, model: Model, at: Vec3, heading: f32,
    done: impl FnOnce(&Game<'_>, Result<ScriptHandle>) -> Result<()> + 'static,
) -> Result<()> {
    g.spawn_ped_async(model, at, heading, move |g, result| {
        if !matches!(result, Err(Error::Refused("no running game script can create a ped yet"))) {
            return done(g, result);
        }
        let is_complete = |items: &[Item]| {
            items.iter().fold(0, |parts, &item| {
                let (slot, mesh) = wardrobe::part(g, model, item);
                parts | wardrobe::npc_appearance_bits(slot, mesh)
            }) == wardrobe::DRESSED_NPC
        };
        let donor = g.peds_near(at, 60.0).into_iter()
            .filter(|p| p.model().ok() == Some(model))
            .filter_map(|p| p.worn_items(g).ok())
            .find(|items| is_complete(items));
        let recipe = donor.or_else(|| {
            let assets = openvi_assets::model(model)?;
            (0..assets.outfits as usize).map(|i| assets.look(i).collect::<Vec<_>>())
                .find(|items| is_complete(items))
        });
        let Some(recipe) = recipe else {
            return done(g, Err(Error::Refused("this scene cannot create the ped and no complete outfit is available for this model")));
        };
        if let Err(error) = g.request_model(model) {
            return done(g, Err(error));
        }
        g.when(6_000, move |g| g.is_model_loaded(model).unwrap_or(false), move |g, loaded| {
            let result = if loaded { g.spawn_ped(model, at, heading) } else { Err(Error::ModelNotLoaded) };
            g.release_model(model);
            let ped = match result {
                Ok(ped) => ped,
                Err(error) => return done(g, Err(error)),
            };
            let setup = (|| {
                let handle = ped.handle()?;
                ped.entity().set_visible(false)?;
                ped.entity().freeze(true)?;
                let outfit = Outfit::new(g)?;
                if !recipe.iter().all(|&item| looks::add_item(g, outfit, item)) {
                    outfit.release(g);
                    return Err(Error::Refused("the model's outfit assets could not be assembled"));
                }
                Ok((handle, outfit))
            })();
            let (handle, outfit) = match setup {
                Ok(pair) => pair,
                Err(error) => {
                    let _ = ped.entity().delete();
                    return done(g, Err(error));
                }
            };
            let done = Rc::new(Cell::new(Some(done)));
            let callback = done.clone();
            let wanted: Vec<_> = recipe.into_iter().map(ward_item_key).collect();
            if let Err(error) = outfit.apply_owned(g, &ped, move |have| {
                wanted.iter().all(|key| have.iter().any(|&i| ward_item_key(i) == *key))
            }, move |g, result| {
                let Some(done) = callback.take() else { return Ok(()) };
                if let Err(error) = result {
                    if let Some(ped) = g.ped_from_handle(handle) {
                        let _ = ped.entity().delete();
                    }
                    return done(g, Err(error));
                }
                let settle = g.now_ms() + 200;
                g.when(5_000, move |g| g.now_ms() >= settle
                    && g.ped_from_handle(handle).is_none_or(|p| p.ready_to_render().unwrap_or(false)),
                    move |g, ready| {
                        let Some(ped) = g.ped_from_handle(handle) else { return done(g, Err(Error::EntityGone)) };
                        if !ready {
                            let _ = ped.entity().delete();
                            return done(g, Err(Error::Refused("the model's outfit did not finish rendering")));
                        }
                        let _ = ped.entity().reset_alpha();
                        let _ = ped.entity().set_visible(true);
                        let _ = ped.entity().freeze(false);
                        done(g, Ok(handle))
                    });
                Ok(())
            }) {
                let _ = ped.entity().delete();
                if let Some(done) = done.take() {
                    return done(g, Err(error));
                }
            }
            Ok(())
        });
        Ok(())
    })
}

/// Whether an entry has a name (a known person, or an archive name to make one from).
fn is_named(e: &Entry) -> bool {
    crate::person_name(e.model).is_some() || !e.asset.is_empty()
}

/// A person's name from the tables or their archive name, if either knows them.
pub fn named_label(model: Model) -> Option<String> {
    if let Some(n) = crate::person_name(model) {
        return Some(n);
    }
    ARCHIVE_NAMES
        .lines()
        .find(|name| Model::from_asset_name(name) == Some(model))
        .map(asset_label)
}

fn asset_label(asset: &str) -> String {
    let mut label = String::new();
    for word in asset.strip_prefix("cs_").unwrap_or(asset).split('_').filter(|word| !word.is_empty()) {
        if !label.is_empty() {
            label.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            label.push(first.to_ascii_uppercase());
        }
        label.push_str(chars.as_str());
    }
    label
}

fn with_default_body(g: &Game<'_>, model: Model, mut saved: Vec<Item>, defaults: &[Item]) -> Vec<Item> {
    let region = |item| {
        let (slot, drawable) = wardrobe::part(g, model, item);
        wardrobe::core_region(slot, drawable)
    };
    let covered: Vec<_> = saved.iter().copied().filter_map(region).collect();
    saved.extend(defaults.iter().copied().filter(|&item| region(item).is_some_and(|r| !covered.contains(&r))));
    saved
}

fn finish(g: &Game<'_>, state: &looks::EditState, name: &str, handle: ScriptHandle, owner: Option<ScriptHandle>, result: Result<()>) {
    let ped = g.ped_from_handle(handle);
    let result = result.and_then(|()| {
        let ped = ped.as_ref().ok_or(Error::EntityGone)?;
        if let Some(owner) = owner {
            // What the story character has equipped, read while it is still the player.
            crate::carry::record(g);
            g.adopt_player_model(owner, ped)
        } else {
            ped.entity().set_visible(true)?;
            ped.entity().freeze(false)
        }
    });
    match result {
        Ok(()) => looks::finish(g, state, &if owner.is_some() { format!("Now Playing As {name}") } else { format!("Spawned {name}") }),
        Err(error) => {
            if let Some(ped) = ped {
                let _ = ped.entity().delete();
            }
            looks::finish(g, state, &format!("Couldn't load {name} ({error})"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_with_several_complete_outfits_are_found() {
        let models = openvi_assets::all_models();
        let several: Vec<_> = models.iter().filter(|&&m| preset_looks(m).len() >= 2).collect();
        assert!(several.len() > 100);
        for &&model in several.iter().take(5) {
            let assets = openvi_assets::model(model).unwrap();
            let look: Vec<_> = assets.look(preset_looks(model)[0]).collect();
            assert!(!look_pieces(model, &look).is_empty(), "a preset names its clothes");
        }
    }

    #[test]
    fn mandy_is_a_story_model_with_the_game_key() {
        assert!(ARCHIVE_NAMES.lines().any(|name| name == "cs_mandy"));
        let model = Model::from_asset_name("cs_mandy").unwrap();
        assert_eq!(model.hash(), 0x9546_0BFD_B390_7738);
        assert_eq!(category(model, "cs_mandy"), 0);
        assert_eq!(asset_label("cs_mandy"), "Mandy");
    }
}
