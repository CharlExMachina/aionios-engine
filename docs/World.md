# World

[aion.world](../pkg/world/world.blood) is the standard look of a game with models. A game says which models stand where and where the camera is. It gets a sun, soft shadows, light from the sky, metal and rough materials, fog, glow, smooth edges and the right brightness for a normal and a bright display. It names no pass, no texture format, no buffer and no system.

A game that does not list `aion.world` holds none of its code and none of its shaders.

| System | Draws it |
| --- | --- |
| macOS, Linux | Yes |
| Browser | Not yet. The game stops at the start and says which word of [the look](Look.md) the system lacks |

## Three steps

```blood
pub struct Art { priv stock: aion.world.Stock }
pub struct View { priv world: aion.world.World, priv tick: u64 }

fn assets(x: Self, _scene: aion.core.Scene<Rules>, show: (aion.scene.Assets) -> ()) { x.stock.show("Lawn", [], show) }
fn stage(x: Self, _scene: aion.core.Scene<Rules>, _state: State) -> View { View { world: x.stock.world(), tick: 0 } }
fn frame(mut p: Self, _stage: Art, view: aion.scene.Viewport, mut out: aion.scene.Frame) {
    a_ball_on_a_lawn(mut p.world, p.tick.to_f32() / 60.0)
    p.world.show(view, p.tick, mut out)
}
```

1. `Stock.new(forms, pictures)` holds the shapes of the game and its picture files. The game's [`stage`](Game.md) makes it once.
2. `stock.world()` gives each running view a world. It remembers where everything stood in the last picture.
3. Every picture says where the camera is with `look(eye, to)`, draws its models with `draw` or `draw_many`, and ends with `show`.

[Marble](../pkg/world-sample/sample.blood) is a whole game made this way.

## Five first programs

[A test](../pkg/world/first_tests.blood) draws all five. They share this shelf of forms:

```blood
aion.world.Stock.new([
    aion.world.floor(200.0, aion.world.Stuff { rough: 0.9 })
    aion.world.ball(aion.world.Stuff {})
    aion.world.ball(aion.world.Stuff { rough: 0.2, metal: 1.0 })
    aion.world.ball(aion.world.Stuff { glow: 12.0 })
], [])
```

**A ball on a lawn**, 3 lines. Nothing here speaks of light.

```blood
world.look([3.0, 2.0, 6.0], [0.0, 0.5, 0.0])
world.draw(LAWN, aion.world.at([0.0, 0.0, 0.0]))
world.draw(TOY, aion.world.at([0.0, 0.5, 0.0]))
```

**An evening**, 1 line more.

```blood
world.hour = 19.5
```

**Gold and a light that glows**, 3 lines more.

```blood
world.glow = 2.0
world.draw(GOLD, aion.world.standing([1.5, 0.5, 0.0], 1.0, 0.0, [255, 200, 120, 255]))
world.draw(BULB, aion.world.at([-1.5, 0.5, 0.0]))
```

**A walk in the fog**, 4 lines.

```blood
world.fog = 8.0
world.look([0.0, 2.0, 6.0 - t], [0.0, 0.5, -t])
world.draw(LAWN, aion.world.at([0.0, 0.0, 0.0]))
world.draw(TOY, aion.world.at([0.0, 0.5, -t]))
```

**Ten thousand balls that jump**, 7 lines.

```blood
world.look([0.0, 20.0, 60.0], [0.0, 0.0, 0.0])
world.draw(LAWN, aion.world.at([0.0, 0.0, 0.0]))
let balls = world.draw_many(TOY, 10000)
for i in 0..balls.len() {
    let (x, z) = ((i % 100).to_f32() - 50.0, (i / 100).to_f32() - 50.0)
    balls[i] = aion.world.at([x, 0.5 + (t + x + z).sin().abs(), z])
}
```

## Wishes

Each is a field of the world. Set it once or in every picture.

| Field | Says | Without a word |
| --- | --- | --- |
| `hour` | The time of day from 0 to 24. It moves the sun and sets the colours of the sky and the brightness of the picture. At night the moon shines | 10 |
| `ground` | The colour of the ground. It lights everything from below, metal mirrors it, and it reaches the horizon where the game draws no floor | Brown earth |
| `fog` | How thick the air is. 0 is none | 1, a little haze far away |
| `glow` | How much bright things shine beyond their edge. 0 is none, and then its passes do not run | 1 |
| `lens` | The height of the view in degrees | 50 |
| `metre` | How many units of the game make a metre. Shadows, fog and the nearest distance follow it | 1 |

## Forms

