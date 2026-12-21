//! The menu's sound cues: the short tones the VISE menu played, now VITrainer's.
//!
//! Each cue is a tiny 16-bit mono PCM WAV made in memory (a tone that slides from one pitch to
//! another, with a quick attack and a decay) and played with Windows' `PlaySoundW` from
//! `winmm.dll`, asynchronously, so nothing waits on it. A new cue cuts the one still playing.
//! [`stop`] silences it before the mod is unloaded, because Windows reads the sound from this
//! module's memory while it plays.

use alloc::vec::Vec;

use crate::sys::Mutex;

/// What happened in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// The menu opened.
    Open,
    /// The menu closed.
    Close,
    /// The highlight moved to another row.
    Navigate,
    /// A row was chosen (an action, or a submenu opened).
    Select,
    /// Back one page.
    Back,
    /// A toggle turned on.
    ToggleOn,
    /// A toggle turned off.
    ToggleOff,
    /// A value stepped left or right.
    Step,
}

impl Cue {
    const ALL: [Cue; 8] = [
        Cue::Open,
        Cue::Close,
        Cue::Navigate,
        Cue::Select,
        Cue::Back,
        Cue::ToggleOn,
        Cue::ToggleOff,
        Cue::Step,
    ];

    /// (start pitch Hz, end pitch Hz, length ms, gain): the VISE menu's tones.
    fn tone(self) -> (f32, f32, u32, f32) {
        match self {
            Cue::Open => (520.0, 780.0, 42, 0.13),
            Cue::Close => (660.0, 440.0, 38, 0.12),
            Cue::Navigate => (880.0, 880.0, 14, 0.09),
            Cue::Select => (1040.0, 1180.0, 24, 0.13),
            Cue::Back => (480.0, 400.0, 22, 0.11),
            Cue::ToggleOn => (740.0, 990.0, 26, 0.12),
            Cue::ToggleOff => (720.0, 500.0, 26, 0.11),
            Cue::Step => (940.0, 940.0, 11, 0.08),
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

const SAMPLE_RATE: u32 = 22_050;

/// The WAV file (header and samples) of a tone sliding from `start` to `end` Hz over `ms`.
pub fn tone_wav(start: f32, end: f32, ms: u32, gain: f32) -> Vec<u8> {
    const TWO_PI: f32 = 6.283_185_3;
    let samples = (SAMPLE_RATE * ms / 1000).max(64);
    let data_bytes = samples * 2;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    let mut phase = 0.0f32;
    for i in 0..samples {
        let t = i as f32 / samples as f32;
        let freq = start + (end - start) * t;
        phase += TWO_PI * freq / SAMPLE_RATE as f32;
        let attack = (t * 18.0).min(1.0);
        let decay = libm::expf(-4.5 * t);
        let v = libm::sinf(phase) * gain * attack * decay;
        let s = (libm::roundf(v * 32767.0) as i32).clamp(-32767, 32767) as i16;
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// The cues' WAVs, made on first use and kept until the module is gone (Windows reads them while
/// they play).
static WAVS: Mutex<Option<Vec<Vec<u8>>>> = Mutex::new(None);

/// Plays `cue` (cutting the cue still playing). Does nothing where Windows' `PlaySoundW` isn't
/// there.
pub fn play(cue: Cue) {
    let Some(play_sound) = imp::play_sound() else { return };
    let mut wavs = WAVS.lock();
    let wavs = wavs.get_or_insert_with(|| {
        Cue::ALL
            .iter()
            .map(|c| {
                let (a, b, ms, gain) = c.tone();
                tone_wav(a, b, ms, gain)
            })
            .collect()
    });
    let wav = &wavs[cue.index()];
    // SAFETY: a whole WAV file in memory that stays alive (static) until `stop`.
    unsafe { play_sound(wav.as_ptr(), imp::SND_MEMORY | imp::SND_ASYNC | imp::SND_NODEFAULT) };
}

/// Silences the cue still playing; call before the module goes away.
pub fn stop() {
    if let Some(play_sound) = imp::play_sound() {
        // SAFETY: a null sound stops whatever this process plays with PlaySound.
        unsafe { play_sound(core::ptr::null(), 0) };
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod imp {
    use core::sync::atomic::{AtomicUsize, Ordering};

    pub const SND_ASYNC: u32 = 0x0001;
    pub const SND_NODEFAULT: u32 = 0x0002;
    pub const SND_MEMORY: u32 = 0x0004;

    /// `PlaySoundW(sound, module, flags)`, the module argument always null.
    pub type PlaySound = unsafe fn(*const u8, u32);

    /// 0 = not looked for yet, 1 = not there, else the function.
    static PLAY_SOUND_W: AtomicUsize = AtomicUsize::new(0);

    unsafe fn call(sound: *const u8, flags: u32) {
        let f: unsafe extern "system" fn(*const u8, usize, u32) -> i32 =
            core::mem::transmute(PLAY_SOUND_W.load(Ordering::Relaxed));
        f(sound, 0, flags);
    }

    pub fn play_sound() -> Option<PlaySound> {
        let mut f = PLAY_SOUND_W.load(Ordering::Relaxed);
        if f == 0 {
            f = find().unwrap_or(1);
            PLAY_SOUND_W.store(f, Ordering::Relaxed);
        }
        (f > 1).then_some(call as PlaySound)
    }

    fn find() -> Option<usize> {
        // SAFETY: looks the loaded module and its export up through the PEB.
        unsafe {
            let base = match crate::win32::find_module("winmm.dll") {
                Some(b) => b,
                None => {
                    let path = crate::sys::WidePath::join(&[], "winmm.dll");
                    crate::sys::load_library(&path, Some(b"winmm.dll"))? as *const u8
                }
            };
            crate::win32::find_export(base, "PlaySoundW").map(|p| p as usize)
        }
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
mod imp {
    pub const SND_ASYNC: u32 = 0x0001;
    pub const SND_NODEFAULT: u32 = 0x0002;
    pub const SND_MEMORY: u32 = 0x0004;
    pub type PlaySound = unsafe fn(*const u8, u32);
    pub fn play_sound() -> Option<PlaySound> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_has_the_vise_menu_layout() {
        let (a, b, ms, gain) = Cue::Navigate.tone();
        let w = tone_wav(a, b, ms, gain);
        // 14 ms at 22050 Hz = 308 samples.
        assert_eq!(w.len(), 44 + 308 * 2);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()), 36 + 616);
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(w[24..28].try_into().unwrap()), 22_050);
        assert_eq!(&w[36..40], b"data");
        assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()), 616);
        // Starts silent (attack), is audible, never clips.
        assert_eq!(i16::from_le_bytes([w[44], w[45]]), 0);
        let peak = w[44..].chunks(2).map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs()).max().unwrap();
        assert!(peak > 1000 && peak <= (0.09f32 * 32767.0) as u16 + 1, "{peak}");
    }

    #[test]
    fn every_cue_has_its_own_tone() {
        for (i, c) in Cue::ALL.iter().enumerate() {
            assert_eq!(c.index(), i);
            let (_, _, ms, _) = c.tone();
            assert!(ms >= 11 && ms <= 44);
        }
        let mut tones: Vec<_> = Cue::ALL.iter().map(|c| tone_wav(c.tone().0, c.tone().1, c.tone().2, c.tone().3)).collect();
        tones.dedup();
        assert_eq!(tones.len(), Cue::ALL.len());
    }

    #[test]
    fn playing_without_windows_does_nothing() {
        play(Cue::Select);
        stop();
    }
}
