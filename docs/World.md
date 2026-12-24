# World

[aion.world](../pkg/world/world.blood) is the standard look of a game with models. A game says which models stand where and where the camera is. It gets a sun, soft shadows, light from the sky, metal and rough materials, fog, glow, smooth edges and the right brightness for a normal and a bright display. It names no pass, no texture format, no buffer and no system.

A game that does not list `aion.world` holds none of its code and none of its shaders.

| System | Draws it |
| --- | --- |
| macOS, Linux | Yes |
| Browser | Yes, where WebGL 2 has what [a look](Look.md) needs. Elsewhere the game stops at the start and says what the browser lacks. The [thinner forms](WebPlayer.md#a-page) of far models join in a moment after the first picture. [Without a graphics chip](WebPlayer.md#a-computer-without-a-graphics-chip) the picture is smaller and [simpler](#on-a-slow-chip) |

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

## Six first programs

[A test](../pkg/world/first_tests.blood) draws all six. They share this shelf of forms:

```blood
aion.world.Stock.new([
    aion.world.floor(200.0, aion.world.Stuff { rough: 0.9 })
    aion.world.ball(aion.world.Stuff {})
    aion.world.ball(aion.world.Stuff { rough: 0.2, metal: 1.0 })
    aion.world.ball(aion.world.Stuff { glow: 12.0 })
    reed()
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

**A reed in the wind**, 1 line more. The reed is a [form with joints](#figures), and `moved` makes a matrix that moves its upper joint aside.

```blood
world.pose(REED, aion.world.at([1.5, 0.0, 0.0]), [moved(0.0), moved(wind)])
```

**A crowd that walks**, 3 lines. The people are one form with a [clip](#clips), each a little further in its walk than the one before.

```blood
for i in 0..1000 {
    world.play(PERSON, aion.world.at([(i % 40).to_f32() - 20.0, 0.0, (i / 40).to_f32() - 12.0]), WALK, t + i.to_f32() * 0.37)
}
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

Each but the last three is a field of the world. Set it once or in every picture.

| Field | Says | Without a word |
| --- | --- | --- |
| `hour` | The time of day from 0 to 24. It moves the sun and sets the colours of the sky and the brightness of the picture. At night the moon shines | 10 |
| `ground` | The colour of the ground. It lights everything from below, metal mirrors it, and it reaches the horizon where the game draws no floor | Brown earth |
| `fog` | How thick the air is. 0 is none | 1, a little haze far away |
| `glow` | How much bright things shine beyond their edge. 0 is none, and then its passes do not run | 1 |
| `lens` | The height of the view in degrees | 50 |
| `metre` | How many units of the game make a metre. Shadows, fog and the nearest distance follow it | 1 |
| `pose(form, place, joints)` | How a form with a skin is bent. Say it for each figure in every picture, in the place of `draw` | A form with a skin that is only drawn stands as it was made |
| `play(form, place, clip, seconds)` | Which of its [clips](#clips) a figure plays, and how many seconds of it are over. Say it for each figure in every picture, in the place of `draw` | The same |
| `blend(form, place, (clip, seconds), (clip, seconds), share)` | A figure between two clips. 0 is the first alone, 1 the second alone | The same |

## Forms

A `Form` is a shape with its material: `vertices`, `indices`, a `picture` from the stock and up to 16 kinds of `Stuff`. The last byte of a vertex colour says which kind the vertex has, and 255 is the first. `ball`, `block` and `floor` make the simplest shapes.

| `Stuff` | Says | Without a word |
| --- | --- | --- |
| `rough` | 0 is a mirror, 1 is chalk | 0.7 |
| `metal` | 1 for metal. Its colour then colours what it mirrors | 0 |
| `glow` | How much light it gives off, in its own colour. It lights nothing else | 0 |

Triangles are seen from the front, where their corners run counter-clockwise, and cast shadows with the same side. Set `open` on a form without an inside, such as a sail or a leaf, to show and cast with both sides.

`at` puts a model somewhere, `standing` also gives it a size, a heading and a tint, and [`aion.scene.Place.new`](Player.md#drawing-models) takes any turn.

Draw each model of a form at the same position among the models of that form in every picture. The world then knows which ones moved. In another order the picture is the same, but every shadow is cast again. The forms themselves may come in any order and take turns: the world joins all models of a form into one list, so ten thousand models that alternate between 20 forms cost what they cost form by form.

## Figures

A form with a `skin` bends. `Skin` holds the number of joints and, for each vertex, up to four of them with their shares, like the [skin of a plain model](Player.md#drawing-models). The joints of `pose` are the matrices that a plain model takes in `frame.joints`: each moves the points of the resting shape to where they are now.

```blood
form.skin = .Some(aion.world.Skin { joints: 40, influences })
```

A figure gets everything that a model gets, and its shadow fits its pose. The world measures the pose itself, so a figure that leaps far out of its resting shape is still drawn and still casts. One whose joints hold still for 60 pictures counts as standing. All figures of a form are one draw in each pass.

A joint may turn, move, mirror and grow evenly. One that grows more in one direction than in another tilts the light on its surface. Set `open` on a form that joints mirror, because its triangles then run the other way round.

A thousand figures of 5,000 triangles and 40 joints, each in its own pose, take 0.28 ms of the processor on [the Linux computer](Vulkan.md#measurement). 0.10 ms of that sends 1.9 MB of joints to the card. A thousand models of the same shape without joints take 0.04 ms there. The card draws the figures of a form nearest first, so what stands in front spares it the light behind, and the thousand take 1.16 ms there.

### Clips

A clip is a motion that the card knows from the start. Give it to the skin. `Clip.cycle` begins again when it is over, and `Clip.once` stays at its last moment. Each calls its function for 30 moments of a second when the form is made, and never again. The function returns the joints that `pose` would take. A figure names a clip by its position in the list.

```blood
form.skin = .Some(aion.world.Skin { joints: 40, influences, clips: [
    aion.world.Clip.cycle(1.1) { t => walk(t) }
    aion.world.Clip.cycle(0.7) { t => run(t) }
] })
```

```blood
world.play(PERSON, place, WALK, t)
```

The card finds the two nearest moments and blends them. So a figure that plays costs the processor about as much as a model without joints, and the card gets 48 bytes for it, however many joints it has. 1,000 of them take 0.04 ms of the processor's time and 10,000 take 0.25 ms, [measured on Linux](Vulkan.md#measurement). Take `play` for a crowd, and `pose` for a figure whose joints the game works out itself. The same form can do both in one picture.

To go from one clip to another without a jump, let the share grow for a moment after the change:

```blood
world.blend(PERSON, place, (WALK, t), (RUN, t), (t - since) / 0.3)
```

The world remembers nothing of it, so the game keeps `since`. A share below 0 counts as 0 and one above 1 as 1. A share that follows the speed of a figure makes every gait between a walk and a run. Two clips at once are the most. The blend moves each point on a straight line, so halfway between two clips that hold a limb 60 degrees apart, the limb is 13 % shorter.

A clip takes 48 bytes of the card's memory for each joint and moment. 40 joints and 2 seconds are 117 KB. All clips of a stock together may take 128 MiB.

The world finds a ball around all moments of a clip when the stock is made, and tests with it which pictures and shadow maps the figure is in. A figure that plays counts as moving, also while its seconds stand still, so it is cast in every picture. Pose a crowd that holds still.

## Shadows

Four shadow maps reach 24, 64, 170 and 400 metres from the camera. What stands still is cast into them once. A map is cast again when the camera has moved 6, 16, 43 or 100 metres, when the sun has moved, or when something that stood in it moves away. What moves is cast into three maps of its own in every picture. The first two have the same 2,048 by 2,048 cells as the first two maps above, 2.9 and 7.8 cm wide, so within 64 metres a figure keeps its shadow when it stops. The third has half as many cells to a side, 41.5 cm wide, so farther away an arm or a leg that moves casts a shadow that is too thin and too pale. A model that has stood still for 60 pictures joins the others when its map is next cast.

On [the Linux computer](Vulkan.md#measurement) the card takes 1.16 ms for 1,000 figures with a new pose in every picture, 5.9 ms for 10,000, and 0.58 ms for the harbour town while its camera walks. A second map with half as many cells to a side would save 6 MiB and no time.

A round form is made of flat sides, and where the sun grazes it these sides would shade one another. So the look-up stands a little off the surface, by an amount that follows its roundness: far off a boulder and close to an arm. A body therefore shows neither its sides nor gaps in the shadow that its own arm casts on it.

So a town that stands still costs nothing in its shadows, and a game pays for what moves. Moving the sun in every picture is the dearest thing a game can do here: once it has turned by a tenth of a degree, all four maps are cast again.

## Large scenes

The library draws a far model with fewer triangles, and the game says nothing for it. [`aion.thin`](Player.md#how-a-scene-loads) makes up to four thinner versions of each form while the game plays. The first pictures draw every triangle, and the thinner versions join in when all are ready. In every picture each model takes the thinnest one whose largest change covers less than 4 by 4 points of the screen. A long thin change, such as a gap under a roof board, counts by its area, and a part that glows counts four times, so far street lamps stay lit. A model changes to a finer version at once and to a thinner one only 10 % later, so nothing flickers at a border. A shadow map takes the thinnest version that moves no corner by more than half of one of its cells. The look-up forgives three quarters of a cell on ground that faces the sun, and a model whose thin version stood higher than that would shade its own surface.

A land of many triangles can be one form: it is cut into parts, and the camera draws only those it sees. A form of fewer than 32 triangles and a [form with a skin](#figures) stay as they are.

A model that stands wholly behind a house is not drawn. Together with the thinner versions the library finds the largest solid box inside each closed form, such as the body of a house. In every picture the eight such boxes that look largest hide whatever lies wholly behind one of them, so the picture stays the same to the last bit. A figure hides behind a wall only while its whole pose does, and it is never a wall itself. A form with an opening has no such box, and neither has a form that the camera stands in. Shadows still come from every model.

## On a slow chip

`World.show` reads [`Viewport.tier`](Look.md#rules-for-the-shaders), so a game writes nothing for it. `Full` and `Light` draw the same picture. `Bare`, for a computer without a graphics chip and for a player who chooses Low, differs in three things. In a window on macOS or Linux only the first of them happens:

- Bright things have no glow around them.
- A shadow has a hard edge, because a pixel reads its map once and not nine times.
- The light, the sky and the fog come from [short formulas](Shaders.md#a-simple-way-for-a-slow-chip). The fog and the sky stay within 0.2 % of the exact ones. Rough metal and surfaces seen from the side can look a little lighter or darker.

## What it costs

Measured on an M4 Max at 2560 by 1440 with a harbour town of 10,021 models, of which 1,000 move. In full shape its view from above has 4.9 million triangles, and the world draws 1.4 million of them. Nothing waits for the display.

| | |
| --- | --- |
| Graphics time at full clock | 0.67 ms from above and 0.55 ms in a street. In full shape it is 1.13 and 0.88 ms |
| Processor time | 0.14 to 0.15 ms |
| Pictures and shadow maps | 82 MiB (computed from their sizes). Without `glow` 4 MiB less, and 18 MiB less until something moves |
| Later first picture | 3 to 5 ms. The thinner versions of the town join in 0.45 s after it |
| Memory asked for while a game plays | None, once the thinner versions have joined in |

About a quarter of the time goes into the triangles. The 1,000 models that move cost about 10 %, and so does the glow.

## How right it is

`Surface`, `beam` and `sky` in [light.blood](../pkg/world/shaders/light.blood) are ordinary Blood functions, so [tests](../pkg/world/light_tests.blood) run them on the processor. A white ball under an even sky gives back all light it gets, within 3 %, and white metal within 6 %. The light of the sky on a matt side is within 0.03 of the sum over the whole sky. The same frame gives the same bytes twice on one computer.

Beside a path tracer, a lawn with three balls and a block has the right brightness on each of them within 2 %. The mean difference from point to point is 2 % on the lawn, 3 % on the block, 4 % on a white ball and 9 % on a gold one, which does not mirror its neighbours.

## Known limits

- No lamps, no shade in corners. A form that glows does not light its neighbours.
- Light from the sky does not know what hides the sky, so the ground under a table is too bright.
- [Movies](Capture.md) blend the places and the joints between two ticks only while both ticks show the same models. When one enters or leaves the picture, or a shadow map is cast again, the pictures up to the next tick show the first of the two.
- Metal mirrors the sky and the colour of the ground, not its neighbours.
- Where the sun only grazes a round surface, the edge of a shadow shows small steps.
