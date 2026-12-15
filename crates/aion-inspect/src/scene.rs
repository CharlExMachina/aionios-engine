//! Compact, open-front diffuse test chamber. The right-hand compartment is
//! separated by a floor-to-ceiling divider. There is no environment light.
//! Trace a cosine-weighted secondary and explicitly sample the ceiling area
//! emitter. This is a one-bounce reference, not a converged multi-bounce oracle.
use crate::{byte, gi, hdr, json, save_maps};
use aion_color::{self as color};
use anyhow::{Result, ensure};
use glam::{Vec3 as V, vec3 as v};
use image::{GrayImage, Luma, Rgb as Pixel, Rgb32FImage, RgbImage};
use serde::Serialize;
use std::{
    f32::consts::{PI, TAU},
    path::Path,
};

const EPS: f32 = 0.0001;
const EMISSION: V = v(23., 21., 18.);
const LIGHT: V = v(-0.20, 1.998, 0.21);
const LIGHT_X: f32 = 0.35;
const LIGHT_Z: f32 = 0.31;
const CAMERA: V = v(0., 1., 3.25);

struct Block {
    lo: V,
    hi: V,
    albedo: V,
}
const fn block(lo: V, hi: V, albedo: V) -> Block {
    Block { lo, hi, albedo }
}
const GREY: V = v(0.72, 0.73, 0.75);
const SCENE: [Block; 8] = [
    block(v(-1.1, -0.05, -1.), v(1.1, 0., 1.), GREY),
    block(v(-1.1, 2., -1.), v(1.1, 2.05, 1.), GREY),
    block(v(-1.1, 0., -1.05), v(1.1, 2., -1.), v(0.76, 0.73, 0.68)),
    block(v(-1.15, 0., -1.), v(-1.1, 2., 1.), v(0.79, 0.077, 0.045)),
    block(v(1.1, 0., -1.), v(1.15, 2., 1.), GREY),
    block(
        v(-0.85, 0., -0.64),
        v(-0.31, 1.13, 0.035),
        v(0.71, 0.65, 0.53),
    ),
    block(v(-0.12, 0., -0.04), v(0.46, 0.52, 0.56), GREY),
    block(v(0.715, 0., -1.), v(0.76, 2., 1.), v(0.04, 0.54, 0.42)),
];

#[derive(Copy, Clone)]
struct Hit {
    p: V,
    n: V,
    a: V,
    t: f32,
    emitter: bool,
}
fn cast(origin: V, dir: V, far: f32) -> Option<Hit> {
    let inv = dir.recip();
    let mut closest = far;
    let mut found = None;
    for (id, b) in SCENE.iter().enumerate() {
        let a = (b.lo - origin) * inv;
        let z = (b.hi - origin) * inv;
        let near = a.min(z);
        let t = near.max_element();
        // The origin already has a normal offset. A second near cutoff here
        // would discard a neighboring blocker where two surfaces meet.
        if t <= 0.0 || t >= closest || t > a.max(z).min_element() {
            continue;
        }
        let n = if t == near.x {
            -V::X * dir.x.signum()
        } else if t == near.y {
            -V::Y * dir.y.signum()
        } else {
            -V::Z * dir.z.signum()
        };
        let p = origin + dir * t;
        let emitter = id == 1
            && n.y < 0.
            && (p.x - LIGHT.x).abs() < LIGHT_X
            && (p.z - LIGHT.z).abs() < LIGHT_Z;
        closest = t;
        found = Some(Hit {
            p,
            n,
            a: b.albedo,
            t,
            emitter,
        });
    }
    found
}

