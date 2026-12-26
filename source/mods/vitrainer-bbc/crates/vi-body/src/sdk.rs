//! Direct bridge to VITrainer's embedded `bbc-host` for `vi-body`.

pub type CValuesPush = bbc_mods::switches::CValuesPush;
pub type CValuesFn = bbc_mods::switches::CValuesFn;

pub fn init() -> bool {
    true
}

pub fn has_mod_settings_sdk() -> bool {
    true
}

#[allow(dead_code)]
pub fn set_dynamic_label(hash: u32, text: &str) {
    bbc_mods::pause_entries::set_dynamic_label(hash, Some(text));
}

pub fn register_switch(
    group: &'static str,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    get: extern "C" fn() -> bool,
    set: extern "C" fn(bool),
) {
    bbc_mods::switches::register_c_switch(group, key, label, help, get, set);
}

pub fn register_choice(
    group: &'static str,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    values: CValuesFn,
    get: extern "C" fn() -> usize,
    set: extern "C" fn(usize),
) {
    bbc_mods::switches::register_c_choice(group, key, label, help, values, get, set);
}

pub fn host_log(msg: &str) {
    tracing::info!("{msg}");
}

pub(crate) fn wardrobe_naked(commit: bool) -> u32 {
    undress_wardrobe::wardrobe::bbc_wardrobe_naked_v1(commit as u32)
}

pub(crate) fn preview_pins(current: &[crate::wardrobe_naked::WornPiece]) -> Vec<crate::wardrobe_naked::Step> {
    let plan = undress_wardrobe::wardrobe::preview::bbc_wardrobe_preview_v1;
    let input: Vec<_> = current.iter().map(|w| [w.item, w.variant, w.slot]).collect();
    let mut out = [[0u32; 3]; 128];
    let n = unsafe { plan(input.as_ptr(), input.len(), out.as_mut_ptr(), out.len()) };
    let Some(valid) = out.get(..n) else { return Vec::new() };
    valid.iter().map(|&[item, variant, add]| crate::wardrobe_naked::Step { item, variant, add: add == 1 }).collect()
}

pub(crate) mod language {
    use std::borrow::Cow;
    #[allow(dead_code)]
    pub fn mode() -> u8 { 0 }
    #[allow(dead_code)]
    pub fn tr(text: &str) -> Cow<'_, str> { Cow::Borrowed(text) }
}
