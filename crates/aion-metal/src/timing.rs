use crate::device::{Gpu, Raw};
use crate::encode::{Completion, Encoder, State};
use aion_present::frames::{self, FrameTime};
use anyhow::{Context, Result};
use objc2::runtime::ProtocolObject;
use objc2_foundation::{NSRange, NSString};
use objc2_metal::{
    MTLCounterSampleBuffer, MTLCounterSampleBufferDescriptor, MTLCounterSet, MTLDevice,
    MTLStorageMode,
};

const RING: usize = 16;
pub const MAX_PASSES: u32 = 2048;

pub struct Timestamps<'a> {
    pub(crate) samples: &'a ProtocolObject<dyn MTLCounterSampleBuffer>,
    pub(crate) start: usize,
    pub(crate) end: usize,
}

pub(crate) fn timestamp_set(
    device: &ProtocolObject<dyn MTLDevice>,
) -> Option<Raw<dyn MTLCounterSet>> {
    device
        .counterSets()?
        .iter()
        .find(|s| s.name().to_string() == "timestamp")
}

fn describe_samples(desc: &MTLCounterSampleBufferDescriptor, count: usize) {
    unsafe { desc.setSampleCount(count) }
}

fn resolved(samples: &ProtocolObject<dyn MTLCounterSampleBuffer>, count: usize) -> Option<Vec<u8>> {
    let data = unsafe { samples.resolveCounterRange(NSRange::new(0, count)) };
    data.map(|d| d.to_vec())
}

const fn finished(state: State) -> Option<bool> {
    match state {
        State::Running => None,
        State::Done => Some(true),
        State::Failed => Some(false),
    }
}

pub(crate) fn period_ns(name: &str) -> f64 {
    if name.starts_with("Intel") {
        83.333
    } else {
        1.
    }
}

struct Slot {
    samples: Raw<dyn MTLCounterSampleBuffer>,
    done: Option<Completion>,
    labels: Vec<&'static str>,
    frame: u64,
    complete: bool,
}

pub fn finish_isolated_pass(gpu: &Gpu, encoder: &mut Encoder) -> Result<()> {
    let done = std::mem::replace(encoder, gpu.encoder()?);
    gpu.submit(done)?.wait()
}

pub struct GpuTimer {
    slots: Vec<Slot>,
    capacity: u32,
    used: u32,
    labels: Vec<&'static str>,
    current: Option<usize>,
    period_ns: f64,
    frame: u64,
}

impl GpuTimer {
    pub fn new(gpu: &Gpu, passes: u32) -> Option<Self> {
        if !gpu.timestamps || passes == 0 || passes > MAX_PASSES {
            return None;
        }
        let capacity = passes * 2;
        let set = timestamp_set(&gpu.device)?;
        let mut slots = Vec::with_capacity(RING);
        for _ in 0..RING {
            let desc = MTLCounterSampleBufferDescriptor::new();
            desc.setCounterSet(Some(&set));
            desc.setStorageMode(MTLStorageMode::Shared);
            desc.setLabel(&NSString::from_str("Pass timestamps"));
            describe_samples(&desc, capacity as usize);
            let samples = gpu
                .device
                .newCounterSampleBufferWithDescriptor_error(&desc)
                .ok()?;
            slots.push(Slot {
                samples,
                done: None,
                labels: Vec::with_capacity(passes as usize),
                frame: 0,
                complete: true,
            });
        }
        Some(Self {
            slots,
            capacity,
            used: 0,
            labels: Vec::with_capacity(passes as usize),
            current: None,
            period_ns: period_ns(&gpu.info.name),
            frame: 0,
        })
    }

    pub fn begin(&mut self, frame: u64) -> bool {
        self.used = 0;
        self.labels.clear();
        self.frame = frame;
        self.current = self.slots.iter().position(|s| s.done.is_none());
        if let Some(i) = self.current {
            self.slots[i].complete = true;
        }
        self.current.is_some()
    }

