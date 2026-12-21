//! Minimal read-only pack-streaming & character-identification shim for
//! `undress` and `wardrobe` when running inside VITrainer.
//!
//! Installs ZERO character-swap hooks (`dress`, `build`, `repeat`, `session`).
//! Only hooks `RVA_EVERY_FRAME_STREAM` (`0x00C4_CE10`, chained cleanly) to stream
//! Mandy/Vicki/Dancer clothing & nude packs on demand when Undress or Mandy & Vicki
//! Wardrobe requests them, and identifies whether the live player ped is Lucia,
//! Mandy, or Vicki from worn body pieces so it works seamlessly with VITrainer's
//! own Character Swap.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::undress_log::read;

const RVA_EVERY_FRAME_STREAM: usize = 0x00C4_CE10;
const ENTRY_EVERY_FRAME_STREAM: &[u8] =
    &[0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x05, 0x15, 0xDF, 0xD5, 0x08];
const RIP_REL_EVERY_FRAME_STREAM: &[usize] = &[7];

const RVA_DEFAULT_LOOK: usize = 0x05B5_6080;
const RVA_LOAD_LOOK: usize = 0x05BA_FA20;
const RVA_PLAYER_PED: usize = 0x0AB5_6E38;
const RVA_COMP_MUL: usize = 0x0ABB_EECC;
const RVA_COMP_TABLE: usize = 0x0ABB_EED8;
const RVA_COMP_POOL: usize = 0x0ABB_EEE8;

const RVA_MAP_COUNT: usize = 0x076D_5CD4;
const RVA_MAP_BUCKETS: usize = 0x076D_5CD8;
const RVA_IN_USE: usize = 0x076D_5CC0;
const RVA_RECORDS: usize = 0x076D_5C98;
const RVA_STRIDE: usize = 0x076D_5CA0;
const BUCKET_STRIDE: usize = 0x58;
const NO_MODEL: u32 = 0x003F_FFFF;
const RECORD_WARDROBE: usize = 0x21C;

const LUCIA_KEY: u64 = 0x6B13_B6B4_3F95_9856;
const MANDY_KEY: u64 = 0x9546_0BFD_B390_7738;
const VICKI_KEY: u64 = 0x6307_3D1E_E4A0_783A;
const MANDY_NIPPLE_KEY: u64 = 0x60C2_ED33_168C_A0AB;
const VICKI_GENITAL_KEY: u64 = 0x701B_45EC_E9EE_F895;

const MANDY_BODYUPPERS: u32 = 0x806B_7D17;
const MANDY_BODYLOWERS: u32 = 0x2D33_8191;
const VICKI_BODYUPPERS: u32 = 0x0E90_6361;
const VICKI_BODYLOWERS: u32 = 0x322B_75C7;

static BASE: AtomicUsize = AtomicUsize::new(0);
static ORIG_EVERY_FRAME: AtomicUsize = AtomicUsize::new(0);

static REQ_OWN_LUCIA: AtomicBool = AtomicBool::new(false);
static REQ_MANDY_NIPPLE: AtomicBool = AtomicBool::new(false);
static REQ_VICKI_GENITAL: AtomicBool = AtomicBool::new(false);
static REQ_PACK: [AtomicBool; 4] = [
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
];
static LOADED_PACK: [AtomicBool; 4] = [
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
    AtomicBool::new(false),
];
static LOADED_MANDY_NIPPLE: AtomicBool = AtomicBool::new(false);
static LOADED_VICKI_GENITAL: AtomicBool = AtomicBool::new(false);

pub struct CharacterInfo {
    pub id: &'static str,
    pub key: u64,
}

const CHAR_LUCIA: CharacterInfo = CharacterInfo { id: "lucia", key: 0 };
const CHAR_MANDY: CharacterInfo = CharacterInfo { id: "mandy", key: MANDY_KEY };
const CHAR_VICKI: CharacterInfo = CharacterInfo { id: "vicki", key: VICKI_KEY };

