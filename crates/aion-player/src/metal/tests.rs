use super::Offscreen;
use aion_scene::{
    Assets, Batch, Frame, Hud, Influence, Matrix, Mesh, Model, Patch, Skin, Sprite, Texture, Vertex,
};
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;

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

fn painted(texel: [u8; 4], tint: [f64; 3], under: [f64; 4]) -> [f64; 4] {
    let a = f64::from(texel[3]) / 255.;
    let rgb: [f64; 3] = std::array::from_fn(|i| {
        linear(f64::from(texel[i]) / 255. * tint[i]) * a + under[i] * (1. - a)
    });
    [rgb[0], rgb[1], rgb[2], a + under[3] * (1. - a)]
}

fn at(pixels: &[[f32; 4]], x: f64, y: f64) -> [f32; 4] {
    let column = ((x + 1.) / 2. * f64::from(WIDTH)) as usize;
    let row = ((1. - y) / 2. * f64::from(HEIGHT)) as usize;
    pixels[row * WIDTH as usize + column]
}

fn near(got: [f32; 4], want: [f64; 4]) -> bool {
    got.iter()
        .zip(want)
        .all(|(&g, w)| (f64::from(g) - w).abs() <= 3e-3 * w.abs().max(1.))
}

fn expect(pixels: &[[f32; 4]], x: f64, y: f64, want: [f64; 4]) {
    let got = at(pixels, x, y);
    assert!(
        near(got, want),
        "pixel at ({x}, {y}) is {got:?}, expected {want:?}"
    );
}

fn empty<'a>() -> Frame<'a> {
    Frame {
        full: false,
        tick: 0,
        epoch: 0,
        camera: [0., 0., 2., 2.],
        before: Vec::new(),
        after: Vec::new(),
        models: Vec::new(),
        hud: Hud::default(),
    }
}

struct Pose {
    a: Vec<Vertex>,
    b: Vec<Vertex>,
}

fn patch(vertices: &[Vertex]) -> Vec<Patch<'_>> {
    (!vertices.is_empty())
        .then_some(Patch { start: 0, vertices })
        .into_iter()
        .collect()
}

fn frame<'a>(sprites: &'a [Sprite; 2], pose: &'a Pose, joints: usize) -> Frame<'a> {
    Frame {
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
        ..empty()
    }
}

