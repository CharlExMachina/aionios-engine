#![cfg(target_os = "macos")]

use aion_metal::device::{Blend, Gpu, PipelineDesc, TextureDesc, Wrap};
use aion_metal::encode::{Load, Pass, Target};
use aion_metal::format::Format;
use aion_metal::present;

const SHADER: &str = r#"
#include <metal_stdlib>
using namespace metal;

struct Out {
    float4 pos [[position]];
};

vertex Out vs(uint i [[vertex_id]], const device float2* p [[buffer(0)]]) {
    Out o;
    o.pos = float4(p[i], 0.5, 1.);
    return o;
}

vertex Out vs_full(uint i [[vertex_id]]) {
    const float2 xy[3] = {float2(-1., -1.), float2(3., -1.), float2(-1., 3.)};
    Out o;
    o.pos = float4(xy[i], 0., 1.);
    return o;
}

fragment float4 fs_texture(Out in [[stage_in]],
                           texture2d<float> t [[texture(0)]],
                           sampler s [[sampler(0)]],
                           constant float4& tint [[buffer(0)]]) {
    return t.sample(s, float2(.5), level(1.)) * tint;
}

fragment float4 fs_flat(Out in [[stage_in]], constant float4& c [[buffer(0)]]) {
    return c;
}

kernel void pack(texture2d<float, access::read> t [[texture(0)]],
                 device uint* out [[buffer(0)]],
                 uint2 id [[thread_position_in_grid]]) {
    if (id.x >= t.get_width() || id.y >= t.get_height()) {
        return;
    }
    out[id.y * t.get_width() + id.x] = pack_float_to_unorm4x8(t.read(id));
}
"#;

fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn near(a: u8, b: u8) -> bool {
    a.abs_diff(b) <= 1
}

#[test]
fn draws_samples_resolves_computes_and_reads_back() -> anyhow::Result<()> {
    let gpu = Gpu::new()?;
    let library = gpu.library(SHADER)?;
    assert!(gpu.library("kernel void broken(").is_err());
    let color = |samples| TextureDesc {
        width: 8,
        height: 8,
        format: Format::Rgba8Unorm,
        mips: 1,
        samples,
    };
    let msaa = gpu.texture(color(4))?;
    let resolved = gpu.texture(color(1))?;
    let depth = gpu.texture(TextureDesc {
        format: Format::Depth32Float,
        ..color(4)
    })?;
    let art = gpu.texture(TextureDesc {
        width: 2,
        height: 2,
        format: Format::Rgba8Unorm,
        mips: 2,
        samples: 1,
    })?;
    gpu.write_texture(&art, 0, &[255; 16])?;
    gpu.write_texture(&art, 1, &[64, 128, 192, 255])?;
    let sampler = gpu.sampler(Wrap::Clamp, 4)?;
    let quad = gpu.buffer_with(&floats(&[-1., -1., 1., -1., 1., 1., -1., 1.]))?;
    let index = gpu.buffer_with(&[0u32, 1, 2, 0, 2, 3].map(u32::to_le_bytes).concat())?;
    let tint = gpu.buffer(16)?;
    gpu.write(&tint, 0, &floats(&[1., 0.5, 1., 1.]))?;
    let textured = gpu.render_pipeline(&PipelineDesc {
        library: &library,
        vertex: "vs",
        fragment: "fs_texture",
        format: Format::Rgba8Unorm,
        blend: None,
        depth: Some(true),
        samples: 4,
        cull_back: true,
    })?;
    let flat = gpu.render_pipeline(&PipelineDesc {
        library: &library,
        vertex: "vs_full",
        fragment: "fs_flat",
        format: Format::Rgba8Unorm,
        blend: Some(Blend::Premultiplied),
        depth: None,
        samples: 1,
        cull_back: false,
    })?;
    let half = gpu.buffer_with(&floats(&[0.5, 0., 0., 0.5]))?;
    let blended = gpu.texture(color(1))?;
    let pack = gpu.compute_pipeline(&library, "pack")?;
    assert!(gpu.compute_pipeline(&library, "missing").is_err());
    let packed = gpu.buffer(8 * 8 * 4 + 4)?;

    let mut enc = gpu.encoder()?;
    {
        let mut pass = enc.render(&Pass {
            color: Target {
                texture: &msaa,
                resolve: Some(&resolved),
                load: Load::Clear([0., 0., 1., 1.]),
                store: false,
            },
            depth: Some(&depth),
            timestamps: None,
        })?;
        pass.pipeline(&textured)?;
        pass.viewport([2, 2, 4, 4]);
        pass.vertex_buffer(0, &quad, 0)?;
        pass.fragment_buffer(0, &tint, 0)?;
        pass.fragment_texture(0, &art)?;
        pass.fragment_sampler(0, &sampler)?;
        pass.draw_indexed(&index, 6)?;
    }
    {
        let mut pass = enc.render(&Pass {
            color: Target {
                texture: &blended,
                resolve: None,
                load: Load::Clear([0., 0., 1., 1.]),
                store: true,
            },
            depth: None,
            timestamps: None,
        })?;
        pass.pipeline(&flat)?;
        pass.fragment_buffer(0, &half, 0)?;
        pass.draw(3, 1);
    }
    assert!(
        enc.render(&Pass {
            color: Target {
                texture: &blended,
                resolve: Some(&resolved),
                load: Load::Keep,
                store: true,
            },
            depth: None,
            timestamps: None,
        })
        .is_err()
    );
    enc.fill(&packed, packed.size(), 0xab)?;
    {
        let mut pass = enc.compute()?;
        pass.pipeline(&pack)?;
        pass.texture(0, &resolved)?;
        pass.buffer(0, &packed)?;
        pass.dispatch([2, 2], [4, 4]);
    }
    let readback = enc.read_buffer(&gpu, &packed)?;
    gpu.submit(enc)?.wait()?;
    let bytes = readback.bytes()?;

    for y in 0..8 {
        for x in 0..8 {
            let p = &bytes[(y * 8 + x) * 4..][..4];
            let inside = (2..6).contains(&x) && (2..6).contains(&y);
            let want = if inside {
                [64, 64, 192, 255]
            } else {
                [0, 0, 255, 255]
            };
            assert!(
                p.iter().zip(want).all(|(&a, b)| near(a, b)),
                "pixel {x},{y}: {p:?} not {want:?}"
            );
        }
    }
    assert_eq!(&bytes[256..], &[0xab; 4]);

    let light = present::read(&gpu, &resolved)?;
    assert!((light[3 * 8 + 3][0] - 64. / 255.).abs() < 1e-3);
    assert_eq!(light[0], [0., 0., 1., 1.]);
    let over = present::read(&gpu, &blended)?;
    assert!(over.iter().all(|p| (p[0] - 0.5).abs() < 3e-3
        && p[1] == 0.
        && (p[2] - 0.5).abs() < 3e-3
        && p[3] == 1.));
    assert!(present::read(&gpu, &msaa).is_err());
    assert!(present::read(&gpu, &depth).is_err());
    Ok(())
}
