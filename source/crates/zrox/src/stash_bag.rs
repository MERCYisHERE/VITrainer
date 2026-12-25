//! Duffel / Stash Bag customization SDK wrapper.

pub use zrox_rt::stash_bag::{
    clear_preview, fallback_for, hash_matches, kit_catalog_contains, take_swap_status, CuratedBag,
    SwapStatus, CURATED_BAGS, STASH_BAG_MODELS,
};

use crate::{Ped, Result};

/// Sets the ped's default stash/duffel bag appearance (`0` = character default), trying
/// `fallback_hash` automatically if `primary_hash` is rejected.
pub fn set_ped_style(ped: &Ped<'_>, primary_hash: u32, fallback_hash: u32) -> Result<bool> {
    let handle = ped.handle()?;
    Ok(zrox_rt::stash_bag::set_ped_style_with_fallback(handle, primary_hash, fallback_hash))
}

/// If the ped is carrying a real stash/duffel bag (not a temporary preview), returns `(handle, item_hash)`.
pub fn carried_real_bag(ped: &Ped<'_>) -> Result<Option<(zrox_rt::command::Handle, u32)>> {
    let handle = ped.handle()?;
    Ok(zrox_rt::stash_bag::carried_real_bag(handle))
}

/// Swaps the ped's currently carried real stash/duffel bag to a new color/texture while preserving
/// all stored loot items and cash.
pub fn request_live_swap(
    ped: &Ped<'_>,
    old_bag: zrox_rt::command::Handle,
    primary_hash: u32,
    fallback_hash: u32,
    now_ms: u64,
) -> Result<bool> {
    let handle = ped.handle()?;
    Ok(zrox_rt::stash_bag::request_live_swap(
        handle,
        old_bag,
        primary_hash,
        fallback_hash,
        now_ms,
    ))
}

/// Advances the temporary preview & live-swap state machines.
pub fn tick(ped: &Ped<'_>, wanted_preview: Option<(u32, u32)>, now_ms: u64) {
    if let Ok(handle) = ped.handle() {
        zrox_rt::stash_bag::tick(handle, wanted_preview, now_ms);
    } else {
        zrox_rt::stash_bag::clear_preview();
    }
}
