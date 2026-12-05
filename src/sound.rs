//! Game feedback sounds: synthesized short tones played through raylib's
//! audio device alongside `rayui`'s own UI tones.
//!
//! [`GameAudio::open`] initializes the audio device once before `rayui::run`
//! starts (skipped in headless capture runs). Because `rayui` detects an
//! already-ready device and does not close it on idle, both sets of tones play
//! without ALSA reopen stalls or shutdown races.

use rayui::ffi;
use std::cell::RefCell;

const RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameSfx {
    /// A step Lean accepted: a gear clicks into place.
    Step,
    /// Lean refused: a low clunk.
    Refuse,
    /// A proof is finished: a rising chime.
    Solved,
    /// The Q.E.D. stamp lands.
    #[allow(dead_code)]
    Stamp,
    /// A level or exhibit opens.
    Open,
}

impl GameSfx {
    pub const ALL: [GameSfx; 5] = [GameSfx::Step, GameSfx::Refuse, GameSfx::Solved, GameSfx::Stamp, GameSfx::Open];

    fn notes(self) -> &'static [(f32, f32, f32)] {
        match self {
            GameSfx::Step => &[(784.0, 0.03, 0.28), (1175.0, 0.05, 0.28)],
            GameSfx::Refuse => &[(196.0, 0.06, 0.45), (147.0, 0.09, 0.45)],
            GameSfx::Solved => &[(523.0, 0.07, 0.3), (659.0, 0.07, 0.3), (784.0, 0.07, 0.3), (1047.0, 0.14, 0.32)],
            GameSfx::Stamp => &[(110.0, 0.05, 0.6), (82.0, 0.08, 0.5)],
            GameSfx::Open => &[(659.0, 0.04, 0.24), (988.0, 0.06, 0.24)],
        }
    }
}

/// Synthesizes mono 16-bit PCM samples at [`RATE`]: each note is a sine with a
/// soft second harmonic, quick attack, and exponential decay ending at zero.
pub fn samples(sfx: GameSfx) -> Vec<i16> {
    let mut out = Vec::new();
    for &(hz, seconds, gain) in sfx.notes() {
        let n = (seconds * RATE as f32) as usize;
        let attack = RATE as f32 * 0.002;
        let release = RATE as f32 * 0.004;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            let phase = std::f32::consts::TAU * hz * t;
            let tone = phase.sin() + 0.2 * (2.0 * phase).sin();
            let left = (n - i) as f32;
            let envelope = (i as f32 / attack).min(1.0) * (-5.0 * t / seconds).exp() * (left / release).min(1.0);
            out.push((tone / 1.2 * envelope * gain * i16::MAX as f32) as i16);
        }
    }
    out
}

thread_local! {
    static SOUNDS: RefCell<Vec<ffi::Sound>> = const { RefCell::new(Vec::new()) };
}

/// Owns the preloaded game sounds (and the audio device if we opened it).
pub struct GameAudio {
    owned_device: bool,
}

impl GameAudio {
    /// Opens raylib's audio device if needed and preloads all game sounds.
    pub fn open() -> Self {
        let already_ready = unsafe { ffi::IsAudioDeviceReady() };
        if !already_ready {
            unsafe { ffi::InitAudioDevice() };
        }
        if !unsafe { ffi::IsAudioDeviceReady() } {
            return Self { owned_device: false };
        }
        let mut loaded = Vec::with_capacity(GameSfx::ALL.len());
        for sfx in GameSfx::ALL {
            let mut data = samples(sfx);
            let wave = ffi::Wave {
                frameCount: data.len() as u32,
                sampleRate: RATE,
                sampleSize: 16,
                channels: 1,
                data: data.as_mut_ptr().cast(),
            };
            loaded.push(unsafe { ffi::LoadSoundFromWave(wave) });
        }
        SOUNDS.with(|slot| *slot.borrow_mut() = loaded);
        Self { owned_device: !already_ready }
    }
}

impl Drop for GameAudio {
    fn drop(&mut self) {
        SOUNDS.with(|slot| {
            let mut sounds = slot.borrow_mut();
            for sound in sounds.drain(..) {
                unsafe {
                    ffi::StopSound(sound);
                    ffi::UnloadSound(sound);
                }
            }
        });
        if self.owned_device && unsafe { ffi::IsAudioDeviceReady() } {
            unsafe { ffi::CloseAudioDevice() };
        }
    }
}

/// Plays a game feedback sound if audio has been opened.
pub fn play(sfx: GameSfx) {
    let idx = GameSfx::ALL.iter().position(|&s| s == sfx).unwrap_or(0);
    SOUNDS.with(|slot| {
        let sounds = slot.borrow();
        if let Some(&sound) = sounds.get(idx) {
            unsafe {
                ffi::SetSoundVolume(sound, 0.6);
                ffi::PlaySound(sound);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_short_and_end_silent() {
        for sfx in GameSfx::ALL {
            let s = samples(sfx);
            let seconds = s.len() as f32 / RATE as f32;
            assert!((0.02..0.4).contains(&seconds), "{sfx:?} lasts {seconds} s");
            assert!(s.iter().any(|&v| v.unsigned_abs() > 2000), "{sfx:?} is audible");
            assert!(
                s.first().unwrap().unsigned_abs() < 200 && s.last().unwrap().unsigned_abs() < 200,
                "{sfx:?} starts and ends without a click"
            );
        }
    }
}
