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
use std::cell::RefCell;
use std::fmt;

const RING: usize = 16;
pub const MAX_PASSES: u32 = 2048;

type Counters = Raw<dyn MTLCounterSampleBuffer>;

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

pub(crate) fn period_ns(name: &str) -> f64 {
    if name.starts_with("Intel") {
        83.333
    } else {
        1.
    }
}

trait Writer {
    fn state(&self) -> State;
    fn same(&self, other: &Self) -> bool;
}

impl Writer for Completion {
    fn state(&self) -> State {
        Completion::state(self)
    }
    fn same(&self, other: &Self) -> bool {
        Completion::same(self, other)
    }
}

trait Samples {
    fn read(&self, pairs: usize) -> Option<Vec<u8>>;
}

impl Samples for Counters {
    fn read(&self, pairs: usize) -> Option<Vec<u8>> {
        resolved(self, pairs * 2)
    }
}

struct Frame {
    id: u64,
    labels: Vec<&'static str>,
    complete: bool,
}

struct Slot<S, W> {
    samples: S,
    writers: Vec<W>,
    frame: Option<Frame>,
}

struct Ring<S, W> {
    slots: Vec<Slot<S, W>>,
    pairs: usize,
    current: Option<usize>,
    period_ns: f64,
}

impl<S: Samples, W: Writer> Ring<S, W> {
    fn new(samples: Vec<S>, pairs: usize, period_ns: f64) -> Self {
        Self {
            slots: samples
                .into_iter()
                .map(|samples| Slot {
                    samples,
                    writers: Vec::new(),
                    frame: None,
                })
                .collect(),
            pairs,
            current: None,
            period_ns,
        }
    }

    fn begin(&mut self, id: u64) -> bool {
        if let Some(i) = self.current.take() {
            self.slots[i].frame = None;
        }
        self.current = self
            .slots
            .iter()
            .position(|s| s.frame.is_none() && s.writers.is_empty());
        if let Some(i) = self.current {
            self.slots[i].frame = Some(Frame {
                id,
                labels: Vec::with_capacity(self.pairs),
                complete: true,
            });
        }
        self.current.is_some()
    }

    fn open(&mut self) -> Option<&mut Slot<S, W>> {
        self.slots.get_mut(self.current?)
    }

    fn next(&mut self) -> Option<(&S, usize)> {
        let pairs = self.pairs;
        let slot = self.open()?;
        let frame = slot.frame.as_mut()?;
        if frame.labels.len() == pairs {
            frame.complete = false;
            return None;
        }
        Some((&slot.samples, frame.labels.len()))
    }

    fn attach(&mut self, label: &'static str, writer: W) {
        let Some(slot) = self.open() else { return };
        if let Some(frame) = slot.frame.as_mut() {
            frame.labels.push(label);
        }
        if !slot.writers.iter().any(|w| w.same(&writer)) {
            slot.writers.push(writer);
        }
    }

    fn resolve(&mut self) {
        let Some(i) = self.current.take() else { return };
        let slot = &mut self.slots[i];
        if slot.frame.as_ref().is_some_and(|f| f.labels.is_empty()) {
            slot.frame = None;
        }
    }

    fn collect(&mut self, mut receive: impl FnMut(FrameTime)) {
        'slots: for (i, slot) in self.slots.iter_mut().enumerate() {
            if self.current == Some(i) {
                continue;
            }
            let mut ok = true;
            for w in &slot.writers {
                match w.state() {
                    State::Running => continue 'slots,
                    State::Done => {}
                    State::Failed | State::Abandoned => ok = false,
                }
            }
            if let Some(f) = slot.frame.take()
                && ok
                && let Some(data) = slot.samples.read(f.labels.len())
            {
                receive(frames::decode(
                    f.id,
                    &f.labels,
                    &data,
                    self.period_ns,
                    f.complete,
                ));
            }
            slot.writers.clear();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Off {
    Unsupported,
    Passes(u32),
    Allocation(String),
}

impl fmt::Display for Off {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => {
                f.write_str("the device samples no timestamps at stage boundaries")
            }
            Self::Passes(n) => write!(f, "{n} timed passes is outside 1 to {MAX_PASSES}"),
            Self::Allocation(e) => write!(f, "Metal refused a counter sample buffer: {e}"),
        }
    }
}

