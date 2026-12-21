//! Lists every vehicle part with its in-game name.
//!
//! How the game gets from a part to its name (found with this tool, 2.4.27-2.4.29):
//! - the part's definition (the add-part handler's table): hash at +32, shop category pointer at
//!   +0x10, whose hash at +0x0C is also the category's text label ("Canards", "Respray");
//! - the item database's main records (0x68 bytes, at +0x58, count at +0x60) include one per
//!   part: the part's hash at +0x30, the record's own key first;
//! - the database's localization records (at +0x110, count at +0x118, 0x30 bytes, key first) give
//!   that key's label kinds (at +0x10, count at +0x18, 0x18 bytes each: kind, labels at +8, count
//!   at +0x10); the name is a label of kind 0x73186832 or 0x1e32a1bb.
//! This tool follows that chain for every part and writes the label and its text (when the game
//! has that text loaded) to VITrainer-PartNames.log.
//!
//! It calls no game function but the text look-up the trainer already uses everywhere, and reads
//! memory only after checking it's readable; a little each frame, so the game never stalls.
use alloc::{format, string::String, vec::Vec};
use core::fmt::Write;
use zrox::{Game, Result, Error, host};
use zrox::__private::rt::{engine, link, sys};

/// The definitions table and the base its offsets count from (game globals; as the add-part
/// handler and `engine::vehicle_shop_part_hashes` read them).
const DEF_TABLE: u32 = 0x0AB8_3EB8;
const DEF_BASE: u32 = 0x0AB8_3EC0;
const DEF_HASH: usize = 32;
const DEF_CATEGORY: usize = 0x10;
const CATEGORY_SLOT: usize = 0x0C;
/// The item database (`mov rcx,[ITEM_DB]` in the localization look-up at 0x03e9af8a and in the
/// item-info look-up at 0x020a075a), its main records and its localization records.
const ITEM_DB: u32 = 0x0ABB_75A0;
const LOC_SITES: [(u32, &[u8]); 4] = [
    (0x03e9_af8a, &[0x48, 0x8b, 0x0d, 0x0f, 0xc6, 0xd1, 0x06]),
    (0x03e9_af9c, &[0x44, 0x0f, 0xb7, 0x81, 0x18, 0x01, 0x00, 0x00]),
    (0x03e9_afa9, &[0x48, 0x8b, 0x91, 0x10, 0x01, 0x00, 0x00]),
    (0x00b1_edac, &[0x0f, 0xb7, 0x4f, 0x60, 0x48, 0x85, 0xc9, 0x74]),
];
const ITEM_RECORDS: usize = 0x58;
const ITEM_SIZE: usize = 0x68;
const ITEM_PART: usize = 0x30;
const LOC_RECORDS: usize = 0x110;
const LOC_SIZE: usize = 0x30;
const LOC_TYPES: usize = 0x10;
const LOC_TYPE_COUNT: usize = 0x18;
const TYPE_SIZE: usize = 0x18;
/// The label kinds a part's name was found under.
const NAME_KINDS: [u32; 2] = [0x7318_6832, 0x1e32_a1bb];
/// Slots whose definitions are dumped with their lists: the respray colors and the six paint
/// slots the shop sets for one (to see how a color leads to its paint parts), the paint finishes,
/// and the side skirts with the bodywork piece the shop fits with them.
const DUMP_SLOTS: &[u32] = &[
    0xe3bf_b1ac, 0xfdb5_08cb, 0xace6_8306, 0x9685_3611, 0x7f52_0968, 0x5a3d_8325, 0x0527_1c29,
    0x1b06_0a0c, 0x4508_0836, 0x7e46_2aec, 0x6991_6bd7, 0x5a43_94ab, 0x576a_6977,
];
/// Parts looked at deeply: Skydiver and Ladybug (Respray colors, and Skydiver's Respray and
/// interior versions), and the six paint pieces the shop fitted for Skydiver with the six it took
/// off, from the Sultan recording.
const DEEP: &[u32] = &[
    0xcf6b_7a1b, 0x1ba9_4bb0, 0xb75a_b5f8, 0xdbd3_99d0, 0x54df_4bcf,
    0x3fef_f3e4, 0x81b0_a905, 0x3b9e_ea1d, 0x6f84_48c8, 0xfb63_deda, 0x8441_dfb6,
    0x0744_6f7b, 0xbe2a_b100, 0x5efd_ceed, 0xc3a8_a3fb, 0xf124_d5aa, 0x3fee_5791,
];
const STEP_BUDGET_US: u64 = 2_000;
const STEP_MS: u64 = 16;

enum Phase { Collect, Items, Nodes, Dump, Deep, Tags, Colors, Find, Tree, Done }

struct Job {
    file: host::HostAppend,
    defs: Vec<(u32, usize)>,
    table: (usize, usize, usize),
    /// (part, item record index), sorted by part.
    keys: Vec<(u32, u32)>,
    /// The item database's main records, copied once.
    items: Vec<u8>,
    /// Every part's tag values: (value, part, slot), sorted.
    tags: Vec<(u32, u32, u32)>,
    /// The Find pass: memory regions to scan (base, size), how far it got, the values sought.
    find_regions: Vec<(usize, usize)>,
    find_at: usize,
    find_values: Vec<u32>,
    /// What parts' tags list: (listed value, listing part), sorted.
    links: Vec<(u32, u32)>,
    /// Item category nodes seen (record +0x08), with how many named parts use each and an example.
    nodes: alloc::collections::BTreeMap<usize, (u32, String)>,
    /// The localization records, copied once: sorted by key.
    loc: Vec<u8>,
    reader: Reader,
    next: usize,
    phase: Phase,
    with_record: usize,
    with_label: usize,
    with_text: usize,
}

