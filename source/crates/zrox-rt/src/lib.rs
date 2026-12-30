//! The Z-ROX runtime.
//!
//! Everything here runs inside the game process, in an image with no imports of its own:
//!
//! * [`bus`]: the block every mod in the process shares, for events and calls between mods.
//! * [`link`]: the link block the patcher filled (game base, import slots, embedded config).
//! * [`sys`]: the OS and CRT through the game's import slots: heap, `mem*`, a mutex, threads, a
//!   monotonic clock, files.
//! * [`log`]: `zrox.log` next to the game, plus the debugger channel.
//! * [`config`]: the `zrox.toml` format (a TOML subset; plain `key = value` lines work too).
//! * [`keys`]: keys, hotkey chords, the [`keys::KeyState`] source and press detection.
//! * [`hash`]: the game's name hash (joaat), usable in `const` context.
//! * [`hot`]: linking a mod DLL loaded while the game runs (hot reload).
//! * [`math`]: a small `Vec3` and heading helpers.
//! * [`script`]: the running script threads and their statics.
//! * [`command`]: calls to the game's script command handlers (typed slots, the verified table).
//! * [`engine`]: raw calls into the game at the addresses in `zrox_layout::game`. The `zrox`
//!   SDK wraps them in typed, checked handles; mods should not need this module.
//!
//! The crate is `no_std` + `alloc`. Parsing, hashing, hotkeys and math are plain code and are
//! unit-tested on the host; the OS and engine parts only do anything inside a patched game.

#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod audio;
pub mod bbc_compat;
pub mod bbc_mods_bridge;
pub mod bus;
pub mod command;
pub mod config;
pub mod diagnostics;
pub mod engine;
pub mod hash;
pub mod hooks;
pub mod hot;
pub mod induction;
pub mod intimacy_keys;
pub mod keys;
pub mod link;
pub mod log;
pub mod math;
pub mod menu_sound;
pub mod script;
pub mod self_link;
pub mod ped_factory;
pub mod sampler;
pub mod script_tick;
pub mod mission_timer;
pub mod cam_guard;
pub mod character_swap;
mod companion_gear;
pub mod lead_look;
pub mod focus;
pub mod cam_smooth;
pub mod camera_shake;
pub mod open_carry;
pub mod code_patch;
pub mod fast_run;
pub mod no_ragdoll;
pub mod outfit_layering;
pub mod outfit_requests;
pub mod pad_filter;
pub mod postfx_guard;
pub mod stash_bag;
pub mod sys;
pub mod tire_grip;
pub mod ui;
pub mod weather_hold;
pub mod wheel_angle;
pub mod win32;

pub use zrox_layout as layout;