fn direct(hit: Hit, u: f32, w: f32) -> V {
    if hit.n.y < -0.5 {
        return V::ZERO;
    }
    let pos = LIGHT + v((2. * u - 1.) * LIGHT_X, 0., (2. * w - 1.) * LIGHT_Z);
    let origin = hit.p + hit.n * EPS;
    let line = pos - origin;
    let r2 = line.length_squared();
    let weight = hit.n.dot(line) * line.y;
    if weight <= 0. || cast(origin, line, 1.).is_some() {
        return V::ZERO;
    }
    hit.a * EMISSION * (weight * (4. * LIGHT_X * LIGHT_Z / PI) / (r2 * r2))
}
fn hash(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
fn unit(x: u32) -> f32 {
    ((x >> 8) as f32 + 0.5) * (1. / 16777216.)
}
fn radical(mut index: u32, base: u32) -> f32 {
    let inv = 1. / base as f32;
    let (mut r, mut f) = (0., inv);
    while index != 0 {
        r += (index % base) as f32 * f;
        index /= base;
        f *= inv;
    }
    r
}

#[derive(Copy, Clone, Default)]
pub struct PixelData {
    pub albedo: V,
    pub normal: V,
    pub depth: f32,
    pub direct: V,
    pub indirect: V,
    pub visibility: f32,
    pub guard: bool,
}

fn trace(x: u32, y: u32, n: u32, samples: &[[f32; 4]], seed: u32) -> PixelData {
    let a = 2. * (x as f32 + 0.5) / n as f32 - 1.;
    let b = 1. - 2. * (y as f32 + 0.5) / n as f32;
    let eye_ray = v(1.1 * a, 1.1 * b, -2.25).normalize();
    let Some(h) = cast(CAMERA, eye_ray, 10.) else {
        return PixelData::default();
    };
    let mut p = PixelData {
        albedo: h.a,
        normal: h.n,
        depth: h.t,
        guard: h.p.x > 0.77 && h.p.z < 0.95,
        ..Default::default()
    };
    if h.emitter {
        p.direct = EMISSION;
        return p;
    }
    let key = hash((x + y * n) ^ seed);
    let shift: [f32; 4] =
        std::array::from_fn(|i| unit(hash(key ^ (i as u32).wrapping_mul(0x9e3779b9))));
    let basis = if h.n.y.abs() > 0.5 { V::X } else { V::Y };
    let tangent = basis.cross(h.n);
    let bitangent = h.n.cross(tangent);
    // With cosine-weighted sampling the primary BRDF*cos/pdf equals albedo.
    for sample in samples {
        let u = (sample[0] + shift[0]).fract();
        let theta = (sample[1] + shift[1]).fract() * TAU;
        let (sin, cos) = theta.sin_cos();
        let wi = h.n * (1. - u).sqrt() + (tangent * cos + bitangent * sin) * u.sqrt();
        if let Some(secondary) = cast(h.p + h.n * EPS, wi, 10.)
            && !secondary.emitter
        {
            p.indirect += direct(
                secondary,
                (sample[2] + shift[2]).fract(),
                (sample[3] + shift[3]).fract(),
            );
        }
    }
    p.indirect *= h.a / (samples.len() as f32);
    const SHADOW_SPP: u32 = 32;
    for i in 0..SHADOW_SPP {
        let val = direct(
            h,
            (i as f32 + 0.5) / SHADOW_SPP as f32,
            unit((i ^ key).reverse_bits()),
        );
        p.direct += val;
        p.visibility += f32::from(val.max_element() > 0.);
    }
    p.visibility /= SHADOW_SPP as f32;
    p.direct /= SHADOW_SPP as f32;
    p
}

pub fn render(n: u32, spp: u32, seed: u32) -> Result<Vec<PixelData>> {
    ensure!(
        (16..=2048).contains(&n) && (1..=65536).contains(&spp),
        "size must be 16..2048 and spp 1..65536"
    );
    let samples: Vec<_> = (0..spp)
        .map(|i| {
            [
                (i as f32 + 0.5) / spp as f32,
                unit(i.reverse_bits()),
                radical(i, 3),
                radical(i, 5),
            ]
        })
        .collect();
    let mut out = vec![PixelData::default(); (n * n) as usize];
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(32);
    let band = out.len().div_ceil(workers);
    std::thread::scope(|scope| {
        for (i, chunk) in out.chunks_mut(band).enumerate() {
            let samples = &samples;
            scope.spawn(move || {
                for (j, p) in chunk.iter_mut().enumerate() {
                    let k = (i * band + j) as u32;
                    *p = trace(k % n, k / n, n, samples, seed);
                }
            });
        }
    });
    Ok(out)
}

pub fn buffer(n: u32, data: &[PixelData], f: impl Fn(PixelData) -> V) -> Rgb32FImage {
    Rgb32FImage::from_fn(n, n, |x, y| Pixel(f(data[(x + y * n) as usize]).to_array()))
}

#[derive(Serialize)]
pub struct Results {
    pub size: u32,
    pub reference_spp: u32,
    pub candidate_spp: u32,
    pub guarded_pixels: u64,
    pub relative_rmse: Option<f64>,
    pub temporal_rmse: Option<f64>,
    pub max_leak_y: f64,
    pub injected_leak_y: f64,
    pub pq_codes: [u16; 9],
    pub max_pq_code_error: u16,
    pub max_signal_y: f64,
    pub over_peak_pixels: u64,
}

pub fn lab(path: &Path, n: u32, reference_spp: u32, candidate_spp: u32) -> Result<Results> {
    ensure!(
        reference_spp > candidate_spp,
        "reference must use more samples than candidate"
    );
    std::fs::create_dir_all(path)?;
    let high = render(n, reference_spp, 7)?;
    let low = render(n, candidate_spp, 73)?;
    let prev = render(n, candidate_spp, 929)?;
    let reference = buffer(n, &high, |p| p.indirect);
    let candidate = buffer(n, &low, |p| p.indirect);
    let previous = buffer(n, &prev, |p| p.indirect);
    let direct = buffer(n, &high, |p| p.direct);
    let beauty = buffer(n, &high, |p| p.direct + p.indirect);
    let albedo = buffer(n, &high, |p| p.albedo);
    let normals = buffer(n, &high, |p| p.normal);
    let depth = buffer(n, &high, |p| V::splat(p.depth));
    let guard = GrayImage::from_fn(n, n, |x, y| {
        Luma([if high[(x + y * n) as usize].guard {
            255
        } else {
            0
        }])
    });
    let mut broken = candidate.clone();
    for (x, y, p) in broken.enumerate_pixels_mut() {
        if guard.get_pixel(x, y)[0] != 0 {
            p.0 = [0.25, 0.1, 0.03];
        }
    }
    let visibility = GrayImage::from_fn(n, n, |x, y| {
        Luma([byte(f64::from(high[(x + y * n) as usize].visibility))])
    });
    visibility.save(path.join("visibility.png"))?;
    guard.save(path.join("guard.png"))?;
    for (name, img) in [
        ("direct", &direct),
        ("indirect", &reference),
        ("beauty", &beauty),
        ("albedo", &albedo),
        ("normals", &normals),
        ("depth", &depth),
        ("candidate", &candidate),
        ("previous", &previous),
        ("leak", &broken),
    ] {
        img.save(path.join(format!("{name}.exr")))?;
    }
    let ldr = |image: &Rgb32FImage, gain: f64| {
        RgbImage::from_fn(n, n, |x, y| {
            Pixel(image.get_pixel(x, y).0.map(|a| {
                let z = f64::from(a) * gain;
                byte(color::to_srgb(z / (1. + z)))
            }))
        })
    };
    let normal_view = RgbImage::from_fn(n, n, |x, y| {
        Pixel(
            normals
                .get_pixel(x, y)
                .0
                .map(|z| byte(f64::from(z) * 0.5 + 0.5)),
        )
    });
    let depth_view = RgbImage::from_fn(n, n, |x, y| {
        Pixel(
            depth
                .get_pixel(x, y)
                .0
                .map(|z| byte((f64::from(z) - 2.) / 2.5)),
        )
    });
    save_maps(
        path,
        &[
            ("direct", &ldr(&direct, 1.)),
            ("indirect", &ldr(&reference, 4.)),
            ("beauty", &ldr(&beauty, 1.)),
            ("candidate", &ldr(&candidate, 4.)),
            ("leak", &ldr(&broken, 4.)),
            ("albedo", &ldr(&albedo, 1.)),
            ("normals", &normal_view),
            ("depth", &depth_view),
        ],
    )?;
    let comparison = gi::compare(&reference, &candidate, Some(&guard), Some(&previous), 0.15)?;
    comparison.write(&path.join("gi"))?;
    let fault = gi::compare(&reference, &broken, Some(&guard), None, 0.15)?;
    fault.write(&path.join("fault"))?;
    // A tagged, synthetic display-linear signal with headroom up to 1,000.
    // A measured display is never inferred from this exposure choice.
    let mapped = Rgb32FImage::from_fn(n, n, |x, y| {
        let rgb = beauty.get_pixel(x, y).0.map(f64::from);
        let wide = color::rec709_to_2020(rgb);
        let max = wide.into_iter().fold(0., f64::max);
        Pixel(wide.map(|c| (c * 203. / (1. + max * 203. / 1000.)) as f32))
    });
    mapped.save(path.join("display-2020.exr"))?;
    let hdr = hdr::analyze(&mapped, hdr::Config::new(hdr::Encoding::Linear2020))?;
    hdr.write(&path.join("hdr"))?;
    let mut over = mapped.clone();
    over.put_pixel(n / 2, n / 2, Pixel([1400., 1250., 1100.]));
    over.save(path.join("over-peak.exr"))?;
    let patches = [0., 1., 10., 100., 203., 400., 1000., 4000., 10000.];
    let pq_codes = patches.map(|v| (color::to_pq(v) * 1023.).round() as u16);
    let codes = [0, 153, 307, 520, 594, 668, 769, 923, 1023];
    let max_pq_code_error = pq_codes
        .into_iter()
        .zip(codes)
        .map(|(a, b)| a.abs_diff(b))
        .max()
        .unwrap();
    let ramp = Rgb32FImage::from_fn(1024, 32, |x, _| Pixel([x as f32 / 1023.; 3]));
    ramp.save(path.join("pq-ramp.exr"))?;
    let r = comparison.report;
    let results = Results {
        size: n,
        reference_spp,
        candidate_spp,
        guarded_pixels: r.guarded_pixels,
        relative_rmse: r.relative_rmse,
        temporal_rmse: r.temporal_rmse,
        max_leak_y: r.max_leak_y.unwrap(),
        injected_leak_y: fault.report.max_leak_y.unwrap(),
        pq_codes,
        max_pq_code_error,
        max_signal_y: hdr.report.max_y,
        over_peak_pixels: hdr.report.above_peak_rgb,
    };
    json(&path.join("lab.json"), &results)?;
    Ok(results)
}

#[cfg(test)]
mod edge_cases {
    use super::*;

    #[test]
    fn a_ray_starting_one_micron_beside_the_divider_cannot_see_the_emitter() {
        let seam = Hit {
            p: v(0.760001, 0., 0.),
            n: V::Y,
            a: GREY,
            t: 0.,
            emitter: false,
        };
        assert_eq!(direct(seam, 0.5, 0.5), V::ZERO);
    }
}