static JOB: host::Mutex<Option<Job>> = host::Mutex::new(None);

pub fn path() -> String {
    let log = super::diagnostics_path();
    let folder = log.rfind(['/', '\\']).map_or("", |i| &log[..=i]);
    format!("{folder}VITrainer-PartNames.log")
}

pub fn active() -> bool { JOB.lock().is_some() }
pub fn label() -> &'static str { if active() { "Finding Part Names..." } else { "Find Vehicle Part Names" } }

/// Reads memory checking each region once per step (the guarded reader asks Windows about the
/// region on every read; with tens of thousands of reads that is what stalled the game). The
/// regions are forgotten after each step, so memory the game frees later is checked again.
pub(crate) struct Reader { spans: Vec<(usize, usize)>, queries: u64, reads: u64 }

impl Reader {
    pub(crate) const fn new() -> Self { Self { spans: Vec::new(), queries: 0, reads: 0 } }
    fn forget(&mut self) { self.spans.clear(); }
    pub(crate) fn read(&mut self, addr: usize, len: usize) -> Vec<u8> {
        self.reads += 1;
        let mut out = Vec::new();
        let mut at = addr;
        let end = addr.saturating_add(len);
        while at < end {
            let known = self.spans.iter().find(|&&(s, e)| s <= at && at < e).map(|&(_, e)| e);
            let stop = match known {
                Some(e) => e,
                None => {
                    self.queries += 1;
                    let Some(r) = sys::query(at) else { break };
                    if !r.readable() || r.size == 0 { break; }
                    let e = r.base.saturating_add(r.size);
                    if self.spans.len() >= 4096 { self.spans.clear(); }
                    self.spans.push((r.base, e));
                    e
                }
            }.min(end);
            if stop <= at { break; }
            let start = out.len();
            out.resize(start + (stop - at), 0);
            // SAFETY: `at..stop` lies in a region Windows reported committed and readable this step.
            unsafe { core::ptr::copy_nonoverlapping(at as *const u8, out[start..].as_mut_ptr(), stop - at) };
            at = stop;
        }
        out
    }
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
pub(crate) fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    b.get(at..at + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap()))
}

/// The game's own look-up of a part by hash (in the code that reads both globals), to confirm the
/// build when the link block's timestamp isn't the one expected:
/// `mov rdx,[DEF_TABLE]` and `mov r8,[DEF_BASE]`.
const LOOKUP_SITES: [(u32, [u8; 7]); 2] = [
    (0x0124_0492, [0x48, 0x8b, 0x15, 0x1f, 0x3a, 0x94, 0x09]),
    (0x0124_04ca, [0x4c, 0x8b, 0x05, 0xef, 0x39, 0x94, 0x09]),
];
/// More parts than any build could hold (the game itself puts no limit on the count).
const MAX_DEFINITIONS: usize = 1 << 20;

/// The part table: where its offsets list is, how many, and the base they count from; or why it
/// couldn't be read, with the values.
pub(crate) fn table() -> core::result::Result<(usize, usize, usize), String> {
    let stamp = link::game_timestamp();
    let code_ok = LOOKUP_SITES.iter().all(|(rva, bytes)| sys::read_readable(link::game_addr(*rva), 7) == bytes);
    if stamp != 0x6af7_83d4 && !code_ok {
        return Err(format!("different game build (timestamp {stamp:08x}, look-up code not found)"));
    }
    let read_ptr = |at: usize| u64_at(&sys::read_readable(at, 8), 0).unwrap_or(0) as usize;
    let table = read_ptr(link::game_addr(DEF_TABLE));
    let base = read_ptr(link::game_addr(DEF_BASE));
    if !engine::plausible(table) || !engine::plausible(base) {
        return Err(format!("part table not loaded (table {table:x}, base {base:x}; timestamp {stamp:08x}, code {code_ok})"));
    }
    let head = sys::read_readable(table, 0x24);
    let (Some(count), Some(list)) = (u32_at(&head, 0x14), u64_at(&head, 0x18)) else {
        return Err(format!("part table header unreadable (table {table:x}, {} bytes)", head.len()));
    };
    let (count, list) = (count as usize, list as usize);
    if count == 0 || count > MAX_DEFINITIONS || !engine::plausible(list) {
        return Err(format!("part table header odd (table {table:x}, count {count}, list {list:x}, header {})", hex_words(&head)));
    }
    Ok((list, count, base))
}

fn hex_words(b: &[u8]) -> String {
    let mut s = String::new();
    for (i, c) in b.chunks(8).enumerate() {
        if i > 0 { s.push(' '); }
        let mut v = [0u8; 8];
        v[..c.len()].copy_from_slice(c);
        let _ = write!(s, "{:016x}", u64::from_le_bytes(v));
    }
    s
}

