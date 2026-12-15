//! Opt-in wgpu renderer primitives. Renderers may fail or be omitted entirely.
//! Inputs are immutable presentation data. CPU simulation never imports this crate.
#![forbid(unsafe_code)]
use anyhow::{Context, Result, ensure};
pub use wgpu;
use wgpu as gpu;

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

    /// Explicit offline readback. Gameplay never calls this in the render loop.
    /// Returns linear float components without clamping negative or HDR values.
    #[cfg(not(target_family = "wasm"))]
    pub fn read(&self, target: &gpu::Texture) -> Result<Vec<[f32; 4]>> {
        use std::time::Duration;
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
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let slice = dest.slice(..);
        slice.map_async(gpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(gpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(30)),
        })?;
        rx.recv_timeout(Duration::from_secs(5))??;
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
