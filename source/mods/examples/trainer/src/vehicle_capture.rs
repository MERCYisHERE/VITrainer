//! Records actual game script calls and the vehicle's confirmed shop state.
use alloc::{format, string::String, vec, vec::Vec};
use core::ffi::c_void;
use core::fmt::Write;
use zrox::{Game, Result, Error, host};
use zrox::__private::rt::sys;

#[repr(C)]
#[derive(Clone, Copy)]
struct TraceEvent {
    seq: u64,
    timestamp_us: u64,
    hash: u64,
    source: u32,
    arg_count: u32,
    args: [u64; 4],
    result: u64,
    unnamed: u32,
    name: [u8; 96],
}

#[repr(C)]
#[derive(Default)]
struct TraceStats {
    hits: u64,
    unique: u64,
    recorded: u64,
    retained: u64,
    enabled: u32,
    game_hook_active: u32,
}

// ABI from core/include/vise/native_tracer.hpp, version 1.
#[repr(C)]
#[derive(Clone, Copy)]
struct Bridge {
    size: u32,
    version: u32,
    ctx: usize,
    is_enabled: extern "C" fn(usize) -> u32,
    set_enabled: extern "C" fn(usize, u32),
    set_flags: extern "C" fn(usize, u32, u32, u32, u32),
    add_allow: extern "C" fn(usize, u64) -> i32,
    add_block: usize,
    clear_filters: extern "C" fn(usize),
    clear_records: extern "C" fn(usize),
    stats: extern "C" fn(usize, *mut TraceStats),
    recent: extern "C" fn(usize, *mut TraceEvent, u32) -> u32,
    summary: usize,
    dump: usize,
    record: usize,
}

const NATIVES: &str = include_str!("vehicle-snapshot-natives.txt");
const TRACE_BATCH: usize = 8192;
const POLL: u64 = 350;
/// The whole catalog is captured automatically: at most CATALOG_BUDGET_US of every
/// CATALOG_STEP_MS step (a tenth of the game thread at most), entries are cheap table look-ups.
const CATALOG_BUDGET_US: u64 = 1_000;
const CATALOG_STEP_MS: u64 = 10;
/// The whole catalog is re-read on a new vehicle, and when the fitted parts change (new options can
/// become compatible), at most this often.
const CATALOG_REFRESH_MS: u64 = 15_000;
/// The full fitted list is logged this often (and at the stop), so the final state is plain.
const FITTED_ALL_MS: u64 = 30_000;


struct Recording {
    bridge: Bridge,
    file: host::HostAppend,
    seq: u64,
    vehicle: Option<zrox::ScriptHandle>,
    installed: Vec<u32>,
    catalog: Vec<(u32, u32)>,
    last_catalog: u64,
    catalog_stale: bool,
    pending_options: Vec<(u32,u32)>,
    /// Catalog items captured, of how many, and when the next may run (µs).
    catalog_done: usize,

    catalog_said: u8,
    slots_seen: Vec<u32>,
    /// The items the shop last looked up (its item-info calls), newest last, and the
    /// (item, label) pairs already logged as NAME lines.
    recent_items: Vec<u32>,
    names_logged: Vec<(u32, u32)>,
    /// Catalog entries already captured for this vehicle (sorted): a refresh after the fitted parts
    /// change re-lists many of the same options, which used to be captured again and again.
    captured: Vec<(u32, u32)>,

    last_fitted_all: u64,
    selected_parts: Vec<u32>,
    assets: Vec<(u32, &'static str)>,
    ui: String,
}
static RECORDING: host::Mutex<Option<Recording>> = host::Mutex::new(None);

pub fn path() -> String {
    let log = super::diagnostics_path();
    let folder = log.rfind(['/', '\\']).map_or("", |i| &log[..=i]);
    format!("{folder}VITrainer-VehicleSnapshot.log")
}

pub fn active() -> bool { RECORDING.lock().is_some() }
pub fn label() -> &'static str {
    if active() { "Stop Vehicle Snapshot" } else { "Record Vehicle Snapshot" }
}

