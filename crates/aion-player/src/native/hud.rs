use aion_scene::{Assets, Batch, Frame, Sprite, Texture};
use fontdue::{Font, FontSettings, Metrics};
use std::{collections::BTreeMap, sync::OnceLock};

const SIDE: usize = 2048;
const EM: f32 = 80.;
const CELL: usize = 112;
const FILL: [f32; 4] = [0.986, 0.986, 0., 0.];

struct Page {
    glyphs: BTreeMap<char, (Metrics, [f32; 4])>,
    png: Vec<u8>,
}

fn page() -> &'static Page {
    static FONT: OnceLock<Page> = OnceLock::new();
    FONT.get_or_init(|| {
        let font = Font::from_bytes(epaint_default_fonts::UBUNTU_LIGHT, FontSettings::default())
            .expect("HUD text");
        let symbols = Font::from_bytes(
            epaint_default_fonts::NOTO_EMOJI_REGULAR,
            FontSettings::default(),
        )
        .expect("HUD symbols");
        let mut glyphs = BTreeMap::new();
        let mut data = vec![255u8; SIDE * SIDE * 2];
        for alpha in data[1..].iter_mut().step_by(2) {
            *alpha = 0;
        }
        for y in (SIDE - 64)..SIDE {
            data[2 * (y * SIDE + SIDE - 64)..2 * (y + 1) * SIDE].fill(255);
        }
        for (i, c) in (' '..='~')
            .chain('¡'..='ÿ')
            .chain("★☆→←↑↓…‘’“”–—".chars())
            .enumerate()
        {
            let face = if font.lookup_glyph_index(c) > 0 {
                &font
            } else {
                &symbols
            };
            let (m, bytes) = face.rasterize(c, EM);
            assert!(m.width + 6 <= CELL && m.height + 6 <= CELL);
            let u = (i % (SIDE / CELL)) * CELL + 3;
            let v = (i / (SIDE / CELL)) * CELL + 3;
            for (j, &coverage) in bytes.iter().enumerate() {
                data[2 * ((v + j / m.width) * SIDE + u + j % m.width) + 1] = coverage;
            }
            glyphs.insert(
                c,
                (m, [u, v, m.width, m.height].map(|n| n as f32 / SIDE as f32)),
            );
        }
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, SIDE as u32, SIDE as u32);
            encoder.set_color(png::ColorType::GrayscaleAlpha);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header().expect("HUD texture");
            writer.write_image_data(&data).expect("HUD pixels");
        }
        Page { glyphs, png }
    })
}

pub struct Overlay {
    texture: usize,
    sprites: Vec<Sprite>,
}

impl Overlay {
    pub fn add(assets: &mut Assets<'_>) -> Self {
        let texture = assets.textures.len();
        assets.textures.push(Texture::Png(&page().png));
        Self {
            texture,
            sprites: Vec::new(),
        }
    }

    pub fn paint<'a>(&'a mut self, frame: &mut Frame<'a>, size: (u32, u32), badge: Option<&str>) {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let fonts = page();
        let glyph = |c: &char| fonts.glyphs.get(c).unwrap_or(&fonts.glyphs[&'?']);
        self.sprites.clear();
        let mut rect =
            |[x, y, width, height]: [f32; 4], [u, v, du, dv]: [f32; 4], [r, g, b, a]: [f32; 4]| {
                self.sprites.push([
                    2. * x / w - 1.,
                    1. - 2. * y / h,
                    2. * width / w,
                    -2. * height / h,
                    u,
                    v,
                    du,
                    dv,
                    r,
                    g,
                    b,
                    a,
                ]);
            };
        let em = (h * 0.029).clamp(8., 80.);
        let margin = (w.min(h) * 0.03).max(2.);
        let mut label = |text: &str, top: f32, align: f32, px: f32, ink: [f32; 4]| {
            if text.is_empty() {
                return;
            }
            let width = text
                .chars()
                .map(|ch| glyph(&ch).0.advance_width)
                .sum::<f32>();
            let scale = (px / EM).min((w - 2. * margin) / (width + EM));
            if scale * EM < 4. {
                return;
            }
            let length = (width + EM) * scale;
            let left = margin + align * (w - 2. * margin - length);
            let height = 1.65 * scale * EM;
            rect([left, top, length, height], FILL, [0.11, 0.1, 0.18, 0.82]);
            let mut x = left + scale * EM * 0.5;
            let base = top + scale * EM * 1.15;
            for ch in text.chars() {
                let (m, uv) = glyph(&ch);
                if m.width > 0 && m.height > 0 {
                    rect(
                        [
                            x + m.xmin as f32 * scale,
                            base - (m.ymin as f32 + m.height as f32) * scale,
                            m.width as f32 * scale,
                            m.height as f32 * scale,
                        ],
                        *uv,
                        ink,
                    );
                }
                x += m.advance_width * scale;
            }
        };
        let hud = &frame.hud;
        label(&hud.title, margin, 0., em, [1.06, 0.96, 0.72, 1.]);
        label(&hud.stats, margin + 1.83 * em, 0., em * 0.9, [1.; 4]);
        label(
            &hud.hint,
            h - margin - 1.5 * em,
            0.5,
            em * 0.84,
            [0.96, 0.96, 1., 1.],
        );
        label(&hud.banner, h * 0.34, 0.5, em * 1.6, [1.15, 1.06, 0.8, 1.]);
        if let Some(text) = badge {
            label(text, margin, 1., em * 0.75, [1.08, 0.71, 0.7, 1.]);
        }
        if !self.sprites.is_empty() {
            frame.after.push(Batch {
                texture: self.texture,
                sprites: &self.sprites,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn text_and_backdrop_are_inside_the_atlas() {
        let bank = page();
        assert!(bank.png.starts_with(b"\x89PNG"));
        for (m, [x, y, w, h]) in bank.glyphs.values() {
            assert!(*x > 0. && *y > 0. && x + w <= 1. && y + h <= 1.);
            assert!(m.advance_width > 0.);
        }
        let (star, _) = bank.glyphs[&'★'];
        assert!(star.width > 0 && star.height > 0);
    }
}
