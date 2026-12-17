use crate::device::Gpu;
use crate::wgpu as gpu;
use aion_present::frames::{self, FrameTime};
use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

const RING: usize = 16;
const _: () = assert!(RING <= u32::BITS as usize);
const FINISHED: u8 = 3;
const MAPPING: u8 = 4;
const FREE: u8 = 0;
const PENDING: u8 = 1;
const READY: u8 = 2;

const fn mapped(ok: bool) -> u8 {
    if ok { READY } else { FREE }
}

struct Slot {
    set: gpu::QuerySet,
    buffer: gpu::Buffer,
    state: Arc<AtomicU8>,
    labels: Vec<&'static str>,
    frame: u64,
    complete: bool,
}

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
}

impl GpuTimer {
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
        })
    }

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
                    state.store(mapped(r.is_ok()), Ordering::Release);
                });
        }
    }

    pub fn drain(&mut self, gpu: &Gpu, mut receive: impl FnMut(FrameTime)) -> anyhow::Result<()> {
        gpu.wait()?;
        self.collect_with(gpu, &mut receive);
        gpu.wait()?;
        self.collect_with(gpu, receive);
        Ok(())
    }

    pub fn collect_with(&mut self, gpu: &Gpu, mut receive: impl FnMut(FrameTime)) {
        let _ = gpu.device.poll(gpu::PollType::Poll);
        self.resolve_finished(gpu);
        for slot in &mut self.slots {
            if slot.state.load(Ordering::Acquire) != READY {
                continue;
            }
            let bytes = slot.labels.len() as u64 * 16;
            if let Ok(data) = slot.buffer.slice(..bytes).get_mapped_range() {
                receive(frames::decode(
                    slot.frame,
                    &slot.labels,
                    &data,
                    self.period_ns,
                    slot.complete,
                ));
            }
            slot.buffer.unmap();
            slot.state.store(FREE, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod map_result {
    use super::*;

    #[test]
    fn a_mapped_slot_is_ready_and_a_failed_map_frees_its_slot() {
        assert_eq!(mapped(true), READY);
        assert_eq!(mapped(false), FREE);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::device;

    fn metal() -> Gpu {
        pollster::block_on(Gpu::new(device::instance(), None)).unwrap()
    }

    fn target(gpu: &Gpu) -> gpu::TextureView {
        gpu.device
            .create_texture(&gpu::TextureDescriptor {
                label: None,
                size: gpu::Extent3d {
                    width: 4,
                    height: 4,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: gpu::TextureFormat::Rgba8Unorm,
                usage: gpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    }

    fn clear(
        encoder: &mut gpu::CommandEncoder,
        view: &gpu::TextureView,
        timestamps: Option<gpu::RenderPassTimestampWrites<'_>>,
    ) {
        encoder.begin_render_pass(&gpu::RenderPassDescriptor {
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: gpu::Operations {
                    load: gpu::LoadOp::Clear(gpu::Color::BLACK),
                    store: gpu::StoreOp::Store,
                },
            })],
            timestamp_writes: timestamps,
            ..Default::default()
        });
    }

    #[test]
    fn timer_is_absent_without_timestamps_or_passes() {
        let mut gpu = metal();
        assert!(GpuTimer::new(&gpu, 0).is_none());
        assert!(GpuTimer::new(&gpu, gpu::QUERY_SET_MAX_QUERIES / 2 + 1).is_none());
        gpu.timestamps = false;
        assert!(GpuTimer::new(&gpu, 1).is_none());
    }

    #[test]
    fn a_full_ring_skips_frames_and_an_extra_pass_marks_the_frame_incomplete() {
        let gpu = metal();
        let Some(mut timer) = GpuTimer::new(&gpu, 1) else {
            assert!(!gpu.timestamps);
            return;
        };
        let view = target(&gpu);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        assert!(timer.begin(0));
        clear(&mut encoder, &view, timer.pass("first"));
        assert!(timer.pass("second").is_none());
        timer.resolve(&mut encoder);
        gpu.queue.submit(Some(encoder.finish()));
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
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            clear(&mut encoder, &view, timer.pass("held"));
            timer.resolve(&mut encoder);
            held.push(encoder);
        }
        assert!(!timer.begin(RING as u64 + 1));
        assert!(timer.pass("skipped").is_none());
        gpu.queue.submit(held.into_iter().map(|e| e.finish()));
        timer.drain(&gpu, |r| records.push(r)).unwrap();
        assert_eq!(records.len(), RING + 1);
        assert!(timer.begin(RING as u64 + 2));
    }

    #[test]
    fn a_lost_device_drops_pending_measurements() {
        let gpu = metal();
        let Some(mut timer) = GpuTimer::new(&gpu, 1) else {
            assert!(!gpu.timestamps);
            return;
        };
        let view = target(&gpu);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        assert!(timer.begin(0));
        clear(&mut encoder, &view, timer.pass("lost"));
        timer.resolve(&mut encoder);
        gpu.queue.submit(Some(encoder.finish()));
        gpu.device.destroy();
        let mut records = Vec::new();
        let free = |timer: &GpuTimer| {
            timer
                .slots
                .iter()
                .all(|s| s.state.load(Ordering::Acquire) == FREE)
        };
        for _ in 0..200 {
            timer.collect_with(&gpu, |r| records.push(r));
            if free(&timer) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(records.is_empty());
        assert!(free(&timer));
    }
}