impl std::error::Error for Off {}

pub struct Timestamps<'a> {
    ring: &'a RefCell<Ring<Counters, Completion>>,
    label: &'static str,
}

impl Timestamps<'_> {
    pub(crate) fn next(&self) -> Option<(Counters, usize)> {
        let mut ring = self.ring.borrow_mut();
        ring.next().map(|(samples, pair)| (samples.clone(), pair))
    }

    pub(crate) fn attach(&self, writer: Completion) {
        self.ring.borrow_mut().attach(self.label, writer);
    }
}

pub fn finish_isolated_pass(gpu: &Gpu, encoder: &mut Encoder) -> Result<()> {
    let done = std::mem::replace(encoder, gpu.encoder()?);
    gpu.submit(done)?.wait()
}

pub struct GpuTimer {
    ring: RefCell<Ring<Counters, Completion>>,
}

impl GpuTimer {
    pub fn new(gpu: &Gpu, passes: u32) -> Result<Self, Off> {
        if passes == 0 || passes > MAX_PASSES {
            return Err(Off::Passes(passes));
        }
        let set = gpu
            .timestamps
            .then(|| timestamp_set(&gpu.device))
            .flatten()
            .ok_or(Off::Unsupported)?;
        let samples = (0..RING)
            .map(|_| {
                let desc = MTLCounterSampleBufferDescriptor::new();
                desc.setCounterSet(Some(&set));
                desc.setStorageMode(MTLStorageMode::Shared);
                desc.setLabel(&NSString::from_str("Pass timestamps"));
                describe_samples(&desc, passes as usize * 2);
                gpu.device
                    .newCounterSampleBufferWithDescriptor_error(&desc)
                    .map_err(|e| Off::Allocation(crate::device::error(&e)))
            })
            .collect::<Result<Vec<_>, Off>>()?;
        Ok(Self {
            ring: RefCell::new(Ring::new(
                samples,
                passes as usize,
                period_ns(&gpu.info.name),
            )),
        })
    }

    pub fn begin(&mut self, frame: u64) -> bool {
        self.ring.get_mut().begin(frame)
    }