fn item_db() -> core::result::Result<usize, String> {
    if !LOC_SITES.iter().all(|(rva, bytes)| sys::read_readable(link::game_addr(*rva), bytes.len()) == *bytes) {
        return Err(String::from("item database look-up code not found"));
    }
    let db = u64_at(&sys::read_readable(link::game_addr(ITEM_DB), 8), 0).unwrap_or(0) as usize;
    if !engine::plausible(db) { return Err(format!("item database not loaded ({db:x})")); }
    Ok(db)
}

/// A database array: its records' bytes (`size` each), from the pointer at `at` and the u16
/// count 8 bytes after it.
fn db_array(db: usize, at: usize, size: usize, what: &str) -> core::result::Result<Vec<u8>, String> {
    let head = sys::read_readable(db + at, 0x10);
    let records = u64_at(&head, 0).unwrap_or(0) as usize;
    let count = head.get(8..10).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize);
    if count == 0 || !engine::plausible(records) {
        return Err(format!("{what} empty (db {db:x}, records {records:x}, count {count})"));
    }
    let bytes = sys::read_readable(records, count * size);
    if bytes.len() < count * size {
        return Err(format!("{what} cut short ({} of {} bytes at {records:x})", bytes.len(), count * size));
    }
    Ok(bytes)
}

fn loc_key(loc: &[u8], i: usize) -> u32 { u32_at(loc, i * LOC_SIZE).unwrap_or(0) }

/// The localization record index for `key`.
fn loc_find(loc: &[u8], key: u32) -> Option<usize> {
    let n = loc.len() / LOC_SIZE;
    let (mut lo, mut hi) = (0usize, n);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if loc_key(loc, mid) < key { lo = mid + 1 } else { hi = mid }
    }
    (lo < n && loc_key(loc, lo) == key).then_some(lo)
}

/// The first name label (of the name kinds) in localization record `i`: (kind, label).
fn name_label(reader: &mut Reader, loc: &[u8], i: usize) -> Option<(u32, u32)> {
    let rec = &loc[i * LOC_SIZE..(i + 1) * LOC_SIZE];
    let types = u64_at(rec, LOC_TYPES).unwrap_or(0) as usize;
    let count = rec.get(LOC_TYPE_COUNT..LOC_TYPE_COUNT + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize).min(64);
    if count == 0 || !engine::plausible(types) { return None; }
    let list = reader.read(types, count * TYPE_SIZE);
    for t in 0..list.len() / TYPE_SIZE {
        let e = &list[t * TYPE_SIZE..(t + 1) * TYPE_SIZE];
        let kind = u32_at(e, 0).unwrap_or(0);
        if !NAME_KINDS.contains(&kind) { continue; }
        let values = u64_at(e, 8).unwrap_or(0) as usize;
        let n = e.get(0x10..0x12).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize);
        if n > 0 && engine::plausible(values) {
            if let Some(label) = u32_at(&reader.read(values, 4), 0).filter(|&l| l != 0) {
                return Some((kind, label));
            }
        }
    }
    None
}

/// A value worth looking up as a text label (small numbers and flags aren't labels).
fn label_text(g: &Game<'_>, word: u32) -> Option<String> {
    if word < 0x0001_0000 || word == u32::MAX { return None; }
    g.text(word).filter(|t| !t.trim().is_empty())
}

fn category_of(g: &Game<'_>, reader: &mut Reader, def: usize) -> (u32, String) {
    let block = reader.read(def, 0x20);
    let slot = u64_at(&block, DEF_CATEGORY).map(|p| p as usize).filter(|&p| engine::plausible(p))
        .and_then(|p| u32_at(&reader.read(p + CATEGORY_SLOT, 4), 0)).unwrap_or(0);
    (slot, label_text(g, slot).unwrap_or_default())
}

/// Collects definitions from the table, a chunk at a time: (hash, address).
fn collect(job: &mut Job, out: &mut String) -> bool {
    const CHUNK: usize = 512;
    let (list, count, base) = job.table;
    let first = job.next;
    let last = (first + CHUNK).min(count);
    let offsets = job.reader.read(list + first * 4, (last - first) * 4);
    for i in 0..offsets.len() / 4 {
        let offset = u32_at(&offsets, i * 4).unwrap_or(0) as usize;
        if offset == 0 { continue; }
        let def = base + offset;
        if let Some(hash) = u32_at(&job.reader.read(def + DEF_HASH, 4), 0).filter(|&h| h != 0) {
            job.defs.push((hash, def));
        }
    }
    job.next = if offsets.len() < (last - first) * 4 { count } else { last };
    if job.next >= count {
        let _ = writeln!(out, "TABLE {} definitions of {count} read ({} reads, {} region checks)",
            job.defs.len(), job.reader.reads, job.reader.queries);
        return true;
    }
    false
}

