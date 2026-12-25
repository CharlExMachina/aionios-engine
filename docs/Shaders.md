# Shaders

A shader is an ordinary Blood file. Blood checks its types, a program can call its functions on the CPU, and `aion.shade` translates it for the GPU. The repository holds no shader text in any other language.

| Package | Holds |
| --- | --- |
| [`shade`](../pkg/shade-vocabulary/vocabulary.blood) | The words a shader uses: vectors, matrices, textures |
| [`aion.shaders`](../pkg/shaders/scene.blood) | The engine's shaders |
| [`aion.world`](../pkg/world/shaders/light.blood) | The shaders of [the standard look](World.md) |
| [`aion.swarm`](../pkg/swarm/shaders/flock.blood) | A function that [moves the birds of a flock](Player.md#models-that-the-chip-moves) |
| [`aion.shade`](../pkg/shade/shaders.blood) | The translator and the `Shaders` service |
| [`aion.bake`](../pkg/bake/files.blood) | Reads shader folders, and the tool that prints or packs translated shaders |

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

A `pub fn` whose name ends in `_vertex`, `_fragment` or `_kernel` is an entry point. Its parameters say what it reads. A `_fragment` function returns the colour of the pixel. One for a pass that keeps only depths, such as a shadow map, returns nothing. One for [glass](Look.md#glass) returns a struct of two `simd<f32, 4>`: the light to add, and what the colour behind is multiplied by. The alpha of the first is one minus the brightness of the second. A browser without `dual-source-blending` uses the first alone.

| Parameter | Meaning |
| --- | --- |
| `vertex_index: u32`, `instance_index: u32` | The vertex and instance number |
| `position: simd<f32, 4>` in a fragment | The pixel centre. |
| `thread`, `grid: simd<u32, 4>` in a kernel | The thread and grid size in the first two lanes |
| A struct with `@derive(Copy, shade.Varying)` | The values the vertex stage hands over. It needs a `position` field |
| A struct with `@derive(shade.Fixed)` | Vulkan specialization constants, numbered in field order |
| A struct with `@derive(shade.Kit)` | Several resources under one name, for shaders that hand many of them to helpers. Each field is a resource with its slot in the namespace of the struct. One that no function reads is left out for Vulkan and WebGPU |
| Any other struct, slice, `shade.Texture`, `shade.Relief`, `shade.Sampler` | A resource. Parameter `art` takes its slot from `pub const ART: u64` |

`@shade.Varying(centroid: true)` and `@shade.Varying(flat: true)` on a field set how it interpolates. `@shade.Varying(soft: true)` hands it over with 16 bits. Integer fields are always flat. A flat value is the one of the triangle's first corner on every system. A kernel writes through `mut plane: [u32]` and reports through `mut fault: shade.Flag`. A fragment may write through a `mut` slice as well, for WebGPU.

A `pub fn` whose name ends in `_place` is no entry point. It [says where a model is](Player.md#models-that-the-chip-moves), and the translator writes the two vertex functions around it: one for meshes with a picture and one for meshes without. They get a namespace of their own, named after the function and the count of its numbers, such as `yard.snow.fall_place.takes_2`. For Metal it also writes `yard.snow.fall_place.sifted_2` with three functions for large crowds: `seen_vertex` writes down which models are in view, [sift.blood](../pkg/shaders/sift.blood) makes a list of them, and `crowd_picked_vertex` and `plain_picked_vertex` draw the models on that list. Beside the shaders of [the standard look](World.md#models-that-the-chip-moves) it writes a second pair, `yard.snow.fall_place.world_2`, with `lit_vertex` for the picture and `cast_vertex` for the shadow maps, `yard.snow.fall_place.holed_2`, whose `cast_vertex` also hands over where the picture of [a form with holes](World.md#forms) lies, and `yard.snow.fall_place.stained_2`, whose `cast_vertex` draws glass for [the light that passes it](World.md#light-through-glass). A function that takes numbers also gets `world_2.moved_vertex`, which places the model with the numbers of this picture and with those of the last one, for [joined pictures](World.md#joined-pictures). For Metal `sifted_world_2` goes with `world_2` in the same way. An error in the function names its own file and line.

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

A `shade.Relief` is a picture of depths, such as a shadow map. `relief.lit(nearer, uv, depth)` gives the share of the four nearest texels that the depth passes, so 1 is full light. A greater depth is nearer. To read the depths themselves, bind the same picture as a `shade.Texture` and read lane 0. `texture.gather(exact, uv)` reads lane 0 of the four texels around a place at once, in the order lower left, lower right, upper right and upper left, where lower means a greater `uv`. A picture of depths needs a sampler that is [`exact`](Look.md#models-in-a-look) for it.

`shade.discard()` in a fragment function throws the pixel away, with its colour and its depth. On the CPU it does nothing.

`v.lane(0)` reads a lane and `shade.xy(v)` picks several. `shade.with_w(v, 1.0)` turns three lanes into four. A lane cannot be assigned, so build a new vector.

The host fills the same `@repr(C)` struct the shader reads. The Metal library asserts each size, and the translator refuses a uniform struct whose fields would move for Vulkan or WebGPU.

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

Each pixel pays for them too, also for `flat` ones. On an M4 Max 1,667 boxes took 54 µs, and a shader that only read their 18 flat numbers took 48. `aion.shaders.ink_metal` therefore hands over the colours and the number of a mark, and a pixel reads what it needs of the mark from the list.

`soft` leaves the texts for WebGPU and Vulkan as they are. Vulkan has 16 bits between the stages only where a device offers `storageInputOutput16`, and WebGPU has them only with the feature `shader-f16`. There only fewer fields help.

## A simple way for a slow chip

`shade.is_bare()` is true in a browser at [the picture quality Low](WebPlayer.md#the-picture-quality-low). A shader then gives a quick answer in place of an exact one.

```blood
fn fifth(x: f32) -> f32 { if shade.is_bare() { x * x * (x * x) * x } else { x.pow(5.0) } }
```

It is a constant of the pipeline, so the browser's compiler keeps one of the two ways and drops the other. macOS, Linux and the CPU always take the exact one.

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

Each such constant is a side of its own. A constant can take another one as its value: with `pub const COLD: bool = SNOWY` beside the lines above, the side `SNOWY` is cold as well, and `COLD` alone is a third side without snow.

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
- For WebGPU a loop over constant bounds is written out turn by turn, up to 8 turns with the loops inside it. A loop with a `break` of its own stays a loop. Safari 27.2 adds [a counter in memory](https://github.com/WebKit/WebKit/blob/WebKit-7625.2.8.11.9/Source/WebGPU/WGSL/Metal/MetalFunctionWriter.cpp#L3039) to every loop, and Metal then unrolls none. On an M4 Max the lit surfaces of a small scene took about 190 MB of stack for it and three times the work of the chip. So give a loop constant bounds where you can. More than 8 turns cost a first visit too much: with 16, Chromium on a Radeon RX 7900 XTX showed the first picture of a small scene after 1,010 ms instead of 570. Cut a longer loop into two, and put a `return` between them. Inside the loop, every turn would carry it.
- WebGPU and Vulkan get a function that takes a texture once for each texture that it is given. So work out before the call what is the same for all of them, and leave only the reads inside. The light reads one of seven shadow maps this way, and its text is a fifth shorter for it.
- No recursion, no shadowed local and no double underscore in a name. A local named `shade` hides the vocabulary.
- One Metal library holds every entry point of a namespace, so an entry point for one target gets its own namespace. `aion.shaders.vulkan` and `aion.shaders.ink_metal` do this.
- The translator refuses what a target cannot run, with file, line and column.
- On the CPU a derivative is zero and mip levels are ignored.

## Targets

| Target | Unit | Resources |
| --- | --- | --- |
| Metal | A namespace | The slot is the buffer, texture or sampler index. [`aion.shade.APART`](Metal.md#pictures-that-repeat) before the text keeps the triangles of a draw apart |
| WebGPU | An entry point, as WGSL | Textures in group 0 at their slots and samplers there from 32 on, uniform blocks in group 1, slices in group 2 and `mut` slices of a fragment in group 3, each at its slot. A slice is a storage buffer, which a shader reads at any place, and only a `mut` one is written. Structs in it lie as in memory, because `[f32; 3]` becomes `array<f32, 3>`. A block is bound with an offset, so one buffer holds the blocks of a whole picture |
| Vulkan | An entry point, as SPIR-V 1.6 | Textures in set 0 and uniform blocks in set 1, each at its slot. The first uniform struct of at most 128 bytes is push constants instead. Slices of structs are vertex attributes in field order. A `[simd<f32, 4>]` or `[simd<u32, 4>]` is a storage buffer in set 1 at its slot, which a shader reads at any place |

## How a build gets them

Code that draws asks the `aion.shade.Shaders` service for `text(target, name)` or `words(name)`.

- Development programs provide `aion.shade.Shaders.Source(aion.bake.read(folders)?)`, which translates the files in the checkout. A game reads `[aion.bake.fetched("aion.shaders")?, "pkg/shaders"]`. `fetched` asks Blood where the package lies. The manifest of the game grants the reader what Blood asks for with `Dep { name: "aion.bake", caps: [.Env, .Fs, .Process, .Stdio] }`.
- A release for macOS or Linux provides `aion.shade.Shaders.Packed(aion.game.native.shaders(stamp)?)`. The Metal texts or the SPIR-V lie in [a file of their own](../pkg/shade/pack.blood), which `Tree.pack` writes, with the program's name and `.shaders`. It lies beside the program, and in an app in `Contents/Resources`. So the compiler does not wait for the translator, a changed shader does not run the compiler, and the program holds no translator. The file ends in a BLAKE3 seal over the stamp and all its bytes. The stamp is the `appId` and the version of the game and the engine revision, which the build writes into the program too. So a game whose file is missing, damaged or left over from another version stops and says so. A new shader needs a new version of the game for this, or a player whose update stopped half way sees the old shader.
- A page provides `aion.web.Packed`. Its texts are [a section of the module](Wasm.md#texts-of-a-module), which `Tree.packed` writes in the same way: each function once, and for each shader the list of its parts.

The shaders of a game have most of their functions in common, so each of these files holds a function once, and for each shader the list of its parts. They are joined when a game asks for the shader. As SPIR-V the 45 shaders that a planted marble ships take 282 KB, and 469 KB if each is whole. As the 51 texts of its page they take 136 KB in the place of 293 KB. As the 15 texts of its Mac app they take 165 KB in the place of 261 KB. Two shaders share a function only when it reads the same in both. So a number behind a name counts only what has that name, and one file gives equal things in its SPIR-V modules the same id.

```sh
blood run pkg/bake -- show metal:aion.shaders.scene pkg/shaders
blood run pkg/bake -- pack "$STAMP" metal:aion.shaders.scene metal:whisker.shaders.street pkg/shaders ../game/pkg/shaders
blood run pkg/bake -- pack "$STAMP" spirv:aion.shaders.vulkan.sprite_vertex spirv:whisker.shaders.street.wall_fragment pkg/shaders ../game/pkg/shaders
```

The commands print to standard output. `STAMP` is the text that the program passes to `aion.game.native.shaders`. The kinds are `metal`, `wgsl` and `spirv`.

## Changing a shader

After a change, start a [sample](Game.md#play-a-sample) that uses the shader and look at the pixels, on every system that it draws on.
