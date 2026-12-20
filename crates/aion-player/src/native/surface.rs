use super::hud::Overlay;
use super::picture::Picture;
use crate::Running;
#[cfg(target_os = "macos")]
use crate::metal::Offscreen;
use aion_build::Dev;
use aion_scene::Viewport;
#[cfg(target_os = "linux")]
use aion_vulkan::Offscreen;
use anyhow::{Result, ensure};

#[cfg(target_os = "linux")]
pub const RENDERER: &str = "vulkan";
#[cfg(target_os = "macos")]
pub const RENDERER: &str = "metal";

pub struct Surface {
    gpu: Offscreen,
    viewport: Viewport,
    width: u32,
    height: u32,
    hud: Option<Overlay>,
}

impl Surface {
    pub fn new(
        dev: Dev,
        run: &dyn Running,
        width: u32,
        height: u32,
        pad: bool,
        hud: bool,
    ) -> Result<Self> {
        ensure!(
            width > 0 && height > 0 && u64::from(width) * u64::from(height) <= 4096 * 2160,
            "requested surface exceeds 4096 × 2160 pixels. Try --size 1920x1080"
        );
        let (w, h) = if !pad {
            (width, height)
        } else if u64::from(width) * 9 > u64::from(height) * 16 {
            ((height * 16 / 9).max(1), height)
        } else {
            (width, (width * 9 / 16).max(1))
        };
        let viewport = Viewport {
            width: w,
            height: h,
            top: 0.,
            bottom: 0.,
            full: true,
        };
        let mut assets = run.assets();
        let hud = hud.then(|| Overlay::add(&mut assets));
        let gpu = Offscreen::new(dev, &assets, w, h)?;
        Ok(Self {
            gpu,
            viewport,
            width,
            height,
            hud,
        })
    }

    pub fn freeze(&self, run: &mut dyn Running) -> Picture {
        Picture::freeze(run.frame(self.viewport))
    }

    pub fn render(&mut self, picture: &Picture, confirm: bool) -> Result<Vec<[f32; 4]>> {
        let mut view = picture.view();
        if picture.show_hud
            && let Some(hud) = &mut self.hud
        {
            hud.paint(&mut view, (self.viewport.width, self.viewport.height), None);
        }
        let raw = self.gpu.draw(&view)?;
        if confirm {
            ensure!(
                self.gpu.draw(&view)? == raw,
                "repeated draw changed the resolved scene at tick {}",
                view.tick
            );
        }
        let (w, h) = (self.viewport.width as usize, self.viewport.height as usize);
        ensure!(raw.len() == w * h, "renderer returned an incomplete scene");
        let (width, height) = (self.width as usize, self.height as usize);
        if (width, height) == (w, h) {
            return Ok(raw);
        }
        let mut pixels = vec![[0., 0., 0., 1.]; width * height];
        for y in 0..h {
            let p = (y + (height - h) / 2) * width + (width - w) / 2;
            pixels[p..p + w].copy_from_slice(&raw[y * w..(y + 1) * w]);
        }
        Ok(pixels)
    }
}

pub(super) fn probe(dev: Dev) -> Result<()> {
    use aion_scene::{Assets, Batch, Frame, Hud, Texture};
    let mut white = Vec::new();
    let mut encoder = png::Encoder::new(&mut white, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut image = encoder.write_header()?;
    image.write_image_data(&[255; 4])?;
    image.finish()?;
    let assets = Assets {
        title: "Probe",
        controls: &[],
        textures: vec![Texture::Png(&white)],
        meshes: &[],
    };
    let mut gpu = Offscreen::new(dev, &assets, 16, 16)?;
    let sprites = [[-1., -1., 2., 2., 0., 0., 1., 1., 2., 1., 0.5, 1.]];
    let frame = Frame {
        tick: 0,
        full: true,
        epoch: 0,
        camera: [0., 0., 2., 2.],
        before: vec![Batch {
            texture: 0,
            sprites: &sprites,
        }],
        after: vec![],
        models: vec![],
        hud: Hud::default(),
    };
    let pixels = gpu.draw(&frame)?;
    let [bright, mid] = [2., 0.5].map(|v| aion_color::from_srgb(v) as f32);
    ensure!(
        pixels.len() == 256
            && pixels
                .iter()
                .all(|v| (v[0] - bright).abs() < 0.01 && (v[2] - mid).abs() < 0.01)
            && gpu.draw(&frame)? == pixels,
        "the selected renderer did not preserve linear highlights"
    );
    Ok(())
}
