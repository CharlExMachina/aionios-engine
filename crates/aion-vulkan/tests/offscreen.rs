#![cfg(target_os = "linux")]

use aion_scene::{
    Assets, Batch, Frame, Hud, Influence, Matrix, Mesh, Model, Patch, Skin, Sprite, Texture, Vertex,
};
use aion_vulkan::{Error, Offscreen};
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;
use std::process::Command;

const WIDTH: u32 = 256;
const HEIGHT: u32 = 192;
const QUADRANTS: [[u8; 4]; 4] = [
    [200, 40, 40, 255],
    [40, 200, 40, 255],
    [40, 40, 200, 255],
    [250, 250, 250, 128],
];
const SKIN: [u8; 4] = [255, 200, 120, 255];
const GREEN: [u8; 4] = [60, 255, 60, 255];
const RED: [u8; 4] = [255, 60, 60, 255];
const COAT: [u8; 3] = [90, 160, 220];
const HDR: [f32; 4] = [8., 8., 8., 1.];

fn encode(image: &RgbaImage, format: ImageFormat) -> Vec<u8> {
    let mut bytes = Vec::new();
    if format == ImageFormat::Jpeg {
        image::DynamicImage::ImageRgba8(image.clone())
            .into_rgb8()
            .write_to(&mut Cursor::new(&mut bytes), format)
            .unwrap();
    } else {
        image
            .write_to(&mut Cursor::new(&mut bytes), format)
            .unwrap();
    }
    bytes
}

fn quadrants() -> RgbaImage {
    RgbaImage::from_fn(4, 4, |x, y| Rgba(QUADRANTS[(y / 2 * 2 + x / 2) as usize]))
}

fn translate(x: f32, y: f32, z: f32) -> Matrix {
    [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., x, y, z, 1.]
}

fn key() -> [f32; 3] {
    let k = [-0.27f32, 0.85, 0.51];
    let length = (k[0] * k[0] + k[1] * k[1] + k[2] * k[2]).sqrt();
    k.map(|c| c / length)
}

fn quad(normal: [f32; 3], tint: [u8; 4]) -> Vec<Vertex> {
    [[-0.1, -0.1], [0.1, -0.1], [-0.1, 0.1], [0.1, 0.1]]
        .into_iter()
        .map(|[x, y]| Vertex {
            position: [x, y, 0.],
            normal,
            uv: [x * 5. + 0.5, 0.5 - y * 5.],
            tint,
        })
        .collect()
}

fn meshes() -> Vec<Mesh> {
    vec![
        Mesh {
            texture: None,
            vertices: quad(key(), SKIN),
            skin: Some(Skin {
                joints: 2,
                influences: [0, 0, 1, 1]
                    .into_iter()
                    .map(|j| Influence {
                        joints: [j, 0, 0, 0],
                        weights: [1., 0., 0., 0.],
                    })
                    .collect(),
            }),
            indices: vec![0, 1, 2, 2, 1, 3],
        },
        Mesh {
            texture: Some(1),
            vertices: quad([0., 0., 1.], [255; 4]),
            skin: None,
            indices: vec![0, 1, 2, 2, 1, 3],
        },
        Mesh {
            texture: None,
            vertices: Vec::new(),
            skin: None,
            indices: Vec::new(),
        },
    ]
}