fn step(g: &Game<'_>) -> bool {
    let mut state = JOB.lock();
    let Some(job) = state.as_mut() else { return false };
    let started = sys::now_us();
    let mut out = String::new();
    let mut message = None;
    // The game's part data stays put while it runs: regions already checked stay known for the
    // tag and color passes (rechecking them every frame made those passes take many minutes).
    if !matches!(job.phase, Phase::Tags | Phase::Colors) {
        job.reader.forget();
    }
    let checks = job.reader.queries;
    // Within the time budget, and few region checks per step whatever each one costs.
    while sys::now_us().saturating_sub(started) < STEP_BUDGET_US && job.reader.queries - checks < 64 {
        match job.phase {
            Phase::Collect => {
                if collect(job, &mut out) {
                    job.next = 0;
                    // 2.4.34: how each shop color leads to its paint pieces.
                    job.phase = Phase::Tags;
                }
            }
            Phase::Items => {
                let Some(&(hash, def)) = job.defs.get(job.next) else {
                    let _ = writeln!(out, "DONE {} parts: {} with an item record, {} with a name label, {} with the name's text loaded",
                        job.defs.len(), job.with_record, job.with_label, job.with_text);
                    job.phase = Phase::Nodes;
                    job.next = 0;
                    continue;
                };
                job.next += 1;
                if job.next % 10000 == 0 {
                    message = Some(format!("Part names: {} of {} parts...", job.next, job.defs.len()));
                }
                let first = job.keys.partition_point(|&(p, _)| p < hash);
                let indices: Vec<usize> = job.keys[first..].iter().take_while(|&&(p, _)| p == hash).map(|&(_, i)| i as usize).collect();
                if indices.is_empty() { continue; }
                let keys: Vec<u32> = indices.iter().map(|&i| u32_at(&job.items, i * ITEM_SIZE).unwrap_or(0)).collect();
                // The record's shop category (+0x14), category node (+0x08) and list (+0x48, count +0x50).
                let mut extra = String::new();
                for &i in &indices {
                    let rec = &job.items[i * ITEM_SIZE..(i + 1) * ITEM_SIZE];
                    let cat = u32_at(rec, 0x14).unwrap_or(0);
                    let node = u64_at(rec, 0x08).unwrap_or(0) as usize;
                    let list = u64_at(rec, 0x48).unwrap_or(0) as usize;
                    let n = rec.get(0x50..0x52).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize).min(16);
                    let mut listed = String::new();
                    if n > 0 && engine::plausible(list) {
                        let b = job.reader.read(list, n * 8);
                        for w in (0..b.len().saturating_sub(3)).step_by(4) {
                            let v = u32_at(&b, w).unwrap_or(0);
                            let _ = write!(listed, " {v:08x}");
                            if let Some(t) = label_text(g, v) { let _ = write!(listed, "={t:?}"); }
                        }
                    }
                    let _ = write!(extra, " [rec={:08x} shopcat={cat:08x}={:?} type={:08x} node={node:x} list{n}:{listed}]",
                        u32_at(rec, 0).unwrap_or(0), label_text(g, cat).unwrap_or_default(), u32_at(rec, 0x18).unwrap_or(0));
                    if engine::plausible(node) {
                        let e = job.nodes.entry(node).or_insert((0, String::new()));
                        e.0 += 1;
                    }
                }
                job.with_record += 1;
                let mut found = None;
                for &key in &keys {
                    if let Some(i) = loc_find(&job.loc, key) {
                        if let Some(name) = name_label(&mut job.reader, &job.loc, i) { found = Some((key, name)); break; }
                    }
                }
                let (slot, category) = category_of(g, &mut job.reader, def);
                match found {
                    Some((key, (kind, label))) => {
                        job.with_label += 1;
                        let text = label_text(g, label).unwrap_or_default();
                        if !text.is_empty() { job.with_text += 1; }
                        let _ = writeln!(out, "PART item={hash:08x} slot={slot:08x} category={category:?} record={key:08x} kind={kind:08x} label={label:08x} name={text:?}{extra}");
                        for &i in &indices {
                            let node = u64_at(&job.items, i * ITEM_SIZE + 0x08).unwrap_or(0) as usize;
                            if let Some(e) = job.nodes.get_mut(&node).filter(|e| e.1.is_empty()) { e.1 = text.clone(); }
                        }
                    }
                    None => {
                        let _ = writeln!(out, "PART item={hash:08x} slot={slot:08x} category={category:?} records={keys:08x?} label=none{extra}");
                    }
                }
            }
            Phase::Nodes => {
                // Already logged by 2.4.31: skipped.
                let Some((&node, (count, example))) = None::<(&usize, (u32, String))> else {
                    let _ = &job.nodes;
                    job.phase = Phase::Dump;
                    job.next = 0;
                    continue;
                };
                job.next += 1;
                // The node, the text behind its values, and one level of what its pointers lead to.
                let b = job.reader.read(node, 0x80);
                let mut texts = String::new();
                for w in (0..b.len().saturating_sub(3)).step_by(4) {
                    if let Some(t) = u32_at(&b, w).and_then(|v| label_text(g, v)) { let _ = write!(texts, " +{w:#x}={t:?}"); }
                }
                let _ = writeln!(out, "NODE {node:x} parts={count} example={example:?} texts:{texts} bytes={}", hex_words(&b));
                for p in (0..b.len().saturating_sub(7)).step_by(8) {
                    let target = u64_at(&b, p).unwrap_or(0) as usize;
                    if !engine::plausible(target) { continue; }
                    let s = job.reader.read(target, 0x60);
                    let mut texts = String::new();
                    for w in (0..s.len().saturating_sub(3)).step_by(4) {
                        if let Some(t) = u32_at(&s, w).and_then(|v| label_text(g, v)) { let _ = write!(texts, " +{w:#x}={t:?}"); }
                    }
                    let _ = writeln!(out, "NODE {node:x} [+{p:#x}]={target:x} texts:{texts} bytes={}", hex_words(&s));
                }
            }
            Phase::Dump => {
                let Some(&(hash, def)) = job.defs.get(job.next) else {
                    job.phase = Phase::Done;
                    message = Some(format!("Part names: done. {} parts named, {} with text loaded. Send VITrainer-PartNames.log.",
                        job.with_label, job.with_text));
                    continue;
                };
                job.next += 1;
                let (slot, _) = category_of(g, &mut job.reader, def);
                if !DUMP_SLOTS.contains(&slot) { continue; }
                let b = job.reader.read(def, 0x80);
                let _ = writeln!(out, "DEF item={hash:08x} slot={slot:08x} bytes={}", hex_words(&b));
                // Its lists: (count u32, pointer) pairs at +0x28/+0x30, +0x38/+0x40 and +0x48/+0x50.
                for (c, p) in [(0x28usize, 0x30usize), (0x38, 0x40), (0x48, 0x50)] {
                    let n = (u32_at(&b, c).unwrap_or(0) as usize).min(32);
                    let list = u64_at(&b, p).unwrap_or(0) as usize;
                    if n == 0 || !engine::plausible(list) { continue; }
                    let entries = job.reader.read(list, n * 8);
                    let _ = writeln!(out, "LIST item={hash:08x} +{p:#x} n={n} entries={}", hex_words(&entries));
                    for e in 0..entries.len() / 8 {
                        let target = u64_at(&entries, e * 8).unwrap_or(0) as usize;
                        if !engine::plausible(target) { continue; }
                        let t = job.reader.read(target, 0x40);
                        let _ = writeln!(out, "ENTRY item={hash:08x} +{p:#x}[{e}]={target:x} bytes={}", hex_words(&t));
                    }
                }
            }
            Phase::Deep => {
                let Some(&part) = DEEP.get(job.next) else {
                    job.phase = Phase::Done;
                    message = Some(String::from("Part names: done. Send VITrainer-PartNames.log."));
                    continue;
                };
                job.next += 1;
                let Some(&(_, def)) = job.defs.iter().find(|(hash, _)| *hash == part) else {
                    let _ = writeln!(out, "DEEP {part:08x} not in the table");
                    continue;
                };
                // Everything the definition leads to, three pointers deep (not code or the
                // vtables, which sit in the game's image): 0x80 bytes of each.
                let mut seen: Vec<usize> = Vec::new();
                let mut queue: Vec<(usize, String, u8)> = alloc::vec![(def, String::from("def"), 0)];
                while let Some((at, path, depth)) = queue.pop() {
                    if seen.contains(&at) || seen.len() >= 80 { continue; }
                    seen.push(at);
                    let b = job.reader.read(at, 0x80);
                    let mut texts = String::new();
                    for w in (0..b.len().saturating_sub(3)).step_by(4) {
                        if let Some(t) = u32_at(&b, w).and_then(|v| label_text(g, v)) { let _ = write!(texts, " +{w:#x}={t:?}"); }
                    }
                    let _ = writeln!(out, "DEEP {part:08x} {path}={at:x} texts:{texts} bytes={}", hex_words(&b));
                    if depth >= 3 { continue; }
                    for p in (0..b.len().saturating_sub(7)).step_by(8) {
                        let target = u64_at(&b, p).unwrap_or(0) as usize;
                        if engine::plausible(target) && target < 0x7ff0_0000_0000 {
                            queue.push((target, format!("{path}[+{p:#x}]"), depth + 1));
                        }
                    }
                }
                break;  // one part per step
            }
            Phase::Tags => {
                // Each part's tags: the list at +0x28 (count) / +0x30 (pointers to tag objects,
                // whose value is at +0x20).
                let Some(&(hash, def)) = job.defs.get(job.next) else {
                    job.tags.sort_unstable();
                    let _ = writeln!(out, "TAGS {} tag values ({} reads, {} region checks)", job.tags.len(), job.reader.reads, job.reader.queries);
                    message = Some(String::from("Part names: matching colors to paint..."));
                    // 2.4.39: how colors expand into the pieces they fit.
                    job.links.sort_unstable();
                    let _ = writeln!(out, "LINKS {}", job.links.len());
                    job.phase = Phase::Tree;
                    job.next = 0;
                    continue;
                };
                job.next += 1;
                if job.next % 10000 == 0 {
                    message = Some(format!("Part names: reading tags, {} of {} parts...", job.next, job.defs.len()));
                }
                let b = job.reader.read(def, 0x38);
                let slot = u64_at(&b, DEF_CATEGORY).map(|p| p as usize).filter(|&p| engine::plausible(p))
                    .and_then(|p| u32_at(&job.reader.read(p + CATEGORY_SLOT, 4), 0)).unwrap_or(0);
                let n = (u32_at(&b, 0x28).unwrap_or(0) as usize).min(8);
                let list = u64_at(&b, 0x30).unwrap_or(0) as usize;
                if n == 0 || !engine::plausible(list) { continue; }
                let entries = job.reader.read(list, n * 8);
                for e in 0..entries.len() / 8 {
                    let tag = u64_at(&entries, e * 8).unwrap_or(0) as usize;
                    if !engine::plausible(tag) { continue; }
                    let t = job.reader.read(tag, 0x28);
                    if let Some(value) = u32_at(&t, 0x20) {
                        job.tags.push((value, hash, slot));
                    }
                    // A tag whose entry is a list (count twice at +0x10, list at +0x18): what it lists.
                    let entry = u64_at(&t, 0x10).unwrap_or(0) as usize;
                    if engine::plausible(entry) {
                        let en = job.reader.read(entry, 0x20);
                        let (c1, c2) = (u32_at(&en, 0x10).unwrap_or(0), u32_at(&en, 0x14).unwrap_or(1));
                        let values = u64_at(&en, 0x18).unwrap_or(0) as usize;
                        if c1 == c2 && c1 > 0 && c1 <= 64 && values > 0x10000 {
                            let v = job.reader.read(values, c1 as usize * 4);
                            for i in 0..v.len() / 4 {
                                job.links.push((u32_at(&v, i * 4).unwrap_or(0), hash));
                            }
                        }
                    }
                }
            }
            Phase::Colors => {
                // The shop's colors (Respray, rims, interior) and finishes: each color's tag leads
                // (its +0x10) to an entry of (hash +0x08, count +0x10, list +0x18) whose list of
                // values names the pieces it sets; each value is matched to the parts tagged with it.
                let Some(&(hash, def)) = job.defs.get(job.next) else {
                    job.phase = Phase::Done;
                    message = Some(String::from("Part names: done. Send VITrainer-PartNames.log."));
                    continue;
                };
                job.next += 1;
                let b = job.reader.read(def, 0x38);
                let slot = u64_at(&b, DEF_CATEGORY).map(|p| p as usize).filter(|&p| engine::plausible(p))
                    .and_then(|p| u32_at(&job.reader.read(p + CATEGORY_SLOT, 4), 0)).unwrap_or(0);
                if !matches!(slot, 0xe3bf_b1ac | 0x7e46_2aec | 0x4508_0836 | 0x1b06_0a0c | 0x6991_6bd7 | 0x2e3a_cce1 | 0x3957_be3f | 0x9377_c44b) {
                    continue;
                }
                let n = (u32_at(&b, 0x28).unwrap_or(0) as usize).min(8);
                let list = u64_at(&b, 0x30).unwrap_or(0) as usize;
                if n == 0 || !engine::plausible(list) { continue; }
                let entries = job.reader.read(list, n * 8);
                let mut line = format!("COLOR item={hash:08x} slot={slot:08x}");
                for e in 0..entries.len() / 8 {
                    let tag = u64_at(&entries, e * 8).unwrap_or(0) as usize;
                    if !engine::plausible(tag) { continue; }
                    let t = job.reader.read(tag, 0x28);
                    let value = u32_at(&t, 0x20).unwrap_or(0);
                    let entry = u64_at(&t, 0x10).unwrap_or(0) as usize;
                    let _ = write!(line, " tag={value:08x}");
                    if !engine::plausible(entry) { continue; }
                    let en = job.reader.read(entry, 0x20);
                    let count = (u32_at(&en, 0x10).unwrap_or(0) as usize).min(16);
                    let values = u64_at(&en, 0x18).unwrap_or(0) as usize;
                    let _ = write!(line, " entry={:08x}x{count}[", u32_at(&en, 0x08).unwrap_or(0));
                    if count > 0 && values > 0x10000 {
                        let v = job.reader.read(values, count * 4);
                        for i in 0..v.len() / 4 {
                            let value = u32_at(&v, i * 4).unwrap_or(0);
                            let first = job.tags.partition_point(|&(t, _, _)| t < value);
                            let parts: Vec<String> = job.tags[first..].iter().take_while(|&&(t, _, _)| t == value).take(6)
                                .map(|&(_, part, slot)| format!("{part:08x}@{slot:08x}")).collect();
                            let _ = write!(line, " {value:08x}={{{}}}", parts.join(","));
                        }
                    }
                    line.push(']');
                }
                let _ = writeln!(out, "{line}");
            }
            Phase::Find => {
                if job.find_values.is_empty() {
                    // The values Skydiver's and Ladybug's tags list, and the regions holding those
                    // tags' entries and a paint piece's tag entry (where tables like them live).
                    let mut seeds = Vec::new();
                    for part in [0xcf6b_7a1bu32, 0x1ba9_4bb0, 0x3fef_f3e4, 0x3b9e_ea1d, 0x6f84_48c8] {
                        let Some(&(_, def)) = job.defs.iter().find(|(h, _)| *h == part) else { continue };
                        let b = job.reader.read(def, 0x38);
                        let list = u64_at(&b, 0x30).unwrap_or(0) as usize;
                        let tag = u64_at(&job.reader.read(list, 8), 0).unwrap_or(0) as usize;
                        let t = job.reader.read(tag, 0x28);
                        let entry = u64_at(&t, 0x10).unwrap_or(0) as usize;
                        if !engine::plausible(entry) { continue; }
                        let en = job.reader.read(entry, 0x20);
                        let _ = writeln!(out, "SEED part={part:08x} tag={tag:x} entry={entry:x} bytes={}", hex_words(&en));
                        seeds.push(entry);
                        let count = (u32_at(&en, 0x10).unwrap_or(0) as usize).min(16);
                        let values = u64_at(&en, 0x18).unwrap_or(0) as usize;
                        if count > 0 && values > 0x10000 && part >> 28 != 0x3 && part >> 28 != 0x6 {
                            let v = job.reader.read(values, count * 4);
                            for i in 0..v.len() / 4 { job.find_values.push(u32_at(&v, i * 4).unwrap_or(0)); }
                        }
                    }
                    let _ = writeln!(out, "FIND values={:08x?}", job.find_values);
                    for entry in seeds {
                        if let Some(r) = sys::query(entry) {
                            if !job.find_regions.iter().any(|&(b, _)| b == r.base) && r.size <= 0x1000_0000 {
                                let _ = writeln!(out, "REGION base={:x} size={:x}", r.base, r.size);
                                job.find_regions.push((r.base, r.size));
                            }
                        }
                    }
                    if job.find_values.is_empty() { job.find_values.push(0); }
                    job.next = 0;
                    job.find_at = 0;
                    continue;
                }
                let Some(&(base, size)) = job.find_regions.get(job.next) else {
                    job.phase = Phase::Done;
                    message = Some(String::from("Part names: done. Send VITrainer-PartNames.log."));
                    continue;
                };
                const CHUNK: usize = 0x10000;
                let at = base + job.find_at;
                let b = job.reader.read(at, CHUNK.min(size - job.find_at) + 0x40);
                for p in (0..b.len().saturating_sub(0x40)).step_by(4) {
                    let Some(w) = u32_at(&b, p) else { break };
                    if !job.find_values.contains(&w) { continue; }
                    let _ = writeln!(out, "HIT value={w:08x} at={:x} around={}", at + p, hex_words(&b[p.saturating_sub(0x10)..p + 0x30]));
                    // A 0x7ac0-style entry: hash at +0x08, count at +0x10, list at +0x18.
                    if p >= 8 {
                        let count = (u32_at(&b, p + 8).unwrap_or(0) as usize).min(32);
                        let list = u64_at(&b, p + 0x10).unwrap_or(0) as usize;
                        if count > 0 && list > 0x10000 {
                            let v = job.reader.read(list, count * 4);
                            let mut line = format!("HITLIST value={w:08x} count={count}");
                            for i in 0..v.len() / 4 {
                                let value = u32_at(&v, i * 4).unwrap_or(0);
                                let first = job.tags.partition_point(|&(t, _, _)| t < value);
                                let parts: Vec<String> = job.tags[first..].iter().take_while(|&&(t, _, _)| t == value).take(8)
                                    .map(|&(_, part, slot)| format!("{part:08x}@{slot:08x}")).collect();
                                let _ = write!(line, " {value:08x}={{{}}}", parts.join(","));
                            }
                            let _ = writeln!(out, "{line}");
                        }
                    }
                }
                job.find_at += CHUNK;
                if job.find_at >= size { job.next += 1; job.find_at = 0; }
                break;
            }
            Phase::Tree => {
                // Roots: Skydiver as a Respray color, a rim color and an interior color, a finish;
                // and the Sultan's rim pieces, the paint pieces the shop fitted, the premix part.
                // 2.4.40: rim colors. Named rim colors (Ice, Pearl, Yacht, Powder, Chalk), rim
                // finishes (Anodized, Gloss, Metallic, Satin Solid, Satin Metallic, Matte Solid,
                // Matte Metallic), rim styles (Color fill...), unnamed rim colorways that list the
                // Sultan's rim pieces, and those pieces.
                const ROOTS: &[u32] = &[
                    0x4505_b254, 0x562a_ba06, 0x8edb_fb32, 0xb0ca_03ad, 0xdf1e_a257,
                    0x3d0e_5521, 0x11b1_91f9, 0x1859_188f, 0x10a3_65c5, 0x1d81_117e, 0xc377_1857, 0x9020_33b9,
                    0x0f87_719e, 0x34a5_3123, 0x3dbb_7747,
                    0x13d9_9286, 0x1a38_05bf, 0x94bb_e9d5, 0xb378_4df6, 0xe530_c734, 0x36d3_732a,
                    0x6c59_d549, 0x80de_a2ce,
                ];
                let Some(&root) = ROOTS.get(job.next) else {
                    job.phase = Phase::Done;
                    message = Some(String::from("Part names: done. Send VITrainer-PartNames.log."));
                    continue;
                };
                job.next += 1;
                let find = |defs: &[(u32, usize)], h: u32| defs.binary_search_by_key(&h, |&(k, _)| k).ok().map(|i| defs[i].1)
                    .or_else(|| defs.iter().find(|(k, _)| *k == h).map(|&(_, d)| d));
                // Down: what each part's tags list, three levels.
                let mut stack: Vec<(u32, u8)> = alloc::vec![(root, 0)];
                let mut seen: Vec<u32> = Vec::new();
                while let Some((part, depth)) = stack.pop() {
                    if seen.contains(&part) || seen.len() > 60 { continue; }
                    seen.push(part);
                    let pad = "  ".repeat(depth as usize);
                    let Some(def) = find(&job.defs, part) else {
                        let first = job.tags.partition_point(|&(t, _, _)| t < part);
                        let carriers: Vec<String> = job.tags[first..].iter().take_while(|&&(t, _, _)| t == part).take(12)
                            .map(|&(_, p, s)| format!("{p:08x}@{s:08x}")).collect();
                        let _ = writeln!(out, "TREE {root:08x} {pad}{part:08x} (not a part) carried by [{}]", carriers.join(", "));
                        continue;
                    };
                    let b = job.reader.read(def, 0x38);
                    let slot = u64_at(&b, DEF_CATEGORY).map(|p| p as usize).filter(|&p| engine::plausible(p))
                        .and_then(|p| u32_at(&job.reader.read(p + CATEGORY_SLOT, 4), 0)).unwrap_or(0);
                    let n = (u32_at(&b, 0x28).unwrap_or(0) as usize).min(8);
                    let list = u64_at(&b, 0x30).unwrap_or(0) as usize;
                    let mut line = format!("TREE {root:08x} {pad}{part:08x}@{slot:08x}");
                    let mut children = Vec::new();
                    if n > 0 && engine::plausible(list) {
                        let entries = job.reader.read(list, n * 8);
                        for e in 0..entries.len() / 8 {
                            let tag = u64_at(&entries, e * 8).unwrap_or(0) as usize;
                            if !engine::plausible(tag) { continue; }
                            let t = job.reader.read(tag, 0x28);
                            let value = u32_at(&t, 0x20).unwrap_or(0);
                            let entry = u64_at(&t, 0x10).unwrap_or(0) as usize;
                            let en = if engine::plausible(entry) { job.reader.read(entry, 0x20) } else { Vec::new() };
                            let _ = write!(line, " tag={value:08x}[{}]", hex_words(&en));
                            let (c1, c2) = (u32_at(&en, 0x10).unwrap_or(0), u32_at(&en, 0x14).unwrap_or(1));
                            let values = u64_at(&en, 0x18).unwrap_or(0) as usize;
                            if c1 == c2 && c1 > 0 && c1 <= 64 && values > 0x10000 {
                                let v = job.reader.read(values, c1 as usize * 4);
                                for i in 0..v.len() / 4 { children.push(u32_at(&v, i * 4).unwrap_or(0)); }
                            }
                        }
                    }
                    // Up: which parts list this one.
                    let first = job.links.partition_point(|&(c, _)| c < part);
                    let parents: Vec<String> = job.links[first..].iter().take_while(|&&(c, _)| c == part).take(12)
                        .map(|&(_, p)| format!("{p:08x}")).collect();
                    let _ = writeln!(out, "{line} listed_by=[{}]", parents.join(", "));
                    if depth < 3 {
                        for c in children.into_iter().rev() { stack.push((c, depth + 1)); }
                    }
                }
                break;
            }
            Phase::Done => break,
        }
    }
    if !out.is_empty() { let _ = job.file.write_all(out.as_bytes()); }
    let done = matches!(job.phase, Phase::Done);
    if done {
        let _ = job.file.flush();
        *state = None;
    }
    drop(state);
    if let Some(m) = message { super::say(g, &m); }
    !done
}

