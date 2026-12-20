#![cfg(target_os = "macos")]

use aion_metal::device::{Blend, Depth, Gpu, PipelineDesc, Rate, Texture, TextureDesc, Wrap};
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
    let index = gpu.index_buffer(&[0, 1, 2, 0, 2, 3], 4)?;
    let tint = gpu.buffer(16)?;
    gpu.write(&tint, 0, &floats(&[1., 0.5, 1., 1.]))?;
    let textured = gpu.render_pipeline(&PipelineDesc {
        library: &library,
        vertex: "vs",
        fragment: "fs_texture",
        format: Format::Rgba8Unorm,
        blend: None,
        depth: Some(Depth::LessEqual),
        samples: 4,
        cull_back: true,
        streams: &[(0, Rate::Vertex)],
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
        streams: &[],
    })?;
    let half = gpu.buffer_with(&floats(&[0.5, 0., 0., 0.5]))?;
    let blended = gpu.texture(color(1))?;
    let pack = gpu.compute_pipeline(&library, "pack", &[0])?;
    assert!(gpu.compute_pipeline(&library, "missing", &[]).is_err());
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
        pass.viewport([2, 2, 4, 4])?;
        pass.vertex_buffer(0, &quad, 0)?;
        pass.fragment_buffer(0, &tint, 0)?;
        pass.fragment_texture(0, &art)?;
        pass.fragment_sampler(0, &sampler)?;
        pass.draw_indexed(&index)?;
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
        pass.draw(3, 1)?;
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
        pass.buffer(0, &packed, 0)?;
        pass.dispatch([8, 8], [4, 4])?;
    }
    let mut host = gpu.host(packed.size() as usize)?;
    let readback = enc.read_buffer(&packed, &mut host)?;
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

#[test]
fn a_stored_multisampled_target_loads_and_resolves_in_a_later_pass() -> anyhow::Result<()> {
    let gpu = Gpu::new()?;
    let library = gpu.library(SHADER)?;
    let color = |samples| TextureDesc {
        width: 8,
        height: 4,
        format: Format::Rgba8Unorm,
        mips: 1,
        samples,
    };
    let msaa = gpu.texture(color(4))?;
    let resolved = gpu.texture(color(1))?;
    let flat = gpu.render_pipeline(&PipelineDesc {
        library: &library,
        vertex: "vs_full",
        fragment: "fs_flat",
        format: Format::Rgba8Unorm,
        blend: None,
        depth: None,
        samples: 4,
        cull_back: false,
        streams: &[],
    })?;
    let green = gpu.buffer_with(&floats(&[0., 1., 0., 1.]))?;
    let mut enc = gpu.encoder()?;
    drop(enc.render(&Pass {
        color: Target {
            texture: &msaa,
            resolve: None,
            load: Load::Clear([1., 0., 0., 1.]),
            store: true,
        },
        depth: None,
        timestamps: None,
    })?);
    {
        let mut pass = enc.render(&Pass {
            color: Target {
                texture: &msaa,
                resolve: Some(&resolved),
                load: Load::Keep,
                store: false,
            },
            depth: None,
            timestamps: None,
        })?;
        pass.pipeline(&flat)?;
        pass.viewport([4, 0, 4, 4])?;
        pass.fragment_buffer(0, &green, 0)?;
        pass.draw(3, 1)?;
    }
    gpu.submit(enc)?.wait()?;
    let light = present::read(&gpu, &resolved)?;
    for (i, p) in light.iter().enumerate() {
        let want = if i % 8 < 4 {
            [1., 0., 0., 1.]
        } else {
            [0., 1., 0., 1.]
        };
        assert_eq!(*p, want, "pixel {}, {}", i % 8, i / 8);
    }
    Ok(())
}

fn refused<T>(result: anyhow::Result<T>) -> String {
    match result {
        Ok(_) => panic!("accepted"),
        Err(e) => format!("{e:#}"),
    }
}

fn target(texture: &Texture) -> Target<'_> {
    Target {
        texture,
        resolve: None,
        load: Load::Keep,
        store: true,
    }
}

fn pass<'a>(color: &'a Texture, depth: Option<&'a Texture>) -> Pass<'a> {
    Pass {
        color: target(color),
        depth,
        timestamps: None,
    }
}

