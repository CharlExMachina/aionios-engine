# Shaders

A shader is an ordinary Blood file. Blood checks its types, tests call its functions on the CPU, and [`aion.shade`](../pkg/shade/shaders.blood) translates it for the GPU. The repository holds no shader text in any other language.

```blood
namespace whisker.shaders.glow

@repr(C) @derive(Copy)
pub struct Glow { pub tint: simd<f32, 4>, pub strength: f32 }

pub const ART: u64 = 0
pub const LINEAR: u64 = 0
pub const GLOW: u64 = 1

pub fn glow_fragment(v: Lit, art: shade.Texture, linear: shade.Sampler, glow: Glow) -> simd<f32, 4> {
    let c = art.sample(linear, v.uv).xyz()
    (c + glow.tint.xyz() * glow.strength).with_w(1.0)
}
```

## Entry points

A `pub fn` whose name ends in `_vertex`, `_fragment` or `_kernel` is an entry point. Its parameters say what it reads.

| Parameter | Meaning |
| --- | --- |
| `vertex_index: u32`, `instance_index: u32` | The vertex and instance number |
| `position: simd<f32, 4>` in a fragment | The pixel centre. WebGL counts `y` from the bottom |
| `thread`, `grid: simd<u32, 4>` in a kernel | The thread and grid size in `x` and `y` |
| A struct with `@derive(Copy, shade.Varying)` | The values the vertex stage hands over. It needs a `position` field |
| A struct with `@derive(shade.Fixed)` | Vulkan specialization constants, numbered in field order |
| Any other struct, slice, `shade.Texture`, `shade.Sampler` | A resource. Parameter `art` takes its slot from `pub const ART: u64` |

`@shade.Varying(centroid: true)` and `@shade.Varying(flat: true)` on a field set how it interpolates. Integer fields are always flat. A kernel writes through `mut plane: [u32]` and reports through `mut fault: shade.Flag`.

## Types

| Shader | Blood |
| --- | --- |
| `float2` | `simd<f32, 2>` |
| `float3`, `float4` | `simd<f32, 4>`. The translator tracks which one a value is and refuses a mix |
| `packed_float3`, `uchar4` in a buffer | `[f32; 3]`, `[u8; 4]`, read with `.xyz()` and `.unpack()` |
| `float3x3`, `float4x4` | `shade.Mat3`, `shade.Mat4` |

Lanes are methods, such as `v.x()` and `v.xy()`. `.with_w(1.0)` turns three lanes into four. A lane cannot be assigned, so build a new vector.

The host fills the same `@repr(C)` struct the shader reads. The Metal library asserts each size, and WebGL and Vulkan refuse a uniform struct whose fields would move.

## Rules

- A shader file holds structs, constants and functions. Functions may live in another shader namespace and are called by their full name.
- No recursion, no shadowed local and no double underscore in a name.
- One Metal library holds every entry point of a namespace, so an entry point for one target gets its own namespace. `aion.shaders.vulkan` and `aion.shaders.web` do this.
- Sample in the entry point and pass the colour on. A Metal library that hands a texture to a helper took 0.1 s longer to compile.
- The translator refuses what a target cannot run, with file, line and column.
- On the CPU a derivative is zero and mip levels are ignored.

## Targets

| Target | Unit | Resources |
| --- | --- | --- |
| Metal | A namespace | The slot is the buffer, texture or sampler index |
| WebGL 2 | An entry point | Texture and block uniforms are named `art_` and `glow_block`. Slices of structs are vertex attributes in field order, and `[u8; 4]` is an integer attribute |
| WebGPU | An entry point | Textures only, in group 0 |
| Vulkan | An entry point, as SPIR-V 1.6 | Textures in set 0 and uniform blocks in set 1, each at its slot. The first uniform struct of at most 128 bytes is push constants instead. Slices of structs are vertex attributes in field order |

## How a build gets them

Code that draws asks the `aion.shade.Shaders` service for `text(target, name)` or `words(name)`.

- Development and tests provide `aion.shade.Shaders.Source(aion.shade.read(folders)?)`, which translates the files in the checkout.
- A release provides `aion.shade.Shaders.Baked`. Packaging writes that layer into an untracked Blood file before it builds, so the shipped program holds the translated text and no translator.

```sh
blood run pkg/shade -- show metal:aion.shaders.scene pkg/shade/shaders
blood run pkg/shade -- bake whisker.release metal:aion.shaders.scene metal:whisker.shaders.street pkg/shade/shaders ../game/pkg/shaders
```

Both commands print to standard output. The kinds are `metal`, `glsl`, `wgsl` and `spirv`.

## Changing a shader

The tests hold a digest of every translated shader whose pixels were compared with the shader it came from. After a deliberate change, look at the pixels, then record the digest the failing test prints.
