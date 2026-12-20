use crate::hdr::Encoding;
use aion_color::{
    from_pq,
    output::{Signal, View},
    to_pq,
};
use std::fmt;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    None,
    Straight,
    Premultiplied,
}
impl Overlay {
    pub const fn code(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Straight => 1,
            Self::Premultiplied => 2,
        }
    }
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reference {
    encoding: Encoding,
    view: View,
}

impl Reference {
    pub const SDR: Self = Self::from_view(View::SDR);

    pub const fn from_view(view: View) -> Self {
        let encoding = match view.signal() {
            Signal::Srgb => Encoding::Sdr,
            Signal::ScRgb => Encoding::ExtendedLinear,
            Signal::Pq2020 => Encoding::Pq,
        };
        Self { encoding, view }
    }

    pub const fn encoding(&self) -> Encoding {
        self.encoding
    }

    pub const fn view(&self) -> View {
        self.view
    }

    pub fn encode(&self, rgb: [f64; 3]) -> [f64; 3] {
        let rgb = rgb.map(|v| if v.is_finite() { v.max(0.) } else { 0. });
        match self.encoding {
            Encoding::Sdr => View::SDR.encode(rgb),
            Encoding::ExtendedLinear => self.view.encode(rgb).map(|v| v * 80. / self.view.paper()),
            Encoding::Pq => self.view.encode(rgb),
        }
    }

    fn relative(&self, v: f64) -> f64 {
        match self.encoding {
            Encoding::Pq => from_pq(v) / self.view.paper(),
            _ => v,
        }
    }
}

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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SignalCheck {
    pub pixels: usize,
    pub max_error: f64,
    pub mean_error: f64,
    pub worst: (u32, u32),
    pub peak: f64,
    pub above_white: usize,
    pub pass: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckError {
    Mismatch,
    Empty,
    ZeroWidth,
    IncompleteRows { pixels: usize, width: u32 },
}
impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mismatch => f.write_str("mismatched readbacks"),
            Self::Empty => f.write_str("empty readbacks"),
            Self::ZeroWidth => f.write_str("readback width is 0"),
            Self::IncompleteRows { pixels, width } => {
                write!(f, "{pixels} pixels do not fill rows of {width}")
            }
        }
    }
}
impl std::error::Error for CheckError {}

fn half_spacing(v: f64) -> f64 {
    let v = v.abs().max(6.103_515_625e-5);
    let (_, e) = libm::frexp(v);
    libm::ldexp(1., e - 11)
}

fn code_error(actual: f64, expected: f64, max: f64) -> f64 {
    ((actual * max).round() - (expected * max).round()).abs()
}

