//! Undress (dedicated CLOTHES tab in the loadout wheel) and the Safehouse Wardrobe
//! `"Mandy and Vicki"` mix-and-match tab.
//!
//! Character Swap is intentionally omitted here because VITrainer provides its own
//! Character Swap; `swap` is a minimal read-only pack-streaming & ped-identification
//! helper so Undress and Mandy & Vicki Wardrobe work seamlessly alongside VITrainer.

pub mod swap;
mod gear_back;
pub mod undress;
pub mod undress_log;
pub mod wardrobe;

/// Installs the streaming helper, Undress, and Mandy & Vicki Wardrobe Tab hooks.
pub fn install(base: usize) {
    swap::install(base);
    undress::install(base);
    wardrobe::install(base);
}
