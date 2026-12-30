//! Character Swap: Lucia or Jason plays as another character while staying themselves to the
//! game (their moves, phone, money, missions and cutscenes). The lead wears the character's face,
//! body, hair and outfits. See `zrox_rt::character_swap` (ported from the Protagonist Swap mod,
//! by way of bbc-mods).
//!
//! ```ignore
//! g.character_swap_install()?;
//! g.set_swap_character(zrox::character_swap::LUCIA, mandy.hash(), "Mandy", body);
//! g.set_character_swap(true);
//! ```

pub use zrox_rt::character_swap::{ReadyMadePoll, State, JASON, JASON_KEY, LEADS, LUCIA, LUCIA_BODY, LUCIA_KEY, MANDY_VICKI_BODY};

pub use zrox_rt::lead_look::Wears;

use alloc::vec::Vec;

use crate::Game;

impl Game<'_> {
    /// Puts Character Swap's hooks in the game (once). `Err(Unsupported)` when the places it hooks
    /// aren't this build's code: another mod (bbc-mods' own Character Swap, say) hooked them.
    pub fn character_swap_install(&self) -> crate::Result<()> {
        zrox_rt::character_swap::install().map_err(|e| {
            crate::log!("character swap: the hooks were not placed: {e}");
            crate::Error::Unsupported("the game's dressing code is already hooked by another mod, or isn't this build's")
        })
    }

    pub fn character_swap_installed(&self) -> bool {
        zrox_rt::character_swap::installed()
    }

    /// Removes Character Swap's hooks from the game so another mod (e.g. BBC Character Swap) can own them.
    pub fn character_swap_uninstall(&self) {
        zrox_rt::character_swap::uninstall();
    }

    /// On or off; off, both leads are as the game has them.
    pub fn set_character_swap(&self, on: bool) {
        zrox_rt::character_swap::set_enabled(on);
    }

    pub fn character_swap_on(&self) -> bool {
        zrox_rt::character_swap::enabled()
    }

    /// The character `lead` ([`LUCIA`] or [`JASON`]) plays as: a model key (0: themselves), its name
    /// and its own body pieces (the pieces in every one of its looks; may be empty).
    pub fn set_swap_character(&self, lead: usize, key: u64, name: &str, body: Vec<u32>) {
        zrox_rt::character_swap::set_character(lead, key, name, body);
    }

    /// Which of the character's looks `lead` wears, from 0.
    pub fn set_swap_look(&self, lead: usize, look: usize) {
        zrox_rt::character_swap::set_look(lead, look);
    }

    /// "Swap places": the character a lead plays as shows as that lead wherever the game has them.
    pub fn set_swap_places(&self, on: bool) {
        zrox_rt::character_swap::set_swap_places(on);
    }

    /// Whether `lead` has ever played as someone else (kept between runs: only then is their own
    /// look given back when they are themselves again).
    pub fn set_swap_swapped(&self, lead: usize, yes: bool) {
        zrox_rt::character_swap::set_swapped(lead, yes);
    }

    pub fn swap_swapped(&self, lead: usize) -> bool {
        zrox_rt::character_swap::swapped(lead)
    }

    /// The own body pieces of every character `lead` wore before (for the way back).
    pub fn set_swap_worn_before(&self, lead: usize, pieces: Vec<u32>) {
        zrox_rt::character_swap::set_worn_before(lead, pieces);
    }

    /// How it stands with the character `lead` is to wear, and how many looks it has (0: not
    /// known yet).
    pub fn swap_status(&self, lead: usize) -> (State, usize) {
        zrox_rt::character_swap::status(lead)
    }

    /// True while a lead has switched back to themselves but `take_off()` has not yet completed.
    pub fn character_swap_pending_revert(&self) -> bool {
        zrox_rt::character_swap::pending_revert()
    }

    /// What `lead` wears as themselves (item hashes): the game's outfits made from it are theirs.
    pub fn set_swap_own_look(&self, lead: usize, pieces: Vec<u32>) {
        zrox_rt::character_swap::set_own_look(lead, pieces);
    }

    /// Has the game dress `lead`, playing as `who` (0: as themselves), in this look wherever it would
    /// put another outfit on them itself. `id`: [`crate::appearance::Outfit::id`] of an outfit that
    /// stays streamed in until another look is kept or this one is forgotten.
    pub fn keep_lead_look(&self, lead: usize, who: u64, id: [u32; 3], items: &[crate::appearance::Item]) {
        zrox_rt::character_swap::keep_look(lead, who, id, items.iter().map(|i| (i.hash, i.variant)).collect());
    }

    pub fn forget_lead_look(&self, lead: usize, who: u64) {
        zrox_rt::character_swap::forget_look(lead, who);
    }

    /// What `ped`, one of the leads, was last dressed in.
    pub fn lead_wears(&self, lead: usize, ped: &crate::Ped<'_>) -> Wears {
        zrox_rt::character_swap::lead_wears(lead, ped.entity().address())
    }

    /// `ped`, one of the leads, shows their own look.
    pub fn lead_wears_own_look(&self, lead: usize, ped: &crate::Ped<'_>) {
        zrox_rt::character_swap::wears_own_look(lead, ped.entity().address());
    }

    /// The game's own outfit for `lead`, as it asked for it while the other lead was played.
    pub fn game_outfit_of(&self, lead: usize) -> Vec<crate::appearance::Item> {
        zrox_rt::character_swap::game_outfit_of(lead).into_iter().map(|(hash, variant)| crate::appearance::Item { hash, variant }).collect()
    }

    /// Whether the loadout wheel was up in the last few seconds.
    pub fn wheel_lately(&self) -> bool {
        zrox_rt::character_swap::wheel_lately()
    }

    /// Whether the lead who isn't played keeps their hat, glasses, mask and vest as they are when
    /// the player's change (the game has them copy it).
    pub fn set_own_gear(&self, on: bool) {
        zrox_rt::character_swap::set_own_gear(on);
    }

    pub fn own_gear(&self) -> bool {
        zrox_rt::character_swap::own_gear()
    }

    /// Temporarily bypasses the way-back hook for `lead` while restoring their own saved outfit.
    pub fn set_swap_bypass_way_back(&self, lead: usize, on: bool) {
        zrox_rt::character_swap::set_bypass_way_back(lead, on);
    }

    /// When `on`, the next `CHARACTER_FRAME_CALL` transition loads `lead`'s chosen character
    /// files without queuing a default-look dress call (used when applying a custom saved outfit).
    pub fn set_swap_skip_next_dress(&self, lead: usize, on: bool) {
        zrox_rt::character_swap::set_skip_next_dress(lead, on);
    }

    /// Updates the core body piece list for `lead`'s active swapped character without re-dressing.
    pub fn update_swap_body(&self, lead: usize, body: Vec<u32>) {
        zrox_rt::character_swap::update_body(lead, body);
    }

    /// Component hashes of the look `lead` currently wears as composed by the game.
    pub fn swap_wearing_pieces(&self, lead: usize) -> Vec<u32> {
        zrox_rt::character_swap::wearing_pieces(lead)
    }

    /// True while `lead`'s newly chosen swapped character/look has not yet been applied on
    /// `CHARACTER_FRAME_CALL`.
    pub fn character_swap_pending_apply(&self, lead: usize) -> bool {
        zrox_rt::character_swap::pending_apply(lead)
    }

    /// Loads the files of a look the player is about to choose, `(lead, character, look)`, so that
    /// it shows at once; `None` lets go of them.
    pub fn character_swap_ahead(&self, choice: Option<(usize, u64, usize)>) {
        zrox_rt::character_swap::load_ahead(choice);
    }

    /// Acts on a new choice of character, look or on/off now, not at the game's next removal of
    /// peds. Call it at each update.
    pub fn character_swap_sync(&self) {
        zrox_rt::character_swap::sync_from_script();
    }

    /// Monotonic sequence of the latest intercepted in-game wardrobe/store outfit for `lead`.
    pub fn swap_wardrobe_intercept_seq(&self, lead: usize) -> u64 {
        zrox_rt::character_swap::wardrobe_intercept_seq(lead)
    }

    /// Peeks `(seq, timestamp_ms, pieces)` of the latest intercepted in-game wardrobe/store outfit
    /// for `lead` if newer than `after_seq`.
    pub fn peek_swap_wardrobe_intercept(&self, lead: usize, after_seq: u64) -> Option<(u64, u64, Vec<(u32, u32)>)> {
        zrox_rt::character_swap::peek_wardrobe_intercept(lead, after_seq)
    }

    /// Clears any pending intercepted wardrobe outfit for `lead`.
    pub fn clear_swap_wardrobe_intercept(&self, lead: usize) {
        zrox_rt::character_swap::clear_wardrobe_intercept(lead);
    }

    /// Starting game outfit captured at session boot (`build_entered` at `TICKS == 0`) for `lead`.
    pub fn initial_game_outfit(&self, lead: usize) -> Vec<crate::appearance::Item> {
        zrox_rt::character_swap::initial_game_outfit(lead)
            .into_iter()
            .map(|(hash, variant)| crate::appearance::Item { hash, variant })
            .collect()
    }

    /// Reads GTA VI's own Outfit Director stored baseline (stored appearance + active wardrobe
    /// collection) for `lead` (`LUCIA` or `JASON`). Strictly read-only: never releases or mutates
    /// the engine-owned collection handles.
    pub fn director_outfit_baseline(&self, lead: usize) -> Vec<crate::appearance::Item> {
        use zrox_rt::command::Args;
        const PERSCHAR_LUCIA: u32 = 0xD058_819F;
        const PERSCHAR_JASON: u32 = 0x072B_3FF4;
        const ORIG_APPEARANCE: u32 = 0x3DB5_F65A;
        const GET_ACTIVE_KEY: u64 = 0x191B_F9A5_3177_25A0;
        const GET_STORED_COLL: u64 = 0x0E21_C276_1D0F_B0EB;

        let who = match lead {
            LUCIA => PERSCHAR_LUCIA,
            JASON => PERSCHAR_JASON,
            _ => return Vec::new(),
        };
        let mut a = Args::new();
        a.u32(who).bool(false);
        let Some(active_key) = crate::core_plugin::call_native_hash(GET_ACTIVE_KEY, &a)
            .map(|r| r.u32())
            .filter(|&k| k != 0)
        else {
            return Vec::new();
        };
        let read_coll = |key: u32| -> Vec<crate::appearance::Item> {
            let mut args = Args::new();
            args.u32(who).u32(key);
            let Some(handle) = crate::core_plugin::call_native_hash(GET_STORED_COLL, &args)
                .map(|r| r.u32())
                .filter(|&h| h != 0 && (h & 0xFFFF) != 0xFFFF)
            else {
                return Vec::new();
            };
            // SAFETY: inside script tick hook; `outfit_items` locks and validates handle.
            unsafe { zrox_rt::engine::outfit_items(handle) }
                .unwrap_or_default()
                .into_iter()
                .filter(|&[hash, _]| hash != 0)
                .map(|[hash, variant]| crate::appearance::Item { hash, variant })
                .collect()
        };
        let mut items = read_coll(ORIG_APPEARANCE);
        let clothes = read_coll(active_key);
        for item in clothes {
            if !items.iter().any(|existing| existing.hash == item.hash) {
                items.push(item);
            }
        }
        items
    }

    /// Requests resolution of a Ready-Made Outfit's `(hash, variant)` pieces on the main thread.
    pub fn request_ready_made_outfit(&self, outfit_hash: u32) {
        zrox_rt::character_swap::request_ready_made_outfit(outfit_hash);
    }

    /// Polls the resolved items for a Ready-Made Outfit requested with `request_ready_made_outfit`.
    pub fn poll_ready_made_outfit(
        &self,
        outfit_hash: u32,
    ) -> core::result::Result<Vec<crate::appearance::Item>, ReadyMadePoll> {
        zrox_rt::character_swap::poll_ready_made_outfit(outfit_hash).map(|pieces| {
            pieces
                .into_iter()
                .map(|(hash, variant)| crate::appearance::Item { hash, variant })
                .collect()
        })
    }
}