fn bridge() -> Option<Bridge> {
    let entry = unsafe { host::resolve_proc("vise_core.dll", "vise_core_get_native_tracer_bridge") }?;
    let get: extern "C" fn(*mut c_void, u32) -> i32 = unsafe { core::mem::transmute(entry) };
    let mut api = core::mem::MaybeUninit::<Bridge>::uninit();
    let size = core::mem::size_of::<Bridge>() as u32;
    if get(api.as_mut_ptr().cast(), size) == 0 { return None; }
    let api = unsafe { api.assume_init() };
    (api.version == 1 && api.size == size).then_some(api)
}

fn write(recording: &Recording, text: &str) -> Result<()> {
    recording.file.write_all(text.as_bytes()).map_err(|_| Error::Refused("vehicle snapshot file write failed"))
}

fn stop_trace(api: Bridge) {
    (api.set_enabled)(api.ctx, 0);
    (api.clear_filters)(api.ctx);
}

pub fn toggle(g: &Game<'_>) -> Result<()> {
    if active() { return stop(g); }
    let api = bridge().ok_or(Error::Unsupported("game script tracing is unavailable"))?;
    if (api.is_enabled)(api.ctx) != 0 {
        return Err(Error::Refused("stop the active native trace before recording a vehicle snapshot"));
    }
    let (file, _) = host::HostAppend::open(&path())
        .map_err(|_| Error::Refused("could not open the vehicle snapshot log"))?;
    (api.clear_filters)(api.ctx);
    (api.clear_records)(api.ctx);
    for line in NATIVES.lines() {
        let (hash, _) = line.split_once('|').unwrap();
        let hash = u64::from_str_radix(hash, 16).unwrap();
        if (api.add_allow)(api.ctx, hash) != 0 {
            stop_trace(api);
            return Err(Error::Refused("could not configure vehicle native capture"));
        }
    }
    (api.set_flags)(api.ctx, 0, 1, 0, 0);
    (api.set_enabled)(api.ctx, 1);
    let mut stats = TraceStats::default();
    (api.stats)(api.ctx, &mut stats);
    if stats.game_hook_active == 0 {
        stop_trace(api);
        return Err(Error::Unsupported("the game script trace hook did not start on this build"));
    }
    let recording = Recording { bridge: api, file, seq: 0, vehicle: None, installed: Vec::new(),
        catalog: Vec::new(), last_catalog: 0, catalog_stale: false, pending_options: Vec::new(), catalog_done: 0, catalog_said: 0,
        slots_seen: Vec::new(), recent_items: Vec::new(), names_logged: Vec::new(), captured: Vec::new(), last_fitted_all: 0, selected_parts: Vec::new(), assets: Vec::new(), ui: String::new() };
    if let Err(error) = write(&recording, &format!("\n=== VEHICLE SNAPSHOT START {} ms; build {:08x} ===\n{}",
        g.now_ms(), zrox::__private::rt::link::game_timestamp(), NATIVES)) {
        stop_trace(api);
        return Err(error);
    }
    *RECORDING.lock() = Some(recording);
    g.every(POLL, |g| {
        if let Err(error) = sample(g) {
            let _ = stop(g);
            super::say(g, &format!("Vehicle snapshot stopped: {error}"));
        }
        Ok(if active() { zrox::Flow::Continue } else { zrox::Flow::Stop })
    });
    g.every(CATALOG_STEP_MS, |g| {
        catalog_step(g);
        Ok(if active() { zrox::Flow::Continue } else { zrox::Flow::Stop })
    });
    super::say(g, "Recording: every part this vehicle can take is being captured automatically (a few minutes). Browse the shop's menus meanwhile to record how the shop shows and fits them.");
    Ok(())
}

