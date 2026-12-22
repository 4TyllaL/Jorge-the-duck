use std::f32::consts::TAU;
use std::sync::OnceLock;

use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

const SAMPLE_RATE: u32 = 22_050;
const DURATION_SECS: f32 = 0.16;

static SQUEAK_WAV: OnceLock<Vec<u8>> = OnceLock::new();

/// Build a tiny in-memory PCM WAV buffer representing a playful rubber-duck squeak.
pub fn build_squeak_wav() -> Vec<u8> {
    let num_samples = (SAMPLE_RATE as f32 * DURATION_SECS) as usize;
    let data_bytes = (num_samples * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);

    // RIFF/WAVE header (mono, 16-bit PCM).
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    let mut phase = 0.0_f32;
    for i in 0..num_samples {
        let t = i as f32 / num_samples as f32;
        // Quick rubber-duck pitch arch: rises sharply, then dips slightly.
        let freq = if t < 0.35 {
            980.0 + 1150.0 * (t / 0.35)
        } else {
            2130.0 - 880.0 * ((t - 0.35) / 0.65)
        };
        phase += TAU * freq / SAMPLE_RATE as f32;

        // Smooth attack and decay envelope.
        let env = (t * 14.0).min(1.0) * (1.0 - t).powf(1.2);
        let sample = (phase.sin() * 0.72 + (phase * 2.0).sin() * 0.18) * env * 0.42;
        let pcm = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }

    wav
}

/// Play the squeak sound asynchronously. Callers must check `sound_enabled` first.
pub fn play_squeak() {
    let wav = SQUEAK_WAV.get_or_init(build_squeak_wav).as_slice();
    unsafe {
        PlaySoundW(
            wav.as_ptr() as *const u16,
            std::ptr::null_mut(),
            SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_wav_header() {
        let wav = build_squeak_wav();
        assert!(wav.len() > 44);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        let declared_data = u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]) as usize;
        assert_eq!(declared_data, wav.len() - 44);
    }
}
