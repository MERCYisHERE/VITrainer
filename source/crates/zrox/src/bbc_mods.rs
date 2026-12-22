//! Control bridge for VITrainer's embedded BBC Mods (`vitrainer-bbc.asi`).

use alloc::string::String;
use alloc::vec::Vec;

pub fn is_overridden() -> bool {
    zrox_rt::bbc_mods_bridge::is_overridden()
}

pub fn is_plugin_loaded() -> bool {
    zrox_rt::bbc_mods_bridge::is_plugin_loaded()
}

pub fn is_ready() -> bool {
    zrox_rt::bbc_mods_bridge::is_ready()
}

pub fn get_switch(key: &str) -> Option<bool> {
    zrox_rt::bbc_mods_bridge::get_switch(key)
}

pub fn set_switch(key: &str, value: bool) -> bool {
    zrox_rt::bbc_mods_bridge::set_switch(key, value)
}

pub fn get_choice(key: &str) -> Option<usize> {
    zrox_rt::bbc_mods_bridge::get_choice(key)
}

pub fn set_choice(key: &str, index: usize) -> bool {
    zrox_rt::bbc_mods_bridge::set_choice(key, index)
}

pub fn choice_count(key: &str) -> usize {
    zrox_rt::bbc_mods_bridge::choice_count(key)
}

pub fn choice_label(key: &str, index: usize) -> Option<String> {
    zrox_rt::bbc_mods_bridge::choice_label(key, index)
}

pub fn choice_labels(key: &str) -> Vec<String> {
    zrox_rt::bbc_mods_bridge::choice_labels(key)
}

pub fn reset_karma_now() -> Option<i32> {
    zrox_rt::bbc_mods_bridge::reset_karma_now()
}

pub fn clear_naked_guard() {
    zrox_rt::bbc_mods_bridge::clear_naked_guard()
}

pub fn allow_content_tag(hash: u32, variant: u32) {
    zrox_rt::bbc_mods_bridge::allow_content_tag(hash, variant)
}

pub use zrox_rt::bbc_mods_bridge::Entry;

/// Every row of a settings group in `vitrainer-bbc.asi`, in registration order.
pub fn entries(group: &str) -> Vec<Entry> {
    zrox_rt::bbc_mods_bridge::entries(group)
}

pub fn optional_enabled(row: usize) -> bool {
    zrox_rt::bbc_mods_bridge::optional_enabled(row)
}