/// The shop shows a name by looking up the item's info, then handing a label to the game's text
/// system: the labels it hands over are turned into the visible text here (the trainer's own
/// text-table read), with the items it had just looked up. Nothing is called in the game.
fn note_name(g: &Game<'_>, recording: &mut Recording, labels: [u32; 2], output: &mut String) {
    let Some(&item) = recording.recent_items.last() else { return };
    let mut texts = String::new();
    let mut new = false;
    for label in labels {
        if label == 0 { continue; }
        let Some(text) = g.text(label).filter(|t| !t.is_empty()) else { continue };
        if !recording.names_logged.contains(&(item, label)) {
            recording.names_logged.push((item, label));
            new = true;
        }
        let _ = write!(texts, " label={label:08x} text={text:?}");
    }
    if new {
        let _ = writeln!(output, "NAME {}ms item={item:08x} recent={:08x?}{texts}", g.now_ms(), recording.recent_items);
    }
}

fn drain(g: &Game<'_>, recording: &mut Recording, output: &mut String) {
    let api = recording.bridge;
    let mut stats = TraceStats::default();
    (api.stats)(api.ctx, &mut stats);
    let count = stats.recorded.saturating_sub(recording.seq).min(TRACE_BATCH as u64) as usize;
    if count == 0 { return; }
    let blank = TraceEvent { seq: 0, timestamp_us: 0, hash: 0, source: 0, arg_count: 0,
        args: [0; 4], result: 0, unnamed: 0, name: [0; 96] };
    let mut events = vec![blank; count];
    let n = (api.recent)(api.ctx, events.as_mut_ptr(), count as u32) as usize;
    for event in events.into_iter().take(n) {
        if event.seq <= recording.seq { continue; }
        if event.seq > recording.seq + 1 {
            let _ = writeln!(output, "TRACE GAP {} records", event.seq - recording.seq - 1);
        }
        let end = event.name.iter().position(|&byte| byte == 0).unwrap_or(event.name.len());
        let name = String::from_utf8_lossy(&event.name[..end]);
        let _ = writeln!(output, "CALL #{} {}us {:016x} {} argc={} args={:016x?} return={:016x}",
            event.seq, event.timestamp_us, event.hash, name, event.arg_count,
            &event.args[..(event.arg_count as usize).min(4)], event.result);
        if name.ends_with("::ITEMDATABASE_FILLOUT_ITEM_INFO") && event.arg_count >= 1 {
            recording.recent_items.push(event.args[0] as u32);
            if recording.recent_items.len() > 4 { recording.recent_items.remove(0); }
        }
        if name.ends_with("::_CREATE_LOCALIZED_TEXT") && event.arg_count >= 2 {
            note_name(g, recording, [event.args[0] as u32, event.args[1] as u32], output);
        }
        if name.ends_with("::_GET_MOD_ITEMS_FOR_SLOT") && event.arg_count >= 3 {
            let slot = event.args[2] as u32;
            if slot != 0 && !recording.slots_seen.contains(&slot) {
                recording.slots_seen.push(slot);
            }
        }
        if matches!(event.hash, 0xF8D9720AB9633C40 | 0xBAF45734DD937C4E) && event.arg_count >= 3 {
            let item = event.args[2] as u32;
            if item != 0 && !recording.selected_parts.contains(&item) {
                recording.selected_parts.push(item);
            }
        }
        recording.seq = event.seq;
    }
}

