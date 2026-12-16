//! Non-blocking GPU pass timestamps. Each frame reserves a pair of queries
//! per named pass, resolves them into one of a few readback buffers and
//! maps that buffer asynchronously. A full ring skips a measurement. Frame
//! IDs identify those gaps without ever blocking the game.
use crate::device::Gpu;
use crate::frames::{self, FrameTime};
use crate::wgpu as gpu;
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

// A burst of eleven present submissions can precede the first readback
// on a ProMotion display. Bound the asynchronous backlog without stalling.
const RING: usize = 16;
const _: () = assert!(RING <= u32::BITS as usize);
const FINISHED: u8 = 3;
const MAPPING: u8 = 4;
const FREE: u8 = 0;
const PENDING: u8 = 1;
const READY: u8 = 2;

struct Slot {
    set: gpu::QuerySet,
    buffer: gpu::Buffer,
    state: Arc<AtomicU8>,
    labels: Vec<&'static str>,
    frame: u64,
    complete: bool,
}

/// Diagnostic use only. An isolated replay submits one pass at a time
/// so another pass's outstanding work cannot contaminate its interval.
/// Do not treat an isolated replay as a real frame pacing benchmark.
pub fn finish_isolated_pass(gpu: &Gpu, encoder: &mut gpu::CommandEncoder) -> anyhow::Result<()> {
    let done = std::mem::replace(
        encoder,
        gpu.device.create_command_encoder(&Default::default()),
    );
    gpu.queue.submit(Some(done.finish()));
    gpu.wait()
}

