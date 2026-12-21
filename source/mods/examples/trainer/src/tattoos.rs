use alloc::{format, vec, vec::Vec};
use zrox::appearance::Item;
use zrox::menu::{Event, Menu, Page, Row};
use zrox::{Game, Result};

use crate::{catalog_data as data, looks, say, wardrobe};

pub const STUDIO: u32 = 136;
pub const AREA: u32 = 137;

pub fn display_name(hash: u32, fallback: &'static str) -> &'static str {
    if let Some(m) = crate::modmee_catalog::find(hash) {
        if !m.name.is_empty() {
            return m.name;
        }
    }
    let label = crate::garment_names::catalog_label(hash);
    label.name.or(label.style).unwrap_or(fallback)
}

pub fn page() -> Page {
    let mut rows = vec![Row::action("Remove All Tattoos")];
    rows.extend(data::ZONES.iter().enumerate().map(|(zone, name)| {
        Row::submenu(*name).detail(format!("{}", data::TATTOOS.iter().filter(|item| item.2 as usize == zone).count()))
    }));
    Page::new(STUDIO, "Tattoo Studio", rows)
}

fn worn(g: &Game<'_>, area: Option<usize>) -> Result<Vec<Item>> {
    let ped = g.player()?;
    let model = ped.model()?;
    Ok(ped.worn_items(g)?.into_iter().filter(|&item| {
        if let Some(known) = data::TATTOOS.iter().find(|entry| entry.0 == item.hash) {
            return area.is_none_or(|area| known.2 as usize == area);
        }
        let (slot, mesh) = wardrobe::part(g, model, item);
        if let Some(area) = area {
            data::TATTOOS.iter().any(|entry| entry.1 == slot && entry.2 as usize == area)
        } else {
            wardrobe::is_tattoo(slot, mesh)
        }
    }).collect())
}

fn remove(g: &Game<'_>, area: Option<usize>, state: &looks::EditState) -> Result<()> {
    let items = worn(g, area)?;
    if items.is_empty() {
        say(g, "No tattoos equipped in this area");
        return Ok(());
    }
    looks::remove(g, items, state.clone())
}

#[derive(Default)]
pub struct Studio {
    area: usize,
    indexed: Option<(usize, alloc::string::String)>,
    listed: Vec<usize>,
    /// What was worn before the try-on, so rows tell kept tattoos from tried-on ones.
    committed: Option<Vec<Item>>,
}

impl Studio {
    /// Marks the look kept before a try-on.
    pub fn set_committed(&mut self, committed: Option<Vec<Item>>) {
        self.committed = committed;
    }

    pub fn item_at(&self, row: usize) -> Option<Item> {
        let &i = self.listed.get(row.checked_sub(1)?)?;
        Some(Item { hash: data::TATTOOS[i].0, variant: 0 })
    }

    fn rows(&mut self, g: &Game<'_>, query: &str) -> Vec<Row> {
        let query = query.trim().to_ascii_lowercase();
        let worn_now = worn(g, Some(self.area)).unwrap_or_default();
        let worn: Vec<Item> = match &self.committed {
            Some(kept) => kept.iter().copied().filter(|k| data::TATTOOS.iter().any(|t| t.0 == k.hash && t.2 as usize == self.area)).collect(),
            None => worn_now.clone(),
        };
        if !self.indexed.as_ref().is_some_and(|(area, text)| *area == self.area && *text == query) {
            self.listed = data::TATTOOS.iter().enumerate()
                .filter(|(_, entry)| entry.2 as usize == self.area &&
                    display_name(entry.0, entry.4).to_ascii_lowercase().contains(&query))
                .map(|(index, _)| index)
                .collect();
            self.listed.sort_by(|&a, &b| {
                let name = |i: usize| display_name(data::TATTOOS[i].0, data::TATTOOS[i].4);
                crate::garage::natural_cmp(name(a), name(b)).then(data::TATTOOS[a].0.cmp(&data::TATTOOS[b].0))
            });
            self.indexed = Some((self.area, query));
        }
        let zone = data::ZONES[self.area];
        let mut rows = vec![Row::action(format!("Remove Tattoos From {zone}"))
            .description("Takes off every tattoo in this area when selected.")];
        rows.extend(self.listed.iter().map(|&i| {
            let item = &data::TATTOOS[i];
            let equipped = worn.iter().any(|w| w.hash == item.0);
            let trying = !equipped && worn_now.iter().any(|w| w.hash == item.0);
            let label = crate::garment_names::catalog_label(item.0);
            let finish = crate::modmee_catalog::find(item.0)
                .and_then(|m| m.variant)
                .or_else(|| label.name.and(label.style));
            let state = if equipped { "Applied" } else if trying { "Trying On" } else { "Not Applied" };
            Row::action(display_name(item.0, item.4))
                .detail(finish.map_or_else(|| alloc::string::String::from(state), |finish| format!("{finish} · {state}")))
                .description("Highlight to preview. A or Enter applies or removes this tattoo.")
        }));
        rows
    }

    pub fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: &Event, state: &looks::EditState) -> Result<bool> {
        match *event {
            Event::Selected { page: STUDIO, row: 0 } => remove(g, None, state)?,
            Event::Selected { page: STUDIO, row } => {
                if let Some(&zone) = data::ZONES.get(row - 1) {
                    self.area = row - 1;
                    let rows = self.rows(g, "");
                    menu.push(Page::new(AREA, zone, rows).with_search().with_verbatim_text());
                }
            }
            Event::Search { page: AREA, ref text } => {
                let rows = self.rows(g, text);
                if let Some(page) = menu.page_mut() {
                    page.set_rows(rows);
                }
            }
            // Kept by the trainer's try-on, which knows what was worn before the preview.
            Event::Selected { page: AREA, .. } => return Ok(false),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// What trying on (or, with `choosing`, keeping) an area row does, against what was worn
    /// before the preview: a tattoo you don't have is put on, one you have is taken off when
    /// chosen, and the first row takes off the area's tattoos.
    pub fn try_on_action(&self, g: &Game<'_>, row: usize, committed: &[Item], choosing: bool) -> crate::dressing::Action {
        use crate::dressing::Action;
        if row == 0 {
            let worn = worn(g, Some(self.area)).unwrap_or_default();
            let kept: Vec<Item> = committed.iter().copied().filter(|i| {
                !worn.iter().any(|w| w.hash == i.hash) &&
                    !data::TATTOOS.iter().any(|t| t.0 == i.hash && t.2 as usize == self.area)
            }).collect();
            return if kept.len() == committed.len() { Action::Nothing } else { Action::Set(kept) };
        }
        let Some(&i) = self.listed.get(row - 1) else { return Action::Nothing };
        let hash = data::TATTOOS[i].0;
        if committed.iter().any(|w| w.hash == hash) {
            if !choosing {
                return Action::Nothing;
            }
            return Action::Set(committed.iter().copied().filter(|w| w.hash != hash).collect());
        }
        let mut look = committed.to_vec();
        look.push(Item { hash, variant: 0 });
        Action::Set(look)
    }

    pub fn try_on_label(&self, row: usize, committed: &[Item]) -> alloc::string::String {
        if row == 0 {
            return format!("Removed tattoos from {}", data::ZONES[self.area]);
        }
        let Some(&i) = self.listed.get(row - 1) else { return "Tattoo".into() };
        let (hash, _, _, _, fallback) = data::TATTOOS[i];
        let name = display_name(hash, fallback);
        if committed.iter().any(|w| w.hash == hash) { format!("Removed {name}") } else { format!("Added {name}") }
    }

    /// Whether the showcase camera should frame the body for this page.
    pub fn showcase(&self, page: u32) -> bool {
        page == STUDIO || page == AREA
    }

    pub fn refresh(&mut self, g: &Game<'_>, menu: &mut Menu) {
        if let Some(page) = menu.open_page_mut(AREA) {
            let query = page.search.clone().unwrap_or_default();
            page.set_rows(self.rows(g, &query));
        }
    }
}