/// One item of the vehicle's catalog, in full (as if hovered), when its turn comes: see CATALOG_DUTY.
fn catalog_step(g: &Game<'_>) {
    let mut state = RECORDING.lock();
    let Some(recording) = state.as_mut() else { return };
    if recording.vehicle.is_none() || recording.pending_options.is_empty() { return; }
    // Each entry is only table look-ups now (the game's name and physical-parts look-ups returned
    // nothing for 5,589 of 5,590 parts and were what made capture slow), so a few milliseconds a
    // step capture hundreds; the list grows while the fitted parts change, and new entries are
    // picked up as they come.
    let started = sys::now_us();
    let now = g.now_ms();
    let mut output = String::new();
    while sys::now_us().saturating_sub(started) < CATALOG_BUDGET_US {
        let Some((slot, item)) = recording.pending_options.pop() else { break };
        if let Err(at) = recording.captured.binary_search(&(slot, item)) { recording.captured.insert(at, (slot, item)); }
        let slot_label = super::vehicle_assets::shop_slot(slot).map_or("", |(label,_)| label);
        let matched = super::vehicle_assets::shop_name(item).unwrap_or("");
        let assets: Vec<_> = recording.assets.iter().filter(|(part,_)| *part == item).map(|(_,asset)| *asset).collect();
        let _ = writeln!(output, "OPTION {now}ms slot={slot:08x} slot_name={slot_label:?} item={item:08x} catalog={matched:?} packs.rpf_assets={assets:?} source=catalog");
        recording.catalog_done += 1;
    }
    let done = recording.catalog_done;
    let finished = recording.pending_options.is_empty();
    if finished {
        let _ = writeln!(output, "CATALOG_DONE {now}ms {done} items");
    }
    let _ = write(recording, &output);
    if finished && recording.catalog_said == 0 {
        recording.catalog_said = 1;
        drop(state);
        super::say(g, &format!("Vehicle snapshot: all {done} parts of this vehicle captured. Open each shop category once, then stop the recording or take another vehicle."));
    }
}

