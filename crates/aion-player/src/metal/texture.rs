use aion_scene::Texture;
use anyhow::{Result, anyhow};
use image::{ImageFormat, Rgba, RgbaImage};

pub(super) fn decode(index: usize, texture: &Texture<'_>) -> Result<RgbaImage> {
    let (bytes, format) = match texture {
        Texture::Png(bytes) => (bytes, ImageFormat::Png),
        Texture::Jpeg(bytes) => (bytes, ImageFormat::Jpeg),
    };
    image::load_from_memory_with_format(bytes, format)
        .map(|image| image.into_rgba8())
        .map_err(|error| anyhow!("Invalid texture {index}: {error}"))
}

fn tap(at: f32, size: u32) -> [(u32, f32); 2] {
    let low = at.floor();
    let last = size - 1;
    let index = |i: f32| (i as u32).min(last);
    [(index(low), 1. - (at - low)), (index(low + 1.), at - low)]
}

fn shrink(source: &RgbaImage) -> RgbaImage {
    let (sw, sh) = source.dimensions();
    let (w, h) = ((sw / 2).max(1), (sh / 2).max(1));
    let center = |i: u32, from: u32, to: u32| (i as f32 + 0.5) * from as f32 / to as f32 - 0.5;
    RgbaImage::from_fn(w, h, |x, y| {
        let mut sum = [0f32; 4];
        for (sy, wy) in tap(center(y, sh, h), sh) {
            for (sx, wx) in tap(center(x, sw, w), sw) {
                for (s, &c) in sum.iter_mut().zip(&source.get_pixel(sx, sy).0) {
                    *s += f32::from(c) * wx * wy;
                }
            }
        }
        Rgba(sum.map(|s| s.round() as u8))
    })
}

pub(super) fn levels(image: RgbaImage) -> Vec<RgbaImage> {
    let mut chain = vec![image];
    while let Some(next) = chain
        .last()
        .filter(|last| last.width().max(last.height()) > 1)
        .map(shrink)
    {
        chain.push(next);
    }
    chain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_chains_halve_down_to_one_texel_with_box_filtered_texels() {
        let image = RgbaImage::from_fn(4, 2, |x, y| Rgba([(x * 40 + y * 100) as u8, 10, 255, 0]));
        let chain = levels(image);
        let sizes: Vec<_> = chain.iter().map(RgbaImage::dimensions).collect();
        assert_eq!(sizes, [(4, 2), (2, 1), (1, 1)]);
        assert_eq!(chain[1].as_raw(), &[70, 10, 255, 0, 150, 10, 255, 0]);
        assert_eq!(chain[2].as_raw(), &[110, 10, 255, 0]);
        let tall = levels(RgbaImage::new(3, 640));
        assert_eq!(tall.len(), 10);
        assert_eq!(tall[1].dimensions(), (1, 320));
        assert_eq!(tall[9].dimensions(), (1, 1));
        let odd = levels(RgbaImage::from_fn(3, 1, |x, _| {
            Rgba([x as u8 * 50, 0, 0, 255])
        }));
        assert_eq!(odd[1].as_raw(), &[50, 0, 0, 255]);
        let uneven = levels(RgbaImage::from_fn(2, 2, |x, y| {
            Rgba([u8::from(x + y > 0), 3 * u8::from(x + y == 2), 0, 0])
        }));
        assert_eq!(uneven[1].as_raw(), &[1, 1, 0, 0]);
    }

    #[test]
    fn textures_decode_without_color_conversion() {
        let mut png = Vec::new();
        let source = RgbaImage::from_raw(2, 1, vec![10, 20, 30, 40, 250, 128, 0, 255]).unwrap();
        source
            .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
            .unwrap();
        assert_eq!(decode(0, &Texture::Png(&png)).unwrap(), source);
        assert!(
            decode(3, &Texture::Jpeg(&png))
                .unwrap_err()
                .to_string()
                .starts_with("Invalid texture 3")
        );
    }
}
