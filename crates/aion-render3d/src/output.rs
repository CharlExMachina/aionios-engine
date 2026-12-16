//! Optional final color transform. Targets here are offscreen signal captures.
//! The OS/window host must negotiate compatible color signaling separately.
use crate::{FULLSCREEN_TRIANGLE, Renderer, wgpu as gpu};
use aion_color::output::{Signal, View};
use anyhow::{Result, ensure};
use gpu::util::DeviceExt;

pub struct OutputPass {
    pipeline: gpu::RenderPipeline,
}
pub struct OutputBinding {
    group: gpu::BindGroup,
    src: gpu::Texture,
    pipeline: gpu::RenderPipeline,
    view: View,
}

impl OutputPass {
    pub async fn new(r: &Renderer) -> Result<Self> {
        ensure!(r.float_attachment, "float capture unavailable");
        let source = [FULLSCREEN_TRIANGLE, include_str!("output.wgsl")].concat();
        Ok(Self {
            pipeline: r
                .fullscreen("Output transform", &source, gpu::TextureFormat::Rgba16Float)
                .await?,
        })
    }

    /// Cache per input texture and output configuration. Replace the binding
    /// on a resize or display change. No per-draw buffer allocations.
    pub fn bind(&self, r: &Renderer, src: &gpu::Texture, view: View) -> Result<OutputBinding> {
        ensure!(
            src.format() == gpu::TextureFormat::Rgba16Float
                && src.sample_count() == 1
                && src.depth_or_array_layers() == 1
                && src.dimension() == gpu::TextureDimension::D2
                && src.usage().contains(gpu::TextureUsages::TEXTURE_BINDING),
            "expected a resolved, readable linear RGBA16F input"
        );
        let mode: u32 = match view.signal() {
            Signal::Srgb => 0,
            Signal::Pq2020 => 1,
            Signal::ScRgb => 2,
        };
        let mut data = [0_u8; 16];
        data[0..4].copy_from_slice(&mode.to_le_bytes());
        data[4..8].copy_from_slice(&(view.paper() as f32).to_le_bytes());
        data[8..12].copy_from_slice(&(view.peak() as f32).to_le_bytes());
        let u = r
            .device
            .create_buffer_init(&gpu::util::BufferInitDescriptor {
                label: Some("Display settings"),
                contents: &data,
                usage: gpu::BufferUsages::UNIFORM,
            });
        let image = src.create_view(&Default::default());
        let group = r.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("Output transform"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                gpu::BindGroupEntry {
                    binding: 0,
                    resource: gpu::BindingResource::TextureView(&image),
                },
                gpu::BindGroupEntry {
                    binding: 1,
                    resource: u.as_entire_binding(),
                },
            ],
        });
        Ok(OutputBinding {
            group,
            src: src.clone(),
            pipeline: self.pipeline.clone(),
            view,
        })
    }

    /// The final output is already encoded. A platform host must avoid a
    /// second OETF and select a separate destination from the input.
    pub fn draw(&self, r: &Renderer, binding: &OutputBinding, dst: &gpu::Texture) -> Result<()> {
        ensure!(
            binding.pipeline == self.pipeline
                && dst != &binding.src
                && dst.width() == binding.src.width()
                && dst.height() == binding.src.height()
                && dst.sample_count() == 1
                && dst.depth_or_array_layers() == 1
                && dst.format() == gpu::TextureFormat::Rgba16Float
                && dst.usage().contains(gpu::TextureUsages::RENDER_ATTACHMENT),
            "incompatible output target"
        );
        r.draw_fullscreen(&self.pipeline, dst, Some(&binding.group));
        Ok(())
    }
}

impl OutputBinding {
    pub const fn view(&self) -> View {
        self.view
    }
}