fn linear(c: f64) -> f64 {
    let c = c.max(0.);
    if c < 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

fn smoothstep(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn lit(texel: [u8; 3], tint: [u8; 4], normal: [f32; 3]) -> [f64; 4] {
    let n = normal.map(f64::from);
    let base: [f64; 3] = std::array::from_fn(|i| {
        f64::from(texel[i]) / 255. * libm::pow(f64::from(tint[i]) / 255., 1. / 2.2)
    });
    let k = key().map(f64::from);
    let sun = k[0] * n[0] + k[1] * n[1] + k[2] * n[2];
    let rim = libm::pow((1. - n[2].abs()).max(0.), 2.6);
    let (lo, hi) = ([0.89, 0.84, 0.985], [1.075, 1.042, 1.01]);
    let s = smoothstep(-0.48, 0.92, sun);
    let edge = smoothstep(0.535, 0.58, sun);
    let fringe = rim * (-n[0] + n[1] * 0.5).max(0.);
    let mask = smoothstep(0.08, 0.42, base[0].max(base[1]));
    let glow = [0.065, 0.045, 0.031];
    let tone = [0.15, 0.115, 0.07];
    let rgb: [f64; 3] = std::array::from_fn(|i| {
        let shade = lo[i] + (hi[i] - lo[i]) * s;
        linear(base[i] * shade + (glow[i] * edge + tone[i] * fringe) * mask)
    });
    [rgb[0], rgb[1], rgb[2], 1.]
}

fn clear() -> [f64; 4] {
    [linear(0.055), linear(0.07), linear(0.14), 1.]
}

fn painted(texel: [u8; 4], under: [f64; 4]) -> [f64; 4] {
    let a = f64::from(texel[3]) / 255.;
    let rgb: [f64; 3] =
        std::array::from_fn(|i| linear(f64::from(texel[i]) / 255.) * a + under[i] * (1. - a));
    [rgb[0], rgb[1], rgb[2], a + under[3] * (1. - a)]
}

struct Pose {
    a: Vec<Vertex>,
    b: Vec<Vertex>,
}

fn frame<'a>(sprites: &'a [Sprite; 2], pose: &'a Pose, joints: usize) -> Frame<'a> {
    let patch = |vertices: &'a [Vertex]| {
        (!vertices.is_empty())
            .then_some(Patch { start: 0, vertices })
            .into_iter()
            .collect()
    };
    Frame {
        full: false,
        tick: 0,
        epoch: 0,
        camera: [0., 0., 2., 2.],
        before: vec![Batch {
            texture: 0,
            sprites: &sprites[..1],
        }],
        after: vec![Batch {
            texture: 0,
            sprites: &sprites[1..],
        }],
        models: vec![
            Model {
                instance: 0,
                mesh: 1,
                transform: translate(0.55, 0.5, 1.),
                joints: Vec::new(),
                patches: Vec::new(),
            },
            Model {
                instance: 0,
                mesh: 0,
                transform: translate(0., 0., 0.),
                joints: vec![translate(0.4, 0.5, 0.); joints],
                patches: patch(&pose.a),
            },
            Model {
                instance: 0,
                mesh: 2,
                transform: translate(0., 0., 0.),
                joints: Vec::new(),
                patches: Vec::new(),
            },
            Model {
                instance: 1,
                mesh: 0,
                transform: translate(0., 0., 0.),
                joints: vec![translate(0.4, -0.5, 0.), translate(0.4, -0.4, 0.)],
                patches: patch(&pose.b),
            },
        ],
        hud: Hud::default(),
    }
}

fn at(pixels: &[[f32; 4]], x: f64, y: f64) -> [f32; 4] {
    let column = ((x + 1.) / 2. * f64::from(WIDTH)) as usize;
    let row = ((1. - y) / 2. * f64::from(HEIGHT)) as usize;
    pixels[row * WIDTH as usize + column]
}

fn expect(pixels: &[[f32; 4]], x: f64, y: f64, want: [f64; 4]) {
    let got = at(pixels, x, y);
    for (g, w) in got.iter().zip(want) {
        assert!(
            (f64::from(*g) - w).abs() <= 3e-3 * w.abs().max(1.),
            "pixel at ({x}, {y}) is {got:?}, expected {want:?}"
        );
    }
}

fn check(pixels: &[[f32; 4]], coat: [u8; 3], a: [u8; 4], b: [u8; 4]) {
    assert_eq!(pixels.len(), (WIDTH * HEIGHT) as usize);
    let under = clear();
    for (i, (x, y)) in [(-0.75, 0.5), (-0.25, 0.5), (-0.75, -0.5), (-0.25, -0.5)]
        .into_iter()
        .enumerate()
    {
        expect(pixels, x, y, painted(QUADRANTS[i], under));
    }
    let front = [0., 0., 1.];
    expect(pixels, 0.35, 0.5, lit([255; 3], a, key()));
    expect(pixels, 0.475, 0.5, lit(coat, [255; 4], front));
    expect(pixels, 0.6, 0.5, lit(coat, [255; 4], front));
    expect(pixels, 0.4, -0.35, lit([255; 3], b, key()));
    let red = QUADRANTS[0];
    let hdr: [f64; 3] =
        std::array::from_fn(|i| linear(f64::from(red[i]) / 255. * f64::from(HDR[i])));
    expect(pixels, 0.4, -0.5, [hdr[0], hdr[1], hdr[2], 1.]);
    assert!(at(pixels, 0.4, -0.5)[0] > 50.);
    assert!(at(pixels, 0.35, 0.5).iter().take(3).any(|&c| c > 1.));
    expect(pixels, 0.4, 0., under);
    expect(pixels, 0.8, 0., under);
    expect(pixels, 0.4, 0.75, under);
}

fn tinted(tint: [u8; 4]) -> Vec<Vertex> {
    quad(key(), tint)
}

fn exercise() -> Result<(), Error> {
    let dev = aion_build::dev().unwrap();
    let art = encode(&quadrants(), ImageFormat::Png);
    let solid = RgbaImage::from_pixel(16, 16, Rgba([COAT[0], COAT[1], COAT[2], 255]));
    let coat = encode(&solid, ImageFormat::Jpeg);
    let decoded = image::load_from_memory_with_format(&coat, ImageFormat::Jpeg)
        .unwrap()
        .into_rgba8();
    let center = *decoded.get_pixel(8, 8);
    assert!(decoded.pixels().all(|p| *p == center));
    let [r, g, b, _] = center.0;
    let texel = [r, g, b];
    assert!(texel.iter().zip(COAT).all(|(&d, c)| d.abs_diff(c) <= 3));
    let meshes = meshes();
    let assets = Assets {
        title: "offscreen",
        controls: &[],
        textures: vec![Texture::Png(&art), Texture::Jpeg(&coat)],
        meshes: &meshes,
    };
    let mut renderer = Offscreen::new(dev, &assets, WIDTH, HEIGHT)?;
    let sprites: [Sprite; 2] = [
        [-1., 1., 1., -2., 0., 0., 1., 1., 1., 1., 1., 1.],
        [
            0.3, -0.45, 0.2, -0.1, 0.25, 0.25, 0., 0., HDR[0], HDR[1], HDR[2], HDR[3],
        ],
    ];
    let still = Pose {
        a: Vec::new(),
        b: Vec::new(),
    };
    let first = renderer.draw(&frame(&sprites, &still, 2))?;
    check(&first, texel, SKIN, SKIN);
    assert_eq!(renderer.draw(&frame(&sprites, &still, 2))?, first);
    let green = Pose {
        a: tinted(GREEN),
        b: Vec::new(),
    };
    check(
        &renderer.draw(&frame(&sprites, &green, 2))?,
        texel,
        GREEN,
        SKIN,
    );
    check(
        &renderer.draw(&frame(&sprites, &still, 2))?,
        texel,
        GREEN,
        SKIN,
    );
    let red = Pose {
        a: Vec::new(),
        b: tinted(RED),
    };
    check(
        &renderer.draw(&frame(&sprites, &red, 2))?,
        texel,
        GREEN,
        RED,
    );
    check(
        &renderer.draw(&frame(&sprites, &still, 2))?,
        texel,
        GREEN,
        RED,
    );
    assert!(matches!(
        renderer.draw(&frame(&sprites, &still, 1)),
        Err(Error::Frame("Model and pose do not match"))
    ));
    let mut blinding = sprites;
    blinding[1][11] = f32::INFINITY;
    assert!(matches!(
        renderer.draw(&frame(&blinding, &still, 2)),
        Err(Error::Frame("The scene resolved to a nonfinite pixel"))
    ));
    let mut swapped = frame(&sprites, &still, 2);
    swapped.models.swap(1, 3);
    check(&renderer.draw(&swapped).unwrap(), texel, GREEN, RED);
    let mut duplicate = frame(&sprites, &green, 2);
    duplicate.models[3].instance = 0;
    assert!(renderer.draw(&duplicate).is_err());
    check(&renderer.draw(&swapped).unwrap(), texel, GREEN, RED);
    let mut absent = frame(&sprites, &still, 2);
    absent.models.pop();
    renderer.draw(&absent).unwrap();
    check(&renderer.draw(&swapped).unwrap(), texel, GREEN, SKIN);
    swapped.full = true;
    assert_eq!(renderer.draw(&swapped).unwrap(), first);
    swapped.full = false;
    renderer.draw(&frame(&sprites, &green, 2)).unwrap();
    swapped.epoch += 1;
    assert_eq!(renderer.draw(&swapped).unwrap(), first);
    let restore = Pose {
        a: tinted(SKIN),
        b: tinted(SKIN),
    };
    assert_eq!(renderer.draw(&frame(&sprites, &restore, 2))?, first);
    assert_eq!(renderer.draw(&frame(&sprites, &still, 2))?, first);
    let empty = Frame {
        full: false,
        tick: 0,
        epoch: 0,
        camera: [0., 0., 2., 2.],
        before: Vec::new(),
        after: Vec::new(),
        models: Vec::new(),
        hud: Hud::default(),
    };
    let blank = renderer.draw(&empty)?;
    let under = clear().map(|c| c as f32);
    assert!(
        blank
            .iter()
            .all(|p| p.iter().zip(under).all(|(g, w)| (g - w).abs() <= 1e-3))
    );
    let mut many = vec![sprites[1]; 5000];
    many[0] = sprites[0];
    let crowd = Frame {
        before: vec![Batch {
            texture: 0,
            sprites: &many,
        }],
        ..empty
    };
    let crowded = renderer.draw(&crowd)?;
    expect(
        &crowded,
        -0.75,
        0.5,
        painted(QUADRANTS[0], under.map(f64::from)),
    );
    assert_eq!(renderer.draw(&frame(&sprites, &still, 2))?, first);
    for (width, height) in [(0, 8), (8, 0)] {
        assert!(matches!(
            Offscreen::new(dev, &assets, width, height),
            Err(Error::NoExtent)
        ));
    }
    assert!(matches!(
        Offscreen::new(dev, &assets, u32::MAX, 8),
        Err(Error::Capacity)
    ));
    let broken = Assets {
        textures: vec![Texture::Png(&coat), Texture::Jpeg(&coat)],
        ..assets
    };
    assert!(matches!(
        Offscreen::new(dev, &broken, WIDTH, HEIGHT),
        Err(Error::Asset(reason)) if reason.starts_with("Invalid texture 0")
    ));
    let huge = RgbaImage::new(65_537, 1);
    let huge = encode(&huge, ImageFormat::Png);
    let oversized = Assets {
        textures: vec![Texture::Png(&huge), Texture::Jpeg(&coat)],
        ..assets
    };
    assert!(matches!(
        Offscreen::new(dev, &oversized, WIDTH, HEIGHT),
        Err(Error::Asset(reason)) if reason == "Texture 0 exceeds the device image limit"
    ));
    Ok(())
}

#[test]
fn offscreen_scene() {
    if std::env::var_os("AION_OFFSCREEN_CHILD").is_some() {
        exercise().unwrap();
        return;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "offscreen_scene", "--nocapture"])
        .env("AION_OFFSCREEN_CHILD", "1")
        .env("VK_INSTANCE_LAYERS", "VK_LAYER_KHRONOS_validation")
        .env("VK_KHRONOS_VALIDATION_VALIDATE_SYNC", "true")
        .env("VK_LOADER_LAYERS_DISABLE", "~implicit~")
        .output()
        .unwrap();
    let messages = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    eprintln!("{messages}");
    assert!(output.status.success());
    assert!(!messages.contains("Validation Error") && !messages.contains("VUID-"));
}
