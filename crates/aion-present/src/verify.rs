//! CPU reference and pixel comparison for a present pass.
//!
//! A backend renders a scene (relative linear Rec.709 light) and optionally
//! an RGBA8 overlay onto its presented image, reads the scene and the
//! presented image back, decodes the raw bytes with [`decode`] and compares
//! them with [`check`]. The expected value of every pixel comes from the
//! `aion_color` reference transform in f64, so every backend is accepted by
//! the same arithmetic.
use crate::hdr::Encoding;
use aion_color::{from_pq, output::View};
use std::fmt;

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
    /// The value present shaders receive for this mode (0, 1, 2).
    pub const fn code(self) -> u32 {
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

/// The transform a present pass must apply: the encoding written to the
/// image and the `aion_color` view that defines the shoulder.
///
/// `view` must match `encoding`: an scRGB view for
/// [`Encoding::ExtendedLinear`], a PQ BT.2020 view for [`Encoding::Pq`].
/// It is ignored for [`Encoding::Sdr`], which always uses [`View::SDR`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reference {
    pub encoding: Encoding,
    pub view: View,
}

impl Reference {
    /// CPU reference for one pixel of relative linear Rec.709 paint light.
    /// The result is exactly what the present pass must write to the image
    /// (before the image format's quantisation). Non-finite and negative
    /// inputs count as 0.
    pub fn encode(&self, rgb: [f64; 3]) -> [f64; 3] {
        let rgb = rgb.map(|v| if v.is_finite() { v.max(0.) } else { 0. });
        match self.encoding {
            Encoding::Sdr => View::SDR.encode(rgb),
            Encoding::ExtendedLinear => self.view.encode(rgb).map(|v| v * 80. / self.view.paper()),
            Encoding::Pq => self.view.encode(rgb),
        }
    }

    /// A written component, relative to reference (paper) white.
    fn relative(&self, v: f64) -> f64 {
        match self.encoding {
            Encoding::Pq => from_pq(v) / self.view.paper(),
            _ => v,
        }
    }
}

/// Expected image value for a scene pixel and an optional overlay texel.
pub fn expected(r: &Reference, scene: [f32; 4], hud: Option<([u8; 4], Overlay)>) -> [f64; 3] {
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
            c[k] += (aion_color::from_srgb(o[k]) - c[k]) * a;
        }
    }
    r.encode(c)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SignalCheck {
    pub pixels: usize,
    /// SDR: largest difference in 8-bit codes. Extended linear: largest
    /// difference in units of the binary16 spacing at the expected value.
    /// PQ: largest difference in 10-bit codes.
    pub max_error: f64,
    pub mean_error: f64,
    pub worst: (u32, u32),
    /// Largest value written, relative to reference white.
    pub peak: f64,
    /// Pixels with any component above reference white.
    pub above_white: usize,
    pub pass: bool,
}

/// Readbacks of different lengths were passed to [`check`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mismatch;
impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("mismatched readbacks")
    }
}
impl std::error::Error for Mismatch {}

fn half_spacing(v: f64) -> f64 {
    let v = v.abs().max(6.103_515_625e-5);
    2f64.powi(v.log2().floor() as i32 - 10)
}

fn code_error(actual: f64, expected: f64, max: f64) -> f64 {
    ((actual * max).round() - (expected * max).round()).abs()
}

/// Compare a presented-image readback with the CPU transform of the scene
/// readback (and overlay, when one was composited). All slices are
/// row-major with `width` pixels per row.
///
/// Pass thresholds: SDR ≤ 1 8-bit code; extended linear ≤ 4 binary16
/// spacings (GPU `pow`/divide may differ from f64 by a few ulps before
/// quantisation); PQ ≤ 1 10-bit code.
pub fn check(
    r: &Reference,
    width: u32,
    scene: &[[f32; 4]],
    hud: Option<(&[[u8; 4]], Overlay)>,
    image: &[[f32; 4]],
) -> Result<SignalCheck, Mismatch> {
    if scene.len() != image.len() || !hud.is_none_or(|(h, _)| h.len() == scene.len()) {
        return Err(Mismatch);
    }
    let mut c = SignalCheck::default();
    let mut sum = 0.;
    for (i, (s, d)) in scene.iter().zip(image).enumerate() {
        let e = expected(r, *s, hud.map(|(h, m)| (h[i], m)));
        let mut err = 0f64;
        let mut above = false;
        for k in 0..3 {
            let actual = f64::from(d[k]);
            err = err.max(match r.encoding {
                Encoding::Sdr => code_error(actual, e[k], 255.),
                Encoding::ExtendedLinear => (actual - e[k]).abs() / half_spacing(e[k]),
                Encoding::Pq => code_error(actual, e[k], 1023.),
            });
            let rel = r.relative(actual);
            c.peak = c.peak.max(rel);
            above |= rel > 1.0001;
        }
        if above {
            c.above_white += 1;
        }
        sum += err;
        if err > c.max_error {
            c.max_error = err;
            c.worst = (i as u32 % width, i as u32 / width);
        }
    }
    c.pixels = scene.len();
    c.mean_error = sum / c.pixels.max(1) as f64;
    c.pass = match r.encoding {
        Encoding::Sdr | Encoding::Pq => c.max_error <= 1.,
        Encoding::ExtendedLinear => c.max_error <= 4.,
    };
    Ok(c)
}

