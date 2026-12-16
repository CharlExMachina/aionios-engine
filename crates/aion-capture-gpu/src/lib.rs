//! Direct offscreen recording for native wgpu hosts. The game supplies its
//! resolved, scene-linear target before display conversion. This crate adds
//! no window, codec, process, filesystem or simulation dependency.
//!
//! A single reusable frame is deliberately backpressured. Call [Tap::write]
//! only on an offline capture thread, after scene drawing has been submitted.
//! For offline pixel comparisons, [Tap::confirmed] also checks a fresh redraw.
//! The caller's wgpu features select the backend.
#![cfg(not(target_family = "wasm"))]
use anyhow::{Context, Result, ensure};
use std::{io::Write, time::Duration};
use wgpu::{BufferUsages as U, Device, Texture};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Format {
    /// BT.2020 PQ, 203 cd/m² diffuse white, 1000 cd/m² mastering peak.
    /// Ten-bit studio range, 4:2:0 center, MSB-aligned little endian.
    #[default]
    P010,
    /// Opaque sRGB, RGBA byte order. For SDR deliveries.
    Rgba,
}
impl Format {
    pub fn frame_bytes(self, width: u32, height: u32) -> Result<usize> {
        ensure!(width > 0 && height > 0, "empty video frame");
        let bytes = match self {
            Self::P010 => {
                ensure!(
                    width.is_multiple_of(2) && height.is_multiple_of(2),
                    "P010 needs even dimensions"
                );
                3
            }
            Self::Rgba => 4,
        };
        (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(bytes))
            .filter(|&n| n <= usize::MAX - 4)
            .context("video frame exceeds address space")
    }
}

pub struct Tap {
    compute: wgpu::ComputePipeline,
    resources: wgpu::BindGroup,
    packed: wgpu::Buffer,
    readback: wgpu::Buffer,
    groups: (u32, u32),
}

impl Tap {
    /// Bind once per target or format change. Retains two frame buffers,
    /// each with a four-byte fault counter, independent of the shot length.
    pub async fn new(device: &Device, scene: &Texture, format: Format) -> Result<Self> {
        ensure!(
            scene.format() == wgpu::TextureFormat::Rgba16Float
                && scene.sample_count() == 1
                && scene.depth_or_array_layers() == 1
                && scene.dimension() == wgpu::TextureDimension::D2
                && scene.mip_level_count() == 1
                && scene.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING),
            "capture requires a resolved single-level linear RGBA16F texture with TEXTURE_BINDING"
        );
        let (w, h) = (scene.width(), scene.height());
        let size = format.frame_bytes(w, h)? as u64 + 4;
        let limits = device.limits();
        ensure!(
            size <= limits.max_buffer_size && size <= limits.max_storage_buffer_binding_size,
            "capture frame exceeds device storage limits"
        );
        let (name, block) = match format {
            Format::P010 => ("p010", 16),
            Format::Rgba => ("rgba", 8),
        };
        let groups = (w.div_ceil(block), h.div_ceil(block));
        ensure!(
            groups.0.max(groups.1) <= limits.max_compute_workgroups_per_dimension,
            "capture frame exceeds device compute limits"
        );
        let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("video output"),
            source: wgpu::ShaderSource::Wgsl(include_str!("video.wgsl").into()),
        });
        let compute = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(name),
            layout: None,
            module: &module,
            entry_point: Some(name),
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(err) = scope.pop().await {
            let _ = memory.pop().await;
            anyhow::bail!("cannot create video pipeline: {err}");
        }
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let packed = buffer("video convert", U::STORAGE | U::COPY_SRC | U::COPY_DST);
        let readback = buffer("video readback", U::MAP_READ | U::COPY_DST);
        let resources = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("video source"),
            layout: &compute.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &scene.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: packed.as_entire_binding(),
                },
            ],
        });
        let validation = scope.pop().await;
        let memory = memory.pop().await;
        if let Some(err) = validation.or(memory) {
            anyhow::bail!("cannot bind video output: {err}");
        }
        Ok(Self {
            compute,
            resources,
            packed,
            readback,
            groups,
        })
    }

    pub fn bytes(&self) -> usize {
        self.readback.size() as usize - 4
    }
    /// Convert a committed picture and stream it directly out of the mapping.
    /// On a downstream error the mapping is still released.
    pub fn write(
        &mut self,
        device: &Device,
        queue: &wgpu::Queue,
        mut sink: impl Write,
    ) -> Result<()> {
        self.read(device, queue, |_| Ok(()), |data| Ok(sink.write_all(data)?))
    }

    /// Request repeated-readback verification for offline work. Allocates one
    /// host frame. The regular tap never pays for a redraw or this allocation.
    pub fn confirmed(self) -> Result<ConfirmedTap> {
        let mut prior = Vec::new();
        prior.try_reserve_exact(self.bytes())?;
        Ok(ConfirmedTap { tap: self, prior })
    }

    fn read<T>(
        &mut self,
        device: &Device,
        queue: &wgpu::Queue,
        draw: impl FnOnce(&mut wgpu::CommandEncoder) -> Result<()>,
        consume: impl FnOnce(&[u8]) -> Result<T>,
    ) -> Result<T> {
        let mut enc = device.create_command_encoder(&Default::default());
        draw(&mut enc)?;
        enc.clear_buffer(&self.packed, 0, Some(4));
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.compute);
            pass.set_bind_group(0, &self.resources, &[]);
            pass.dispatch_workgroups(self.groups.0, self.groups.1, 1);
        }
        enc.copy_buffer_to_buffer(&self.packed, 0, &self.readback, 0, self.packed.size());
        let submitted = queue.submit([enc.finish()]);
        let (send, recv) = std::sync::mpsc::sync_channel(1);
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = send.send(result);
            });
        let result = (|| -> Result<T> {
            device.poll(wgpu::PollType::Wait {
                submission_index: Some(submitted),
                timeout: Some(Duration::from_secs(20)),
            })?;
            recv.recv_timeout(Duration::from_secs(1))??;
            let view = self.readback.slice(..).get_mapped_range()?;
            ensure!(view[..4] == [0u8; 4], "nonfinite light in capture source");
            consume(&view[4..])
        })();
        self.readback.unmap();
        result
    }
}

