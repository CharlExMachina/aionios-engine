use crate::{
    device::{Buffer, Gpu, PipelineDesc, RenderPipeline, Texture, TextureDesc},
    display::{Output, Signal},
    encode::{Encoder, Load, Pass, Target},
    format::Format,
    timing::Timestamps,
};
use aion_present::verify::{self, Overlay};
use anyhow::{Context, Result, ensure};

pub const SHADER: &str = include_str!("present.metal");

pub struct PresentPass {
    pipeline: RenderPipeline,
    params: Buffer,
    blank: Texture,
    format: Format,
}

impl PresentPass {
    pub fn new(gpu: &Gpu, out: &Output) -> Result<Self> {
        let library = gpu.library(SHADER)?;
        let pipeline = gpu.render_pipeline(&PipelineDesc {
            library: &library,
            vertex: "vs",
            fragment: "fs",
            format: out.format,
            blend: None,
            depth: None,
            samples: 1,
            cull_back: false,
        })?;
        let params = gpu.buffer(16)?;
        let blank = gpu.texture(TextureDesc {
            width: 1,
            height: 1,
            format: Format::Rgba8Unorm,
            mips: 1,
            samples: 1,
        })?;
        let pass = Self {
            pipeline,
            params,
            blank,
            format: out.format,
        };
        pass.configure(gpu, out, Overlay::None)?;
        Ok(pass)
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn configure(&self, gpu: &Gpu, out: &Output, overlay: Overlay) -> Result<()> {
        let mode: u32 = match out.signal {
            Signal::Sdr => 0,
            Signal::Edr => 1,
        };
        let span = (out.peak_relative - 1.).max(1e-6) as f32;
        let mut data = [0u8; 16];
        data[0..4].copy_from_slice(&mode.to_le_bytes());
        data[4..8].copy_from_slice(&span.to_le_bytes());
        data[8..12].copy_from_slice(&overlay.code().to_le_bytes());
        gpu.write(&self.params, 0, &data)
    }

    pub fn draw(
        &self,
        encoder: &mut Encoder,
        target: &Texture,
        scene: &Texture,
        hud: Option<&Texture>,
        timestamps: Option<Timestamps<'_>>,
    ) -> Result<()> {
        ensure!(
            target.format() == self.format,
            "present pass built for {:?} cannot draw into {:?}",
            self.format,
            target.format()
        );
        let mut pass = encoder.render(&Pass {
            color: Target {
                texture: target,
                resolve: None,
                load: Load::Clear([0., 0., 0., 1.]),
                store: true,
            },
            depth: None,
            timestamps,
        })?;
        pass.pipeline(&self.pipeline)?;
        pass.fragment_texture(0, scene)?;
        pass.fragment_texture(1, hud.unwrap_or(&self.blank))?;
        pass.fragment_buffer(0, &self.params, 0)?;
        pass.draw(3, 1);
        Ok(())
    }
}

pub fn read(gpu: &Gpu, texture: &Texture) -> Result<Vec<[f32; 4]>> {
    let format = texture
        .format()
        .readback()
        .with_context(|| format!("unsupported readback format {:?}", texture.format()))?;
    let mut encoder = gpu.encoder()?;
    let readback = encoder.read_texture(gpu, texture)?;
    gpu.submit(encoder)?;
    let pitch = readback.pitch as u32;
    let data = readback.bytes()?;
    Ok(verify::decode(
        &data,
        texture.width(),
        texture.height(),
        pitch,
        format,
    )?)
}
