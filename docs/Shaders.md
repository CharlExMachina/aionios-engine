# Shaders

A shader is an ordinary Blood file. Blood checks its types, a program can call its functions on the CPU, and `aion.shade` translates it for the GPU. The repository holds no shader text in any other language.

| Package | Holds |
| --- | --- |
| [`shade`](../pkg/shade-vocabulary/vocabulary.blood) | The words a shader uses: vectors, matrices, textures |
| [`aion.shaders`](../pkg/shaders/scene.blood) | The engine's shaders |
| [`aion.world`](../pkg/world/shaders/light.blood) | The shaders of [the standard look](World.md) |
| [`aion.swarm`](../pkg/swarm/shaders/flock.blood) | A function that [moves the birds of a flock](Player.md#models-that-the-chip-moves) |
| [`aion.shade`](../pkg/shade/shaders.blood) | The translator and the `Shaders` service |
| [`aion.bake`](../pkg/bake/files.blood) | Reads shader folders, and the tool that prints or bakes translated text |

```blood
namespace whisker.shaders.glow

@repr(C) @derive(Copy)
pub struct Glow { pub tint: simd<f32, 4>, pub strength: f32 }

@derive(Copy, shade.Varying)
pub struct Lit { pub position: simd<f32, 4>, pub uv: simd<f32, 2>, pub normal: [f32; 3] }

pub const ART: u64 = 0
pub const LINEAR: u64 = 0
pub const GLOW: u64 = 1

pub fn glow_fragment(v: Lit, art: shade.Texture, linear: shade.Sampler, glow: Glow) -> simd<f32, 4> {
    let n = shade.normalize(shade.unpack3(v.normal))
    let c = shade.xyz(art.sample(linear, v.uv))
    shade.with_w(c + shade.xyz(glow.tint) * glow.strength * n.lane(1).max(0.0), 1.0)
}
```

## Entry points

A `pub fn` whose name ends in `_vertex`, `_fragment` or `_kernel` is an entry point. Its parameters say what it reads. A `_fragment` function returns the colour of the pixel. One for a pass that keeps only depths, such as a shadow map, returns nothing. One for [glass](Look.md#glass) returns a struct of two `simd<f32, 4>`: the light to add, and what the colour behind is multiplied by. The alpha of the first is one minus the brightness of the second. WebGL takes the first alone.

| Parameter | Meaning |
| --- | --- |
| `vertex_index: u32`, `instance_index: u32` | The vertex and instance number |
| `position: simd<f32, 4>` in a fragment | The pixel centre. WebGL counts the second lane from the bottom |
| `thread`, `grid: simd<u32, 4>` in a kernel | The thread and grid size in the first two lanes |
| A struct with `@derive(Copy, shade.Varying)` | The values the vertex stage hands over. It needs a `position` field |
| A struct with `@derive(shade.Fixed)` | Vulkan specialization constants, numbered in field order |
| A struct with `@derive(shade.Kit)` | Several resources under one name, for shaders that hand many of them to helpers. Each field is a resource with its slot in the namespace of the struct. One that no function reads is left out for Vulkan and WebGL |
| Any other struct, slice, `shade.Texture`, `shade.Relief`, `shade.Sampler` | A resource. Parameter `art` takes its slot from `pub const ART: u64` |

`@shade.Varying(centroid: true)` and `@shade.Varying(flat: true)` on a field set how it interpolates. `@shade.Varying(soft: true)` hands it over with 16 bits. Integer fields are always flat. A flat value is the one of the triangle's first corner on Metal, on Vulkan and in a browser with `WEBGL_provoking_vertex`. In a browser without it the last corner counts, so give all three corners the same value. A kernel writes through `mut plane: [u32]` and reports through `mut fault: shade.Flag`.

A `pub fn` whose name ends in `_place` is no entry point. It [says where a model is](Player.md#models-that-the-chip-moves), and the translator writes the two vertex functions around it: one for meshes with a picture and one for meshes without. They get a namespace of their own, named after the function and the count of its numbers, such as `yard.snow.fall_place.takes_2`. Beside the shaders of [the standard look](World.md#models-that-the-chip-moves) it writes a second pair, `yard.snow.fall_place.world_2`, with `lit_vertex` for the picture and `cast_vertex` for the shadow maps, `yard.snow.fall_place.holed_2`, whose `cast_vertex` also hands over where the picture of [a form with holes](World.md#forms) lies, and `yard.snow.fall_place.stained_2`, whose `cast_vertex` draws glass for [the light that passes it](World.md#light-through-glass). A function that takes numbers also gets `world_2.moved_vertex`, which places the model with the numbers of this picture and with those of the last one, for [joined pictures](World.md#joined-pictures). An error in the function names its own file and line.

## Types and words

| Shader | Blood |
| --- | --- |
| `float2` | `simd<f32, 2>` |
| `float3`, `float4` | `simd<f32, 4>`. The translator tracks which one a value is and refuses a mix |
| `packed_float3`, `uchar4` in a buffer | `[f32; 3]`, `[u8; 4]`, read with `shade.unpack3` and `shade.unpack_bytes`, written with `shade.pack3` and `shade.pack_bytes` |
| `packed_uint4` in a buffer | `[u32; 4]`, read one number at a time |
| `float3x3`, `float4x4` | `shade.Mat3`, `shade.Mat4`, made from their columns with `shade.mat3` and `shade.mat4` |
| `half`, `half2`, `half3`, `half4` | `shade.soft1(v)`, `shade.soft2(v)`, `shade.soft(v)` |

Operators and the methods Blood gives numbers and vectors keep their form, such as `x.max(0.0)` and `v.clamp(0.0, 1.0)`. Everything else is a function in `shade`, because a fetched package cannot add methods to a vector. A name that ends in 1 or 2 takes one or two lanes, such as `shade.mix1` and `shade.dot2`. The plain name takes three.

A `shade.Relief` is a picture of depths, such as a shadow map. `relief.lit(nearer, uv, depth)` gives the share of the four nearest texels that the depth passes, so 1 is full light. A greater depth is nearer. To read the depths themselves, bind the same picture as a `shade.Texture` and read lane 0.

`shade.discard()` in a fragment function throws the pixel away, with its colour and its depth. On the CPU it does nothing.

`v.lane(0)` reads a lane and `shade.xy(v)` picks several. `shade.with_w(v, 1.0)` turns three lanes into four. A lane cannot be assigned, so build a new vector.

The host fills the same `@repr(C)` struct the shader reads. The Metal library asserts each size, and WebGL and Vulkan refuse a uniform struct whose fields would move.

## Values with 16 bits

`shade.soft` says that 16 bits are enough for a value. Metal then computes with `half`, which takes half the registers. The other targets and the CPU keep 32 bits, so a shader may not depend on the rounding.

```blood
let n = shade.normalize(shade.unpack3(v.normal))
let base = shade.soft(shade.xyz(art.sample(linear, v.uv)))
let c = base * (0.4 + 0.6 * n.lane(1).max(0.0))
```

- A soft value stays soft through operators, words and function calls, as long as everything it meets is soft or a constant.
- Where it meets a value with 32 bits, the result has 32 bits. A soft local takes such a result only through another `shade.soft`, and the translator names the line that forgets it.
- `soft` holds colours, normals and factors up to about 100. Places in the world, texture coordinates and distances need 32 bits.
- Give a normal the length 1 before it goes into a `soft` field. A model that is drawn very small or very large otherwise leaves the range of 16 bits.

What a vertex function returns costs more than it seems. A Mac GPU keeps these values of every corner in memory until it draws the pixels. For a million models of 24 corners, two `soft` fields of three numbers instead of eight numbers with 32 bits took 1.2 GB instead of 2.7 GB on an M4 Max, and the picture came a quarter faster. Return only what the pixels read.

`soft` leaves the texts for WebGL and Vulkan as they are. Vulkan has 16 bits between the stages only where a device offers `storageInputOutput16`, and WebGL's `mediump` is a hint that a browser may ignore. There only fewer fields help.

## A simple way for a slow chip

`shade.is_bare()` is true where [a browser draws without a graphics chip](WebPlayer.md#a-computer-without-a-graphics-chip). A shader then gives a quick answer in place of an exact one.

```blood
fn fifth(x: f32) -> f32 { if shade.is_bare() { x * x * (x * x) * x } else { x.pow(5.0) } }
```

It is a constant, so the browser's compiler keeps one of the two ways and drops the other. macOS, Linux and the CPU always take the exact one.

SwiftShader, which draws for Chromium there, runs both sides of every other `if` and throws one result away. It does skip a loop that has no turn left. So work that only some pixels need, such as reading the right one of seven shadow maps, costs least inside a loop.

## Two sides of one shader

A constant that is `false` gives a file a second side, in which it is `true`. Each side is translated by itself and holds nothing of the other, so a pixel never asks which one it has.

```blood
pub const SNOWY: bool = false

@derive(shade.Kit)
pub struct Room { pub lamp: Lamp, @shade.Kit(only: "SNOWY") pub snow: Snow }

pub fn lit(room: Room) -> simd<f32, 4> {
    if SNOWY { return room.snow.color }
    room.lamp.glow
}
```

A paint names the second side with a colon after the namespace: `yard.light:SNOWY`. It holds the vertex and fragment functions that ask the constant, also through the functions they call. A field of a kit with `only` is there on that side alone, so only its paints hand it over. Shaders in other files that call such functions have both sides too, without a word of their own. The world draws a [style](World.md#style) this way, and the fur of a game follows it.

A build stores a text once when both sides come out the same.

## Parts that a picture leaves out

`shade.uses(PART)` asks whether the picture needs a part of the shader. `PART` is a constant from 0 to 31.

```blood
pub const RIM: u32 = 7

if shade.uses(RIM) { give = give + past * past * past * room.dress.lit_zenith.lane(3) }
```

The answer is a constant for the compiler of the chip, so a part that is not needed leaves nothing behind, no branch and no read. Vulkan gets it as specialization constant 64 + `PART`. Metal and the browser get a number at the head of the text, which `aion.shade.using(text, uses)` sets. On the CPU the answer is always yes.

[A look](Look.md#what-a-look-holds) says in `uses` which parts a paint has, and a frame says in `Frame.uses` which of them its next draws need, one bit for each. A part that is left out must be one that would change nothing: the renderer draws with the whole shader until the smaller one is ready.

## Rules

- A shader file holds structs, constants and functions. Functions may live in another shader namespace and are called by their full name. An entry point is a function too, so another one may call it.
- `break` ends the innermost loop on every target. There is no `continue`.
- No recursion, no shadowed local and no double underscore in a name. A local named `shade` hides the vocabulary.
- One Metal library holds every entry point of a namespace, so an entry point for one target gets its own namespace. `aion.shaders.vulkan` and `aion.shaders.web` do this.
- Sample in the entry point and pass the colour on. A Metal library that hands a texture to a helper took 0.1 s longer to compile.
- The translator refuses what a target cannot run, with file, line and column.
- On the CPU a derivative is zero and mip levels are ignored.

## Targets

| Target | Unit | Resources |
| --- | --- | --- |
| Metal | A namespace | The slot is the buffer, texture or sampler index. [`aion.shade.APART`](Metal.md#pictures-that-repeat) before the text keeps the triangles of a draw apart |
| WebGL 2 | An entry point | Texture and block uniforms are named `art_` and `glow_block`. Slices of structs are vertex attributes in field order, and `[u8; 4]` is an integer attribute. WebGL has no storage buffers, so a `[simd<f32, 4>]` or `[simd<u32, 4>]` is a picture named after its slot, such as `list_6`, with 2,048 rows of the list side by side in each of its lines. A shader reads it at any place, as elsewhere. A struct carries its whole namespace, because both stages have to declare a block alike. A canvas shows its last row at the top, and a picture that a later pass reads has its first row there, so a vertex function has a translation for each |
| WebGPU | An entry point | Textures only, in group 0 |
| Vulkan | An entry point, as SPIR-V 1.6 | Textures in set 0 and uniform blocks in set 1, each at its slot. The first uniform struct of at most 128 bytes is push constants instead. Slices of structs are vertex attributes in field order. A `[simd<f32, 4>]` or `[simd<u32, 4>]` is a storage buffer in set 1 at its slot, which a shader reads at any place |

## How a build gets them

Code that draws asks the `aion.shade.Shaders` service for `text(target, name)` or `words(name)`.

- Development programs provide `aion.shade.Shaders.Source(aion.bake.read(folders)?)`, which translates the files in the checkout. A game reads `[aion.bake.fetched("aion.shaders")?, "pkg/shaders"]`, and its manifest grants the reader what Blood asks for with `Dep { name: "aion.bake", caps: [.Fs, .Env, .Stdio] }`.
- A release provides the layer `Baked` from a file the tool writes, such as `whisker.release.Baked`. Packaging writes that untracked file before it builds, so the shipped program holds the translated text and no translator. Its package needs only `aion.shade`, with no capabilities.

The shaders of a game have most of their functions in common, so the file holds each function once, and for each shader the list of its parts. `aion.shade.told` and `aion.shade.linked` join them when a game asks for the shader. The parts are constant tables, which a program carries as data. As SPIR-V the 86 different shaders of a planted marble take 400 KB, and 1,049 KB if each is whole. As the texts of its page they take 142 KB in the place of 654 KB. Two shaders share a function only when it reads the same in both. So a number behind a name counts only what has that name, and one bake gives equal things in its SPIR-V modules the same id.

```sh
blood run pkg/bake -- show metal:aion.shaders.scene pkg/shaders
blood run pkg/bake -- bake whisker.release metal:aion.shaders.scene metal:whisker.shaders.street pkg/shaders ../game/pkg/shaders
```

Both commands print to standard output. The kinds are `metal`, `glsl`, `glsl-picture`, `wgsl` and `spirv`. `glsl` draws to a canvas and `glsl-picture` into a picture.

## Changing a shader

After a change, start a [sample](Game.md#play-a-sample) that uses the shader and look at the pixels, on every system that it draws on.