A `Form` is a shape with its material: `vertices`, `indices`, a `picture` from the stock and up to 16 kinds of `Stuff`. The last byte of a vertex colour says which kind the vertex has, and 255 is the first. `ball`, `block` and `floor` make the simplest shapes.

| `Stuff` | Says | Without a word |
| --- | --- | --- |
| `rough` | 0 is a mirror, 1 is chalk | 0.7 |
| `metal` | 1 for metal. Its colour then colours what it mirrors | 0 |
| `glow` | How much light it gives off, in its own colour. It lights nothing else | 0 |

Triangles are seen from the front, where their corners run counter-clockwise, and cast shadows with the same side. Set `open` on a form without an inside, such as a sail or a leaf, to show and cast with both sides.

`at` puts a model somewhere, `standing` also gives it a size, a heading and a tint, and [`aion.scene.Place.new`](Player.md#drawing-models) takes any turn.

Draw the forms in the same order in every picture, and each model of a form at the same position in its list. The world then knows which ones moved. In another order the picture is the same, but every shadow is cast again.

## Shadows

Four shadow maps reach 24, 64, 170 and 400 metres from the camera. What stands still is cast into them once. A map is cast again when the camera has moved 6, 16, 43 or 100 metres, when the sun has moved, or when something that stood in it moves away. What moves is cast into three smaller maps in every picture. A model that has stood still for 60 pictures joins the others when its map is next cast.

So a town that stands still costs nothing in its shadows, and a game pays for what moves. Moving the sun in every picture is the dearest thing a game can do here: once it has turned by a tenth of a degree, all four maps are cast again.

## Large scenes

The library draws a far model with fewer triangles, and the game says nothing for it. [`aion.thin`](Player.md#how-a-scene-loads) makes up to four thinner versions of each form while the game loads. In every picture each model takes the thinnest one whose largest change covers less than 4 by 4 points of the screen. A long thin change, such as a gap under a roof board, counts by its area, and a part that glows counts four times, so far street lamps stay lit. A model changes to a finer version at once and to a thinner one only 10 % later, so nothing flickers at a border. A shadow map takes the thinnest version that moves no corner by more than one of its cells.

A land of many triangles can be one form: it is cut into parts, and the camera draws only those it sees. A form of fewer than 32 triangles stays as it is.

A model that stands wholly behind a house is not drawn. While the game loads, the library finds the largest solid box inside each closed form, such as the body of a house. In every picture the eight such boxes that look largest hide whatever lies wholly behind one of them, so the picture stays the same to the last bit. A form with an opening has no such box, and neither has a form that the camera stands in. Shadows still come from every model.

## What it costs

Measured on an M4 Max at 2560 by 1440 with a harbour town of 10,021 models, of which 1,000 move, and 4.92 million triangles in view. Nothing waits for the display.

| | |
| --- | --- |
| Graphics time at full clock | 1.03 to 1.07 ms, and 0.95 ms when nothing moves |
| Processor time | 0.13 ms, and 0.16 ms on a busy computer |
| Pictures and shadow maps | 70 MiB (computed from their sizes). Without `glow` 4 MiB less, and 6 MiB less until something moves |
| Later first picture | 3 to 5 ms |
| Memory asked for after the first pictures | None |

The time goes into the triangles. The 1,000 models that move cost about 10 %, the glow 2 %, the soft edge of the shadows 2 % and the fog nothing that can be measured. So thin out models before you give up light.

## How right it is

`Surface`, `beam` and `sky` in [light.blood](../pkg/world/shaders/light.blood) are ordinary Blood functions, so [tests](../pkg/world/light_tests.blood) run them on the processor. A white ball under an even sky gives back all light it gets, within 3 %, and white metal within 6 %. The light of the sky on a matt side is within 0.03 of the sum over the whole sky. The same frame gives the same bytes twice on one computer.

Beside a path tracer, a lawn with three balls and a block has the right brightness on each of them within 2 %. The mean difference from point to point is 2 % on the lawn, 3 % on the block, 4 % on a white ball and 9 % on a gold one, which does not mirror its neighbours.

## Known limits

- No lamps, no shade in corners, no figures with joints. A form that glows does not light its neighbours.
- Light from the sky does not know what hides the sky, so the ground under a table is too bright.
- [Movies](Capture.md) show each model where it stood at a tick. They do not blend its place between two ticks as they do for [a plain crowd](Player.md#drawing-models).
- Metal mirrors the sky and the colour of the ground, not its neighbours.
- Where the sun only grazes a round surface, the edge of a shadow shows small steps.
