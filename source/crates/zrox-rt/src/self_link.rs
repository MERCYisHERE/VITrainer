//! Linking a mod into the running game from inside the process: what the VITrainer launcher
//! (and `zrox-patch` before it) did from outside, done by the mod itself once the VITrainer core
//! has loaded it as a plug-in.
//!
//! The core loads the mod DLL with the system loader (which maps and relocates it; a Z-ROX mod has
//! no imports and no entry point), tells it where the game image is, and the mod then:
//!
//! 1. checks the image is the supported build ([`check_image`]);
//! 2. finds the game's import slots for [`IMPORTS`] in its import directory, or uses the
//!    verified slots from the executable on disk if the runner omitted import metadata;
//! 3. fills its own link block ([`crate::hot::fill_link`]) with the game's base, timestamp,
//!    import slots, its settings, and as `hook_resume` a trampoline that runs the hooked
//!    function's moved prologue and jumps back into it ([`trampoline`]);
//! 4. writes a `jmp` to its hook entry over that prologue ([`site_jump`]).
//!
//! Everything here works on plain memory and is unit-tested on fake images.

use core::ptr::read_unaligned;

use zrox_layout::{game::SUPPORTED, Build, Image, Mismatch, IMPORTS, IMPORT_COUNT};

/// A mapped game image read through its RVAs (the image as the loader laid it out).
pub struct Mapped {
    pub base: usize,
    pub size: usize,
}

impl Image for Mapped {
    fn read(&self, rva: u32, len: usize) -> Option<&[u8]> {
        let end = (rva as usize).checked_add(len)?;
        if end > self.size {
            return None;
        }
        // SAFETY: inside the mapped image (the caller's promise in `Mapped`'s use).
        Some(unsafe { core::slice::from_raw_parts((self.base + rva as usize) as *const u8, len) })
    }
}

/// Why the game's imports couldn't be resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportError {
    /// The image has no PE headers or no import directory where they should be.
    NoImportDirectory,
    /// The import names are gone (no lookup table): the loader overwrote them.
    NoNames,
    /// The game doesn't import this function.
    Missing(usize),
    /// There is no fallback table for this game image.
    UnverifiedImage,
    /// The process memory protections couldn't be queried before linking.
    MemoryQueryUnavailable,
    /// A required slot is unreadable or has no executable target.
    UnresolvedSlot(&'static str),
}

fn ascii_eq_ignore_case(a: &[u8], b: &str) -> bool {
    a.len() == b.len() && a.iter().zip(b.bytes()).all(|(x, y)| x.to_ascii_lowercase() == y.to_ascii_lowercase())
}

/// The NUL-terminated name at `p`, at most `max` bytes.
///
/// # Safety
/// `p` must be readable up to its NUL or `max` bytes.
unsafe fn c_name<'a>(p: *const u8, max: usize) -> &'a [u8] {
    let mut n = 0;
    while n < max && *p.add(n) != 0 {
        n += 1;
    }
    core::slice::from_raw_parts(p, n)
}

