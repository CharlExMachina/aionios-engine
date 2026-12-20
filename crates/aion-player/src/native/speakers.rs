use crate::audio::Mixer;
use aion_capture::timeline::{SAMPLE_RATE, sample_boundary};
use aion_scene::Event;
use anyhow::{Context, Result, ensure};
#[cfg(target_os = "linux")]
mod alsa;
#[cfg(target_os = "linux")]
use alsa::Output;
#[cfg(target_os = "macos")]
mod core_audio;
#[cfg(target_os = "macos")]
use core_audio::Output;

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
    mpsc::{Receiver, SyncSender, TrySendError, sync_channel},
};

const N: usize = 512;

struct Block {
    epoch: u64,
    samples: [f32; N],
    used: usize,
}

struct Sink {
    stream: Receiver<Block>,
    block: Option<Block>,
    index: usize,
    epoch: Arc<AtomicU64>,
}

impl Sink {
    fn write(&mut self, dst: &mut [f32]) -> usize {
        let channels = 2;
        let samples = dst.len();
        let epoch = self.epoch.load(Ordering::Acquire);
        let mut output = dst;
        while output.len() >= channels {
            if self.block.is_none() {
                let Ok(next) = self.stream.try_recv() else {
                    break;
                };
                self.index = 0;
                self.block = Some(next);
            }
            let block = self.block.as_ref().unwrap();
            if block.epoch != epoch {
                self.block = None;
                continue;
            }
            let count = (block.used - self.index).min(output.len() / channels);
            let (here, rest) = output.split_at_mut(count * channels);
            for (frame, &sample) in here
                .chunks_exact_mut(channels)
                .zip(&block.samples[self.index..])
            {
                frame.fill(sample);
            }
            output = rest;
            self.index += count;
            if self.index == block.used {
                self.block = None;
            }
        }
        output.fill(0.);
        (samples - output.len()) / channels
    }
}

pub struct Speakers {
    sender: SyncSender<Block>,
    _output: Output,
    epoch: Arc<AtomicU64>,
    mixer: Mixer,
    tick: u64,
    group: u64,
    congested: bool,
}

impl Speakers {
    pub fn open() -> Result<Self> {
        let (sender, stream) = sync_channel(24);
        let epoch = Arc::new(AtomicU64::default());
        let sink = Sink {
            stream,
            epoch: epoch.clone(),
            index: 0,
            block: None,
        };
        let output = Output::open(sink).context("open 48 kHz stereo output")?;
        Ok(Self {
            _output: output,
            sender,
            epoch,
            mixer: Mixer::default(),
            tick: 0,
            group: 0,
            congested: false,
        })
    }

    pub fn reset(&mut self) {
        self.epoch.fetch_add(1, Ordering::Release);
        self.mixer = Mixer::default();
        self.tick = 0;
        self.group = 0;
    }
    pub fn commit(&mut self, tick: u64, hz: u32, events: &[Event]) -> Result<()> {
        ensure!(tick >= self.tick, "audio needs a new scene anchor");
        for event in events {
            if event.tones.is_empty() {
                continue;
            }
            self.mix(sample_boundary(
                event.tick.saturating_sub(1),
                u64::from(hz),
            )?)?;
            self.group += 1;
            self.mixer.start(self.group, &event.tones)?;
        }
        self.mix(sample_boundary(tick, u64::from(hz))?)?;
        self.tick = tick;
        Ok(())
    }
    fn mix(&mut self, through: u64) -> Result<()> {
        while self.mixer.cursor() < through {
            let used = (through - self.mixer.cursor()).min(N as u64) as usize;
            let mut block = Block {
                samples: [0.; N],
                used,
                epoch: self.epoch.load(Ordering::Relaxed),
            };
            self.mixer.mix(&mut block.samples[..used]);
            match self.sender.try_send(block) {
                Ok(()) => self.congested = false,
                Err(TrySendError::Full(_)) => {
                    if !self.congested {
                        eprintln!("Speaker queue full. Dropped live audio.");
                    }
                    self.congested = true;
                }
                Err(TrySendError::Disconnected(_)) => anyhow::bail!("speaker stream closed"),
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_drops_queued_and_partly_used_blocks_after_a_scene_change() {
        let (sender, stream) = sync_channel(4);
        let epoch = Arc::new(AtomicU64::default());
        let mut sink = Sink {
            stream,
            index: 0,
            block: None,
            epoch: epoch.clone(),
        };
        for (k, value) in [(0, 0.25), (0, 0.5), (1, 0.75)] {
            sender
                .send(Block {
                    epoch: k,
                    samples: [value; N],
                    used: 3,
                })
                .unwrap();
        }
        let mut stereo = [0f32; 2];
        assert_eq!(sink.write(&mut stereo), 1);
        assert_eq!(stereo, [0.25; 2]);
        epoch.store(1, Ordering::Release);
        let mut out = [1f32; 8];
        assert_eq!(sink.write(&mut out), 3);
        assert_eq!(out, [0.75, 0.75, 0.75, 0.75, 0.75, 0.75, 0., 0.]);
    }
}