pub struct GpuTimer {
    resolve: gpu::Buffer,
    slots: Vec<Slot>,
    capacity: u32,
    used: u32,
    labels: Vec<&'static str>,
    current: Option<usize>,
    period_ns: f64,
    frame: u64,
    latest: Option<(u64, Vec<(&'static str, f64)>)>,
}

impl GpuTimer {
    /// `None` when the device lacks `TIMESTAMP_QUERY`.
    pub fn new(gpu: &Gpu, passes: u32) -> Option<Self> {
        if !gpu.timestamps || passes == 0 || passes > gpu::QUERY_SET_MAX_QUERIES / 2 {
            return None;
        }
        let capacity = passes * 2;
        let size = u64::from(capacity) * 8;
        let set = || {
            gpu.device.create_query_set(&gpu::QuerySetDescriptor {
                label: Some("Pass timestamps"),
                ty: gpu::QueryType::Timestamp,
                count: capacity,
            })
        };
        let resolve = gpu.device.create_buffer(&gpu::BufferDescriptor {
            label: Some("Timestamp resolve"),
            size,
            usage: gpu::BufferUsages::QUERY_RESOLVE | gpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let slots = (0..RING)
            .map(|_| Slot {
                set: set(),
                buffer: gpu.device.create_buffer(&gpu::BufferDescriptor {
                    label: Some("Timestamp readback"),
                    size,
                    usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                state: Arc::new(AtomicU8::new(FREE)),
                labels: Vec::with_capacity(passes as usize),
                frame: 0,
                complete: true,
            })
            .collect();
        Some(Self {
            resolve,
            slots,
            capacity,
            used: 0,
            labels: Vec::with_capacity(passes as usize),
            current: None,
            period_ns: f64::from(gpu.queue.get_timestamp_period()),
            frame: 0,
            latest: None,
        })
    }

    /// Start a frame. Returns false (and records nothing this frame) when all
    /// readback buffers are still in flight.
    pub fn begin(&mut self, frame: u64) -> bool {
        self.used = 0;
        self.labels.clear();
        self.frame = frame;
        self.current = self
            .slots
            .iter()
            .position(|s| s.state.load(Ordering::Acquire) == FREE);
        if let Some(i) = self.current {
            self.slots[i].complete = true;
        }
        self.current.is_some()
    }

    /// Timestamp writes for one render pass, if a pair of queries is free.
    pub fn pass(&mut self, label: &'static str) -> Option<gpu::RenderPassTimestampWrites<'_>> {
        let i = self.current?;
        if self.used + 2 > self.capacity {
            self.slots[i].complete = false;
            return None;
        }
        let first = self.used;
        self.used += 2;
        self.labels.push(label);
        Some(gpu::RenderPassTimestampWrites {
            query_set: &self.slots[i].set,
            beginning_of_pass_write_index: Some(first),
            end_of_pass_write_index: Some(first + 1),
        })
    }

    /// Seal the set for this frame. Metal's end-of-fragment counter may
    /// still contain the previous sample when read by an in-buffer blit.
    /// Wait for GPU completion asynchronously before resolving the counters.
    pub fn resolve(&mut self, encoder: &mut gpu::CommandEncoder) {
        let Some(i) = self.current.take() else { return };
        if self.used == 0 {
            return;
        }
        let slot = &mut self.slots[i];
        slot.labels.clone_from(&self.labels);
        slot.frame = self.frame;
        let state = slot.state.clone();
        state.store(PENDING, Ordering::Release);
        encoder.on_submitted_work_done(move || state.store(FINISHED, Ordering::Release));
    }

    fn resolve_finished(&mut self, gpu: &Gpu) {
        let mut encoder = None;
        let mut mask = 0u32;
        for (i, slot) in self.slots.iter().enumerate() {
            if slot.state.load(Ordering::Acquire) != FINISHED {
                continue;
            }
            let n = slot.labels.len() as u32 * 2;
            let e = encoder.get_or_insert_with(|| {
                gpu.device
                    .create_command_encoder(&gpu::CommandEncoderDescriptor {
                        label: Some("Resolve completed Metal timestamps"),
                    })
            });
            e.resolve_query_set(&slot.set, 0..n, &self.resolve, 0);
            e.copy_buffer_to_buffer(&self.resolve, 0, &slot.buffer, 0, u64::from(n) * 8);
            mask |= 1 << i;
        }
        let Some(encoder) = encoder else { return };
        gpu.queue.submit(Some(encoder.finish()));
        for (i, slot) in self.slots.iter().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            let state = slot.state.clone();
            state.store(MAPPING, Ordering::Release);
            slot.buffer
                .slice(..slot.labels.len() as u64 * 16)
                .map_async(gpu::MapMode::Read, move |r| {
                    state.store(if r.is_ok() { READY } else { FREE }, Ordering::Release);
                });
        }
    }

    /// For test and capture teardown only. Normal gameplay uses collect_with.
    pub fn drain(&mut self, gpu: &Gpu, mut receive: impl FnMut(FrameTime)) -> anyhow::Result<()> {
        gpu.wait()?;
        self.collect_with(gpu, &mut receive);
        gpu.wait()?;
        self.collect_with(gpu, receive);
        Ok(())
    }

    /// Collect finished results without blocking. Returns the newest frame's
    /// pass durations in milliseconds.
    pub fn collect(&mut self, gpu: &Gpu) -> Option<&(u64, Vec<(&'static str, f64)>)> {
        self.collect_with(gpu, |_| {});
        self.latest.as_ref()
    }

    /// Report every ready measurement, even when several frames finish
    /// between polls. A busy ring or failed map leaves a missing frame ID.
    /// Join by submission ID. Never reuse a previous sample in an empty slot.
    pub fn collect_with(&mut self, gpu: &Gpu, mut receive: impl FnMut(FrameTime)) {
        let _ = gpu.device.poll(gpu::PollType::Poll);
        self.resolve_finished(gpu);
        for slot in &mut self.slots {
            if slot.state.load(Ordering::Acquire) != READY {
                continue;
            }
            let n = slot.labels.len();
            {
                let data = slot.buffer.slice(..(n as u64 * 16)).get_mapped_range();
                if let Ok(data) = data {
                    let result = frames::decode(
                        slot.frame,
                        &slot.labels,
                        &data,
                        self.period_ns,
                        slot.complete,
                    );
                    if self.latest.as_ref().is_none_or(|(f, _)| *f < slot.frame) {
                        let rows = result
                            .passes
                            .iter()
                            .filter_map(|p| p.nanoseconds.map(|v| (p.name, v as f64 * 1e-6)))
                            .collect();
                        self.latest = Some((slot.frame, rows));
                    }
                    receive(result);
                }
            }
            slot.buffer.unmap();
            slot.state.store(FREE, Ordering::Release);
        }
    }
}
