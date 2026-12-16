//! CPU reference and pixel comparison for a present pass.
//!
//! A backend renders a scene (relative linear Rec.709 light) and optionally
//! an RGBA8 overlay onto its presented image, reads the scene and the
//! presented image back, decodes the raw bytes with [`decode`] and compares
//! them with [`check`]. The expected value of every pixel comes from the
//! `aion_color` reference transform in f64, so every backend is accepted by
//! the same arithmetic.
//!
//! [`check`] is strict: it refuses empty or malformed layouts with a
//! [`CheckError`], and any non-finite (or, for PQ, out-of-range) written
//! value fails the check. A proof can therefore never pass on missing or
//! corrupt output.
use crate::hdr::Encoding;
use aion_color::{
    from_pq,
    output::{Signal, View},
    to_pq,
};
use std::fmt;

/// How an RGBA8 sRGB-coded overlay is composited over the scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overlay {
    /// No overlay: the scene is presented alone and overlay texels are
    /// ignored.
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
    /// Alpha is 0 for [`Overlay::None`]; premultiplied codes with alpha 0
    /// are returned as stored.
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
/// The encoding is always derived from the view ([`Reference::from_view`]),
/// so the two cannot disagree: an sRGB view means [`Encoding::Sdr`], an
/// scRGB view [`Encoding::ExtendedLinear`] and a PQ BT.2020 view
/// [`Encoding::Pq`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reference {
    encoding: Encoding,
    view: View,
}

impl Reference {
    /// The SDR reference: 8-bit sRGB codes through [`View::SDR`].
    pub const SDR: Self = Self::from_view(View::SDR);

    /// The reference for `view`, with the encoding its signal implies.
    pub const fn from_view(view: View) -> Self {
        let encoding = match view.signal() {
            Signal::Srgb => Encoding::Sdr,
            Signal::ScRgb => Encoding::ExtendedLinear,
            Signal::Pq2020 => Encoding::Pq,
        };
        Self { encoding, view }
    }

    /// The signal the present pass writes.
    pub const fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// The `aion_color` view that defines the levels and the shoulder.
    pub const fn view(&self) -> View {
        self.view
    }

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
/// Non-finite and negative scene values count as 0 (deliberate
/// sanitisation of the input, unlike the strict checks on the output).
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

/// The result of [`check`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SignalCheck {
    /// Pixels compared (every pixel of the readback; never 0 for a result
    /// returned by [`check`]).
    pub pixels: usize,
    /// Largest per-pixel error: the largest error of the pixel's three
    /// colour components. SDR: difference in 8-bit codes. Extended linear:
    /// difference in units of the binary16 spacing at the expected value.
    /// PQ: difference in 10-bit codes. Infinite when any written component
    /// is non-finite (or, for PQ, outside 0–1).
    pub max_error: f64,
    /// Mean over all pixels of each pixel's largest component error, in the
    /// same unit as `max_error`.
    pub mean_error: f64,
    /// Zero-based `(x, y)` of the first pixel with `max_error`, counted from
    /// the first pixel of the readback in row-major order.
    pub worst: (u32, u32),
    /// Largest finite value written, relative to reference white (decoded
    /// from PQ for PQ output, rounding of the stored code included).
    pub peak: f64,
    /// Pixels with any component above reference white. SDR and extended
    /// linear: a value above `1.0001` (compared in f32). PQ: a stored 10-bit
    /// code above the code nearest to paper white.
    pub above_white: usize,
    /// `max_error` is within the encoding's threshold (see [`check`]).
    pub pass: bool,
}

/// Why [`check`] refused to compare two readbacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckError {
    /// The scene, image (and overlay) readbacks have different lengths.
    Mismatch,
    /// The readbacks hold no pixels.
    Empty,
    /// The row width is 0.
    ZeroWidth,
    /// The pixel count is not a whole number of rows.
    IncompleteRows {
        /// Pixels in each readback.
        pixels: usize,
        /// The row width passed to [`check`].
        width: u32,
    },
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
///
/// Refuses (with a [`CheckError`]) readbacks of different lengths, empty
/// readbacks, a zero width and a pixel count that is not a whole number of
/// rows. A written component that is non-finite, or outside 0–1 for PQ,
/// gives that pixel an infinite error, so the check fails. Non-finite and
/// negative scene values are sanitised to 0 (see [`expected`]).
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
    // The stored code nearest to paper white. Comparing decoded light with
    // a small margin would count quantised paper white as a highlight.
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
    /// Bytes one texel occupies in a readback row.
    pub const fn bytes_per_pixel(self) -> u32 {
        match self {
            Self::Rgba16Float => 8,
            Self::Rgba32Float => 16,
            Self::Rgba8 | Self::Bgra8 | Self::Rgb10A2 => 4,
        }
    }
}

/// The readback buffer is smaller than `pitch * height`, a row is wider
/// than `pitch`, or the layout's byte counts do not fit in `usize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutError;
impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("readback buffer does not match its layout")
    }
}
impl std::error::Error for LayoutError {}

/// Bytes used per row and in total, checked against the buffer length
/// without overflowing on 32-bit targets.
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

/// Decode a row-pitched readback into RGBA floats. UNORM codes become
/// `code / max`; floats are returned exactly. Bytes after `width` texels in
/// a row (row alignment padding) are ignored, as are bytes after `height`
/// rows. Returns `width * height` texels in row-major order.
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
    // row_bytes <= pitch, so w * h <= total / bpp and cannot overflow.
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

    /// The exact quantised image a correct present pass writes for `scene`.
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
            // Nothing to compare.
            assert!(check(&r, 2, &[], None, &[]).is_err());
            // Zero width, with and without a wrong pixel (used to panic).
            assert!(check(&r, 0, &px, None, &good).is_err());
            let mut bad = good.clone();
            bad[1][0] = 0.;
            assert!(check(&r, 0, &px, None, &bad).is_err());
            // Incomplete last row: 4 pixels at width 3, 1 pixel at width 2.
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
        // Non-finite scene input stays a deliberate 0, not a failure.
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
        // Rounds to code 0, but no 10-bit code decodes below 0.
        let c = check(&r, 1, &scene, None, &[[-0.0004, 0., 0., 1.]]).unwrap();
        assert!(!c.pass && c.max_error == f64::INFINITY, "{c:?}");
        // Brightest highlight the view allows: expected code 1023 exactly.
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
            // Peak stays the decoded measurement, rounding included.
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
    fn legacy_above_white_threshold_is_compared_in_f32() {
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
        // A PQ view always scores PQ codes, so a PQ-encoded white passes
        // and the same light written as scRGB does not.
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
        // On 64-bit targets u32 inputs cannot overflow; 32-bit targets
        // (wasm32) can, so the arithmetic is checked on usize directly.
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
