//! The final pass onto a negotiated drawable, plus the CPU reference and a
//! readback check of what was actually written to the presented texture.
//!
//! The CPU reference, overlay unpacking, pixel comparison and byte decoding
//! are API-neutral and live in [`aion_present::verify`]; the items below keep
//! their `aion_metal::present` paths and behaviour.
use crate::{
    device::Gpu,
    display::{Output, Signal},
};
use aion_present::verify::{self, PixelFormat};
use anyhow::{Result, bail, ensure};
use wgpu as gpu;

pub use aion_present::verify::{Overlay, SignalCheck};

pub struct PresentPass {
    pipeline: gpu::RenderPipeline,
    layout: gpu::BindGroupLayout,
    params: gpu::Buffer,
    dummy: gpu::TextureView,
    format: gpu::TextureFormat,
}

pub const SHADER: &str = include_str!("present.wgsl");

impl PresentPass {
    pub fn new(gpu: &Gpu, out: &Output) -> Result<Self> {
        let d = &gpu.device;
        let scope = d.push_error_scope(gpu::ErrorFilter::Validation);
        let module = d.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("Aionios present"),
            source: gpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let texture = |binding| gpu::BindGroupLayoutEntry {
            binding,
            visibility: gpu::ShaderStages::FRAGMENT,
            ty: gpu::BindingType::Texture {
                sample_type: gpu::TextureSampleType::Float { filterable: false },
                view_dimension: gpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = d.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("Aionios present"),
            entries: &[
                texture(0),
                texture(1),
                gpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: gpu::ShaderStages::FRAGMENT,
                    ty: gpu::BindingType::Buffer {
                        ty: gpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = d.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("Aionios present"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = d.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("Aionios present"),
            layout: Some(&pipeline_layout),
            vertex: gpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(gpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(out.format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        if let Some(e) = pollster_block(scope.pop()) {
            bail!("present pipeline rejected: {e}");
        }
        let params = d.create_buffer(&gpu::BufferDescriptor {
            label: Some("Aionios present params"),
            size: 16,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dummy = d
            .create_texture(&gpu::TextureDescriptor {
                label: Some("No overlay"),
                size: gpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format: gpu::TextureFormat::Rgba8Unorm,
                usage: gpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let pass = Self {
            pipeline,
            layout,
            params,
            dummy,
            format: out.format,
        };
        pass.configure(gpu, out, Overlay::None);
        Ok(pass)
    }

    pub fn format(&self) -> gpu::TextureFormat {
        self.format
    }

    /// Update the transform for `out` (same drawable format) and how an
    /// overlay is composited.
    pub fn configure(&self, gpu: &Gpu, out: &Output, overlay: Overlay) {
        let mode: u32 = match out.signal {
            Signal::Sdr => 0,
            Signal::Edr => 1,
        };
        let span = (out.peak_relative - 1.).max(1e-6) as f32;
        let mut data = [0u8; 16];
        data[0..4].copy_from_slice(&mode.to_le_bytes());
        data[4..8].copy_from_slice(&span.to_le_bytes());
        data[8..12].copy_from_slice(&overlay.code().to_le_bytes());
        gpu.queue.write_buffer(&self.params, 0, &data);
    }

    /// `scene`: RGBA16F (or RGBA32F) relative linear light, same size as the
    /// drawable. `hud`: RGBA8 sRGB codes, same size, alpha per [`Overlay`].
    pub fn bind(
        &self,
        gpu: &Gpu,
        scene: &gpu::TextureView,
        hud: Option<&gpu::TextureView>,
    ) -> gpu::BindGroup {
        gpu.device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("Aionios present"),
            layout: &self.layout,
            entries: &[
                gpu::BindGroupEntry {
                    binding: 0,
                    resource: gpu::BindingResource::TextureView(scene),
                },
                gpu::BindGroupEntry {
                    binding: 1,
                    resource: gpu::BindingResource::TextureView(hud.unwrap_or(&self.dummy)),
                },
                gpu::BindGroupEntry {
                    binding: 2,
                    resource: self.params.as_entire_binding(),
                },
            ],
        })
    }

    pub fn draw(
        &self,
        encoder: &mut gpu::CommandEncoder,
        target: &gpu::TextureView,
        bind: &gpu::BindGroup,
        timestamps: Option<gpu::RenderPassTimestampWrites<'_>>,
    ) {
        let mut pass = encoder.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("Aionios present"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: target,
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
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn pollster_block<F: std::future::Future>(f: F) -> F::Output {
    // The validation scope future resolves immediately on native backends.
    let waker = std::task::Waker::noop();
    let mut cx = std::task::Context::from_waker(waker);
    let mut f = std::pin::pin!(f);
    loop {
        if let std::task::Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}

/// Expected drawable value for a scene pixel and an optional overlay texel.
pub fn expected(out: &Output, scene: [f32; 4], hud: Option<([u8; 4], Overlay)>) -> [f64; 3] {
    verify::expected(&out.target(), scene, hud)
}

/// Compare a drawable readback with the CPU transform of the scene readback.
/// SDR passes within 1 8-bit code, EDR within 4 binary16 spacings.
pub fn check(
    out: &Output,
    width: u32,
    scene: &[[f32; 4]],
    hud: Option<(&[[u8; 4]], Overlay)>,
    drawable: &[[f32; 4]],
) -> Result<SignalCheck> {
    Ok(verify::check(&out.target(), width, scene, hud, drawable)?)
}

/// Copy a single-sample 2D colour texture back to the CPU (blocking).
/// Offline capture and verification only; never in the interactive loop.
pub fn read(gpu: &Gpu, texture: &gpu::Texture) -> Result<Vec<[f32; 4]>> {
    use gpu::TextureFormat as F;
    let (w, h) = (texture.width(), texture.height());
    let format = match texture.format() {
        F::Rgba16Float => PixelFormat::Rgba16Float,
        F::Rgba32Float => PixelFormat::Rgba32Float,
        F::Rgba8Unorm | F::Rgba8UnormSrgb => PixelFormat::Rgba8,
        F::Bgra8Unorm | F::Bgra8UnormSrgb => PixelFormat::Bgra8,
        f => bail!("unsupported readback format {f:?}"),
    };
    let bpp = format.bytes_per_pixel();
    ensure!(
        texture.usage().contains(gpu::TextureUsages::COPY_SRC) && texture.sample_count() == 1,
        "texture is not copyable"
    );
    let pitch = (w * bpp).next_multiple_of(gpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&gpu::BufferDescriptor {
        label: Some("Readback"),
        size: u64::from(pitch) * u64::from(h),
        usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        gpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: gpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(pitch),
                rows_per_image: Some(h),
            },
        },
        texture.size(),
    );
    gpu.queue.submit([enc.finish()]);
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    buffer.slice(..).map_async(gpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    gpu.device.poll(gpu::PollType::wait_indefinitely())?;
    rx.recv()??;
    let data = buffer.slice(..).get_mapped_range()?;
    let out = verify::decode(&data, w, h, pitch, format)?;
    drop(data);
    buffer.unmap();
    Ok(out)
}