pub fn start(g: &Game<'_>) -> Result<()> {
    if active() { return Ok(()); }
    let (file, _) = host::HostAppend::open(&path()).map_err(|_| Error::Refused("could not open the part names log"))?;
    let _ = file.write_all(format!("\n=== PART NAMES {} ms; build {:08x} ===\n", g.now_ms(), link::game_timestamp()).as_bytes());
    let fail = |why: String| {
        let _ = file.write_all(format!("couldn't start: {why}\n").as_bytes());
        let _ = file.flush();
        super::say(g, &format!("Part names: {why}. Send VITrainer-PartNames.log."));
    };
    let table = match table() { Ok(t) => t, Err(why) => { fail(why); return Ok(()); } };
    let db = match item_db() { Ok(d) => d, Err(why) => { fail(why); return Ok(()); } };
    let items = match db_array(db, ITEM_RECORDS, ITEM_SIZE, "item records") { Ok(i) => i, Err(why) => { fail(why); return Ok(()); } };
    let loc = match db_array(db, LOC_RECORDS, LOC_SIZE, "item localization") { Ok(l) => l, Err(why) => { fail(why); return Ok(()); } };
    let mut keys: Vec<(u32, u32)> = items.chunks_exact(ITEM_SIZE).enumerate()
        .filter_map(|(i, r)| Some((u32_at(r, ITEM_PART).filter(|&p| p != 0)?, i as u32))).collect();
    keys.sort_unstable();
    let _ = file.write_all(format!("TABLE list={:x} count={} base={:x}; ITEMS {} records, {} with a part; LOCALIZATION {} records\n",
        table.0, table.1, table.2, items.len() / ITEM_SIZE, keys.len(), loc.len() / LOC_SIZE).as_bytes());
    *JOB.lock() = Some(Job { file, defs: Vec::with_capacity(table.1), table, keys, items, tags: Vec::new(), find_regions: Vec::new(), find_at: 0, find_values: Vec::new(), links: Vec::new(), nodes: alloc::collections::BTreeMap::new(), loc, reader: Reader::new(), next: 0,
        phase: Phase::Collect, with_record: 0, with_label: 0, with_text: 0 });
    g.every(STEP_MS, |g| Ok(if step(g) { zrox::Flow::Continue } else { zrox::Flow::Stop }));
    super::say(g, "Listing every vehicle part with its name (reads only). A notification says when it's done.");
    Ok(())
}
