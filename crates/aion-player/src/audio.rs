mod track;
use aion_capture::timeline::SAMPLE_RATE;
use aion_scene::Tone;
use anyhow::{Result, ensure};
pub use track::render;

#[derive(Clone)]
struct Voice {
    group: u64,
    start: u64,
    length: u64,
    hz: f64,
    end_hz: f64,
    gain: f64,
    pitch: f64,
    phase: f64,
}

#[derive(Clone, Default)]
pub struct Mixer {
    voices: Vec<Voice>,
    cursor: u64,
}

impl Mixer {
    pub fn cursor(&self) -> u64 {
        self.cursor
    }

    pub fn start(&mut self, group: u64, tones: &[Tone]) -> Result<()> {
        ensure!(
            tones.len() <= 256 && self.voices.len() + tones.len() <= 4096,
            "audio voice budget exceeded"
        );
        let valid = |tone: &Tone| {
            tone.ms > 0
                && tone.ms <= 60000
                && tone.delay_ms <= 60000
                && (0.0..=24000.0).contains(&tone.hz)
                && (0.0..=24000.0).contains(&tone.end_hz)
                && (0.0..=8.).contains(&tone.gain)
        };
        ensure!(tones.iter().all(valid), "invalid sound cue");
        for tone in tones {
            self.voices.push(Voice {
                group,
                start: self.cursor + tone.delay_ms as u64 * 48,
                length: tone.ms as u64 * 48,
                hz: tone.hz,
                end_hz: tone.end_hz,
                gain: tone.gain,
                pitch: 1.,
                phase: 0.,
            });
        }
        Ok(())
    }

    pub fn stop(&mut self, group: u64) {
        self.voices.retain(|v| v.group != group);
    }

    pub fn adjust(&mut self, group: u64, gain: f64, pitch: f64) -> Result<()> {
        ensure!(
            (0.0..=8.).contains(&gain) && (0.125..=8.).contains(&pitch),
            "invalid gain or pitch"
        );
        for v in self.voices.iter_mut().filter(|v| v.group == group) {
            v.gain = gain;
            v.pitch = pitch;
        }
        Ok(())
    }

    pub fn mix(&mut self, output: &mut [f32]) {
        output.fill(0.);
        for voice in &mut self.voices {
            let first = voice
                .start
                .saturating_sub(self.cursor)
                .min(output.len() as u64) as usize;
            let end = (voice.start + voice.length)
                .saturating_sub(self.cursor)
                .min(output.len() as u64) as usize;
            for (i, sample) in output[first..end].iter_mut().enumerate() {
                let position = (self.cursor + first as u64 + i as u64 - voice.start) as f64;
                let fraction = position / voice.length as f64;
                let frequency = voice.hz + (voice.end_hz - voice.hz) * fraction;
                let envelope = (position / 96.).min(1.) * (1. - fraction) * (1. - fraction);
                *sample += (libm::sin(voice.phase) * voice.gain * envelope) as f32;
                voice.phase += std::f64::consts::TAU * voice.pitch * frequency / SAMPLE_RATE as f64;
            }
        }
        self.cursor += output.len() as u64;
        self.voices
            .retain(|voice| voice.start + voice.length > self.cursor);
        for sample in output {
            *sample = sample.clamp(-1., 1.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callbacks_and_offline_mix_are_sample_identical_including_a_mid_cue_cut() {
        let mut live = Mixer::default();
        live.start(
            2,
            &[Tone {
                hz: 220.,
                end_hz: 440.,
                ms: 100,
                delay_ms: 5,
                gain: 0.7,
            }],
        )
        .unwrap();
        let mut offline = live.clone();
        let mut block = [0.; 5200];
        offline.mix(&mut block);
        let mut samples = [0.; 5200];
        for group in samples.chunks_mut(137) {
            live.mix(group);
        }
        assert_eq!(block, samples);
        assert!(block[..240].iter().all(|&x| x == 0.));
        assert!(block[800..1600].iter().any(|&x| x != 0.));
        assert!(block[5040..].iter().all(|&x| x == 0.));
        assert_eq!(live.cursor(), 5200);
    }
}