fn sample(g: &Game<'_>) -> Result<()> {
    let mut state = RECORDING.lock();
    let Some(recording) = state.as_mut() else { return Ok(()); };
    let mut output = String::new();
    drain(g, recording, &mut output);
    let now = g.now_ms();
    let current_handle = g.player().ok().and_then(|player| player.vehicle().ok().flatten().and_then(|v| v.handle().ok()));
    let vehicle = current_handle.or(recording.vehicle).and_then(|handle| g.vehicle_from_handle(handle));
    if let Some(vehicle) = vehicle {
        let handle = vehicle.handle()?;
        let changed = recording.vehicle != Some(handle);
        if changed {
            recording.vehicle = Some(handle);
            recording.catalog.clear();
            recording.installed.clear();
            recording.pending_options.clear();
            recording.catalog_done = 0;

            recording.catalog_said = 0;
            recording.captured.clear();
            recording.assets.clear();
            if let Ok(model) = vehicle.model() {
                let internal = super::vehicle_assets::models().find(|name| zrox::Model::from_asset_name(name) == Some(model));
                if let Some(name) = internal {
                    recording.assets.extend(include_str!("vehicle-snapshot-assets.txt").lines().filter_map(|line| {
                        let mut fields = line.split('|');
                        if fields.next()? != name { return None; }
                        let item = u32::from_str_radix(fields.next()?,16).ok()?;
                        let _ = fields.next()?;
                        Some((item, fields.next()?))
                    }));
                }
            }
            let _ = writeln!(output, "VEHICLE {now}ms model={:016x} handle={handle:?} config={:?} plate={:?}",
                vehicle.model()?.hash(), vehicle.creation_config(), vehicle.license_plate());
            super::engine_swap::snapshot(&vehicle, &mut output);
        }
        let mut installed = vehicle.installed_custom_hashes().unwrap_or_default();
        installed.sort_unstable();
        installed.dedup();
        if now.saturating_sub(recording.last_fitted_all) >= FITTED_ALL_MS {
            recording.last_fitted_all = now;
            let _ = writeln!(output, "FITTED_ALL {now}ms {:08x?}", installed);
        }
        if changed || installed != recording.installed {
            let _ = writeln!(output, "FITTED {now}ms added={:08x?} removed={:08x?}",
                installed.iter().filter(|hash| !recording.installed.contains(hash)).collect::<Vec<_>>(),
                recording.installed.iter().filter(|hash| !installed.contains(hash)).collect::<Vec<_>>());
            recording.installed = installed;
            recording.catalog_stale = true;
        }
        if changed || (recording.catalog_stale && now.saturating_sub(recording.last_catalog) >= CATALOG_REFRESH_MS) {
            recording.catalog_stale = false;
            recording.last_catalog = now;
            let items = vehicle.shop_items().unwrap_or_default();
            let mut catalog: Vec<_> = items.iter().map(|item| (item.slot, item.hash)).collect();
            catalog.sort_unstable();
            catalog.dedup();
            let mut queued = recording.pending_options.clone();
            queued.sort_unstable();
            let fresh: Vec<(u32, u32)> = catalog.iter()
                .filter(|entry| recording.captured.binary_search(entry).is_err() && queued.binary_search(entry).is_err())
                .copied().collect();
            recording.pending_options.extend(fresh);

            recording.catalog = catalog;
            let _ = writeln!(output, "SLOT_STATE {now}ms {:08x?}", items.iter()
                .filter(|item| item.installed).map(|item| (item.slot, item.hash)).collect::<Vec<_>>());
        }
        // Every item previewed in the shop is logged at once (source=preview).
        let hovered: Vec<(u32,u32)> = recording.selected_parts.drain(..).map(|item| {
            let slot = recording.catalog.iter().find(|(_, hash)| *hash == item).map_or(0, |(slot,_)| *slot);
            (slot,item)
        }).collect();
        for (slot,item) in hovered {
            let slot_label = super::vehicle_assets::shop_slot(slot).map_or("", |(label,_)| label);
            let matched = super::vehicle_assets::shop_name(item).unwrap_or("");
            let assets: Vec<_> = recording.assets.iter().filter(|(part,_)| *part == item).map(|(_,asset)| *asset).collect();
            let _ = writeln!(output, "OPTION {now}ms slot={slot:08x} slot_name={slot_label:?} item={item:08x} catalog={matched:?} packs.rpf_assets={assets:?} source=preview");
        }
        // The whole catalog is captured by catalog_step().
    } else if recording.vehicle.take().is_some() {
        let _ = writeln!(output, "VEHICLE_EXIT {now}ms");
    }
    // UI and script identities let native calls be correlated with the actual shop screens.
    let mut ui = String::new();
    for movie in g.game_movies() {
        let lower = movie.name.to_ascii_lowercase();
        let _ = write!(ui, "{}({}) ", movie.name, movie.order);
        if ["shop", "store", "menu", "generic", "vehicle", "custom"].iter().any(|part| lower.contains(part)) {
            for field in ["root.currentLabel", "root.selectedIndex", "root.currentItem", "root.selectedItem",
                "root.itemName", "root.title", "root.numChildren"] {
                if let Ok(value) = g.game_movie_get(&movie, field) { let _ = write!(ui, "{field}={value:?} "); }
            }
        }
    }
    if ui != recording.ui {
        let _ = writeln!(output, "UI {now}ms {ui}");
        let _ = writeln!(output, "SCRIPTS {:?}", g.scripts().iter().map(|script| (script.name_hash(),script.id())).collect::<Vec<_>>());
        recording.ui = ui;
    }
    if !output.is_empty() { write(recording, &output)?; }
    Ok(())
}

pub fn stop(g: &Game<'_>) -> Result<()> {
    let Some(mut recording) = RECORDING.lock().take() else { return Ok(()); };
    stop_trace(recording.bridge);
    let mut output = String::new();
    drain(g, &mut recording, &mut output);
    if let Some(vehicle) = recording.vehicle.and_then(|handle| g.vehicle_from_handle(handle)) {
        let mut installed = vehicle.installed_custom_hashes().unwrap_or_default();
        installed.sort_unstable();
        installed.dedup();
        let _ = writeln!(output, "FITTED_ALL {}ms {:08x?}", g.now_ms(), installed);
    }
    let _ = writeln!(output, "=== VEHICLE SNAPSHOT STOP {} ms ===", g.now_ms());
    write(&recording, &output)?;
    recording.file.flush().map_err(|_| Error::Refused("could not flush the vehicle snapshot file"))?;
    super::say(g, "Vehicle snapshot saved.");
    Ok(())
}
