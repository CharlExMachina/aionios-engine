//! Opt-in wgpu renderer primitives. Renderers may fail or be omitted entirely.
//! Inputs are immutable presentation data. CPU simulation never imports this crate.
#![forbid(unsafe_code)]
use anyhow::{Context, Result, ensure};
pub use wgpu;
pub mod mesh;
pub mod output;
use wgpu as gpu;

/// A three-vertex, full-screen triangle with the standard vs entry point.
pub const FULLSCREEN_TRIANGLE: &str = include_str!("fullscreen.wgsl");

pub struct Renderer {
    pub device: gpu::Device,
    pub queue: gpu::Queue,
    pub info: gpu::AdapterInfo,
    pub float_attachment: bool,
}

impl Renderer {
    pub async fn offscreen() -> Result<Self> {
        let instance =
            gpu::Instance::new(gpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = instance
            .request_adapter(&gpu::RequestAdapterOptions::default())
            .await
            .context("no offscreen wgpu adapter")?;
        Self::on_adapter(adapter).await
    }
    pub async fn on_adapter(adapter: gpu::Adapter) -> Result<Self> {
        let info = adapter.get_info();
        let needed = gpu::TextureUsages::RENDER_ATTACHMENT
            | gpu::TextureUsages::COPY_SRC
            | gpu::TextureUsages::TEXTURE_BINDING;
        let float_attachment = adapter
            .get_texture_format_features(gpu::TextureFormat::Rgba16Float)
            .allowed_usages
            .contains(needed);
        let (device, queue) = adapter
            .request_device(&gpu::DeviceDescriptor {
                label: Some("Aionios"),
                required_limits: gpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .context("requesting graphics device")?;
        Ok(Self {
            device,
            queue,
            info,
            float_attachment,
        })
    }

    pub fn target(
        &self,
        label: &str,
        width: u32,
        height: u32,
        format: gpu::TextureFormat,
    ) -> Result<gpu::Texture> {
        let max = self.device.limits().max_texture_dimension_2d;
        ensure!(
            (1..=max).contains(&width) && (1..=max).contains(&height),
            "invalid render target extent"
        );
        ensure!(
            matches!(
                format,
                gpu::TextureFormat::Rgba8Unorm
                    | gpu::TextureFormat::Rgba16Float
                    | gpu::TextureFormat::Depth32Float
            ),
            "unsupported target format"
        );
        ensure!(
            format != gpu::TextureFormat::Rgba16Float || self.float_attachment,
            "float rendering unavailable"
        );
        let mut usage = gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::TEXTURE_BINDING;
        if format != gpu::TextureFormat::Depth32Float {
            usage |= gpu::TextureUsages::COPY_SRC;
        }
        Ok(self.device.create_texture(&gpu::TextureDescriptor {
            label: Some(label),
            size: gpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        }))
    }

    /// Build a candidate under a validation scope. Callers replace a known-good
    /// pipeline only after this succeeds and a trial draw passes inspection.
    pub async fn fullscreen(
        &self,
        label: &str,
        source: &str,
        format: gpu::TextureFormat,
    ) -> Result<gpu::RenderPipeline> {
        let scope = self.device.push_error_scope(gpu::ErrorFilter::Validation);
        let module = self
            .device
            .create_shader_module(gpu::ShaderModuleDescriptor {
                label: Some(label),
                source: gpu::ShaderSource::Wgsl(source.into()),
            });
        let pipeline = self
            .device
            .create_render_pipeline(&gpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: gpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(gpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        if let Some(error) = scope.pop().await {
            anyhow::bail!("rejected {label} pipeline: {error}");
        }
        Ok(pipeline)
    }

    pub fn draw_fullscreen(
        &self,
        pipeline: &gpu::RenderPipeline,
        target: &gpu::Texture,
        bindings: Option<&gpu::BindGroup>,
    ) {
        let view = target.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&gpu::RenderPassDescriptor {
                label: Some("Fullscreen pass"),
                color_attachments: &[Some(gpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: gpu::Operations {
                        load: gpu::LoadOp::Clear(gpu::Color::BLACK),
                        store: gpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            if let Some(group) = bindings {
                pass.set_bind_group(0, group, &[]);
            }
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
    }

    fn stage_capture(&self, target: &gpu::Texture) -> Result<Capture> {
        let (width, height) = (target.width(), target.height());
        let bpp = match target.format() {
            gpu::TextureFormat::Rgba16Float => 8,
            gpu::TextureFormat::Rgba8Unorm => 4,
            _ => anyhow::bail!("unsupported readback format"),
        };
        ensure!(
            target.usage().contains(gpu::TextureUsages::COPY_SRC)
                && target.sample_count() == 1
                && target.depth_or_array_layers() == 1,
            "target must be a copyable resolved 2D texture"
        );
        let pitch = (width * bpp).next_multiple_of(gpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let size = u64::from(pitch) * u64::from(height);
        ensure!(
            size <= self.device.limits().max_buffer_size,
            "capture exceeds device budget"
        );
        let dest = self.device.create_buffer(&gpu::BufferDescriptor {
            label: Some("Offline readback"),
            size,
            usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            gpu::TexelCopyBufferInfo {
                buffer: &dest,
                layout: gpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: Some(height),
                },
            },
            target.size(),
        );
        let submission = self.queue.submit([encoder.finish()]);
        #[cfg(target_family = "wasm")]
        let _ = submission;
        Ok(Capture {
            dest,
            width,
            height,
            bpp,
            pitch,
            #[cfg(not(target_family = "wasm"))]
            submission,
        })
    }

    /// Offline readback on native hosts. Never block the interactive draw loop.
    #[cfg(not(target_family = "wasm"))]
    pub fn read(&self, target: &gpu::Texture) -> Result<Vec<[f32; 4]>> {
        use std::time::Duration;
        let capture = self.stage_capture(target)?;
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        capture
            .dest
            .slice(..)
            .map_async(gpu::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
        self.device.poll(gpu::PollType::Wait {
            submission_index: Some(capture.submission.clone()),
            timeout: Some(Duration::from_secs(30)),
        })?;
        rx.recv_timeout(Duration::from_secs(5))??;
        capture.decode()
    }

    /// The browser owns GPU progress. Yield to its event loop until mapping
    /// completes. Dropping a pending capture never publishes a partial image.
    #[cfg(target_family = "wasm")]
    pub async fn read_async(&self, target: &gpu::Texture) -> Result<Vec<[f32; 4]>> {
        let capture = self.stage_capture(target)?;
        let (tx, rx) = futures_channel::oneshot::channel();
        capture
            .dest
            .slice(..)
            .map_async(gpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
        rx.await.context("readback cancelled")??;
        capture.decode()
    }
}

struct Capture {
    dest: gpu::Buffer,
    width: u32,
    height: u32,
    bpp: u32,
    pitch: u32,
    #[cfg(not(target_family = "wasm"))]
    submission: gpu::SubmissionIndex,
}
impl Capture {
    /// Both paths return the same row order and preserve float components
    /// outside [0,1]. Strip the device pitch before exposing pixels.
    fn decode(self) -> Result<Vec<[f32; 4]>> {
        let Capture {
            dest,
            width,
            height,
            bpp,
            pitch,
            ..
        } = self;
        let slice = dest.slice(..);
        let mapped = slice.get_mapped_range()?;
        let mut pixels = Vec::with_capacity(width as usize * height as usize);
        for row in mapped.chunks_exact(pitch as usize) {
            for bytes in row[..(width * bpp) as usize].chunks_exact(bpp as usize) {
                pixels.push(std::array::from_fn(|i| {
                    if bpp == 4 {
                        f32::from(bytes[i]) / 255.
                    } else {
                        half::f16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]).to_f32()
                    }
                }));
            }
        }
        drop(mapped);
        dest.unmap();
        Ok(pixels)
    }
}
