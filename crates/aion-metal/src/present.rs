//! The final pass onto a negotiated drawable, plus the CPU reference and a
//! readback check of what was actually written to the presented texture.
use crate::{
    device::Gpu,
    display::{Output, Signal},
};
use anyhow::{Result, bail, ensure};
use wgpu as gpu;

pub struct PresentPass {
    pipeline: gpu::RenderPipeline,
    layout: gpu::BindGroupLayout,
    params: gpu::Buffer,
    dummy: gpu::TextureView,
    format: gpu::TextureFormat,
}

pub const SHADER: &str = include_str!("present.wgsl");

/// How an RGBA8 sRGB-coded overlay is composited over the scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    None,
    /// Colour codes with straight alpha.
    Straight,
    /// Colour codes multiplied by alpha, as left by premultiplied blending.
    Premultiplied,
}
impl Overlay {
    fn code(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Straight => 1,
            Self::Premultiplied => 2,
        }
    }
    /// Straight-alpha sRGB codes (0–1) and alpha for an overlay texel.
    pub fn unpack(self, h: [u8; 4]) -> ([f64; 3], f64) {
        let a = f64::from(h[3]) / 255.;
        let c = [0, 1, 2].map(|k| {
            let v = f64::from(h[k]) / 255.;
            match self {
                Self::Premultiplied if a > 0. => v / a,
                _ => v,
            }
        });
        (c, if self == Self::None { 0. } else { a })
    }
}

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

fn srgb_to_linear(c: f64) -> f64 {
    aion_color::from_srgb(c)
}

/// Expected drawable value for a scene pixel and an optional overlay texel.
pub fn expected(out: &Output, scene: [f32; 4], hud: Option<([u8; 4], Overlay)>) -> [f64; 3] {
    let mut c = [scene[0], scene[1], scene[2]].map(|v| {
        if v.is_finite() {
            f64::from(v).max(0.)
        } else {
            0.
        }
    });
    if let Some((h, mode)) = hud {
        let (o, a) = mode.unpack(h);
        for k in 0..3 {
            c[k] += (srgb_to_linear(o[k]) - c[k]) * a;
        }
    }
    out.reference(c)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SignalCheck {
    pub pixels: usize,
    /// SDR: largest difference in 8-bit codes. EDR: largest difference in
    /// units of the binary16 spacing at the expected value.
    pub max_error: f64,
    pub mean_error: f64,
    pub worst: (u32, u32),
    /// Largest value written, relative to reference white.
    pub peak: f64,
    /// Pixels with any component above reference white.
    pub above_white: usize,
    pub pass: bool,
}

fn half_spacing(v: f64) -> f64 {
    let v = v.abs().max(6.103_515_625e-5);
    2f64.powi(v.log2().floor() as i32 - 10)
}

/// Compare a drawable readback with the CPU transform of the scene readback.
pub fn check(
    out: &Output,
    width: u32,
    scene: &[[f32; 4]],
    hud: Option<(&[[u8; 4]], Overlay)>,
    drawable: &[[f32; 4]],
) -> Result<SignalCheck> {
    ensure!(
        scene.len() == drawable.len() && hud.is_none_or(|(h, _)| h.len() == scene.len()),
        "mismatched readbacks"
    );
    let mut r = SignalCheck::default();
    let mut sum = 0.;
    for (i, (s, d)) in scene.iter().zip(drawable).enumerate() {
        let e = expected(out, *s, hud.map(|(h, m)| (h[i], m)));
        let mut err = 0f64;
        for k in 0..3 {
            let actual = f64::from(d[k]);
            let diff = (actual - e[k]).abs();
            err = err.max(match out.signal {
                Signal::Sdr => ((actual * 255.).round() - (e[k] * 255.).round()).abs(),
                Signal::Edr => diff / half_spacing(e[k]),
            });
            r.peak = r.peak.max(actual);
        }
        if d[..3].iter().any(|&v| v > 1.0001) {
            r.above_white += 1;
        }
        sum += err;
        if err > r.max_error {
            r.max_error = err;
            r.worst = (i as u32 % width, i as u32 / width);
        }
    }
    r.pixels = scene.len();
    r.mean_error = sum / r.pixels.max(1) as f64;
    // GPU pow/divide may differ from f64 by a few ulps before quantisation.
    r.pass = match out.signal {
        Signal::Sdr => r.max_error <= 1.,
        Signal::Edr => r.max_error <= 4.,
    };
    Ok(r)
}

/// Copy a single-sample 2D colour texture back to the CPU (blocking).
/// Offline capture and verification only; never in the interactive loop.
pub fn read(gpu: &Gpu, texture: &gpu::Texture) -> Result<Vec<[f32; 4]>> {
    use gpu::TextureFormat as F;
    let (w, h) = (texture.width(), texture.height());
    let bpp = match texture.format() {
        F::Rgba16Float => 8,
        F::Rgba32Float => 16,
        F::Rgba8Unorm | F::Rgba8UnormSrgb | F::Bgra8Unorm | F::Bgra8UnormSrgb => 4,
        f => bail!("unsupported readback format {f:?}"),
    };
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
    let bgra = matches!(texture.format(), F::Bgra8Unorm | F::Bgra8UnormSrgb);
    let mut out = Vec::with_capacity((w * h) as usize);
    for row in data.chunks_exact(pitch as usize) {
        for px in row[..(w * bpp) as usize].chunks_exact(bpp as usize) {
            let v: [f32; 4] = match bpp {
                8 => std::array::from_fn(|i| {
                    half::f16::from_le_bytes([px[i * 2], px[i * 2 + 1]]).to_f32()
                }),
                16 => std::array::from_fn(|i| {
                    f32::from_le_bytes(px[i * 4..i * 4 + 4].try_into().unwrap())
                }),
                _ => {
                    let c: [f32; 4] = std::array::from_fn(|i| f32::from(px[i]) / 255.);
                    if bgra { [c[2], c[1], c[0], c[3]] } else { c }
                }
            };
            out.push(v);
        }
    }
    drop(data);
    buffer.unmap();
    Ok(out)
}
