use crate::{
    device::{Buffer, Gpu, PipelineDesc, RenderPipeline, Surface, Texture, TextureDesc},
    display::{Output, Signal},
    encode::{Encoder, Load, Pass, Target},
    format::Format,
    timing::Timestamps,
};
use aion_present::verify::{self, Overlay};
use anyhow::{Context, Result, ensure};

const SHADER: &str = include_str!("present.metal");
const OVERLAY_OFF: u64 = 16;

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
        let params = gpu.buffer(32)?;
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
        let mut data = [0u8; 32];
        for (at, code) in [
            (0, overlay.code()),
            (OVERLAY_OFF as usize, Overlay::None.code()),
        ] {
            data[at..at + 4].copy_from_slice(&mode.to_le_bytes());
            data[at + 4..at + 8].copy_from_slice(&span.to_le_bytes());
            data[at + 8..at + 12].copy_from_slice(&code.to_le_bytes());
        }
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
        let t = target.texture();
        ensure!(
            t.format() == self.format && t.samples() == 1,
            "present pass built for single-sample {:?} cannot draw into {:?} at {} samples",
            self.format,
            t.format(),
            t.samples()
        );
        let size = (t.width(), t.height());
        for (name, layer) in [("scene", Some(scene)), ("HUD", hud)] {
            if let Some(l) = layer {
                ensure!(
                    (l.width(), l.height()) == size,
                    "{name} of {}x{} does not match the {}x{} target",
                    l.width(),
                    l.height(),
                    size.0,
                    size.1
                );
            }
        }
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
        let params = if hud.is_some() { 0 } else { OVERLAY_OFF };
        pass.fragment_buffer(0, &self.params, params)?;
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

    fn halves(values: &[f32]) -> Vec<u8> {
        values
            .iter()
            .flat_map(|&v| {
                let h: u16 = if v.is_nan() {
                    0x7e00
                } else if v == f32::INFINITY {
                    0x7c00
                } else if v == f32::NEG_INFINITY {
                    0xfc00
                } else if v == -1. {
                    0xbc00
                } else if v == 1. {
                    0x3c00
                } else {
                    assert_eq!(v, 0.5);
                    0x3800
                };
                h.to_le_bytes()
            })
            .collect()
    }

    #[test]
    fn nonfinite_and_negative_light_never_reach_the_display() {
        let gpu = Gpu::new().unwrap();
        let screen = crate::display::ScreenEdr {
            current: 4.,
            potential: 4.,
            reference: 1.,
            offscreen: false,
        };
        for out in [
            negotiate(None, Preferences::default()),
            negotiate(Some(screen), Preferences::default()),
        ] {
            let pass = PresentPass::new(&gpu, &out).unwrap();
            let scene = texture(&gpu, Format::Rgba16Float);
            let mut pixels = Vec::new();
            for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.] {
                pixels.extend([bad, 0.5, bad, 1.]);
            }
            gpu.write_texture(&scene, 0, &halves(&pixels)).unwrap();
            let target = texture(&gpu, out.format);
            let mut encoder = gpu.encoder().unwrap();
            pass.draw(&mut encoder, &target, &scene, None, None)
                .unwrap();
            gpu.submit(encoder).unwrap();
            let mid = out.target().encode([0., 0.5, 0.])[1];
            for p in read(&gpu, &target).unwrap() {
                assert!(p.iter().all(|c| c.is_finite()), "{:?}: {p:?}", out.signal);
                assert_eq!((p[0], p[2], p[3]), (0., 0., 1.), "{:?}", out.signal);
                assert!((f64::from(p[1]) - mid).abs() < 2. / 255.);
            }
        }
    }

    #[test]
    fn the_present_pass_draws_only_matching_layers() {
        let gpu = Gpu::new().unwrap();
        let out = negotiate(None, Preferences::default());
        let pass = PresentPass::new(&gpu, &out).unwrap();
        let scene = texture(&gpu, Format::Rgba16Float);
        let target = texture(&gpu, out.format);
        let shape = |width, samples, format| TextureDesc {
            width,
            height: 2,
            format,
            mips: 1,
            samples,
        };
        let wide = gpu.texture(shape(3, 1, Format::Rgba16Float)).unwrap();
        let hud = gpu.texture(shape(3, 1, Format::Rgba8Unorm)).unwrap();
        let msaa = gpu.texture(shape(2, 4, out.format)).unwrap();
        let other = texture(&gpu, Format::Rgba16Float);
        let mut encoder = gpu.encoder().unwrap();
        assert!(pass.draw(&mut encoder, &msaa, &scene, None, None).is_err());
        assert!(pass.draw(&mut encoder, &other, &scene, None, None).is_err());
        assert!(pass.draw(&mut encoder, &target, &wide, None, None).is_err());
        assert!(
            pass.draw(&mut encoder, &target, &scene, Some(&hud), None)
                .is_err()
        );
        pass.draw(&mut encoder, &target, &scene, None, None)
            .unwrap();
        gpu.submit(encoder).unwrap().wait().unwrap();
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