    pub fn pass(&mut self, label: &'static str) -> Option<Timestamps<'_>> {
        self.ring.get_mut().current?;
        Some(Timestamps {
            ring: &self.ring,
            label,
        })
    }

    pub fn resolve(&mut self) {
        self.ring.get_mut().resolve();
    }

    pub fn drain(&mut self, gpu: &Gpu, receive: impl FnMut(FrameTime)) -> Result<()> {
        gpu.wait().context("waiting for timed GPU work")?;
        self.collect_with(receive);
        Ok(())
    }

    pub fn collect_with(&mut self, receive: impl FnMut(FrameTime)) {
        self.ring.get_mut().collect(receive);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Texture, TextureDesc};
    use crate::encode::{Load, Pass, Target};
    use crate::format::Format;
    use aion_present::SpanError;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Clone)]
    struct Fake(Rc<Cell<State>>);
    impl Fake {
        fn new() -> Self {
            Self(Rc::new(Cell::new(State::Running)))
        }
        fn set(&self, s: State) {
            self.0.set(s)
        }
    }
    impl Writer for Fake {
        fn state(&self) -> State {
            self.0.get()
        }
        fn same(&self, other: &Self) -> bool {
            Rc::ptr_eq(&self.0, &other.0)
        }
    }

    #[derive(Clone)]
    struct Memory(Rc<RefCell<Vec<u64>>>);
    impl Samples for Memory {
        fn read(&self, pairs: usize) -> Option<Vec<u8>> {
            let words = self.0.borrow();
            Some(
                words[..pairs * 2]
                    .iter()
                    .flat_map(|w| w.to_le_bytes())
                    .collect(),
            )
        }
    }

    fn ring(slots: usize, pairs: usize) -> Ring<Memory, Fake> {
        let memory = (0..slots)
            .map(|_| Memory(Rc::new(RefCell::new(vec![0; pairs * 2]))))
            .collect();
        Ring::new(memory, pairs, 1.)
    }

    fn timed(ring: &mut Ring<Memory, Fake>, label: &'static str, writer: &Fake, at: [u64; 2]) {
        let (samples, pair) = ring.next().map(|(s, p)| (s.clone(), p)).unwrap();
        samples.0.borrow_mut()[2 * pair..2 * pair + 2].copy_from_slice(&at);
        ring.attach(label, writer.clone());
    }

    fn collect(ring: &mut Ring<Memory, Fake>) -> Vec<FrameTime> {
        let mut out = Vec::new();
        ring.collect(|r| out.push(r));
        out
    }

    #[test]
    fn a_frame_waits_for_every_submission_and_drops_on_any_failure() {
        let mut ring = ring(1, 2);
        for (first, want) in [(State::Failed, 0), (State::Abandoned, 0), (State::Done, 1)] {
            let (a, b) = (Fake::new(), Fake::new());
            assert!(ring.begin(7));
            timed(&mut ring, "scene", &a, [100, 140]);
            timed(&mut ring, "present", &b, [150, 160]);
            ring.resolve();
            a.set(first);
            assert!(collect(&mut ring).is_empty());
            assert!(!ring.begin(8), "a slot was reused while a writer still ran");
            b.set(State::Done);
            let records = collect(&mut ring);
            assert_eq!(records.len(), want, "{first:?}");
            if let Some(r) = records.first() {
                assert_eq!((r.frame, r.span_ns), (7, Some(60)));
                assert_eq!(r.passes.len(), 2);
            }
        }
    }

    #[test]
    fn a_reused_slot_reports_only_its_own_frame() {
        let mut ring = ring(1, 2);
        let a = Fake::new();
        assert!(ring.begin(1));
        timed(&mut ring, "scene", &a, [100, 140]);
        timed(&mut ring, "present", &a, [150, 160]);
        ring.resolve();
        a.set(State::Done);
        assert_eq!(collect(&mut ring)[0].passes.len(), 2);
        let b = Fake::new();
        assert!(ring.begin(2));
        timed(&mut ring, "scene", &b, [300, 320]);
        assert!(ring.next().is_some());
        ring.resolve();
        b.set(State::Done);
        let records = collect(&mut ring);
        assert_eq!(records.len(), 1);
        assert_eq!((records[0].frame, records[0].span_ns), (2, Some(20)));
        assert_eq!(records[0].passes.len(), 1);
    }

    #[test]
    fn an_abandoned_frame_frees_its_slot_once_its_writers_settle() {
        let mut ring = ring(1, 1);
        let a = Fake::new();
        assert!(ring.begin(1));
        timed(&mut ring, "scene", &a, [100, 140]);
        assert!(!ring.begin(2), "the abandoned frame's writer still runs");
        a.set(State::Done);
        assert!(collect(&mut ring).is_empty());
        assert!(ring.begin(3));
        ring.resolve();
        assert!(ring.begin(4), "a frame without passes holds no slot");
    }

    #[test]
    fn a_failed_counter_and_an_extra_pass_are_reported() {
        let mut ring = ring(1, 1);
        let a = Fake::new();
        assert!(ring.begin(5));
        timed(&mut ring, "scene", &a, [1 << 50, u64::MAX]);
        assert!(ring.next().is_none());
        ring.resolve();
        a.set(State::Done);
        let r = &collect(&mut ring)[0];
        assert_eq!(r.passes[0].nanoseconds, None);
        assert_eq!(r.span_error, Some(SpanError::Incomplete));
        let a = Fake::new();
        assert!(ring.begin(6));
        timed(&mut ring, "scene", &a, [1 << 50, u64::MAX]);
        ring.resolve();
        a.set(State::Done);
        assert_eq!(
            collect(&mut ring)[0].span_error,
            Some(SpanError::InvalidCounter)
        );
    }

    #[test]
    fn a_full_ring_skips_frames_until_a_slot_settles() {
        let mut ring = ring(2, 1);
        let writers = [Fake::new(), Fake::new()];
        for (frame, w) in writers.iter().enumerate() {
            assert!(ring.begin(frame as u64));
            timed(&mut ring, "scene", w, [10, 20]);
            ring.resolve();
        }
        assert!(!ring.begin(2));
        assert!(ring.next().is_none());
        ring.resolve();
        writers[1].set(State::Done);
        assert_eq!(collect(&mut ring)[0].frame, 1);
        assert!(ring.begin(3));
        assert_eq!(ring.current, Some(1));
    }

    #[test]
    fn timing_is_off_with_a_reason() {
        assert_eq!(period_ns("Intel(R) Iris(TM) Plus Graphics"), 83.333);
        assert_eq!(period_ns("Apple M4 Max"), 1.);
        let mut gpu = Gpu::new().unwrap();
        for n in [0, MAX_PASSES + 1] {
            assert_eq!(GpuTimer::new(&gpu, n).err(), Some(Off::Passes(n)));
        }
        gpu.timestamps = false;
        assert_eq!(GpuTimer::new(&gpu, 1).err(), Some(Off::Unsupported));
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
    fn metal_timestamps_cover_split_submissions_and_a_full_ring() {
        let gpu = Gpu::new().unwrap();
        let mut timer = match GpuTimer::new(&gpu, 2) {
            Err(Off::Unsupported) => {
                eprintln!(
                    "unsupported: {} has no stage-boundary timestamps, so the Metal ring was not run",
                    gpu.info.name
                );
                return;
            }
            t => t.unwrap(),
        };
        let view = target(&gpu);
        let mut encoder = gpu.encoder().unwrap();
        assert!(timer.begin(0));
        clear(&mut encoder, &view, timer.pass("first"));
        finish_isolated_pass(&gpu, &mut encoder).unwrap();
        clear(&mut encoder, &view, timer.pass("second"));
        clear(&mut encoder, &view, timer.pass("extra"));
        timer.resolve();
        gpu.submit(encoder).unwrap();
        let mut records = Vec::new();
        timer.drain(&gpu, |r| records.push(r)).unwrap();
        assert_eq!(records.len(), 1);
        let names: Vec<_> = records[0].passes.iter().map(|p| p.name).collect();
        assert_eq!(names, ["first", "second"]);
        assert!(records[0].passes.iter().all(|p| p.nanoseconds.is_some()));
        assert_eq!(records[0].span_error, Some(SpanError::Incomplete));
        let mut held = Vec::new();
        for frame in 1..=RING as u64 {
            assert!(timer.begin(frame));
            let mut encoder = gpu.encoder().unwrap();
            clear(&mut encoder, &view, timer.pass("held"));
            timer.resolve();
            held.push(encoder);
        }
        assert!(!timer.begin(RING as u64 + 1));
        assert!(timer.pass("skipped").is_none());
        timer.collect_with(|_| panic!("unsubmitted work was measured"));
        drop(held.pop());
        for encoder in held {
            gpu.submit(encoder).unwrap();
        }
        timer.drain(&gpu, |r| records.push(r)).unwrap();
        assert_eq!(records.len(), RING);
        assert!(records[1..].iter().all(|r| r.span_ns.is_some()));
        assert!(timer.begin(RING as u64 + 2));
    }
}