#[test]
fn bindings_must_cover_what_each_draw_and_dispatch_reads() -> anyhow::Result<()> {
    let gpu = Gpu::new()?;
    let library = gpu.library(SHADER)?;
    let shape = |samples| TextureDesc {
        width: 8,
        height: 8,
        format: Format::Rgba8Unorm,
        mips: 1,
        samples,
    };
    let msaa = gpu.texture(shape(4))?;
    let depth = gpu.texture(TextureDesc {
        format: Format::Depth32Float,
        ..shape(4)
    })?;
    let single = gpu.texture(shape(1))?;
    let quad = gpu.buffer_with(&floats(&[-1., -1., 1., -1., 1., 1., -1., 1.]))?;
    assert!(refused(gpu.index_buffer(&[0, 1, 4], 4)).contains("index 4 at 2"));
    assert!(gpu.index_buffer(&[], 4).is_err());
    let one_past = gpu.index_buffer(&[0, 1, 4], 5)?;
    let index = gpu.index_buffer(&[0, 1, 2, 0, 2, 3], 4)?;
    let tint = gpu.buffer(16)?;
    let sampler = gpu.sampler(Wrap::Clamp, 1)?;
    let desc = |streams| PipelineDesc {
        library: &library,
        vertex: "vs",
        fragment: "fs_texture",
        format: Format::Rgba8Unorm,
        blend: None,
        depth: Some(Depth::LessEqual),
        samples: 4,
        cull_back: true,
        streams,
    };
    assert!(gpu.render_pipeline(&desc(&[(3, Rate::Vertex)])).is_err());
    assert!(
        gpu.render_pipeline(&PipelineDesc {
            format: Format::Depth32Float,
            ..desc(&[(0, Rate::Vertex)])
        })
        .is_err()
    );
    let textured = gpu.render_pipeline(&desc(&[(0, Rate::Vertex)]))?;
    let flat = gpu.render_pipeline(&PipelineDesc {
        vertex: "vs_full",
        fragment: "fs_flat",
        depth: None,
        samples: 1,
        ..desc(&[])
    })?;

    let mut enc = gpu.encoder()?;
    assert!(enc.render(&pass(&depth, None)).is_err());
    let small_depth = gpu.texture(TextureDesc {
        width: 4,
        height: 4,
        ..depth.desc()
    })?;
    assert!(enc.render(&pass(&msaa, Some(&small_depth))).is_err());
    let single_depth = gpu.texture(TextureDesc {
        samples: 1,
        ..depth.desc()
    })?;
    assert!(enc.render(&pass(&msaa, Some(&single_depth))).is_err());
    assert!(enc.render(&pass(&msaa, Some(&msaa))).is_err());
    {
        let mut p = enc.render(&pass(&msaa, Some(&depth)))?;
        assert!(refused(p.draw(3, 1)).contains("pipeline"));
        assert!(p.pipeline(&flat).is_err());
        p.pipeline(&textured)?;
        assert!(p.viewport([4, 4, 5, 4]).is_err());
        assert!(p.viewport([0, 0, 0, 8]).is_err());
        assert!(p.viewport([u32::MAX, 0, 2, 2]).is_err());
        p.viewport([0, 0, 8, 8])?;
        assert!(p.draw_indexed(&index).is_err());
        p.vertex_buffer(0, &quad, 0)?;
        p.fragment_buffer(0, &tint, 12)?;
        p.fragment_texture(0, &single)?;
        p.fragment_sampler(0, &sampler)?;
        assert!(refused(p.draw_indexed(&index)).contains("fragment function"));
        assert!(p.fragment_buffer(0, &tint, 16).is_err());
        assert!(p.fragment_buffer(0, &tint, 2).is_err());
        assert!(p.fragment_texture(1, &msaa).is_err());
        assert!(p.fragment_texture(1, &depth).is_err());
        assert!(p.fragment_texture(31, &single).is_err());
        assert!(p.fragment_sampler(16, &sampler).is_err());
        p.fragment_buffer(0, &tint, 0)?;
        assert!(refused(p.draw_indexed(&one_past)).contains("short of 5 elements"));
        assert!(p.draw(5, 1).is_err());
        p.vertex_buffer(0, &quad, 8)?;
        assert!(p.draw_indexed(&index).is_err());
        p.vertex_buffer(0, &quad, 0)?;
        p.draw_indexed(&index)?;
        p.draw(4, 1)?;
    }
    {
        let mut p = enc.render(&pass(&single, None))?;
        assert!(p.pipeline(&textured).is_err());
        p.pipeline(&flat)?;
        assert!(p.draw(3, 1).is_err());
        p.fragment_buffer(0, &tint, 0)?;
        p.draw(3, 1)?;
        p.draw(0, 1)?;
    }

    let pack = gpu.compute_pipeline(&library, "pack", &[0])?;
    assert!(gpu.compute_pipeline(&library, "pack", &[1]).is_err());
    let short = gpu.buffer(8 * 8 * 4 - 4)?;
    let packed = gpu.buffer(8 * 8 * 4)?;
    assert!(enc.fill(&packed, 2, 0).is_err());
    assert!(enc.fill(&packed, 8 * 8 * 4 + 4, 0).is_err());
    enc.fill(&packed, 0, 0)?;
    {
        let mut c = enc.compute()?;
        assert!(c.dispatch([8, 8], [4, 4]).is_err());
        c.pipeline(&pack)?;
        c.buffer(0, &packed, 0)?;
        assert!(refused(c.dispatch([8, 8], [4, 4])).contains("texture slot 0"));
        c.texture(0, &single)?;
        assert!(c.texture(1, &msaa).is_err());
        assert!(c.dispatch([8, 8], [0, 4]).is_err());
        assert!(c.dispatch([8, 8], [64, 64]).is_err());
        assert!(c.dispatch([0, 8], [4, 4]).is_err());
        assert!(c.dispatch([8, 9], [4, 4]).is_err());
        c.buffer(0, &short, 0)?;
        assert!(refused(c.dispatch([8, 8], [4, 4])).contains("short of 64 elements"));
        c.buffer(0, &packed, 4)?;
        assert!(c.dispatch([8, 8], [4, 4]).is_err());
        c.buffer(0, &packed, 0)?;
        c.dispatch([8, 8], [8, 8])?;
    }
    std::mem::forget(enc.compute()?);
    assert!(enc.render(&pass(&single, None)).is_err());
    assert!(enc.compute().is_err());
    let mut host = gpu.host(packed.size() as usize)?;
    assert!(enc.read_buffer(&packed, &mut host).is_err());
    let mut small = gpu.host(packed.size() as usize - 4)?;
    let mut fresh = gpu.encoder()?;
    assert!(fresh.read_buffer(&packed, &mut small).is_err());
    assert!(fresh.read_texture(&msaa, &mut host).is_err());
    assert!(gpu.host(0).is_err());
    assert!(refused(gpu.submit(enc)).contains("still open"));
    let mut enc = gpu.encoder()?;
    std::mem::forget(enc.render(&pass(&single, None))?);
    assert!(enc.fill(&packed, 4, 0).is_err());
    drop(enc);
    gpu.wait()
}