fn detect_live_female_character() -> &'static CharacterInfo {
    let b = BASE.load(Ordering::Acquire);
    if b == 0 {
        return &CHAR_LUCIA;
    }
    let Some(ped) = read::<usize>(b + RVA_PLAYER_PED).filter(|&p| p != 0) else {
        return &CHAR_LUCIA;
    };
    let Some(handle) = read::<u32>(ped + 0x9C) else {
        return &CHAR_LUCIA;
    };
    if (handle & 0x3E_0000) != 0x6_0000 {
        return &CHAR_LUCIA;
    }
    let mul = read::<u32>(b + RVA_COMP_MUL).unwrap_or(0);
    let idx = ((handle & 0x1_FFFF).wrapping_mul(mul)).wrapping_add(7) as usize;
    let Some(table) = read::<usize>(b + RVA_COMP_TABLE).filter(|&p| p != 0) else {
        return &CHAR_LUCIA;
    };
    let Some(e) = read::<u16>(table + idx * 2).filter(|&e| e != 0xFFFF) else {
        return &CHAR_LUCIA;
    };
    let Some(pool) = read::<usize>(b + RVA_COMP_POOL).filter(|&p| p != 0) else {
        return &CHAR_LUCIA;
    };
    let Some(stride) = read::<u64>(pool + 0x78) else { return &CHAR_LUCIA };
    let Some(first) = read::<u64>(pool + 0x70) else { return &CHAR_LUCIA };
    let v = (e as u64).wrapping_mul(stride).wrapping_add(first) as usize;
    let count = read::<u32>(v + 0x160).unwrap_or(0).min(200) as usize;
    for i in 0..count {
        let Some(page) = read::<usize>(v + 0x168 + (i / 3) * 8).filter(|&p| p != 0) else {
            continue;
        };
        let entry = page + (i % 3) * 0x28;
        let Some(item_ptr) = read::<usize>(entry + 8).filter(|&p| p != 0) else {
            continue;
        };
        let Some(item_hash) = read::<u32>(item_ptr) else { continue };
        if item_hash == MANDY_BODYUPPERS || item_hash == MANDY_BODYLOWERS {
            return &CHAR_MANDY;
        }
        if item_hash == VICKI_BODYUPPERS || item_hash == VICKI_BODYLOWERS {
            return &CHAR_VICKI;
        }
    }
    &CHAR_LUCIA
}

pub mod settings {
    use super::{CharacterInfo, detect_live_female_character};

    pub fn restore() -> bool {
        false
    }

    pub fn character(_lead: usize) -> &'static CharacterInfo {
        detect_live_female_character()
    }
}

pub fn lucia_plays_as() -> u64 {
    detect_live_female_character().key
}

pub fn wear_vicki_nude_base() {
    load_wardrobe_pack(2);
    load_vicki_genital_files();
}

pub fn load_mandy_nipple_files() {
    REQ_MANDY_NIPPLE.store(true, Ordering::Release);
}

pub fn load_vicki_genital_files() {
    REQ_VICKI_GENITAL.store(true, Ordering::Release);
}

pub fn load_own_look_files(lead: usize) {
    if lead == 0 {
        REQ_OWN_LUCIA.store(true, Ordering::Release);
    }
}

pub fn load_wardrobe_pack(pack: u8) {
    if let Some(flag) = REQ_PACK.get(pack as usize) {
        flag.store(true, Ordering::Release);
    }
}

fn lookup_model(base: usize, key: u64) -> Option<(u32, usize)> {
    if base == 0 || key == 0 {
        return None;
    }
    let buckets = u64::from(read::<u32>(base + RVA_MAP_COUNT)?);
    if buckets == 0 {
        return None;
    }
    let bucket = base + RVA_MAP_BUCKETS + (key % buckets) as usize * BUCKET_STRIDE;
    let entries = (read::<u32>(bucket + 4)? as usize).min(1 << 20);
    let keys = read::<usize>(bucket + 8)?;
    let numbers = read::<usize>(bucket + 0x18)?;
    let idx = (0..entries).find(|&i| read::<u64>(keys + i * 8) == Some(key))?;
    let number = read::<u32>(numbers + idx * 4)? & NO_MODEL;
    if number == NO_MODEL {
        return None;
    }
    let in_use = read::<usize>(base + RVA_IN_USE)?;
    if (read::<u8>(in_use + (number >> 3) as usize)? >> (number & 7)) & 1 == 0 {
        return None;
    }
    let records = read::<usize>(base + RVA_RECORDS)?;
    let stride = read::<u32>(base + RVA_STRIDE)? as usize;
    let record = read::<usize>(records + number as usize * stride)?;
    (record >= 0x1_0000).then_some((number, record))
}

unsafe fn look_of(base: usize, model_num: u32, idx: usize) -> ([u8; 16], u32) {
    type DefaultLookFn = unsafe extern "C" fn(*mut u8, u32, u32);
    let f: DefaultLookFn = unsafe { std::mem::transmute(base + RVA_DEFAULT_LOOK) };
    let mut out = [0u8; 16];
    unsafe { f(out.as_mut_ptr(), model_num, idx as u32) };
    let under = u32::from_le_bytes([out[4], out[5], out[6], out[7]]);
    (out, under)
}