pub fn check(
    r: &Reference,
    width: u32,
    scene: &[[f32; 4]],
    hud: Option<(&[[u8; 4]], Overlay)>,
    image: &[[f32; 4]],
) -> Result<SignalCheck, CheckError> {
    if scene.len() != image.len() || !hud.is_none_or(|(h, _)| h.len() == scene.len()) {
        return Err(CheckError::Mismatch);
    }
    if scene.is_empty() {
        return Err(CheckError::Empty);
    }
    if width == 0 {
        return Err(CheckError::ZeroWidth);
    }
    let w = width as usize;
    if !scene.len().is_multiple_of(w) {
        return Err(CheckError::IncompleteRows {
            pixels: scene.len(),
            width,
        });
    }
    let white_code = (to_pq(r.view.paper()) * 1023.).round();
    let mut c = SignalCheck::default();
    let mut sum = 0.;
    for (i, (s, d)) in scene.iter().zip(image).enumerate() {
        let e = expected(r, *s, hud.map(|(h, m)| (h[i], m)));
        let mut err = 0f64;
        let mut above = false;
        for k in 0..3 {
            let actual = f64::from(d[k]);
            let valid = d[k].is_finite()
                && e[k].is_finite()
                && (r.encoding != Encoding::Pq || (0. ..=1.).contains(&actual));
            if !valid {
                err = f64::INFINITY;
                continue;
            }
            err = err.max(match r.encoding {
                Encoding::Sdr => code_error(actual, e[k], 255.),
                Encoding::ExtendedLinear => (actual - e[k]).abs() / half_spacing(e[k]),
                Encoding::Pq => code_error(actual, e[k], 1023.),
            });
            c.peak = c.peak.max(r.relative(actual));
            above |= match r.encoding {
                Encoding::Pq => (actual * 1023.).round() > white_code,
                _ => d[k] > 1.0001_f32,
            };
        }
        if above {
            c.above_white += 1;
        }
        sum += err;
        if err > c.max_error {
            c.max_error = err;
            c.worst = ((i % w) as u32, (i / w) as u32);
        }
    }
    c.pixels = scene.len();
    c.mean_error = sum / c.pixels as f64;
    c.pass = match r.encoding {
        Encoding::Sdr | Encoding::Pq => c.max_error <= 1.,
        Encoding::ExtendedLinear => c.max_error <= 4.,
    };
    Ok(c)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Rgba16Float,
    Rgba8,
    Bgra8,
    Rgb10A2,
}
impl PixelFormat {
    pub const fn bytes_per_pixel(self) -> u32 {
        match self {
            Self::Rgba16Float => 8,
            Self::Rgba8 | Self::Bgra8 | Self::Rgb10A2 => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutError;
impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("readback buffer does not match its layout")
    }
}
impl std::error::Error for LayoutError {}

fn layout(
    width: usize,
    height: usize,
    pitch: usize,
    bpp: usize,
    len: usize,
) -> Result<(usize, usize), LayoutError> {
    let row = width.checked_mul(bpp).ok_or(LayoutError)?;
    let total = pitch.checked_mul(height).ok_or(LayoutError)?;
    if row > pitch || len < total {
        return Err(LayoutError);
    }
    Ok((row, total))
}

pub fn decode(
    data: &[u8],
    width: u32,
    height: u32,
    pitch: u32,
    format: PixelFormat,
) -> Result<Vec<[f32; 4]>, LayoutError> {
    let bpp = format.bytes_per_pixel() as usize;
    let (w, h, pitch) = (width as usize, height as usize, pitch as usize);
    let (row_bytes, total) = layout(w, h, pitch, bpp, data.len())?;
    let mut out = Vec::with_capacity(w * h);
    if pitch == 0 {
        return Ok(out);
    }
    for row in data[..total].chunks_exact(pitch) {
        for px in row[..row_bytes].chunks_exact(bpp) {
            let v: [f32; 4] = match format {
                PixelFormat::Rgba16Float => std::array::from_fn(|i| {
                    half::f16::from_le_bytes([px[i * 2], px[i * 2 + 1]]).to_f32()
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

pub fn linear_scene(data: &[u8], width: u32, height: u32) -> Result<Vec<[f32; 4]>, &'static str> {
    let pitch = width.checked_mul(8).ok_or("Invalid linear frame size")?;
    let pixels = decode(data, width, height, pitch, PixelFormat::Rgba16Float)
        .map_err(|_| "Invalid linear frame size")?;
    if pixels.as_flattened().iter().all(|c| c.is_finite()) {
        Ok(pixels)
    } else {
        Err("The scene resolved to a nonfinite pixel")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aion_color::output::Signal;

    #[test]
    fn scene_readback_preserves_finite_half_floats_and_rejects_invalid_light() {
        let texel = |bits: [u16; 4]| bits.map(u16::to_le_bytes).concat();
        let top = texel([0x3c00, 0x4200, 0x3800, 0x3c00]);
        let bottom = texel([0x7bff, 0xc000, 0x0001, 0x8000]);
        let image = [top.clone(), bottom].concat();
        let pixels = linear_scene(&image, 1, 2).unwrap();
        assert_eq!(pixels[0], [1., 3., 0.5, 1.]);
        assert_eq!(pixels[1], [65504., -2., 1. / 16_777_216., -0.]);
        assert!(pixels[1][3].is_sign_negative());
        assert!(linear_scene(&image[..15], 1, 2).is_err());
        assert!(linear_scene(&image, u32::MAX, 2).is_err());
        for bad in [0x7c00, 0xfc00, 0x7e00] {
            for channel in 0..4 {
                let mut bits = [0x3c00; 4];
                bits[channel] = bad;
                let bytes = [top.clone(), texel(bits)].concat();
                assert_eq!(
                    linear_scene(&bytes, 2, 1),
                    Err("The scene resolved to a nonfinite pixel")
                );
            }
        }
    }

    fn edr(peak_relative: f64) -> Reference {
        Reference::from_view(View::hdr(Signal::ScRgb, 203., 203. * peak_relative).unwrap())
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
            Reference::SDR,
            edr(3.),
            Reference::from_view(View::hdr(Signal::Pq2020, 54., 266.).unwrap()),
        ];
        for r in refs {
            let quantise = |v: f64| match r.encoding() {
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
            assert!(ok.pass, "{:?} {ok:?}", r.encoding());
            assert_eq!(ok.pixels, 64);
            if r.encoding() == Encoding::Sdr {
                assert_eq!(ok.above_white, 0);
            } else {
                assert!(
                    ok.above_white > 0 && ok.peak > 1.5,
                    "{:?} {ok:?}",
                    r.encoding()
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
            CheckError::Mismatch
        );
    }

    fn sdr() -> Reference {
        Reference::SDR
    }

    fn pq(paper: f64) -> Reference {
        Reference::from_view(View::hdr(Signal::Pq2020, paper, paper * 1000. / 203.).unwrap())
    }

    fn written(r: &Reference, scene: &[[f32; 4]]) -> Vec<[f32; 4]> {
        scene
            .iter()
            .map(|s| {
                let e = expected(r, *s, None);
                let q = |v: f64| match r.encoding() {
                    Encoding::Sdr => (v * 255.).round() / 255.,
                    Encoding::Pq => (v * 1023.).round() / 1023.,
                    _ => f64::from(half::f16::from_f64(v).to_f32()),
                };
                [q(e[0]) as f32, q(e[1]) as f32, q(e[2]) as f32, 1.]
            })
            .collect()
    }

    #[test]
    fn malformed_layouts_are_rejected_not_passed() {
        let px = [[0.5f32, 0.5, 0.5, 1.]; 4];
        for r in [sdr(), edr(3.), pq(54.)] {
            let good = written(&r, &px);
            assert!(check(&r, 2, &px, None, &good).unwrap().pass);
            assert!(check(&r, 2, &[], None, &[]).is_err());
            assert!(check(&r, 0, &px, None, &good).is_err());
            let mut bad = good.clone();
            bad[1][0] = 0.;
            assert!(check(&r, 0, &px, None, &bad).is_err());
            assert!(check(&r, 3, &px, None, &good).is_err());
            assert!(check(&r, 2, &px[..1], None, &good[..1]).is_err());
        }
    }

    #[test]
    fn non_finite_output_fails_instead_of_vanishing_in_max() {
        let scene: Vec<[f32; 4]> = (0..4).map(|i| [0.25 * i as f32, 0.5, 0.1, 1.]).collect();
        for r in [sdr(), edr(3.), pq(54.)] {
            let good = written(&r, &scene);
            for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                let mut bad = good.clone();
                bad[3][1] = v;
                let c = check(&r, 2, &scene, None, &bad).unwrap();
                assert!(!c.pass, "{:?} {v} {c:?}", r.encoding());
                assert_eq!(c.max_error, f64::INFINITY);
                assert_eq!(c.worst, (1, 1));
            }
            let nan = vec![[f32::NAN; 4]; 4];
            let c = check(&r, 2, &scene, None, &nan).unwrap();
            assert!(
                !c.pass && c.max_error == f64::INFINITY,
                "{:?} {c:?}",
                r.encoding()
            );
            assert_eq!(c.worst, (0, 0));
        }
        let r = sdr();
        let scene = [[f32::NAN, f32::INFINITY, -1., 1.]];
        let c = check(&r, 1, &scene, None, &[[0., 0., 0., 1.]]).unwrap();
        assert!(c.pass && c.max_error == 0.);
    }

    #[test]
    fn pq_values_outside_the_code_range_fail() {
        let r = pq(203.);
        let scene = [[0., 0., 0., 1.]];
        assert!(
            check(&r, 1, &scene, None, &[[0., 0., 0., 1.]])
                .unwrap()
                .pass
        );
        let c = check(&r, 1, &scene, None, &[[-0.0004, 0., 0., 1.]]).unwrap();
        assert!(!c.pass && c.max_error == f64::INFINITY, "{c:?}");
        let top = Reference::from_view(View::hdr(Signal::Pq2020, 203., 10_000.).unwrap());
        let scene = [[1e30, 1e30, 1e30, 1.]];
        let e = expected(&top, scene[0], None);
        assert_eq!((e[0] * 1023.).round(), 1023.);
        let ok = check(&top, 1, &scene, None, &[[1., 1., 1., 1.]]).unwrap();
        assert!(ok.pass, "{ok:?}");
        let c = check(&top, 1, &scene, None, &[[1.0004, 1., 1., 1.]]).unwrap();
        assert!(!c.pass && c.max_error == f64::INFINITY, "{c:?}");
    }

    #[test]
    fn pq_paper_white_is_not_a_highlight() {
        for paper in [54., 100., 200.] {
            let r = pq(paper);
            let code = (aion_color::to_pq(paper) * 1023.).round();
            let white = |c: f64| {
                [
                    (c / 1023.) as f32,
                    (c / 1023.) as f32,
                    (c / 1023.) as f32,
                    1.,
                ]
            };
            let scene = [[1., 1., 1., 1.]; 4];
            let at = check(&r, 2, &scene, None, &[white(code); 4]).unwrap();
            assert!(at.pass, "{paper} {at:?}");
            assert_eq!(at.above_white, 0, "{paper} {at:?}");
            let decoded = from_pq(f64::from((code / 1023.) as f32)) / paper;
            assert!((at.peak - decoded).abs() < 1e-12, "{paper} {at:?}");
            let over = check(&r, 2, &scene, None, &[white(code + 1.); 4]).unwrap();
            assert!(over.pass, "{paper} {over:?}");
            assert_eq!(over.above_white, 4, "{paper} {over:?}");
            let under = check(&r, 2, &scene, None, &[white(code - 1.); 4]).unwrap();
            assert_eq!(under.above_white, 0, "{paper} {under:?}");
        }
    }

    #[test]
    fn linear_above_white_threshold_is_compared_in_f32() {
        let t = 1.0001_f32;
        let below = f32::from_bits(t.to_bits() - 1);
        let above = f32::from_bits(t.to_bits() + 1);
        for r in [sdr(), edr(3.)] {
            let count = |v: f32| {
                check(&r, 1, &[[0.; 4]], None, &[[v, 0., 0., 1.]])
                    .unwrap()
                    .above_white
            };
            assert_eq!(count(below), 0, "{:?}", r.encoding());
            assert_eq!(count(t), 0, "{:?}", r.encoding());
            assert_eq!(count(above), 1, "{:?}", r.encoding());
        }
    }

    #[test]
    fn reference_encoding_follows_the_view() {
        assert_eq!(Reference::SDR.encoding(), Encoding::Sdr);
        assert_eq!(Reference::SDR.view(), View::SDR);
        for (signal, encoding) in [
            (Signal::ScRgb, Encoding::ExtendedLinear),
            (Signal::Pq2020, Encoding::Pq),
        ] {
            let view = View::hdr(signal, 203., 1000.).unwrap();
            let r = Reference::from_view(view);
            assert_eq!(r.encoding(), encoding);
            assert_eq!(r.encoding().color_signal(), signal);
            assert_eq!(r.view(), view);
        }
        let r = pq(203.);
        let scene = [[1., 1., 1., 1.]];
        let code = (aion_color::to_pq(203.) * 1023.).round() / 1023.;
        let ok = check(
            &r,
            1,
            &scene,
            None,
            &[[code as f32, code as f32, code as f32, 1.]],
        );
        assert!(ok.unwrap().pass);
        assert!(!check(&r, 1, &scene, None, &[[203. / 80.; 4]]).unwrap().pass);
    }

    #[test]
    fn check_errors_explain_the_layout() {
        let r = Reference::SDR;
        let px = [[0.; 4]; 3];
        assert_eq!(check(&r, 1, &px, None, &px[..2]), Err(CheckError::Mismatch));
        assert_eq!(CheckError::Mismatch.to_string(), "mismatched readbacks");
        assert_eq!(check(&r, 1, &[], None, &[]), Err(CheckError::Empty));
        assert_eq!(check(&r, 0, &px, None, &px), Err(CheckError::ZeroWidth));
        let e = check(&r, 2, &px, None, &px).unwrap_err();
        assert_eq!(
            e,
            CheckError::IncompleteRows {
                pixels: 3,
                width: 2
            }
        );
        assert_eq!(e.to_string(), "3 pixels do not fill rows of 2");
        assert_eq!(check(&r, 3, &px, None, &px).unwrap().pixels, 3);
    }

    #[test]
    fn layout_sizes_never_overflow() {
        let max = usize::MAX;
        assert_eq!(layout(max, 1, max, 16, max), Err(LayoutError));
        assert_eq!(layout(1, max, 16, 16, max), Err(LayoutError));
        assert_eq!(layout(max / 4 + 1, 1, max, 4, max), Err(LayoutError));
        assert_eq!(layout(2, 3, 12, 4, 36), Ok((8, 36)));
        assert_eq!(layout(2, 3, 12, 4, 35), Err(LayoutError));
        assert_eq!(layout(4, 1, 12, 4, 12), Err(LayoutError));
        assert_eq!(decode(&[], 0, 0, 0, PixelFormat::Rgba8), Ok(Vec::new()));
    }

    #[test]
    fn overlay_composites_in_linear_light() {
        let r = Reference::SDR;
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
