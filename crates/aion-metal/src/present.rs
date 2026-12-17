use crate::{
    device::{Buffer, Gpu, PipelineDesc, RenderPipeline, Surface, Texture, TextureDesc},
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
            streams: &[],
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
        target: &dyn Surface,
        scene: &Texture,
        hud: Option<&Texture>,
        timestamps: Option<Timestamps<'_>>,
    ) -> Result<()> {
        let format = target.texture().format();
        ensure!(
            format == self.format,
            "present pass built for {:?} cannot draw into {format:?}",
            self.format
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
        pass.draw(3, 1)
    }
}

pub fn read(gpu: &Gpu, surface: &dyn Surface) -> Result<Vec<[f32; 4]>> {
    let texture = surface.texture();
    let format = texture
        .format()
        .readback()
        .with_context(|| format!("unsupported readback format {:?}", texture.format()))?;
    let pitch = texture.width() * texture.format().bytes_per_pixel();
    let mut host = gpu.host(pitch as usize * texture.height() as usize)?;
    let mut encoder = gpu.encoder()?;
    let readback = encoder.read_texture(texture, &mut host)?;
    gpu.submit(encoder)?;
    let data = readback.bytes()?;
    Ok(verify::decode(
        data,
        texture.width(),
        texture.height(),
        pitch,
        format,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::display::negotiate;
    use aion_present::Preferences;

    fn texture(gpu: &Gpu, format: Format) -> Texture {
        gpu.texture(TextureDesc {
            width: 2,
            height: 2,
            format,
            mips: 1,
            samples: 1,
        })
        .unwrap()
    }

    #[test]
    fn a_missing_overlay_leaves_the_scene_untouched() {
        let gpu = Gpu::new().unwrap();
        let out = negotiate(None, Preferences::default());
        let scene = texture(&gpu, Format::Rgba16Float);
        let half = [0x00, 0x38, 0x00, 0x38, 0x00, 0x38, 0x00, 0x3c].repeat(4);
        gpu.write_texture(&scene, 0, &half).unwrap();
        let pass = PresentPass::new(&gpu, &out).unwrap();
        let mut shown = Vec::new();
        for overlay in [Overlay::None, Overlay::Straight, Overlay::Premultiplied] {
            pass.configure(&gpu, &out, overlay).unwrap();
            let target = texture(&gpu, out.format);
            let mut encoder = gpu.encoder().unwrap();
            pass.draw(&mut encoder, &target, &scene, None, None)
                .unwrap();
            gpu.submit(encoder).unwrap();
            shown.push(read(&gpu, &target).unwrap());
        }
        let want = out.target().encode([0.5; 3]);
        for p in &shown[0] {
            assert!((0..3).all(|c| (f64::from(p[c]) - want[c]).abs() < 2. / 255.));
        }
        assert_eq!(shown[0], shown[1]);
        assert_eq!(shown[0], shown[2]);
    }
}