unsafe fn ask_files(base: usize, model_num: u32, look_ptr: usize) {
    type LoadLookFn = unsafe extern "C" fn(*mut u8, u32, *const u8, u8);
    let f: LoadLookFn = unsafe { std::mem::transmute(base + RVA_LOAD_LOOK) };
    let out: &'static mut [u8; 0x40] = Box::leak(Box::new([0u8; 0x40]));
    unsafe { f(out.as_mut_ptr(), model_num, look_ptr as *const u8, 1) };
}

unsafe fn ask_all_looks(base: usize, lucia_num: u32, src_key: u64, label: &str) {
    let Some((src_num, src_rec)) = lookup_model(base, src_key) else {
        return;
    };
    let filed = read::<u32>(src_rec + RECORD_WARDROBE).unwrap_or(0);
    let mut count = 0usize;
    let mut first = 0u32;
    while count < 64 {
        let (l, under) = unsafe { look_of(base, src_num, count) };
        let id = u32::from_le_bytes([l[0], l[1], l[2], l[3]]);
        if (filed != 0 && under != filed) || (count > 0 && id == first) {
            break;
        }
        if count == 0 {
            first = id;
        }
        let kept: &'static mut [u8; 16] = Box::leak(Box::new(l));
        unsafe {
            ask_files(base, lucia_num, kept.as_ptr() as usize);
            if src_num != lucia_num {
                ask_files(base, src_num, kept.as_ptr() as usize);
            }
        }
        count += 1;
    }
    tracing::info!("undress-wardrobe[stream]: requested {count} look(s) for {label} ({src_key:#018x})");
}

extern "win64" fn hook_every_frame_stream() {
    let base = BASE.load(Ordering::Acquire);
    if base != 0 {
        let any_req = REQ_OWN_LUCIA.load(Ordering::Relaxed)
            || REQ_MANDY_NIPPLE.load(Ordering::Relaxed)
            || REQ_VICKI_GENITAL.load(Ordering::Relaxed)
            || REQ_PACK.iter().any(|f| f.load(Ordering::Relaxed));
        if any_req {
            if let Some((lucia_num, _)) = lookup_model(base, LUCIA_KEY) {
                if REQ_OWN_LUCIA.swap(false, Ordering::AcqRel) {
                    unsafe { ask_all_looks(base, lucia_num, LUCIA_KEY, "Lucia") };
                }
                if REQ_MANDY_NIPPLE.swap(false, Ordering::AcqRel)
                    && !LOADED_MANDY_NIPPLE.swap(true, Ordering::AcqRel)
                {
                    unsafe { ask_all_looks(base, lucia_num, MANDY_NIPPLE_KEY, "Mandy-nipples") };
                }
                if REQ_VICKI_GENITAL.swap(false, Ordering::AcqRel)
                    && !LOADED_VICKI_GENITAL.swap(true, Ordering::AcqRel)
                {
                    unsafe { ask_all_looks(base, lucia_num, VICKI_GENITAL_KEY, "Vicki-genitals") };
                }
                for (i, &(key, label)) in [
                    (LUCIA_KEY, "Lucia"),
                    (MANDY_KEY, "Mandy"),
                    (VICKI_KEY, "Vicki"),
                    (MANDY_NIPPLE_KEY, "Dancer"),
                ]
                .iter()
                .enumerate()
                {
                    if REQ_PACK[i].swap(false, Ordering::AcqRel)
                        && !LOADED_PACK[i].swap(true, Ordering::AcqRel)
                    {
                        unsafe { ask_all_looks(base, lucia_num, key, label) };
                    }
                }
            }
        }
    }

    let orig = ORIG_EVERY_FRAME.load(Ordering::Acquire);
    if orig != 0 {
        let f: extern "win64" fn() = unsafe { std::mem::transmute(orig) };
        f();
    }
}

pub fn install(base: usize) {
    BASE.store(base, Ordering::Release);
    match bbc_mods::host::detour_rip(
        base + RVA_EVERY_FRAME_STREAM,
        ENTRY_EVERY_FRAME_STREAM,
        RIP_REL_EVERY_FRAME_STREAM,
        hook_every_frame_stream as *const () as usize,
        &ORIG_EVERY_FRAME,
    ) {
        Ok(()) => tracing::info!("undress-wardrobe[stream]: pack-streaming hook placed cleanly"),
        Err(e) => tracing::warn!("undress-wardrobe[stream]: streaming hook skipped: {e}"),
    }
}