fn check(pixels: &[[f32; 4]], coat: [u8; 3], a: [u8; 4], b: [u8; 4]) {
    assert_eq!(pixels.len(), (WIDTH * HEIGHT) as usize);
    let under = clear();
    for (i, (x, y)) in [(-0.75, 0.5), (-0.25, 0.5), (-0.75, -0.5), (-0.25, -0.5)]
        .into_iter()
        .enumerate()
    {
        expect(pixels, x, y, painted(QUADRANTS[i], [1.; 3], under));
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

#[test]
fn a_sprite_paints_linear_light_from_the_top_row_down() {
    let dev = aion_build::dev().unwrap();
    let texel = [200, 100, 50, 255];
    let art = encode(&RgbaImage::from_pixel(2, 2, Rgba(texel)), ImageFormat::Png);
    let assets = Assets {
        title: "sprite",
        controls: &[],
        textures: vec![Texture::Png(&art)],
        meshes: &[],
    };
    let mut renderer = Offscreen::new(dev, &assets, WIDTH, HEIGHT).unwrap();
    let tint = [4., 1., 0.5];
    let sprites: [Sprite; 1] = [[
        -1., 1., 1., -1., 0., 0., 1., 1., tint[0], tint[1], tint[2], 1.,
    ]];
    let scene = Frame {
        before: vec![Batch {
            texture: 0,
            sprites: &sprites,
        }],
        ..empty()
    };
    let pixels = renderer.draw(&scene).unwrap();
    assert_eq!(pixels.len(), (WIDTH * HEIGHT) as usize);
    let under = clear();
    let want = painted(texel, tint.map(f64::from), under);
    assert!(want[0] > 1.);
    for (x, y) in [(-0.9, 0.9), (-0.5, 0.5), (-0.1, 0.1)] {
        expect(&pixels, x, y, want);
    }
    for (x, y) in [(-0.5, -0.5), (0.5, 0.5), (0.5, -0.5)] {
        expect(&pixels, x, y, under);
    }
    assert!(near(pixels[0], want) && near(pixels[pixels.len() - 1], under));
    assert_eq!(renderer.draw(&scene).unwrap(), pixels);
    let missing = Frame {
        after: vec![Batch {
            texture: 1,
            sprites: &sprites,
        }],
        ..empty()
    };
    assert_eq!(
        renderer.draw(&missing).unwrap_err().to_string(),
        "Missing sprite texture"
    );
    let blown: [Sprite; 1] = [[-1., 1., 2., -2., 0., 0., 1., 1., 1e6, 1e6, 1e6, 1.]];
    let overflow = Frame {
        before: vec![Batch {
            texture: 0,
            sprites: &blown,
        }],
        ..empty()
    };
    assert_eq!(
        renderer.draw(&overflow).unwrap_err().to_string(),
        "The frame drew a non-finite color at column 0, row 0"
    );
    assert_eq!(renderer.draw(&scene).unwrap(), pixels);
    let blank = renderer.draw(&empty()).unwrap();
    assert!(blank.iter().all(|p| {
        p.iter()
            .zip(under)
            .all(|(&g, w)| (f64::from(g) - w).abs() <= 1e-3)
    }));
}

#[test]
fn textured_skinned_models_keep_patches_per_instance() {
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
    let mut renderer = Offscreen::new(dev, &assets, WIDTH, HEIGHT).unwrap();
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
    let first = renderer.draw(&frame(&sprites, &still, 2)).unwrap();
    check(&first, texel, SKIN, SKIN);
    assert_eq!(renderer.draw(&frame(&sprites, &still, 2)).unwrap(), first);
    let green = Pose {
        a: tinted(GREEN),
        b: Vec::new(),
    };
    check(
        &renderer.draw(&frame(&sprites, &green, 2)).unwrap(),
        texel,
        GREEN,
        SKIN,
    );
    check(
        &renderer.draw(&frame(&sprites, &still, 2)).unwrap(),
        texel,
        GREEN,
        SKIN,
    );
    let red = Pose {
        a: Vec::new(),
        b: tinted(RED),
    };
    check(
        &renderer.draw(&frame(&sprites, &red, 2)).unwrap(),
        texel,
        GREEN,
        RED,
    );
    let settled = renderer.draw(&frame(&sprites, &still, 2)).unwrap();
    check(&settled, texel, GREEN, RED);
    let mut rejected = frame(&sprites, &green, 2);
    rejected.models.push(Model {
        instance: 0,
        mesh: 3,
        transform: translate(0., 0., 0.),
        joints: Vec::new(),
        patches: Vec::new(),
    });
    assert_eq!(
        renderer.draw(&rejected).unwrap_err().to_string(),
        "Missing model mesh"
    );
    let beyond = tinted(GREEN);
    let mut outside = frame(&sprites, &green, 2);
    outside.models[3].patches = vec![Patch {
        start: 1,
        vertices: &beyond,
    }];
    assert_eq!(
        renderer.draw(&outside).unwrap_err().to_string(),
        "Pose exceeds model bounds"
    );
    assert_eq!(
        renderer
            .draw(&frame(&sprites, &green, 1))
            .unwrap_err()
            .to_string(),
        "Model and pose do not match"
    );
    assert_eq!(renderer.draw(&frame(&sprites, &still, 2)).unwrap(), settled);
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
    assert_eq!(renderer.draw(&frame(&sprites, &restore, 2)).unwrap(), first);
    assert_eq!(renderer.draw(&frame(&sprites, &still, 2)).unwrap(), first);
    let mut many = vec![sprites[1]; 5000];
    many[0] = sprites[0];
    let crowded = renderer
        .draw(&Frame {
            before: vec![Batch {
                texture: 0,
                sprites: &many,
            }],
            ..empty()
        })
        .unwrap();
    expect(
        &crowded,
        -0.75,
        0.5,
        painted(QUADRANTS[0], [1.; 3], clear()),
    );
    let reds = tinted(RED);
    let greens = tinted(GREEN);
    let mut models = vec![Model {
        instance: 0,
        mesh: 0,
        transform: translate(0., 0., 0.),
        joints: vec![translate(0.4, 0.5, 0.); 2],
        patches: patch(&greens),
    }];
    models.extend((1..130).map(|i| Model {
        instance: i,
        mesh: 0,
        transform: translate(0., 0., i as f32 * 0.01),
        joints: vec![translate(0.4, -0.5, 0.), translate(0.4, -0.4, 0.)],
        patches: patch(&reds),
    }));
    models.extend((0..100).map(|i| Model {
        instance: i,
        mesh: 1,
        transform: translate(0.55, 0.5, 1.),
        joints: Vec::new(),
        patches: Vec::new(),
    }));
    let herd = renderer
        .draw(&Frame {
            models,
            ..frame(&sprites, &still, 2)
        })
        .unwrap();
    check(&herd, texel, GREEN, RED);
    check(
        &renderer.draw(&frame(&sprites, &still, 2)).unwrap(),
        texel,
        GREEN,
        RED,
    );
    assert_eq!(renderer.draw(&frame(&sprites, &restore, 2)).unwrap(), first);
}

#[test]
fn coplanar_models_keep_the_first_one_drawn() {
    let dev = aion_build::dev().unwrap();
    let art = encode(&quadrants(), ImageFormat::Png);
    let meshes = meshes();
    let assets = Assets {
        title: "coplanar",
        controls: &[],
        textures: vec![Texture::Png(&art), Texture::Png(&art)],
        meshes: &meshes,
    };
    let mut renderer = Offscreen::new(dev, &assets, WIDTH, HEIGHT).unwrap();
    let red = quad([0., 0., 1.], RED);
    let model = |instance, patches| Model {
        instance,
        mesh: 1,
        transform: translate(0.55, 0.5, 1.),
        joints: Vec::new(),
        patches,
    };
    let pixels = renderer
        .draw(&Frame {
            models: vec![model(0, Vec::new()), model(1, patch(&red))],
            ..empty()
        })
        .unwrap();
    let front = [0., 0., 1.];
    let texel = [QUADRANTS[0][0], QUADRANTS[0][1], QUADRANTS[0][2]];
    expect(&pixels, 0.475, 0.55, lit(texel, [255; 4], front));
    let pixels = renderer
        .draw(&Frame {
            models: vec![model(1, Vec::new())],
            ..empty()
        })
        .unwrap();
    expect(&pixels, 0.475, 0.55, lit(texel, RED, front));
}

#[test]
fn assets_and_targets_that_do_not_fit_are_rejected() {
    let dev = aion_build::dev().unwrap();
    let solid = encode(
        &RgbaImage::from_pixel(2, 2, Rgba([9; 4])),
        ImageFormat::Jpeg,
    );
    let meshes = meshes();
    let assets = Assets {
        title: "rejected",
        controls: &[],
        textures: vec![Texture::Png(&solid), Texture::Jpeg(&solid)],
        meshes: &meshes,
    };
    let reason = |assets: &Assets<'_>, width: u32, height: u32| {
        Offscreen::new(dev, assets, width, height)
            .err()
            .unwrap()
            .to_string()
    };
    assert!(reason(&assets, WIDTH, HEIGHT).starts_with("Invalid texture 0"));
    let fine = Assets {
        textures: vec![Texture::Jpeg(&solid), Texture::Jpeg(&solid)],
        ..assets
    };
    assert!(Offscreen::new(dev, &fine, 8, 8).is_ok());
    for (width, height) in [(0, 8), (8, 0), (u32::MAX, 8)] {
        assert_eq!(
            reason(&fine, width, height),
            format!("The {width}x{height} offscreen target does not fit this GPU")
        );
    }
    let huge = encode(&RgbaImage::new(65_537, 1), ImageFormat::Png);
    let oversized = Assets {
        textures: vec![Texture::Png(&huge), Texture::Jpeg(&solid)],
        ..fine
    };
    assert_eq!(
        reason(&oversized, WIDTH, HEIGHT),
        "Texture 0 does not fit this GPU"
    );
    let broken = [Mesh {
        texture: Some(2),
        vertices: quad(key(), SKIN),
        skin: None,
        indices: vec![0, 1, 2],
    }];
    assert_eq!(
        reason(
            &Assets {
                meshes: &broken,
                ..fine
            },
            WIDTH,
            HEIGHT
        ),
        "Invalid texture or triangle in mesh 0"
    );
}