    pub fn pass(&mut self, label: &'static str) -> Option<Timestamps<'_>> {
        let i = self.current?;
        if self.used + 2 > self.capacity {
            self.slots[i].complete = false;
            return None;
        }
        let first = self.used as usize;
        self.used += 2;
        self.labels.push(label);
        Some(Timestamps {
            samples: &self.slots[i].samples,
            start: first,
            end: first + 1,
        })
    }

    pub fn resolve(&mut self, encoder: &Encoder) {
        let Some(i) = self.current.take() else { return };
        if self.used == 0 {
            return;
        }
        let slot = &mut self.slots[i];
        slot.labels.clone_from(&self.labels);
        slot.frame = self.frame;
        slot.done = Some(encoder.completion());
    }

    pub fn drain(&mut self, gpu: &Gpu, receive: impl FnMut(FrameTime)) -> Result<()> {
        gpu.wait().context("waiting for timed GPU work")?;
        self.collect_with(receive);
        Ok(())
    }

    pub fn collect_with(&mut self, mut receive: impl FnMut(FrameTime)) {
        for slot in &mut self.slots {
            let Some(state) = slot.done.as_ref().map(Completion::state) else {
                continue;
            };
            let Some(ok) = finished(state) else { continue };
            if ok && let Some(data) = resolved(&slot.samples, slot.labels.len() * 2) {
                receive(frames::decode(
                    slot.frame,
                    &slot.labels,
                    &data,
                    self.period_ns,
                    slot.complete,
                ));
            }
            slot.done = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Texture, TextureDesc};
    use crate::encode::{Load, Pass, Target};
    use crate::format::Format;

    #[test]
    fn a_failed_command_buffer_frees_its_slot_without_a_measurement() {
        assert_eq!(finished(State::Running), None);
        assert_eq!(finished(State::Done), Some(true));
        assert_eq!(finished(State::Failed), Some(false));
        assert_eq!(period_ns("Intel(R) Iris(TM) Plus Graphics"), 83.333);
        assert_eq!(period_ns("Apple M4 Max"), 1.);
    }

    fn target(gpu: &Gpu) -> Texture {
        gpu.texture(TextureDesc {
            width: 4,
            height: 4,
            format: Format::Rgba8Unorm,
            mips: 1,
            samples: 1,
        })
        .unwrap()
    }

    fn clear(encoder: &mut Encoder, texture: &Texture, timestamps: Option<Timestamps<'_>>) {
        encoder
            .render(&Pass {
                color: Target {
                    texture,
                    resolve: None,
                    load: Load::Clear([0., 0., 0., 1.]),
                    store: true,
                },
                depth: None,
                timestamps,
            })
            .unwrap();
    }

    #[test]
    fn timer_is_absent_without_timestamps_or_passes() {
        let mut gpu = Gpu::new().unwrap();
        assert!(GpuTimer::new(&gpu, 0).is_none());
        assert!(GpuTimer::new(&gpu, MAX_PASSES + 1).is_none());
        gpu.timestamps = false;
        assert!(GpuTimer::new(&gpu, 1).is_none());
    }

    #[test]
    fn a_full_ring_skips_frames_and_an_extra_pass_marks_the_frame_incomplete() {
        let gpu = Gpu::new().unwrap();
        assert!(
            gpu.timestamps,
            "{} samples no stage-boundary timestamps",
            gpu.info.name
        );
        let mut timer = GpuTimer::new(&gpu, 1).unwrap();
        let view = target(&gpu);
        let mut encoder = gpu.encoder().unwrap();
        assert!(timer.begin(0));
        clear(&mut encoder, &view, timer.pass("first"));
        assert!(timer.pass("second").is_none());
        timer.resolve(&encoder);
        gpu.submit(encoder).unwrap();
        let mut records = Vec::new();
        timer.drain(&gpu, |r| records.push(r)).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].passes.len(), 1);
        assert_eq!(
            records[0].span_error.map(aion_present::SpanError::code),
            Some("incomplete")
        );
        let mut held = Vec::new();
        for frame in 1..=RING as u64 {
            assert!(timer.begin(frame));
            let mut encoder = gpu.encoder().unwrap();
            clear(&mut encoder, &view, timer.pass("held"));
            timer.resolve(&encoder);
            held.push(encoder);
        }
        assert!(!timer.begin(RING as u64 + 1));
        assert!(timer.pass("skipped").is_none());
        timer.collect_with(|_| panic!("unsubmitted work was measured"));
        for encoder in held {
            gpu.submit(encoder).unwrap();
        }
        timer.drain(&gpu, |r| records.push(r)).unwrap();
        assert_eq!(records.len(), RING + 1);
        assert!(timer.begin(RING as u64 + 2));
    }
}
