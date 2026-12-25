# Look

A plain scene of [aion.scene](../pkg/scene/scene.blood) has sprites, and models with one texture and one light. A game with models that wants shadows, sky light and glow takes [the standard look](World.md). A game that wants everything its own gives the scene a look: `Assets.look`. A look is data. It names the game's shaders, the pictures they draw into and the order, and it says nothing about Metal, Vulkan or WebGPU. Each renderer of the engine reads the same look.

| System | Draws a look |
| --- | --- |
| macOS and Linux, in the window, in stills and in movies | Yes |
| Browser | Yes, [with WebGPU](WebPlayer.md#what-a-browser-needs) |

[A look of the game's own](Game.md#a-look-of-the-games-own) shows how a project names its shaders and files. `System.draws` in [aion.game.build](../pkg/game-build/program.blood) says what a build translates for each system.

## What a look holds

| Field | Says |
| --- | --- |
| `sheets` | Pixels that the game makes itself: `Color` with four bytes a texel or `Cover` with one. Pictures from files stay in `Assets.textures` |
| `pictures` | What passes draw into. `Light` is a half float for each of four channels, `Height` one half float, `Color` four bytes, `Whole` a whole number of 32 bits for each of four channels. `Relief` keeps depths, for a shadow map, and `Depth` the finer depths of a pass. The size is the screen's, `Half` of it on each side, fixed, `Deep` for a [picture with layers](#pictures-with-layers), or the screen divided by the whole number that leaves at most `Rows(n)` rows. One with `smaller: 5` gets five smaller copies after its pass, each half as large as the one before, and `sample_level` reads them |
| `passes` | In order. Each draws into a picture, the `Screen` or the `Overlay`, starts from `clear`, and may be `smooth` ([several samples a pixel](Game.md#smooth-edges)) and have a `depth` test. With `reversed`, depth starts at 0 and a greater depth is nearer. A pass with `keep` does not run in a frame that draws nothing in it, and its picture stays as it was. `cover` lets such a pass draw [many small pictures](#many-small-pictures-in-one) into one. One that is [`aside`](#a-pass-beside-the-next-one) spares the others the wait. A `smooth` pass can keep the `depths` of its pixels, the first of their samples, in a `Depth` picture of the screen's size. One with `paints_every_point` [spares the card the `clear`](#a-pass-that-paints-every-point), and one with `clamps` keeps [what reaches out of a shadow map](#a-shadow-map-that-clamps) |
| `streams` | Vertex data with the cells of one vertex. A `live` stream changes while the game plays, and one that also `grows` takes more than it began with. A `poured` one carries no data, only the number of its bytes |
| `nets` | Triangle indices |
| `tiers` | `true` when the game reads [`Viewport.tier`](#rules-for-the-shaders), so that [the player can choose it](Present.md#picture-quality). `false` unless the look says so |
| `traced` | Other pictures, passes and paints, and more streams, for [a player that hands lists to a shader](#lists-that-a-shader-searches) |
| `joined` | Other pictures, passes and paints, for [a player who joins pictures](#a-picture-with-a-past) |
| `paints` | One way to draw: its pass, the shader file with a vertex and a fragment function, the streams, blocks of numbers and pictures these read, and whether it tests depth, blends and hides back faces. A paint with a `body` draws the models of the scene. `fill` [cuts holes](#holes) and [draws glass](#glass). `display` lets the paint of the `Screen` [write the display](#the-pass-that-writes-the-display) |

A paint names a [shader](Shaders.md) by its namespace. Its `vertex` function may come from another file, and then it is written with its namespace, such as `aion.world.light.lit_vertex`. A paint names each slot by the constant of the shader file. Blocks and pictures carry the name of the shader's parameter too, so [a mistake](#when-a-look-does-not-fit) is named by it. List the lanes in the order of the parameters, which is the attribute order of Vulkan.

`meanwhile` names another paint that can draw the same things until this one is ready. Such a paint is made when a frame first names it: at once for the first picture, later beside the frames. The late paints of one pass change over together. Both have the same pass, body, streams, `fill` and tests, and the blocks of the other come first in this one.

`uses` has a bit for each [part of the shader that a picture can leave out](Shaders.md#parts-that-a-picture-leaves-out). A frame sets `Frame.uses` before it draws. The first picture, a still and a movie have the paint for exactly these parts at once. When the parts change while a game plays, the whole paint draws the next pictures, and the exact one is made beside them and takes over. Each paint keeps the exact paints of four such sets. A fifth takes the place of the one that has gone undrawn for the longest time, and of none that was drawn in the last four pictures. Until a place is free, the whole paint draws.

`Look.outline` checks all of it once when the scene opens and names the first part that is wrong, such as `Invalid paint 3 in the look`. A paint may read a picture only after a pass has drawn it. A `Fixed` or `Deep` picture may also be read before its pass, and then holds what the last frame left there.

A picture takes memory from the first frame that draws into it. So an effect whose passes keep, and that never draws, costs nothing. The `depths` of a pass are kept only in a frame that draws a paint which reads them.

### When a look does not fit

A paint has to hand over what its shader functions read. The types of Blood do not hold the two together, and a mistake can draw well on one system and end the start of the game on the others. So `aionios build` compares every paint of every scene with its shaders for macOS, Linux and the browser, whichever of them it builds on. When something differs, the last package stays as it was and the build says where:

```text
aionios: the game would stop or draw wrongly.
The harbour. Paint 4 of the look. Slot 6. `yard.shaders.flag.flag_vertex` at pkg/shaders/flag.blood:61 reads `weights` as a list of simd<f32, 4>. The paint hands it stream 5 with [f32; 4]. A list holds only the joints, the actors and the clips of a body. A shader takes a stream as a slice of what one vertex has, such as `[[f32; 4]]`.
```

[The comparison](../pkg/game-look/fit.blood) looks at the kind, the slot, the name and the size of all that a function reads, at the order of the streams, and at the values that the vertex function gives to the fragment function. A shader has to read every stream of its paint and may leave out the rest. A pass that keeps its `depths` where it cannot is named with the rule it breaks. So is a scene whose [mover](Player.md#models-that-the-chip-moves) no shader file has, and a mesh of a scene without a look that [lacks the word `open`](Player.md#hidden-back-faces). Paints count from 0. It opens each scene as a game does, with the files of the look, but without a window or a graphics card. `aionios run` leaves it out.

## Models in a look

A paint with a `body` draws meshes of `Assets.meshes`, each many times. `points` is the slot where its vertex function finds the vertices of the mesh as `[Point]`, and `places` the slot of the models as `[Place]`. The function takes both by `vertex_index` and `instance_index`, the points first, because Vulkan numbers its inputs in the order of the parameters. `From.Mesh` binds the texture of the mesh that is drawn, or a white one. `From.Worn(0)`, `From.Worn(1)` and `From.Worn(2)` bind its other pictures, `Mesh.worn`, in the same way, and only a paint that names one has a place for it. A mesh with `open` shows its back faces also where the paint hides them.

```blood
let near = out.pick(birds.len()) { mut room => nearest(birds, mut room) }
out.draw(BIRDS, [air], .Many { mesh: BIRD, places: near })
```

`pick(most, choose)` lends room for `most` places. `choose` fills the first ones and returns a `Pick` with the `count` it took. `Pick.stamp(number)` marks which ones these are. A movie blends the places of two ticks only when the marks are equal, so a list that may hold other models in the next frame needs them. Several draws may use the same places.

The marks do not tell the order. A list that is sorted anew in each frame, for example from near to far, gives its models names:

```blood
out.name(near, names)
```

`names` holds a number for each place, and a model keeps its number from tick to tick. A movie then finds the place of a model in the next tick by its name. Without names it takes the place at the same position of the list.

A `body` without `places` is for models that [the chip moves](Player.md#models-that-the-chip-moves). The vertex function works out the place of each one from `instance_index` and the numbers of a block:

```blood
let numbers = out.block([[t, wind, 0.0, 0.0]])
out.draw(SNOW, [numbers], .Moved { mesh: FLAKE, count: 100_000 })
```

A movie blends the numbers while both ticks draw the same ones in the same order. Rows that hold bits and not amounts, such as the marks that say which lamps reach a part of the picture, must not be blended. Push their `Span` of `out.rows` to `out.bits`, and a picture between two ticks gets every bit that is set in one of them.

A paint whose body also has `bends` draws the meshes with a skin, each instance bent by its own joints. `influences` is the slot of the skin of the mesh as `[Influence]`, by `vertex_index`, and `bones` the slot of all joints of the frame as `[simd<f32, 4>]`, three rows for each. The `places` are then `[Figure]`: a place, and the number of its first joint. The function takes `points`, `places` and `influences` in this order.

```blood
let first = out.bones.len().to_u32()
for joint in joints { out.bones.push(aion.scene.Bone { rows: rows(joint) }) }
let dancers = out.pick_figures(1) { mut room =>
    room[0] = aion.scene.Figure { place, bones: first }
    aion.scene.Pick { count: 1 }
}
out.draw(DANCE, [air], .Bent { mesh: DANCER, figures: dancers })
```

A movie finds each figure of a tick in the next one by its joints, so the ticks may draw their figures in different orders. Figures that share their joints keep their order, or the movie shows the tick as it is.

`Bends.Played` is for figures whose motion the card knows already. The look carries it in `clips`. A `Clip` is the number of its joints and its bones, joint by joint, with all moments of a joint side by side. The paint names three slots:

- `clips` holds all clips as `[simd<f32, 4>]`. First comes one row for each clip, which says where its bones begin, how many steps lie between its first and its last moment, and how many rows a joint takes. The bones follow, three rows for each.
- `actors` holds the figures of the frame as `[simd<u32, 4>]`, three rows for each `Actor`: its place, two clips, how far it is through the moments of each from 0 to 1, and the share of the second.
- `places` holds the numbers of the actors that this draw shows, as `[u32]`. The function takes `points`, `places` and `influences` in this order.

```blood
out.actors.push(aion.scene.Actor { place, clips: [WALK, RUN], phases: [0.25, 0.4], share: 0.5 })
let chosen = out.choose(out.actors.len()) { mut room => nearest(mut room) }
out.draw(CROWD, [air], .Played { mesh: DANCER, chosen })
```

An actor is written once, however many draws show it. A movie blends actors by their position in the list, so `choose` needs no mark.

A pass into a `Relief` is `reversed`, has a `depth` test and is not `smooth`. Its paints leave `fragment` empty, because they draw only depths. One that names a fragment function does so to throw pixels away, and a chip from Apple then takes longer for that draw. A paint reads a relief with a sampler that `compares`, which its shader takes as a [`shade.Relief`](Shaders.md), or with one that is `exact`, which hands over the depths themselves as a `shade.Texture`. [The standard look](World.md) is made of these words.

macOS, Linux and the browser draw them. In a browser, [the range of depths](WebPlayer.md#depth) decides how near two surfaces may lie to each other far away.

### Holes

A mesh with `holes` has its outline in the alpha of its texture. Two paints with the same vertex function draw it:

| `fill` | Draws |
| --- | --- |
| `Whole` | As usual |
| `Cut` | Only depths. The alpha that the fragment function returns is the share of the pixel that is covered, and so many of its samples take the depth |
| `Within` | Only where the depth is the one that `Cut` left, and leaves that depth alone |

```blood
out.draw(CUT, [air], .Many { mesh: FERN, places })
out.draw(FILL, [air, lamps], .Many { mesh: FERN, places })
```

- Draw everything solid first, then all cuts, then all fills. No pixel is then lit twice, however many leaves lie behind one another.
- `Viewport.samples` says how many samples a pixel has. With one, `Cut` keeps every pixel, so its function throws the holes away with [`shade.discard`](Shaders.md#types-and-words). It does the same in a pass into a `Relief`.
- The engine translates the shaders of a look with `Cut` or `Within` so that the same corners get the same depth in both paints.
- Where the texture of such a mesh is see-through, the engine gives it the colour of the texels beside it. A leaf cut out of a black picture has no black edge.

### Glass

Two more values of `fill` draw what one can look through. The fragment function of such a paint returns [two colours](Shaders.md#entry-points): the light that the glass adds, and the share of the light behind it that it lets through.

| `fill` | Draws |
| --- | --- |
| `Far` | The sides that look away from the eye, whatever the mesh says about `open` |
| `Near` | The sides that look at the eye |

Both test the depth and leave it alone, and both leave the alpha of the picture alone. Draw them after everything solid and after the sky, from far to near. Panes that do not cover one another on the screen can share a draw. A bottle takes both, first `Far` and then `Near`, so that its back wall is seen through its front wall. A solid block of glass takes `Near` alone.

Where the graphics system cannot blend two colours at once, the renderer takes the first one and its alpha, which is the share of the light behind that is lost. The glass is then as clear or dark as it should be, but grey, and the report for `ColoredGlass` says so.

### The light behind glass

`Stain` is the `fill` for a picture that says what colour light has once it passed some glass. Such a paint draws into a picture of the format `Light` without depths. The first three lanes that its fragment function returns multiply what is there, so the order of the panes does not matter. Of the fourth lane the greater one stays, which keeps the place of the glass nearest to the light. Clear the picture to `[1.0, 1.0, 1.0, -1.0]`.

## Pouring a large stream

A stream that the game computes, such as the walls of a city, would take memory twice: once in the game and once in the graphics. In a browser the page keeps the memory of the first copy until it closes, because the memory of a Wasm module only grows. So a stream may say `poured: bytes` and leave `data` empty. The game then writes it in pieces:

```blood
fn pour(x: Self, scene: aion.core.Scene<Game>, stream: u32, take: ([[f32; 4]]) -> ()) {
    for wall in x.walls { take(wall.rows()) }
}
```

`aion.player.Stage.pour` is called once for each poured stream, after `assets`. The pieces are rows of four numbers and come in the order of the stream. A browser copies each one into the graphics at once, and a page whose pieces are more or fewer bytes than announced stops and names the stream. macOS and Linux fill one buffer for the whole look, so there `aion.player.whole` gathers the pieces first. The seal of the art is the same either way. A poured stream cannot be `live`.

## What a frame says

```blood
let lamp = out.block([haze, glow])
out.draw(FLOOR, [lamp], .Net { net: 0, first: 0, count: 6 })
out.draw(FINISH, [], .Loose { first: 0, count: 3 })
```

- `block(rows)` puts rows of four numbers into the frame and returns where they begin. `draw` gives a paint one such place for each of its blocks.
- `draw` adds triangles of a net, or the vertices in order. Draws come in the order of the passes.
- `feed(stream, first)` replaces vertices of a live stream with the numbers pushed to `out.words`. A stream that `grows` takes a feed of any length from its start on.
- `reshape(mesh, start)` replaces corners of a mesh from `start` on with the ones pushed to `out.vertices`. The mesh has `live` set, and only a look can draw such a mesh.
- `repaint(sheet)` replaces a whole sheet with the bytes pushed to `out.texels`. It makes a new texture, so call it when the pixels change and not in every frame.

A frame with `full` set stands alone: it feeds every live stream, sends all corners of every live mesh and repaints every sheet that differs from the one in the look. A window asks for one after a loss, and each still or movie begins with one. Every frame is checked against the look before the GPU sees it. A frame that only draws, feeds and fills blocks allocates nothing.

A scene with a look draws its models through its paints. It has no plain models, no plain crowds and no sprites, and a frame that has some is refused.

## What fits everywhere

A look has to stay within what every graphics card and every browser with WebGPU promises. A larger one opens on no system, so a look that works on one works on all.

| Part | Most |
| --- | --- |
| A side of a sheet or a fixed picture | 4,096 texels |
| Different picture slots in all paints | 16 |
| Different block slots in all paints | 8 |
| Different list slots in all paints | 8 |
| One block | 1,024 rows of four numbers, which are 16 KiB |
| Cells of all streams in one paint | 16 |

The first block of a shader, up to 8 rows, is the cheapest to change between draws. Put what differs from object to object there.

## The pass that writes the display

The last full-screen pass of a look can write the picture that the window shows. No further pass then copies the light of the `Screen`, lays the overlay over it and applies the tone curve. On macOS and in the browser that light also needs no picture of its own, which saves 8 bytes a pixel. On Linux its picture lies in [the memory of the four samples](Vulkan.md#ownership) and takes none. With [FXAA](Game.md#smooth-edges) the same pass writes the picture that FXAA reads: the codes of the screen without the overlay, and their brightness in the fourth lane. `aion.shaders.present.shown` knows what the picture is for, so a look needs no word about it.

```blood
aion.scene.Paint {
    pass: FINISH
    shaders: "my.game.lantern"
    vertex: "sheet_vertex"
    fragment: "finish_fragment"
    display: .Some(aion.scene.Display { overlay: .Some(OVERLAY), signal: SIGNAL })
}
```

`display` names two slots of the fragment function. Its parameters there are called `overlay`, a picture, and `signal`, an `aion.shaders.present.Signal`. The engine fills both. The function ends with `shown`, which knows every kind of display:

```blood
aion.shaders.present.shown(light, overlay.read(shade.to_uvec2(v.uv * overlay.size())), signal)
```

- The pass is the only one of the `Screen`. All its paints have `display`, and a frame draws one of them. They have no streams, depth, smooth edges, blending or hidden back faces.
- A look without an `Overlay` leaves `overlay` out and gives `shown` four zeros in its place.
- The renderer draws it after all other passes, wherever it stands in the list, because it reads the finished overlay.
- A still and a movie need the light itself. There `signal` says so and `shown` returns the light as it is. On macOS and in the browser the engine makes the picture for it on first use.

## A pass that keeps its picture

A pass with `keep` costs nothing in a frame that draws nothing in it. The game knows best when its picture is still right, so it draws the pass when one of its inputs changed and leaves it out otherwise.

- Draw all of the pass, not only the part that changed. It starts from `clear`.
- To empty the picture, draw nothing in it: `.Loose { first: 0, count: 0 }`.
- Draw it when `Viewport.full` is set.
- The `Overlay` and a picture that takes its size from the screen are empty after a new size, so draw them when `Viewport.width` or `Viewport.height` changed too.
- The time of a pass is listed only for frames that drew it.

### Many small pictures in one

A pass with `keep` into a picture of a fixed size can hold a small picture for each of many things, such as a shadow map for each of many lights in a `Relief`. It has no `smooth` edges. `cover` says so, and then every draw names its part of the picture:

```blood
let tile = aion.scene.Tile { x: 512, y: 0, width: 256, height: 256 }
out.draw_in(tile, WIPE, [], .Loose { first: 0, count: 3 })
out.draw_in(tile, CASTER, [light], .Many { mesh: FERN, places })
```

| `cover` | The picture before the first draw |
| --- | --- |
| `Whole` | Clear. The draws have no tile. This is what a pass does without a word |
| `Tiles` | Clear, so a frame draws all the tiles that it reads |
| `Kept` | As the last frame left it, so a frame draws only the tiles that changed |

The clip space of a draw is its tile, and nothing is drawn outside of it. In a pass that is `Kept`, first empty the tile. In a `Relief` a paint whose `fill` is `Wipe` does that and writes its own depth over whatever is there. In a picture of colours any paint without `blend` does. A `Kept` picture has lost all its tiles when `Viewport.full` is set.

## A pass beside the next one

On macOS every pass waits until the ones before it are done, because it may read what they drew. A pass whose picture nobody reads in the same frame can say `aside: true`. The passes after it then start at once, and the card works on both. A few long rays do not hold back a whole picture that way.

- It draws into a picture, without `depth` and without `smooth`.
- `Look.outline` refuses a paint that reads its picture later in the same frame. Read it in the next frame, in an earlier pass.
- On Linux and in the browser it is an ordinary pass.

## Pictures with layers

A `Deep` picture has a width, a height and a depth. A shader takes one as a `shade.Volume`, which it can sample between eight texels, or as `shade.Cells` when its format is `Whole`. No pass draws into the layers one by one. A pass paints a flat picture, and a paint with `pours` then copies boxes of it into the layers:

```blood
aion.scene.Paint { pass: KEEP, shaders: "", vertex: "", fragment: "", pours: .Some(FRESH) }
```

`.Poured { row, count, depth }` pours `count` boxes. For each box `Frame.rows` holds two rows from `row` on: the place and size in the flat picture, then the place in the deep one and how many layers there are. The flat picture has one box of layers after the other, from left to right. The pass of the paint has `keep` and says `cover: .Kept`, so each box stays until another one is poured over it.

## A pass that paints every point

`paints_every_point: true` says that a pass leaves no point of its picture out. A sky behind everything does that, and so does one sheet over the whole picture. What `clear` puts there is then never seen, and the card need not write it. Linux makes use of it. On macOS and in the browser the pass starts from `clear` all the same.

- It has to hold in every frame that draws in the pass, with every setting of the game. A point that is left out shows whatever lay in the memory.
- It says nothing about depth, which starts afresh in any case.
- A frame that draws nothing in the pass still starts from `clear`. So keep the `clear` right.
- A pass that a game sometimes [empties](#a-pass-that-keeps-its-picture) does not paint every point then, so it goes without the word.

[aion.world](World.md) says it for its scene, whose sky covers what no model does, and for every pass that is one sheet. With four samples at 3840 by 2160 a Radeon RX 7900 XTX draws its harbour town in 1.46 ms, and in 1.55 ms without the word. Without samples it also makes up for [a picture that stays uncompressed](Vulkan.md#looks).

## A shadow map that clamps

`clamps: true` on a pass into a `Relief` is for light that comes from one direction, like that of the sun. What lies nearer to the light than depth 1 is then drawn at depth 1 and still casts its shadow. Without the word the card cuts it off. A shader that limits the depth of each corner is no way around that: the two triangles of a floor 300 metres wide have all their corners outside a map of 48 metres, so the limited corners put its middle at a wrong depth.

A map that a lamp casts around itself goes without the word. What lies between the lamp and the first depth of its map, such as its own glass, would otherwise cast over everything.

A browser without `depth-clip-control` limits the corners all the same and says so as [`WideCasters`](World.md#shadows).

## A picture with a past

[TAA](Game.md#taa) joins the picture of a frame with the ones before it. A look offers it with `joined`, a `Route` of `pictures`, `passes` and `paints` that takes the place of the look's own while the player joins pictures. The rest of the look stays: its sheets, streams, nets and clips.

- A picture with `past: true` is two pictures that take turns. A pass draws into one, and a paint reads the other, which the frame before drew, as `.Past(picture)`. `.Picture(picture)` is the one of this frame, once its pass is done. It has no smaller copies and holds no depths, and its pass does not `keep`.
- Both are empty at the start and after a new size. Keep a count in the fourth lane: 0 says that nothing was joined yet.
- `Viewport.joins` tells the scene that this route is drawn, so its frame names the paints of the route.
- `Viewport.making` is true while a paint is [made beside the frames](#what-a-look-holds). The picture then changes when the paint is ready, though nothing in the scene does. So count many pictures of a view that stands only while it is false.
- The paints of both have the same number where they are the same, so one frame function can serve both.
- Stills, movies and [every other picture that is not drawn for a player](Capture.md) take the look's own passes.

[The standard look](World.md#joined-pictures) is the example.

## Lists that a shader searches

A vertex function reads a stream one vertex after the other. A `List` hands the whole of it to both functions of a paint, which then read it at any place. That is how a shader walks [the trees of a scene](Rays.md):

```blood
lists: [aion.scene.List { name: "nodes", slot: my.game.mirror.NODES, stream: NODES }]
```

- The stream has one cell, `F32x4` or `U32x4`, and is not poured. The shader takes it as `[simd<f32, 4>]` or `[simd<u32, 4>]`.
- `traced` holds two routes, `plain` and `joined`, which take the place of the look's own and of [the one for joined pictures](#a-picture-with-a-past). Its `streams` follow those of the look. `Viewport.traces` tells the scene that such a route is drawn.
- The player on macOS draws it. The players on Linux and in the browser take the other routes, and refuse a look whose own paints have lists.

A paint without a `body` can bind the picture of a mesh too. `.Dyed { mesh, count }` draws `count` corners with the picture of that mesh in `From.Mesh`. So a look can gather the pictures of its models in one picture of its own.

## Colours, light and numbers

The `reads` of an `Art` says what its picture holds and what the shader gets. The files of a game hold sRGB bytes, and those are no measure of light: 128 is a fifth of the light of 255.

| `reads` | The picture | The shader gets | Smaller copies |
| --- | --- | --- | --- |
| `.Colors`, the default | sRGB colours | the bytes as they are | the mean light |
| `.Light` | sRGB colours | light, mixed as light between texels and between copies | the mean light |
| `.Numbers` | height, roughness, metal, directions, noise | the numbers as they are | the mean of the numbers |

Say `.Light` for a surface that is lit, and do not call `linear_light` on it again. The card does that work when it reads, so the shader gets shorter and fine detail keeps its brightness from every distance. Say `.Numbers` for a picture that holds no colours. Alpha is a number in all three. A picture that several paints read holds numbers only when each of them says so. A sheet of one lane holds numbers and is never `.Light`. The word means nothing for a picture that a pass has drawn.

## Rules for the shaders

- The `Screen` is linear light where 1.0 is reference white, as in a plain scene. `Viewport.hdr` says whether the display can show more.
- `Viewport.tier` says how many effects the graphics can take: `Full`, `Light` or `Bare`. It is `Full` in a window and [can be less in a page](WebPlayer.md#fewer-effects-on-a-slow-chip), unless [the player chooses](Present.md#picture-quality). The first frame with a new `tier` has `Viewport.full` set.
- `Viewport.near_first` says that the chip saves work when near things are drawn first. It is `true` in a window on Linux and in a page on any chip that does not call itself one from Apple, and `false` on macOS and in films, stills and captures. [The standard look](World.md#what-it-costs) follows it. A look of your own can follow it too.
- The `Overlay` holds premultiplied sRGB bytes of the screen's size. It is laid over the finished picture and stays at reference white on a bright display.
- Every picture has its first row at the top.
- A picture without a sampler in the paint is only read with `read`, never sampled.
- `.Loose` with a `first` other than 0 is for paints that read streams. `vertex_index` counts from `first` in WebGPU and Vulkan and from 0 in Metal, so a vertex function that computes with it needs `first` to be 0.
- Read a picture with `sample` before a branch that depends on the pixel, not inside it. A graphics card finds the right mip level from the neighbouring pixels, and where only some of them take the branch the level is undefined: one card draws what you meant and another draws dots. `sample_level` and `read` work anywhere.
- `Viewport.center` and `Viewport.zoom` crop the picture for a [directed camera](Capture.md). A plain scene is cropped by the player. A look has its own projection, so the game applies them there: a point of the screen from -1 to 1 becomes `(point - center) * zoom`.

A movie may show a moment between two ticks. The player blends the numbers in blocks and in live streams, except bytes and the streams of the overlay, and the corners of live meshes. It blends the [models of a look](#models-in-a-look), with their joints, while both ticks draw the same ones.

## Words of the game's own

[The interface](Player.md#the-interface) draws words and buttons over any look. [A game without it](Player.md#a-game-without-the-interface) draws its words in the overlay. `Viewport` says what it has to show:

| Field | Says |
| --- | --- |
| `words` | False when a still or movie wants no words |
| `least` | The smallest scale at which [the interface](Ui.md#how-it-looks) can still be read and touched, in pixels for each of its units. It is 0 in a window |
| `halt` | Why play stands still: `Paused`, `Interrupted` or `Help` |
| `gated` | A controller has to come to rest before it counts |
| `audible` | How the switch for sound stands. It is `None` when the game has [no sound](Audio.md), and then there is no such switch to show. A still or movie shows it on |
| `hdr` | How the switch for bright display stands |
| `quits` | The game can end here, as in a window |
| `notice` | What just changed: `SoundOn`, `SoundOff`, `NoSound`, `Quality` with [the step the player chose](Present.md#picture-quality), `Edges` with [the way to smooth edges](Present.md#antialiasing), or `NoEdges` with a way that the computer refused. It lasts 2.1 seconds of play, or until play pauses or goes on. `text()` gives the words |

[`aion.font.Pen`](../pkg/font/pen.blood) writes the letters of the engine into a picture, the same on every system.