/// The address of the game's import slot for each of [`IMPORTS`], from the import directory of the
/// image mapped at `base` (`size` bytes).
///
/// # Safety
/// `base..base + size` must be a mapped PE32+ image, readable.
pub unsafe fn resolve_imports(base: usize, size: usize) -> Result<[u64; IMPORT_COUNT], ImportError> {
    let img = Mapped { base, size };
    let rd16 = |rva: u32| img.read(rva, 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let rd32 = |rva: u32| img.read(rva, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let rd64 = |rva: u32| img.read(rva, 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
    if rd16(0) != Some(0x5A4D) {
        return Err(ImportError::NoImportDirectory);
    }
    let nt = rd32(0x3C).ok_or(ImportError::NoImportDirectory)?;
    if rd32(nt) != Some(0x4550) || rd16(nt + 0x18) != Some(0x20B) {
        return Err(ImportError::NoImportDirectory);
    }
    // PE32+: the data directories start at optional header + 112; the import table is entry 1.
    let dirs = nt + 0x18 + 112;
    let count = rd32(nt + 0x18 + 108).unwrap_or(0);
    if count < 2 {
        return Err(ImportError::NoImportDirectory);
    }
    let table = rd32(dirs + 8).unwrap_or(0);
    if table == 0 {
        return Err(ImportError::NoImportDirectory);
    }
    let mut out = [0u64; IMPORT_COUNT];
    let mut found = [false; IMPORT_COUNT];
    let mut names_seen = false;
    for d in 0..4096u32 {
        let desc = table + d * 20;
        let (Some(lookup), Some(name), Some(first)) = (rd32(desc), rd32(desc + 12), rd32(desc + 16)) else {
            return Err(ImportError::NoImportDirectory);
        };
        if lookup == 0 && name == 0 && first == 0 {
            break;
        }
        if name == 0 || name as usize >= size || first == 0 {
            continue;
        }
        let dll = c_name((base + name as usize) as *const u8, (size - name as usize).min(256));
        let wanted: [bool; IMPORT_COUNT] = core::array::from_fn(|i| ascii_eq_ignore_case(dll, IMPORTS[i].0));
        if !wanted.iter().any(|&w| w) {
            continue;
        }
        if lookup == 0 {
            // Only the slots, which the loader has filled: the names are gone.
            continue;
        }
        names_seen = true;
        for t in 0..65536u32 {
            let Some(thunk) = rd64(lookup + t * 8) else { break };
            if thunk == 0 {
                break;
            }
            if thunk & (1 << 63) != 0 {
                continue; // by ordinal
            }
            let hint_name = (thunk & 0x7FFF_FFFF) as usize + 2;
            if hint_name >= size {
                continue;
            }
            let func = c_name((base + hint_name) as *const u8, (size - hint_name).min(256));
            for i in 0..IMPORT_COUNT {
                if wanted[i] && !found[i] && func == IMPORTS[i].1.as_bytes() {
                    out[i] = (base + first as usize + t as usize * 8) as u64;
                    found[i] = true;
                }
            }
        }
    }
    if let Some(i) = found.iter().position(|&f| !f) {
        return Err(if names_seen { ImportError::Missing(i) } else { ImportError::NoNames });
    }
    Ok(out)
}

/// Uses the disk-verified slots when a runner mapped the IAT without the import names.
///
/// Call only after [`check_image`] succeeds for the supported build.
pub fn resolve_verified_slots(img: &Mapped, timestamp: u32) -> Result<[u64; IMPORT_COUNT], ImportError> {
    if timestamp != SUPPORTED.timestamp || !SUPPORTED.matches_image_size(img.size as u32) {
        return Err(ImportError::UnverifiedImage);
    }
    let query = crate::sys::startup_memory_query().ok_or(ImportError::MemoryQueryUnavailable)?;
    let mut slots = [0u64; IMPORT_COUNT];
    for (index, &rva) in zrox_layout::game::REQUIRED_IMPORT_RVAS.iter().enumerate() {
        let slot = img.base + rva as usize;
        let invalid = ImportError::UnresolvedSlot(IMPORTS[index].1);
        if !query(slot).is_some_and(|region| {
            region.readable() && slot + 8 <= region.base.saturating_add(region.size)
        }) {
            return Err(invalid);
        }
        let bytes = img.read(rva, 8).ok_or(invalid)?;
        let target = u64::from_le_bytes(bytes.try_into().unwrap()) as usize;
        if !query(target).is_some_and(|region| region.executable()) {
            return Err(invalid);
        }
        slots[index] = slot as u64;
    }
    Ok(slots)
}

/// Checks the mapped image is the supported build: its size, and the bytes at the hook. Returns
/// the other sites whose bytes differ in memory (something else in the game, such as another mod,
/// may have patched them; the runtime's own installers check their sites again before using them).
pub fn check_image(build: &Build, img: &Mapped, timestamp: u32) -> Result<usize, Mismatch> {
    if timestamp != build.timestamp {
        return Err(Mismatch::Timestamp { found: timestamp });
    }
    if !build.matches_image_size(img.size as u32) {
        return Err(Mismatch::SizeOfImage { found: img.size as u32 });
    }
    let hook = build.input_dispatch;
    if !hook.shape_ok() {
        return Err(Mismatch::HookShape(hook.site));
    }
    if img.read(hook.site.rva, hook.site.bytes.len()) != Some(hook.site.bytes) {
        return Err(Mismatch::Site(hook.site));
    }
    Ok(build
        .sites
        .iter()
        .filter(|s| s.is_known() && img.read(s.rva, s.bytes.len()) != Some(s.bytes))
        .count())
}

/// The supported build's hook: its RVA and how many prologue bytes move.
pub fn hook_site() -> (u32, usize) {
    match SUPPORTED.input_dispatch.kind {
        zrox_layout::HookKind::Prologue { len } => (SUPPORTED.input_dispatch.site.rva, len as usize),
        zrox_layout::HookKind::Branch => (SUPPORTED.input_dispatch.site.rva, 0),
    }
}

/// `jmp qword ptr [rip + 0]` followed by the target: an absolute jump anywhere (14 bytes).
pub fn abs_jump(to: u64) -> [u8; 14] {
    let mut j = [0u8; 14];
    j[..6].copy_from_slice(&[0xFF, 0x25, 0, 0, 0, 0]);
    j[6..].copy_from_slice(&to.to_le_bytes());
    j
}

/// The code a hook needs, on one page near the game: at offset 0 the trampoline (the moved
/// prologue, then a jump back to `site + moved.len()`), at [`RELAY_AT`] a jump to the hook entry.
pub const RELAY_AT: usize = 32;

/// Builds that page's bytes (at most 64).
pub fn hook_page(moved: &[u8], site: u64, entry: u64) -> [u8; 64] {
    let mut page = [0xCCu8; 64];
    page[..moved.len()].copy_from_slice(moved);
    page[moved.len()..moved.len() + 14].copy_from_slice(&abs_jump(site + moved.len() as u64));
    page[RELAY_AT..RELAY_AT + 14].copy_from_slice(&abs_jump(entry));
    page
}

/// The sixteen bytes to write at the (sixteen-aligned) site: `jmp rel32` to `relay`, then the
/// site's own bytes after the jump. `None` when `relay` is out of `rel32` reach.
pub fn site_jump(original: [u8; 16], site: u64, relay: u64) -> Option<[u8; 16]> {
    let delta = i32::try_from(relay as i128 - (site as i128 + 5)).ok()?;
    let mut b = original;
    b[0] = 0xE9;
    b[1..5].copy_from_slice(&delta.to_le_bytes());
    Some(b)
}

/// Reads 16 bytes at `p`.
///
/// # Safety
/// `p` must be readable for 16 bytes.
pub unsafe fn read16(p: usize) -> [u8; 16] {
    read_unaligned(p as *const [u8; 16])
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// A fake mapped image with an import directory naming every one of [`IMPORTS`], plus one
    /// unrelated DLL and an import by ordinal.
    fn fake_image() -> (alloc::vec::Vec<u8>, alloc::vec::Vec<u32>) {
        let mut img = vec![0u8; 0x20000];
        img[0..2].copy_from_slice(b"MZ");
        img[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        img[0x80..0x84].copy_from_slice(b"PE\0\0");
        img[0x98..0x9A].copy_from_slice(&0x20Bu16.to_le_bytes());
        img[0x98 + 108..0x98 + 112].copy_from_slice(&16u32.to_le_bytes());
        let dirs = 0x98 + 112;
        let table = 0x1000u32;
        img[dirs + 8..dirs + 12].copy_from_slice(&table.to_le_bytes());
        // Group the imports by DLL.
        let mut dlls: alloc::vec::Vec<&str> = alloc::vec::Vec::new();
        for (d, _) in IMPORTS {
            if !dlls.iter().any(|x| x.eq_ignore_ascii_case(d)) {
                dlls.push(d);
            }
        }
        dlls.insert(0, "UNRELATED.dll");
        let mut strings = 0x4000usize;
        let mut thunks = 0x8000usize;
        let mut iat = 0xC000usize;
        let mut slots = vec![0u32; IMPORT_COUNT];
        for (n, dll) in dlls.iter().enumerate() {
            let desc = table as usize + n * 20;
            let name_rva = strings;
            // Upper-case DLL names: matched without case.
            let upper = dll.to_ascii_uppercase();
            img[strings..strings + upper.len()].copy_from_slice(upper.as_bytes());
            strings += upper.len() + 1;
            let lookup = thunks;
            let first = iat;
            // An import by ordinal first.
            img[thunks..thunks + 8].copy_from_slice(&(1u64 << 63 | 7).to_le_bytes());
            thunks += 8;
            iat += 8;
            for (i, (d, f)) in IMPORTS.iter().enumerate() {
                if !d.eq_ignore_ascii_case(dll) {
                    continue;
                }
                let hn = strings;
                img[hn + 2..hn + 2 + f.len()].copy_from_slice(f.as_bytes());
                strings += f.len() + 3;
                img[thunks..thunks + 8].copy_from_slice(&(hn as u64).to_le_bytes());
                slots[i] = iat as u32;
                thunks += 8;
                iat += 8;
            }
            thunks += 8; // terminator
            iat += 8;
            img[desc..desc + 4].copy_from_slice(&(lookup as u32).to_le_bytes());
            img[desc + 12..desc + 16].copy_from_slice(&(name_rva as u32).to_le_bytes());
            img[desc + 16..desc + 20].copy_from_slice(&(first as u32).to_le_bytes());
        }
        (img, slots)
    }

    #[test]
    fn finds_every_import_slot_in_a_mapped_image() {
        let (img, slots) = fake_image();
        let base = img.as_ptr() as usize;
        let got = unsafe { resolve_imports(base, img.len()) }.unwrap();
        for i in 0..IMPORT_COUNT {
            assert_eq!(got[i], (base + slots[i] as usize) as u64, "{:?}", IMPORTS[i]);
        }
    }

    #[test]
    fn a_missing_import_or_lost_names_is_an_error() {
        let (mut img, _) = fake_image();
        // Rename the last function of the table.
        let (_, f) = IMPORTS[IMPORT_COUNT - 1];
        let at = img.windows(f.len()).rposition(|w| w == f.as_bytes()).unwrap();
        img[at] = b'#';
        let base = img.as_ptr() as usize;
        assert_eq!(unsafe { resolve_imports(base, img.len()) }, Err(ImportError::Missing(IMPORT_COUNT - 1)));
        // No lookup tables at all: the names are gone.
        let (mut img, _) = fake_image();
        for d in 0..64 {
            let desc = 0x1000 + d * 20;
            img[desc..desc + 4].copy_from_slice(&0u32.to_le_bytes());
        }
        let base = img.as_ptr() as usize;
        assert_eq!(unsafe { resolve_imports(base, img.len()) }, Err(ImportError::NoNames));
        // Not an image.
        let junk = vec![0u8; 0x1000];
        assert_eq!(unsafe { resolve_imports(junk.as_ptr() as usize, junk.len()) }, Err(ImportError::NoImportDirectory));
    }

    #[test]
    fn hook_code_moves_the_prologue_and_jumps_back() {
        let (rva, len) = hook_site();
        assert_eq!(rva, 0x01BA_E8B0);
        assert_eq!(len, 7);
        assert_eq!(rva % 16, 0, "the site must take one sixteen-byte write");
        let site = 0x1_4000_0000u64 + rva as u64;
        let moved = &SUPPORTED.input_dispatch.site.bytes[..len];
        let page = hook_page(moved, site, 0xDEAD_BEEF_0000);
        assert_eq!(&page[..7], moved);
        assert_eq!(&page[7..13], &[0xFF, 0x25, 0, 0, 0, 0]);
        assert_eq!(u64::from_le_bytes(page[13..21].try_into().unwrap()), site + 7);
        assert_eq!(&page[RELAY_AT..RELAY_AT + 6], &[0xFF, 0x25, 0, 0, 0, 0]);
        assert_eq!(u64::from_le_bytes(page[RELAY_AT + 6..RELAY_AT + 14].try_into().unwrap()), 0xDEAD_BEEF_0000);
        let original: [u8; 16] = SUPPORTED.input_dispatch.site.bytes[..16].try_into().unwrap();
        let relay = site + 0x1000_0000;
        let j = site_jump(original, site, relay).unwrap();
        assert_eq!(j[0], 0xE9);
        assert_eq!(i32::from_le_bytes(j[1..5].try_into().unwrap()) as i64, 0x1000_0000 - 5);
        assert_eq!(&j[5..], &original[5..]);
        assert!(site_jump(original, site, site + 0x9000_0000).is_none());
    }

    #[test]
    fn image_checks_size_timestamp_and_the_hook() {
        let mut img = vec![0u8; 0x0200_0000];
        let (rva, _) = hook_site();
        let hook = SUPPORTED.input_dispatch.site.bytes;
        img[rva as usize..rva as usize + hook.len()].copy_from_slice(hook);
        let small = Build { size_of_image: img.len() as u32, sites: &[], vtable_slots: &[], ..SUPPORTED };
        let m = Mapped { base: img.as_ptr() as usize, size: img.len() };
        assert_eq!(check_image(&small, &m, SUPPORTED.timestamp), Ok(0));
        assert!(matches!(check_image(&small, &m, 1), Err(Mismatch::Timestamp { .. })));
        img[rva as usize] = 0xE9;
        let m = Mapped { base: img.as_ptr() as usize, size: img.len() };
        assert!(matches!(check_image(&small, &m, SUPPORTED.timestamp), Err(Mismatch::Site(_))));
    }
}