/// Offline-only confirmation of the bytes that will reach the encoder.
/// This checks repeatability within a picture. Separate re-renders still
/// need an independent comparison of the recorded frame hashes.
pub struct ConfirmedTap {
    tap: Tap,
    prior: Vec<u8>,
}

impl ConfirmedTap {
    /// Bound the work and fail the picture if the renderer cannot settle.
    pub const MAX_DRAWS: u32 = 5;

    pub fn bytes(&self) -> usize {
        self.tap.bytes()
    }

    /// Render one immutable presentation repeatedly. Update uniforms and
    /// state before entry. The closure must draw the whole target without
    /// advancing pose, history, random streams or any other mutable state.
    /// Only two consecutive byte-identical draws can commit one picture.
    /// The return value is the number of draws, including the first two.
    pub fn write(
        &mut self,
        device: &Device,
        queue: &wgpu::Queue,
        mut draw: impl FnMut(&mut wgpu::CommandEncoder) -> Result<()>,
        mut sink: impl Write,
    ) -> Result<u32> {
        self.prior.clear();
        for n in 1..=Self::MAX_DRAWS {
            let confirmed = self.tap.read(device, queue, &mut draw, |data| {
                if self.prior == data {
                    sink.write_all(data)?;
                    return Ok(true);
                }
                self.prior.clear();
                self.prior.extend_from_slice(data);
                Ok(false)
            })?;
            if confirmed {
                return Ok(n);
            }
        }
        anyhow::bail!("unstable GPU picture after {} draws", Self::MAX_DRAWS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_packed_sizes() {
        assert_eq!(Format::default(), Format::P010);
        assert_eq!(Format::P010.frame_bytes(3840, 2160).unwrap(), 24_883_200);
        assert_eq!(Format::Rgba.frame_bytes(117, 319).unwrap(), 149_292);
        assert!(Format::P010.frame_bytes(101, 10).is_err());
        assert!(Format::P010.frame_bytes(16, 0).is_err());
        assert!(Format::Rgba.frame_bytes(u32::MAX, u32::MAX).is_err());
    }
}