/// Layout of one readback texel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    /// Four little-endian binary16 values.
    Rgba16Float,
    /// Four little-endian f32 values.
    Rgba32Float,
    /// Four 8-bit UNORM codes, RGBA order (sRGB-view formats included: the
    /// codes are returned as stored, not decoded).
    Rgba8,
    /// Four 8-bit UNORM codes, BGRA order. Returned as RGBA.
    Bgra8,
    /// 32-bit little-endian word, R in bits 0–9, G 10–19, B 20–29, A 30–31
    /// (Vulkan `A2B10G10R10_UNORM_PACK32`).
    Rgb10A2,
}
impl PixelFormat {
    pub const fn bytes_per_pixel(self) -> u32 {
        match self {
            Self::Rgba16Float => 8,
            Self::Rgba32Float => 16,
            Self::Rgba8 | Self::Bgra8 | Self::Rgb10A2 => 4,
        }
    }
}

/// The readback buffer is smaller than `pitch * height` or a row is wider
/// than `pitch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutError;
impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("readback buffer does not match its layout")
    }
}
impl std::error::Error for LayoutError {}

/// Decode a row-pitched readback into RGBA floats. UNORM codes become
/// `code / max`; floats are returned exactly. Bytes after `width` texels in
/// a row (row alignment padding) are ignored.
pub fn decode(
    data: &[u8],
    width: u32,
    height: u32,
    pitch: u32,
    format: PixelFormat,
) -> Result<Vec<[f32; 4]>, LayoutError> {
    let bpp = format.bytes_per_pixel() as usize;
    let (w, h, pitch) = (width as usize, height as usize, pitch as usize);
    if w * bpp > pitch || data.len() < pitch * h {
        return Err(LayoutError);
    }
    let mut out = Vec::with_capacity(w * h);
    if pitch == 0 {
        return Ok(out);
    }
    for row in data[..pitch * h].chunks_exact(pitch) {
        for px in row[..w * bpp].chunks_exact(bpp) {
            let v: [f32; 4] = match format {
                PixelFormat::Rgba16Float => std::array::from_fn(|i| {
                    half::f16::from_le_bytes([px[i * 2], px[i * 2 + 1]]).to_f32()
                }),
                PixelFormat::Rgba32Float => std::array::from_fn(|i| {
                    f32::from_le_bytes([px[i * 4], px[i * 4 + 1], px[i * 4 + 2], px[i * 4 + 3]])
                }),
                PixelFormat::Rgba8 => std::array::from_fn(|i| f32::from(px[i]) / 255.),
                PixelFormat::Bgra8 => {
                    let c: [f32; 4] = std::array::from_fn(|i| f32::from(px[i]) / 255.);
                    [c[2], c[1], c[0], c[3]]
                }
                PixelFormat::Rgb10A2 => {
                    let word = u32::from_le_bytes([px[0], px[1], px[2], px[3]]);
                    let ten = |shift: u32| ((word >> shift) & 0x3FF) as f32 / 1023.;
                    [ten(0), ten(10), ten(20), (word >> 30) as f32 / 3.]
                }
            };
            out.push(v);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use aion_color::output::Signal;

    fn edr(peak_relative: f64) -> Reference {
        Reference {
            encoding: Encoding::ExtendedLinear,
            view: View::hdr(Signal::ScRgb, 203., 203. * peak_relative).unwrap(),
        }
    }

    #[test]
    fn edr_reference_is_relative_scrgb_with_a_capped_shoulder() {
        let out = edr(3.);
        for v in [0., 0.18, 0.5, 1.] {
            let r = out.encode([v, v * 0.5, v * 0.25]);
            assert!((r[0] - v).abs() < 1e-12 && (r[1] - v * 0.5).abs() < 1e-12);
        }
        let mut last = 1.;
        for i in 1..200 {
            let v = 1. + i as f64 * 0.25;
            let r = out.encode([v, v * 0.42, 0.1]);
            assert!(r[0] > last && r[0] < 3.);
            assert!((r[1] / r[0] - 0.42).abs() < 1e-12);
            last = r[0];
        }
        assert_eq!(out.encode([f64::NAN, -1., 0.5])[0], 0.);
    }

    #[test]
    fn checks_accept_the_reference_and_reject_an_offset() {
        let scene: Vec<[f32; 4]> = (0..64)
            .map(|i| {
                let v = i as f32 / 8.;
                [v, v * 0.5, 0.1, 1.]
            })
            .collect();
        let refs = [
            Reference {
                encoding: Encoding::Sdr,
                view: View::SDR,
            },
            edr(3.),
            Reference {
                encoding: Encoding::Pq,
                view: View::hdr(Signal::Pq2020, 54., 266.).unwrap(),
            },
        ];
        for r in refs {
            let quantise = |v: f64| match r.encoding {
                Encoding::Sdr => (v * 255.).round() / 255.,
                Encoding::Pq => (v * 1023.).round() / 1023.,
                _ => f64::from(half::f16::from_f64(v).to_f32()),
            };
            let image: Vec<[f32; 4]> = scene
                .iter()
                .map(|s| {
                    let e = expected(&r, *s, None);
                    [0, 1, 2]
                        .map(|k| quantise(e[k]) as f32)
                        .into_iter()
                        .chain([1.])
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap()
                })
                .collect();
            let ok = check(&r, 8, &scene, None, &image).unwrap();
            assert!(ok.pass, "{:?} {ok:?}", r.encoding);
            assert_eq!(ok.pixels, 64);
            if r.encoding == Encoding::Sdr {
                assert_eq!(ok.above_white, 0);
            } else {
                assert!(
                    ok.above_white > 0 && ok.peak > 1.5,
                    "{:?} {ok:?}",
                    r.encoding
                );
            }
            let mut bad = image.clone();
            bad[13][1] += 0.05;
            let no = check(&r, 8, &scene, None, &bad).unwrap();
            assert!(!no.pass);
            assert_eq!(no.worst, (5, 1));
        }
        assert_eq!(
            check(&refs[0], 8, &scene, None, &scene[1..]).unwrap_err(),
            Mismatch
        );
    }

    #[test]
    fn overlay_composites_in_linear_light() {
        let r = Reference {
            encoding: Encoding::Sdr,
            view: View::SDR,
        };
        let e = expected(
            &r,
            [0., 0., 0., 1.],
            Some(([255, 0, 0, 255], Overlay::Straight)),
        );
        assert!((e[0] - 1.).abs() < 1e-12 && e[1] == 0.);
        let none = expected(&r, [0.5; 4], Some(([255, 255, 255, 255], Overlay::None)));
        assert_eq!(none, expected(&r, [0.5; 4], None));
        assert_eq!(Overlay::Premultiplied.unpack([64, 0, 0, 128]).0[0], 0.5);
        assert_eq!(Overlay::Premultiplied.code(), 2);
    }

    #[test]
    fn decode_handles_padding_and_every_format() {
        // Two pixels per row, pitch 12 bytes for 4-byte formats.
        let mut data = vec![0u8; 24];
        data[..4].copy_from_slice(&[10, 20, 30, 255]);
        data[12..16].copy_from_slice(&[1, 2, 3, 4]);
        let rgba = decode(&data, 2, 2, 12, PixelFormat::Rgba8).unwrap();
        assert_eq!(rgba.len(), 4);
        assert_eq!(rgba[0], [10. / 255., 20. / 255., 30. / 255., 1.]);
        assert_eq!(rgba[2][0], 1. / 255.);
        let bgra = decode(&data, 2, 2, 12, PixelFormat::Bgra8).unwrap();
        assert_eq!(bgra[0][0], 30. / 255.);
        let word: u32 = 1023 | (512 << 10) | (1 << 20) | (3 << 30);
        let px = decode(&word.to_le_bytes(), 1, 1, 4, PixelFormat::Rgb10A2).unwrap();
        assert_eq!(px[0], [1., 512. / 1023., 1. / 1023., 1.]);
        let half: Vec<u8> = [1.5f32, -2., 0.25, 1.]
            .iter()
            .flat_map(|v| half::f16::from_f32(*v).to_le_bytes())
            .collect();
        assert_eq!(
            decode(&half, 1, 1, 8, PixelFormat::Rgba16Float).unwrap()[0],
            [1.5, -2., 0.25, 1.]
        );
        let full: Vec<u8> = [3.25f32, 0., 1e-3, 1.]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        assert_eq!(
            decode(&full, 1, 1, 16, PixelFormat::Rgba32Float).unwrap()[0],
            [3.25, 0., 1e-3, 1.]
        );
        assert_eq!(
            decode(&data, 4, 2, 12, PixelFormat::Rgba8),
            Err(LayoutError)
        );
        assert_eq!(
            decode(&data[..20], 2, 2, 12, PixelFormat::Rgba8),
            Err(LayoutError)
        );
    }
}
