# World

[aion.world](../pkg/world/world.blood) is the standard look of a game with models. A game says which models stand where and where the camera is. It gets a sun, soft shadows, light from the sky, shade in corners, metal and rough materials, fog, glow, smooth edges and the right brightness for a normal and a bright display. It names no pass, no texture format, no buffer and no system.

A game that does not list `aion.world` holds none of its code and none of its shaders.

| System | Draws it |
| --- | --- |
| macOS, Linux | Yes |
| Browser | Yes, [with WebGPU](WebPlayer.md#what-a-browser-needs). The [thinner forms](WebPlayer.md#a-page) of far models are made beside the page. At the picture quality Low the picture is smaller and [simpler](#on-a-slow-chip) |

## Three steps

```blood
pub struct Art { priv stock: aion.world.Stock }
pub struct View { priv world: aion.world.World, priv tick: u64 }

fn assets(x: Self, _scene: aion.core.Scene<Rules>, show: (aion.scene.Assets) -> ()) { x.stock.show(show) }
fn stage(x: Self, _scene: aion.core.Scene<Rules>, _state: State) -> View { View { world: x.stock.world(), tick: 0 } }
fn frame(mut p: Self, _stage: Art, view: aion.scene.Viewport, mut out: aion.scene.Frame) {
    a_ball_on_a_lawn(mut p.world, p.tick.to_f32() / 60.0)
    p.world.show(view, p.tick, mut out)
}
```

1. `Stock.new(forms, pictures)` holds the shapes of the game and its [pictures](#pictures). The game's [`stage`](Game.md) makes it once. `stock.open` adds [a model from a `.glb` file](Models.md).
2. `stock.world()` gives each running view a world. It remembers where everything stood in the last picture.
3. Every picture says where the camera is with `look(eye, to)`, draws its models with `draw` or `draw_many`, and ends with `show`.

One more line in the stage makes the game take less memory:

```blood
fn free_memory(mut x: Self) { x.stock.free_memory() }
```

The graphics card holds its own copy of every shape and picture. Without the line the game keeps a second one that it hardly ever needs. With it that copy goes [once the first picture is on the screen](Player.md#what-a-game-provides). In a scene with 10 MB of shapes the game then takes 69 MiB instead of 77, and every picture comes as fast as before. For the game itself nothing changes: `stock.world()` works as before, and a stock takes no new forms after `Stock.new` with or without the line.

A [large scene](#large-scenes) can use it as well. The world measures every form before the shapes go, and those measures are all it asks for when it decides what a picture can leave out. The thinner versions and the parts of a large form are cut from a copy that the window makes when it loads the art and drops when they are done, so they join in later as before.

The price comes when the card needs the shapes once more, for another scene, for other [edges](Game.md#smooth-edges) or after it was lost. The game's `stage` then runs again, so it must be able to run more than once. In that scene the change to another one takes 18 ms instead of 9, and from then on the game takes 5 MiB less and not 8. Leave the line out in a game that changes scenes in the middle of play. All these numbers are from Linux. On macOS the game can use the freed memory again, but the system keeps counting it, so the game looks as large as before. In a browser the line does nothing.

[Marble](../pkg/world-sample/sample.blood) is a whole game made this way.

## Six first programs

All six share this shelf of forms:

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

**Gold and a lamp**, 4 lines more. The ball with `glow` is the bulb you see, and `lamp` is the light that falls on everything around it.

```blood
world.style.glow = 2.0
world.draw(GOLD, aion.world.standing([1.5, 0.5, 0.0], 1.0, 0.0, [255, 200, 120, 255]))
world.draw(BULB, aion.world.standing([-1.5, 0.5, 0.0], 0.4, 0.0, [255, 190, 110, 255]))
world.lamp([-1.5, 0.5, 0.0], [255, 190, 110, 255], 6.0)
```

**A lamp behind a wall**, 1 line more, where the game makes its stock. Every lamp then [casts shadows](#shadows-of-lamps), and the bulb itself blocks none of its light.

```blood
stock.lamp_shadows = true
```

**A church window**, 1 line more in the same place. The light of the sun and of every lamp then [takes the colour of the glass](#light-through-glass) that it passes.

```blood
stock.tinted_light = true
```

**A walk in the fog**, 4 lines.

```blood
world.style.fog = 8.0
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

Each is a field of the world, but for the calls at the end. Set a field once or in every picture.

| Wish | Says | Without a word |
| --- | --- | --- |
| `hour` | The time of day from 0 to 24. It moves the sun and sets the colours of the sky and the brightness of the picture. At night the moon shines | 10 |
| `sun` | Where the sun stands: a direction from the scene toward it, of any length, such as `[1.0, 2.0, 0.5]`. The hour still sets its colour, the sky and the brightness. At night the moon stands there | Where the hour puts it |
| `ground` | The colour of the ground. It lights everything from below, metal mirrors it, and it reaches the horizon where the game draws no floor | Brown earth |
| `lens` | The height of the view in degrees | 50 |
| `metre` | How many units of the game make a metre. Shadows, fog and the nearest distance follow it | 1 |
| `move_many(form, count, numbers, ball)` | [Models that the graphics chip moves](#models-that-the-chip-moves), such as grass and snow. Say it in every picture, like `draw` | None |
| `lamp(at, color, reach)` | A lamp: its place, its colour and how far its light goes. Say it in every picture, like `draw`. The nearest 128 in view shine, and [fewer on a slow chip](#on-a-slow-chip). They [cast shadows](#shadows-of-lamps) when the stock says so | No lamp |
| `anchor(at, size)` | Where something touches the ground, such as a paw, and how wide it is. The ground gets darker there, on every chip and with `contact` off too. Say it in every picture, like `draw`. The 8 nearest to the eye count | None |
| `pose(form, place, joints)` | How a form with a skin is bent. Say it for each figure in every picture, in the place of `draw` | A form with a skin that is only drawn stands as it was made |
| `play(form, place, clip, seconds)` | Which of its [clips](#clips) a figure plays, and how many seconds of it are over. Say it for each figure in every picture, in the place of `draw` | The same |
| `blend(form, place, (clip, seconds), (clip, seconds), share)` | A figure between two clips. 0 is the first alone, 1 the second alone | The same |

## Clear sky

At noon a level patch of ground in sun gets about 7.1 times as much light as one in open shade. Near sunset the light spreads along the horizon. The sky overhead stays blue as the sun sets. Once the sun is 4 degrees below the horizon the sky fades into moonlight, reaching it at about 7 degrees.

A surface shader can call [aion.world.light.sky](../pkg/world/shaders/light.blood) with the air, a unit direction and a blur. Use 0 for the view in a mirror and 1 for the light on a matt surface with that normal. The sun disc and the direct beam are separate. The ground colour supplies the light from below.

[Seven rows](../pkg/world/day.blood) follow the sine of the sun's height. Direct and diffuse light follow [Jones and Condit, Table IV](https://doi.org/10.1364/JOSA.38.000123), with [CIE clear sky type 12](https://publications.ibpsa.org/proceedings/bs/2019/papers/BS2019_210626.pdf#page=7) for a wall facing away from the sun. The sun's colour follows [Hošek and Wilkie](https://cgg.mff.cuni.cz/projects/SkylightModelling/). The view of the sky fits the [Prague model](https://cgg.mff.cuni.cz/publications/skymodel-2021/) at 59.4 km visibility over ground that reflects 20 percent. The diffuse light at dusk follows [field spectra](https://doi.org/10.1038/srep26756). The sharp view and the light on a matt surface have independent fits.

## Style

How the picture looks is one plain value, `world.style`. It says nothing about what happens in the game. Set a part of it, or give the whole value a name and hand it over:

```blood
world.style.fog = 8.0
world.style = aion.world.Style { vivid: 1.4, contrast: 1.2 }
```

Colours are `[u8; 4]`, as in a picture. The last number is the opacity: how much of the colour counts. At 0 the hour of the day decides alone, at 255 your colour stands at every hour, and only its brightness still follows the day.

| The light | Says | Without a word |
| --- | --- | --- |
| `sunlight` | The colour of a white wall in the sun | Opacity 0 |
| `shade` | The colour of a white wall in the shade. It and `sunlight` each count by their own opacity | Opacity 0 |
| `edge` | The colour of a white wall where light turns to shade | Opacity 0 |
| `steps` | In how many steps light turns to shade, 1 to 8. It shows once `soft` is below 1 | 1 |
| `soft` | How soft each step is. 0 is a cut, 1 has no steps | 1 |
| `wrap` | How far the light reaches around a round thing, 0 to 0.6 | 0 |
| `lift` | How much light even black paint gives back in the shade, 0 to 0.3. Metal keeps its own | 0 |
| `rim` | A light edge on things that the sun reaches | 0 |

| The air | Says | Without a word |
| --- | --- | --- |
| `fog` | How thick the air is. At 1 half of a thing is gone at 580 m, at 10 at 58 m. 0 is none | 1 |
| `fog_from` | How far you see before the air begins, in metres | 0 |
| `fog_low`, `fog_high` | The colour of the air near the ground and high up. The sky behind it takes the high colour at the horizon | Opacity 0 |
| `fog_rise` | The height where the air has its high colour, in metres | 20 |
| `beams` | How much the light of [lamps](#wishes) shows in the air, 0 to 4. Thicker air shows more of it, and at `fog: 0` there is nothing to see. A house in front of a lamp cuts its light off, a thing beside it casts no shadow into the air | 0 |

| The picture | Says | Without a word |
| --- | --- | --- |
| `glow` | How much bright things shine beyond their edge. 0 is none, and then its passes do not run | 1 |
| `shadows` | The shadows that things throw in the sun. `false` turns them off, and then no shadow map is cast or kept | `true` |
| `contact` | Shade where little sky gets in: under a table, in a corner, between houses. `false` turns it off, and then its passes do not run | `true` |
| `blur` | How much the lens blurs what is nearer or farther than the point that `look` looks at. At 1 the far distance blurs like in a portrait | 0, all is sharp |
| `bright` | How bright the whole picture is, 0.05 to 4 | 1 |
| `warmth` | 1 makes the picture warmer, -1 colder | 0 |
| `vivid` | The strength of the colours. 0 is black and white | 1 |
| `contrast` | Above 1, dark gets darker and bright gets brighter | 1 |
| `darks`, `middles`, `brights` | A tint for each part of the picture. It changes the colour and keeps the brightness | Opacity 0 |
| `corners` | The colour laid over the corners of the picture | A little black |
| `grain` | Fine noise that changes with every picture, as on film, 0 to 1 | 0 |

This is a painted afternoon with lilac shade and a rose horizon:

```blood
world.style = aion.world.Style {
    sunlight: [255, 240, 216, 255], shade: [160, 143, 198, 255], lift: 0.05, wrap: 0.3, soft: 0.65, rim: 0.8
    fog: 3.0, fog_from: 60.0, fog_low: [82, 100, 199, 255], fog_high: [247, 131, 123, 255], fog_rise: 60.0, vivid: 1.1
}
```

A word costs chip time only while it says something. The world finds out which words of the light and the air do, and draws with a paint that is made for exactly these. There is nothing to choose or to list. The first picture has its paint at once. While a game plays, the full paint shows every change in the next picture, and the exact one [takes over](Look.md#what-a-look-holds) when it is ready. Both give the same picture.

A game that sets none of these words, no `anchor` and no `Stuff` with a `light` of its own makes none of these paints. A game that sets its first one while it plays sees it as soon as the full paint is ready, a moment later. The tints, the colour of `corners` and `grain` have a last pass of their own, and with [TAA](#joined-pictures) the first two have a join of their own. They are made in the same way.

[aion.tune](Tune.md) lists every word with its range and one sentence, so a panel, an editor and a text file turn them without knowing their names.

## Forms

A `Form` is a shape with its material: `vertices`, `indices`, a `picture` from the stock and up to 16 kinds of `Stuff`. The picture holds sRGB colours, as PNG, JPEG and WebP files do, and the colours of the vertices multiply it. It is [read as light](Look.md#colours-light-and-numbers), so fine bright detail keeps its brightness from afar. The last byte of a vertex colour says which kind the vertex has, and 255 is the first. `ball`, `block` and `floor` make the simplest shapes.

| `Stuff` | Says | Without a word |
| --- | --- | --- |
| `rough` | 0 is a mirror, 1 is chalk | 0.7 |
| `metal` | 1 for metal. Its colour then colours what it mirrors | 0 |
| `glow` | How much light it gives off, in its own colour. It lights nothing else, so put a `lamp` at the same place | 0 |
| `light` | `.World` takes the light of the place. `.Flat` shows the painted colour as it is, without light or shade. `.Own(0.8)` lights it by 0.8 with a light that comes with the camera, so a face stays readable in a dark street, and by 0.2 with the light of the place. Glass always takes the light of the place | `.World` |

Brick, bark and scratched steel need more than one number for the whole form. A second picture from the stock says it for each place:

```blood
form.surface = .Some(aion.world.Surface { picture: BRICK_RELIEF, deep: 0.03 })
```

| In the second picture | Says |
| --- | --- |
| Red | How high the place is. Light, shade and mirrors follow the slopes. The outline of the form and its shadow stay as they are |
| Green | How rough, as `rough` says it |
| Blue | How much metal, as `metal` says it |

| `Surface` | Says | Without a word |
| --- | --- | --- |
| `picture` | Which picture of the stock | |
| `deep` | How far the lowest place lies below the highest, as a share of the width of the picture where it lies on the form. 0.02 is plaster, 0.1 is a wall of rough stones. It holds at every size of the model. At 0 the form is even and pays nothing for the red | 0.02 |
| `rough`, `metal` | What the green and the blue are multiplied by, so one picture serves wet and dry stone | 1 |

A picture of slopes, which other programs call a normal map, holds finer bumps than a height:

```blood
form.bumps = .Some(aion.world.Bumps { picture: BRICK_BUMPS })
```

Red and green say how far the place leans along the picture and up in it, as glTF and Blender write them, and 128 is even. `deep` makes the bumps flatter below 1 and steeper above it. With `bumps` the red of `surface` is not drawn, because one place cannot follow two slopes. The program says so at its start, unless `deep` of the `surface` is 0.

Windows at night, a screen or lava glow only in some places. A picture of the light says where and in which colour, and black gives none:

```blood
form.glow = .Some(aion.world.Glow { picture: .Some(WINDOWS), bright: 4.0 })
```

| `Glow` | Says | Without a word |
| --- | --- | --- |
| `picture` | Which picture of the stock. Without one the whole form glows | |
| `tint` | The colour that the light is multiplied by. The colours of the form and of the place it stands in do not change its light | White |
| `bright` | How much light a white place gives off, as `glow` of a `Stuff` says it | 1 |

These pictures lie on the form like the first one. With any of them the form has the `rough` and `metal` of its first `Stuff`, with a `surface` those of the picture, and with a `glow` the `glow` of a `Stuff` says nothing. Save `surface` and `bumps` as PNG: the losses of JPEG and WebP show as small steps in the light. The card holds a PNG here as it is, 4 bytes for each texel and a third more for its smaller copies, so one of 2,048 by 2,048 takes 21 MiB. They work with a [style](#style), with `holes`, on a figure, with [shadows of lamps](#shadows-of-lamps), under coloured glass and with [a shader of your own](#a-shader-of-your-own). Glass itself takes none. A form without them pays nothing for them, and [this](#what-you-can-turn-off) is what the others pay.

Triangles are seen from the front, where their corners run counter-clockwise, and cast shadows with the same side. Set `open` on a form without an inside, such as a sail or a petal, to show and cast with both sides.

A leaf, a wire fence or hair can be a flat form with its outline in the picture:

```blood
form.picture = .Some(FERN)
form.holes = true
```

The form and its shadow then end where the alpha of the picture falls below one half, with an edge as smooth as that of a triangle. Alpha means holes and nothing else, so nothing gets half transparent, and a form without `holes` ignores it. Both sides show and cast. Far away the leaves of a tree grow thin and pale together and do not vanish. Such a form keeps all its triangles far away and hides nothing behind it. It is drawn twice, first its outline and then its colour, and the nearest models come first. Still [it costs more](#what-it-costs) than a form without holes. Leave `holes` out where nobody looks through.

A window, a bottle or a visor is glass:

```blood
form.glass = true
```

The colours of its model, its corners and its picture say what light passes, so white is clear and red lets only red through. It mirrors the sky, the sun and the lamps, and more of them the flatter one looks at it. Several panes behind one another look right from every side, in whatever order the game draws them. `rough` blurs what it mirrors, and glass without any `stuff` is polished. `glow` adds light of its own. Where the alpha of its picture is 0 there is no glass. Set `open` for a pane that one sees from both sides and for a bottle whose back wall shows through its front. Glass casts no shadow, and with [one more word](#light-through-glass) the light that falls through it takes its colour. What stands behind it is neither bent nor blurred. Coloured glass needs a card and a browser that tint and add in one step. Without them it is [grey](Look.md#glass), and the report for `ColoredGlass` says so.

`at` puts a model somewhere, `standing` also gives it a size, a heading and a tint, and [`aion.scene.Place.new`](Player.md#drawing-models) takes any turn.

A crowd that turns in every picture takes lists. `standing_each` is `standing` for many, bit for bit, and fills the places that `draw_many` gives:

```blood
aion.libm.atan2f_each(dx, dz, mut headings)
let places = world.draw_many(PERSON, spots.len())
aion.world.standing_each(spots, sizes, headings, tints, mut places)
```

Here `dx` and `dz` say where each one walks, and the form looks along its z axis. 5,000 places take 12 µs, and 49 µs with `standing` in a loop. In Chromium they take 24 µs and 64 µs. Both are one core of a Ryzen 9 7950X.

Draw each model of a form at the same position among the models of that form in every picture. The world then knows which ones moved. In another order the picture is the same, but every shadow is cast again. The forms themselves may come in any order and take turns: the world joins all models of a form into one list, so ten thousand models that alternate between 20 forms cost what they cost form by form.

### Pictures

The second list of `Stock.new` holds the pictures, and a form names one by its number there:

```blood
aion.world.Stock.new(forms, [
    .File(files.take("bark.webp")?),
    .Painted { width: 64, height: 64, texels: lattice() },
])
```

`File` is a PNG, a JPEG or a WebP file. `Painted` is a picture that the game paints itself, with four bytes a pixel, for red, green, blue and opacity, in rows from the top left. The fence of [Marble](../pkg/world-sample/sample.blood) is painted so. Never pack such a picture into a PNG first. Without the packing and unpacking, a game that paints one picture of 1,024 by 1,024 and one of 600 by 300 pixels starts 19 ms sooner on a Ryzen 9 7950X, 25 ms instead of 44. Its page carries no packer either, which would be a sixth of the download.

## Corners that change

Cloth, a rope, a face: a form with `live` set lets the game move its corners while it plays.

```blood
form.live = true
```

```blood
world.reshape(FLAG, 0, 400) { mut corners => wave(t, mut corners) }
world.draw(FLAG, place)
```

`reshape(form, start, count)` lends the function `count` corners from `start` on, as the game left them. What it writes there holds until the next change, so a game changes only what moves, and several times in a picture if it likes. The number of corners and the triangles stay as they are. Every model of the form takes the new shape, with its shadow, in the same picture. Two flags that wave in their own ways are two forms.

- A form that changes counts as moving. Once its corners hold still for 60 pictures, it stands again.
- A form with a [skin](#figures) can change too: the joints then bend the corners as they are now. Change them before the first `pose` of the picture. A live form takes no [clips](#clips).
- The world measures a form anew when all its corners change at once. A change of some corners lets the measure grow, and never shrink. A form that reaches far for a moment is therefore drawn and cast also where it would not have to be, until all of its corners change.
- No thinner versions are made of a live form, and it hides nothing behind it.

The world keeps its own copy of the corners, 36 bytes for each, and 20 bytes more for each corner with a skin. A form without `live` pays nothing for any of this.

## Models that the chip moves

Grass, snow, leaves and sparks follow a rule. Write the rule as [one function](Player.md#models-that-the-chip-moves), and the graphics chip works out where every model stands while it draws. The form names the function:

```blood
form.mover = .Some(aion.world.Mover { place: "fox.snow.fall_place", numbers: 2 })
```

A `mover` casts no shadow unless it says `shadow: true`, because the chip then draws the crowd again for each shadow map in which its shadow can be seen. With the camera in the middle of a million blocks of 12 cm, a picture takes 0.8 ms on an M4 Max without shadows and 5.4 ms with them. With 100,000 blocks it takes 0.3 ms and 0.7 ms. Every lamp [with shadows](#shadows-of-lamps) that reaches the crowd adds up to six maps: 100,000 blocks around eight lamps take 4.3 ms, and a million take 27 ms and 250 MB more memory, because the list of each map holds 4 bytes a model. All lamps together get at most 256 MB for their lists, the nearest first, and a lamp beyond that draws the whole crowd: its shadows look the same and only take longer.

```blood
world.move_many(FLAKE, 100_000, [t, wind], [eye[0], eye[1], eye[2], 30.0])
```

The numbers go to the function. The last value is a ball, its middle and its radius, that holds all models of the call. The world draws a call only when its ball is in view and not wholly behind [a house](#large-scenes), and casts it only into the maps in which its shadow can be seen. It does not check the ball: a model outside it vanishes when the ball leaves the view.

`around` works out a ball with the same function, on the processor:

```blood
let ball = form.around(500) { i => fox.meadow.blade_place(i, t, x, z) }
```

It holds for the numbers that you give it. It runs the function once for each model, so call it once at the start.

On macOS the chip draws only the models in view of a call of 100,000 or more, and only those that a shadow map covers, [as in a plain scene](Player.md#models-that-the-chip-moves). A form with `live` set is left out of this, and so are the shadows of a form with holes.

A smaller call, and any call on Linux and in a browser, is drawn whole or not at all. So cut a lawn into patches with a small ball each, and ask for fewer blades far away:

```blood
for (x, z) in patches { world.move_many(BLADE, 500, [t, x, z], [x, 0.0, z, 4.0]) }
```

400 patches, of which 322 are in view, take 0.05 ms of the processor, however many blades they have. [The marble game](../pkg/world-sample/sample.blood) has a lawn of 100,800 blades in 112 patches, and 240 petals that follow the camera. [Both rules](../pkg/world-sample/shaders/meadow.blood) take 34 lines with their constants.

- These models get the sun, the shadows of others, the sky, the lamps, the fog, `contact`, `blur` and the form's own `shader` like all others.
- With `shadow: true` they are cast in every picture in which their shadow can fall into the view, as far as 170 metres. [The two nearer maps](#shadows) leave out a form that is smaller than one of their cells. The map beyond 64 metres has cells of 41.5 cm and leaves out a form less than half as wide, so a small mover loses its shadow there.
- Give the form the size at which it is drawn, and let the function only turn and move it. The world asks for the size of the form and does not know what the function makes of it. A form of 1 metre that the function shrinks to 12 cm is drawn into the third map too, and that costs time.
- They keep their full shape far away, they hide nothing, and joints do not bend them.
- [`Viewport.tier`](Look.md#rules-for-the-shaders) says how fast the computer is. The marble game asks for half of its grass in `Light` and a sixth in `Bare`.
- A movie blends the numbers of two ticks. It shows a tick as it is when a call comes into view, leaves it or changes its place in the order from near to far before the next one.

## A shader of your own

A form can bring its own shader for its surface. The world still gives it the sun, the shadows, the sky, the lamps, the fog and its place in the picture.

```blood
let form = aion.world.ball(aion.world.Stuff {})
form.shader = "fox.fur"
```

A moving model is in the shadow maps only where its shadow meets a surface of the picture, so ask `spot`, `target` and `sunlit` only for the surface that is drawn.

The name is the namespace of a [shader file](Shaders.md) in a folder that the project lists under [`look.shaders`](Game.md#a-look-of-the-games-own). The file holds one function, `lit_fragment`. This one gives a surface its own colour and roughness and lets it glow at its edge:

```blood
namespace fox.fur

pub fn lit_fragment(v: aion.world.light.Seen, room: aion.world.light.Room) -> simd<f32, 4> {
    let p = aion.world.light.skin(v, room)
    let s = aion.world.light.surface(shade.xyz(p.normal), shade.xyz(p.view), shade.xyz(p.color), 0.8, 0.0, p.bend)
    let edge = (1.0 - s.facing).pow(3.0)
    aion.world.light.finished(p, s, shade.xyz(p.color) * edge, room)
}
```

`skin` finds the place, the normal, the direction to the eye and the colour of the pixel. `surface` makes a material of a normal, a colour, how rough and how metal it is. `finished` lights it, and its third value is light that the surface adds by itself. Change what lies between them. [The fur of the marble game](../pkg/world-sample/shaders/fur.blood) does so in 22 lines. `room.stuff.kinds[v.kind]` holds the `rough`, `metal` and `glow` of the form's `Stuff`. On a form with a [second picture](#forms) `p.leaning` is the normal with the slopes, and `p.made` holds the height, the roughness and the metal of the place. `aion.world.light.of_stuff(p, room.stuff.kinds[v.kind])` makes the material that the world would take, and `aion.world.light.own_light(v, p, room)` is the light that the form gives off.

The `lit_fragment` of a form with `glass` returns an `aion.world.glass.Pane`, the light that the glass adds and the share that it lets through. It says what colour of light the glass lets through, and how much of the pixel is glass:

```blood
pub fn lit_fragment(v: aion.world.light.Seen, room: aion.world.light.Room) -> aion.world.glass.Pane {
    let stripe = if (v.uv.lane(0) * 8.0).fract() > 0.5 { shade.vec4(0.9, 0.2, 0.1, 1.0) } else { shade.vec4(0.1, 0.3, 0.9, 1.0) }
    aion.world.glass.finished(v, aion.world.glass.glance(v, stripe, room), room)
}
```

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

`world.style.shadows = false` turns all of them off. The sun then lights everything that faces it, [glass](#light-through-glass) leaves its light as it is, and `contact` still darkens the corners. The [shadows of lamps](#shadows-of-lamps) stay. They can come back in any picture.

Four shadow maps reach 24, 64, 170 and 400 metres from the camera. What stands still is cast into them once. A map is cast again when the camera has moved 6, 16, 43 or 100 metres, when the sun has moved, or when something that stood in it moves away. What moves is cast in every picture into three maps of its own that reach 24, 64 and 170 metres. The first two have the same 2,048 by 2,048 cells as the first two maps above, 2.9 and 7.8 cm wide, so within 64 metres a figure keeps its shadow when it stops. Behind them the maps of what stands have 4,096 by 4,096 cells, 10.4 and 24.4 cm wide. The third map of what moves has a quarter as many to a side, 41.5 cm wide, so farther away an arm or a leg that moves casts a shadow that is too thin and too pale. A model that has stood still for 60 pictures joins the others when its map is next cast.

Each point of the picture reads the smallest map that reaches it. So a map is cast only when a point of the picture can read it, and it takes no memory before that: a room, or a street that ends within 24 metres, has the first map alone. When the camera sees farther for the first time, the next map comes in with that same picture. At worst a view opens from a wall onto the whole town and all of them come in at once. At 2560 by 1440 and 144 pictures a second that one picture takes 3.9 ms on the Radeon and the later ones 1.8 ms. With 90,000 models around the camera it takes 12.6 ms, so one picture is missed. A flat surface that turns away from the sun, such as the painted backdrop of a stage in the evening, reads no map. What moves is cast only into the maps in which a point of the picture can read its shadow. The shadow ends at the lowest ground that is in view. A single flat sheet wider than 48 metres that follows the camera, such as a painted sky, is not cast at all while everything else in view stands on its sunny side.

On [the Linux computer](Vulkan.md#measurement) the card takes 1.28 ms for 1,000 figures with a new pose in every picture, 6.1 ms for 10,000, and 0.60 ms for the harbour town while its camera walks. A second map with half as many cells to a side would save 6 MiB and no time.

A roof, a wall or a floor casts its shadow however large it is and however few triangles it has. The card holds what reaches out of the depth of a map at the edge of that depth. The report calls this `WideCasters`. In a browser without `depth-clip-control` a form that reaches out of that depth can cast no shadow. There, make a wide floor of smaller triangles.

The edge of a shadow is soft over about two cells. Every point of the picture reads its map four times and gets four depths each time. Each of these 16 depths is compared with the plane of the surface at the middle of its own cell. So a wall that the sun grazes does not shade itself, and the look-up needs no step away from the surface: the shadow of eaves, of a lintel or of a window sill begins right under them. Within 64 metres the depths of what stands and of what moves come in pairs, and the nearer of the two counts.

Beside one exact ray to the sun for each point, in 36 views of a town, a street, a room, a wood and houses with eaves, from 3 to 200 metres away and under a low, a middle and a steep sun, 1.0 % of the points on flat surfaces are lit where they should be dark, and 0.6 % are dark where they should be lit. The edge of a shadow lies 6 cm beside the true one at 8 and at 30 metres, 13 cm at 80 and 17 cm at 200. Leaves lie closer to each other than a cell is wide, so in a hedge seen from near 9 % of the points are lit and 6 % are dark that should not be.

A round form is made of flat sides. The plane is that of the side itself, moved toward the sun by as much as the next side can rise, two cells at most. A side that turns away from the sun more than the round surface does would lie in its own shadow. So there the look-up starts on the round surface that the sides stand for, up to 0.6 metres above the middle of a side and not at all above its corners. On the other sides of a round form it starts there too, but at most four points of the picture above the side. A [thinner version](#large-scenes) of a model may lie that far below the one that cast the shadow, and without this step a far tree would show dark dots. The shadow of a neighbour therefore crosses a rock of few triangles in one line, and a body shows no gaps in the shadow that its own arm casts on it.

So a town that stands still costs nothing in its shadows, and a game pays for what moves. Moving the sun in every picture, by `hour` or by `sun`, is the dearest thing a game can do here: once it has turned by a tenth of a degree, all four maps are cast again. In the harbour town the Radeon takes 0.75 ms more for a picture in which that happens. A day of 24 minutes is such a picture every 0.4 seconds.

## Shadows of lamps

A lamp shines through walls until the game says one word to its stock, before the first `show` and `world`:

```blood
stock.lamp_shadows = true
```

A game that does not say it pays nothing while it runs: no picture is made, no pass runs, and the shaders that it uses hold no line of it. Its build carries the other shaders all the same, 1 KB of a compressed page and 3 KB of a Linux archive, because it holds what they share with the plain ones [only once](Shaders.md#how-a-build-gets-them).

Every lamp looks in six directions, up, down and to four sides, and has a small depth picture for each. All of them lie in two pictures that the lamps share. What stands still is cast once into the first one and stays there. What moves near a lamp is cast in every picture into the second one, whose cells are twice as wide. So lamps and things that stand still cost only the look-up. Something that comes to rest joins the first picture after 60 pictures, as with the sun.

The nearest lamps get the finest pictures. Near means the distance to the camera, measured in reaches of the lamp:

| Lamps, from the nearest | Cells to a side of each direction | Width of a cell 4 metres from the lamp |
| --- | --- | --- |
| 3 | 512 | 1.6 cm |
| The next 13 | 256 | 3.2 cm |
| The next 24 | 128 | 6.6 cm |
| The next 24 | 64 | 14 cm |
| All others | None. They shine without a shadow | |

A lamp keeps its place a little longer than it is among them, so nothing flickers at a border. A lamp that moves, by its place, casts everything around it in every picture, with cells twice as wide, until it has rested for 60 pictures. The colour of a lamp may change at any time and costs nothing. The edge of a shadow is soft over about two cells, like that of the sun.

Three things cast no shadow of a lamp:

- A form whose every `Stuff` has `glow`, such as a bulb or a flame.
- The thing that holds the lamp, if the lamp is in it or within 0.25 metres of it. That is a post, a bracket or a shade up to 24 cm thick, and one up to 1 metre thick when a part of it glows, such as a street lamp in one piece. A figure always casts its shadow, so put its torch or its headlamp in front of the body and not inside.
- [Glass](#forms).

## Light through glass

Light passes [glass](#forms) as if it were not there until the game says one word to its stock, before the first `show` and `world`:

```blood
stock.tinted_light = true
```

A red pane then lays red light on the floor, and a picture on the pane lies there as a picture. It works for the sun and for the lamps, with [shadows of lamps](#shadows-of-lamps) and without them. The colour is the one that the pane shows to an eye at the place of the light, so glass that light meets at a flat angle lets less of it through. Two panes behind one another take their share one after the other. Where the alpha of the picture is 0 the light passes whole. The pane colours the `sunlight` of a [style](#style) in the same way, and where it lets little light through, the floor keeps the tone of `shade`.

A game without the word, or without a form that is `glass`, compiles none of it and pays nothing while it runs. Its build carries the shaders and their code all the same, 15 KB of a page packed with Brotli. With the word, one picture of 64 MiB holds the colours, and the panes pass through a second one of 16 MiB on their way into it. The game makes both when the first glass comes near a light, and only the parts of the picture near glass read the colours. The world draws a part of them anew when glass near that light comes, goes or moves, when the light does, and when the shadow map behind it changes. Of the sun's maps it draws only the places where glass is or was. So windows in walls cost only the look-up. Glass that is part of a figure or of a flock is drawn anew in every picture.

| Light | Width of a cell |
| --- | --- |
| The sun, up to 24 metres from the camera | 2.9 cm |
| Up to 64 metres | 16 cm |
| Up to 170 metres | 42 cm |
| Up to 400 metres | 2 metres |
| A lamp | Four times that of [its shadow](#shadows-of-lamps) |

The edges of the colours are soft over about two cells, so a fine picture on a pane blurs under a lamp that stands far from the camera. The world softens them once, when it draws the part, and a point reads one softened colour. A lamp that is not among the nearest 64 keeps its own colour.

## Large scenes

The library draws a far model with fewer triangles by itself, and the game says nothing for it. [`aion.thin`](Player.md#how-a-scene-loads) makes up to four thinner versions of each form. The first pictures draw every triangle, and the thinner versions join in when all are ready. On an [Apple chip](Player.md#how-a-scene-loads) the smallest forms have them in the first picture already. In every picture each model takes the thinnest one whose largest change covers less than 4 by 4 points of the screen. A long thin change, such as a gap under a roof board, counts by its area, and a part that glows counts four times, so far street lamps stay lit. A model changes to a finer version at once and to a thinner one only 10 % later, so nothing flickers at a border. For the shadow of the sun, a model that stands still takes the thinnest version that moves no corner by more than a fifth of a cell of the map. That is what [the look-up](#shadows) forgives, and a version that stood higher would shade the model's own surface. A model that moves takes half a cell, and so does every model in the map of a lamp.

How many triangles a model has is the game's own choice. One word turns the thinner versions off for a form, and it keeps every triangle at any distance, in the picture and in every shadow map:

```blood
form.full = true
```

A [form with a skin](#figures), one [with holes](#forms) and one [whose corners change](#corners-that-change) always keep all of theirs, and so does a form of fewer than 32 triangles.

A land of many triangles can be one form: it is cut into parts, and the camera draws only those it sees. That leaves the picture as it is, so it happens to a full form too.

A model that stands wholly behind a house is not drawn. Together with the thinner versions the library finds a large solid box inside each closed form, such as the body of a house. No triangle of any version reaches into it, so a gap in a form, however narrow, is never taken for a wall. In every picture the eight such boxes that look largest hide whatever lies wholly behind one of them, so the picture stays the same to the last bit. A figure hides behind a wall only while its whole pose does, and it is never a wall itself. A full form hides what is behind it like any other. A form with an opening has no such box, and neither has a form that the camera stands in. The shadows of what stands still come from every model. Of what moves, only the models whose shadow can fall into the picture are cast, and here too the picture on the screen stays the same.

## Bounced light

```blood
aion.world.Stock.new(forms, pictures, bounce: true)
```

Light then comes from what stands around a place and not from the open sky alone. A red wall gives the floor before it a red tint, a room with one window is dark at the back, a lamp behind a corner lights the wall across from it, and what glows lights what is near. It goes from wall to wall as often as it can. Without the word nothing of it is made or drawn.

The world keeps a net of points around the camera, five times over. The finest has a point every metre for 16 metres to each side, and each further one twice as far apart, up to 256 metres. Each point knows how much light arrives from the six sides. A few [rays](Rays.md) in every picture find out what a point sees, and their answers are joined with the earlier ones. Points on two sides of a wall do not mix: the net knows for each pair where the wall between them stands.

The net is read once for each point of a picture of half the width and height. That picture is brought back to full size along the edges of depth and slope, so a railing or a leaf takes the light of its own place and not that of the wall behind it. Everything else a surface shows, its art, its shadow and its own edge, stays as sharp as without the word.

- After the start and after a cut the light comes in from the camera outwards. Until a part of the net is ready, the next coarser one stands for it, and at last the open sky with the shade of `contact`.
- A form that comes to rest, or leaves, wakes the points near it. A lamp that is lit, moved or put out wakes those in its reach. The sun and the sky wake all of them when they change.
- What moves takes the light of the net and gives none until it has stood still for a moment. So it is with [figures](#figures), forms [with holes](#forms), those [whose corners change](#corners-that-change) and those [that the chip moves](#models-that-the-chip-moves).
- `contact` darkens only the last half metre in a corner, because the net knows the rest. Nothing gets dark twice.
- How fast the light comes in hangs on the pictures a second, so two machines may differ for a moment. The rules of a game never see it. [Stills and movies](Capture.md) wait until it is finished.
- It needs a player that [hands lists to a look](Look.md#lists-that-a-shader-searches), which is the one on macOS. Elsewhere the picture is the one without the word.
- A player at [the picture quality Low](#on-a-slow-chip) draws none.

## Mirrors

```blood
aion.world.Stock.new(forms, pictures, mirrors: true)
```

Polished metal then mirrors the houses around it, a window the street before it, and wet stone the lamp post beside it. It holds for every kind of `Stuff` with a `rough` below 0.45. A rougher surface, and every surface without the word, mirrors the open sky and the colour of the ground. Without the word nothing of the rest is made or drawn, and with it nothing is drawn while no smooth form is in view.

Where a smooth surface is in view, each point of a picture of half the size follows one [ray](Rays.md) to what stands in its mirror. The colour there is the form's own picture, its tints and its glow, in the light of the sun, with its shadow, and of the sky. With `contact` on, the map of roofs says how much of the sky reaches that place: it is read straight up and at three distances in six directions. A satin surface reads a smaller copy of that picture and so sees its neighbours blurred, the more the further away they are. Glass and polished metal read the picture itself. With [TAA](#joined-pictures) each frame asks at other places between its points, so the joined picture shows what the half size leaves out. Without it a mirror is a little softer than the rest, which hides the steps.

- It needs a player that [hands lists to a look](Look.md#lists-that-a-shader-searches), which is the one on macOS. Elsewhere the picture is the one without the word.
- What moves is not in a mirror until it has stood still for a moment, and [figures](#figures) and forms [with holes](#forms), [whose corners change](#corners-that-change) or [that the chip moves](#models-that-the-chip-moves) never are. All of them show mirrors.
- The lamps do not light what is in a mirror. What glows does glow there.
- The world holds the trees and the pictures of its forms once more for it, 128 by 128 texels a picture.
- A player at [the picture quality Low](#on-a-slow-chip) draws none.

## On a slow chip

`World.show` reads [`Viewport.tier`](Look.md#rules-for-the-shaders), so a game writes nothing for it. `Full` draws every effect that the game asks for. `Light`, for a phone or a tablet and for a player who chooses Medium, leaves out `blur` and lights with the 32 nearest lamps in view at most. `Bare`, for a player who chooses Low, differs in four things. In a window on macOS or Linux only the first two of them happen:

- Bright things have no glow around them, lamps do not show in the air, corners get all the light of the sky, and nothing is blurred. The passes of these effects do not run, and nothing is cast from above.
- The 8 nearest lamps in view shine, and no others.
- A shadow has a hard edge, because a pixel reads its map once and not four times.
- The light, the sky and the fog come from [short formulas](Shaders.md#a-simple-way-for-a-slow-chip). The fog and the sky stay within 0.2 % of the exact ones. Rough metal and surfaces seen from the side can look a little lighter or darker.

## Joined pictures

A player who takes [TAA](Game.md#taa) gets one sample a pixel. Each picture is drawn from a place up to half a pixel beside the last one, and [past.blood](../pkg/world/shaders/past.blood) joins it with the ones before. This is the method that Brian Karis of Epic Games [showed in 2014](https://advances.realtimerendering.com/s2014/), with what later work added:

- **Finding the past.** The depth of a pixel and the camera of the last picture say where its surface was. A pixel takes the way of the nearest of the nine around it, so an edge moves with the thing it belongs to. Models that move are drawn once more into a picture of where each point was: models that the game places, posed figures, figures that play a clip and models that the chip moves with the numbers of the last picture. [Holes](#forms) are cut out there too, so what shows through a leaf keeps its own way.
- **Reading it.** A sharp cubic filter in five reads, [as Jorge Jimenez does](https://advances.realtimerendering.com/s2016/), keeps a picture that is read again and again from getting soft.
- **Holding it.** Something may have covered the place a picture ago. So the past may leave the mean of the nine pixels by at most 1.25 times their spread, [as Marco Salvi proposes](https://developer.download.nvidia.com/gameworks/events/GDC2016/msalvi_temporal_supersampling.pdf), in a space that keeps brightness apart from colour. The further it had to be pulled, the fewer pictures it counts for.
- **Mixing.** Each pixel counts its pictures, up to 8 while something moves or a word of the [style](#style) does, and until its paint is ready. While nothing in the picture changes it counts up to 64. The newest gets its share. A picture that has 64 stands still to the last bit.
- **Thinning leaves.** Far away the share of a pixel that a form with holes covers decides in how many pixels it is drawn. The pattern of these pixels changes with each picture, so the join makes an even tone of it.

Two things differ from the talk of 2014. The join comes last, after the shade in corners, the glow, the lens and the tone curve, so a bright point weighs what the eye sees, and no effect spreads a pixel that flickers. And where the nine pixels are nearly alike, most of the colour comes from the new picture, read at the middle of the pixel. That keeps fine patterns sharp while the camera walks, and there is no edge to smooth.

The numbers below say how far a picture of the harbour town at 2560 by 1440 is from the true one, which has 256 samples a pixel. They are [FLIP](https://research.nvidia.com/publication/flip), a measure of what an eye notices when it switches between two pictures: 0 is no difference. The second number of a pair counts only the pixels at edges. A row with a walk is the mean of 30 pictures in a row.

| | FXAA | Four samples | TAA |
| --- | --- | --- | --- |
| Nothing moves, after 64 pictures | 0.0207, 0.1159 | 0.0110, 0.0532 | 0.0051, 0.0161 |
| The same in a street | 0.0122, 0.1128 | 0.0091, 0.0614 | 0.0046, 0.0195 |
| The camera stands, people and birds move | 0.0206, 0.1161 | 0.0110, 0.0532 | 0.0122, 0.0618 |
| The camera walks | 0.0206, 0.1172 | 0.0112, 0.0544 | 0.0154, 0.0745 |
| The camera walks in a street | 0.0112, 0.1155 | 0.0083, 0.0640 | 0.0113, 0.0794 |
| The camera walks at night | 0.0111, 0.0803 | 0.0065, 0.0338 | 0.0091, 0.0515 |

[ColorVideoVDP](https://github.com/gfxdisp/ColorVideoVDP) judges the same half second of a walk as a film, where flicker counts too. 10 means that nobody sees a difference to the true one:

| | Off | FXAA | Four samples | TAA |
| --- | --- | --- | --- | --- |
| The camera walks | 9.48 | 9.48 | 9.80 | 9.65 |
| The camera walks in a street | 9.73 | 9.74 | 9.92 | 9.79 |
| The camera walks at night | 9.70 | 9.66 | 9.80 | 9.77 |

So joined pictures are the best choice while nothing moves, and four samples while the camera walks. An upright edge that slides by 0.37 of a pixel in each picture keeps half of its contrast up to 0.37 cycles a pixel, and up to 0.63 with four samples.

The words and marks of a game are drawn after the join and never mix with an older picture. The past starts anew after a new size, after a new scene and wherever it lies outside the last picture. So edges show plain steps for about four pictures after a cut. The world remembers what moved by the order in which the game draws it, so a model that is drawn in another order than before is joined as if it had come from the place of the other one, and the hold takes most of that away.

[Glass](#forms) is part of every picture that is joined. A pixel of a pane follows what is seen through it, so nothing behind a pane leaves a trail, whether the camera, the pane or the thing moves. The rim of a pane has no motion of its own to follow. While it slides over what is behind it, it looks as with Off.

## What it costs

Measured at 2560 by 1440 with a harbour town of 10,021 models, of which 1,000 move. In full shape its view from above has 4.9 million triangles, and the world draws 1.4 million of them. Nothing waits for the display. The numbers are those of an M4 Max. The Radeon RX 7900 XTX is the one in [the Linux computer](Vulkan.md#measurement).

| | |
| --- | --- |
| Graphics time at full clock | 0.79 ms from above and 0.76 ms in a street. In full shape it is 1.06 ms from above. With every effect below at once it is 1.01 ms |
| Graphics time on the Radeon | 0.63 ms from above and 0.44 ms in a street. In full shape it is 0.98 ms from above. With every effect below at once it is 0.82 ms |
| Processor time | 0.14 to 0.17 ms |
| Pictures and shadow maps | 153 MiB (computed from their sizes). `contact` is 22 MiB of it, `glow` 4 MiB and what moves 18 MiB. `blur` adds 14 MiB. A view that ends within 24 metres takes 82 MiB less |
| Later first picture | 3 to 5 ms, measured with `glow` alone. The thinner versions of the town join in 0.45 s after it |
| Memory asked for while a game plays | None, once the thinner versions have joined in and [the camera has seen far](#shadows). Until then the shadow maps ask for 16, 34 and 32 MiB in the first pictures that look farther than 24, 64 and 170 metres |

The ways [to smooth edges](Game.md#smooth-edges) add this to a picture without any, on the Radeon while the camera walks. The two times are those from above and in a street, and the memory is the card's:

| | 1920 by 1080 | 2560 by 1440 | 3840 by 2160 |
| --- | --- | --- | --- |
| FXAA | 0.02 and 0.03 ms, 16 MiB | 0.05 and 0.04 ms, 29 MiB | 0.13 and 0.11 ms, 64 MiB |
| Two samples | 0.04 and 0.04 ms, 37 MiB | 0.08 and 0.06 ms, 62 MiB | 0.26 and 0.18 ms, 132 MiB |
| TAA | 0.09 and 0.08 ms, 57 MiB | 0.17 and 0.17 ms, 102 MiB | 0.49 and 0.49 ms, 225 MiB |
| Four samples | 0.07 and 0.05 ms, 82 MiB | 0.15 and 0.09 ms, 147 MiB | 0.49 and 0.33 ms, 320 MiB |
| Eight samples | 0.17 and 0.08 ms, 180 MiB | 0.48 and 0.32 ms, 323 MiB | 1.16 and 1.06 ms, 704 MiB |

Until a model moves, TAA holds less: 32, 58 and 128 MiB.

### What you can turn off

A game pays for the effects that it shows and for no others. Each row says how to leave one out, what it costs while it is on, and what the picture has without it.

| Effect | Leave it out with | M4 Max | Radeon RX 7900 XTX | What stays |
| --- | --- | --- | --- | --- |
| Shadows of the sun | `style.shadows = false` | 0.43 ms on an M4 Pro | 0.16 ms, 52 MiB | The sun lights everything that faces it. `contact` still darkens corners |
| Shadows of what moves | No model that moves | 0.06 ms | 0.04 ms, 18 MiB | The shadows of what stands. The row above holds these too |
| Shade in corners | `style.contact = false` | 0.18 ms from above and 0.25 ms in a street | 0.12 ms, 25 MiB | The spots of `anchor` |
| Shine and the mirrored sky | `Stuff { rough: 1.0 }` on every kind of a form | 0.08 ms on an M4 Pro | 0.08 ms | A faint, even sheen, as on chalk |
| Lamps | No `lamp` | 0.07 ms | 0.07 ms for 110 of them | The sun and the sky |
| `glow` | `style.glow = 0.0` | 0.09 ms | 0.03 ms, 5 MiB | Bright things end at their edge |
| `blur` | `style.blur = 0.0`, as it is without a word | 0.21 ms | 0.08 ms, 15 MiB | All is sharp |
| Lamps in the air | `style.beams = 0.0`, as it is without a word | 0.56 ms on an M4 Pro for 110 lamps, with TAA 0.40 ms | 0.30 ms for 110 lamps | Lamps light things and not the air |
| Haze | `style.fog = 0.0` | 0.04 ms on an M4 Pro | 0.01 ms | Clear air as far as the eye reaches |
| [A second picture](#forms) | No `surface` on a form. With `deep: 0.0` its relief is gone and the rest stays | 0.17 ms on an M4 Pro, with TAA 0.12 ms, with one on every form of the town | 0.18 ms with one on every form of the town, 0.16 ms of it for the relief | One `rough` and one `metal` for each kind |
| [Bumps](#forms) | No `bumps` on a form, and no normal map in the `.glb` | 0.57 ms on an M4 Pro in a street where 105 of 132 materials have them, 0.12 ms in a hall where 10 of 25 do | | The shape, the colours, and one `rough` and `metal` or their picture |
| The light of the sky | `style.shade` and `style.sunlight` at full opacity | 0.07 ms on an M4 Pro | 0.03 ms | Two painted tones |
| Grain | `style.grain = 0.0`, as it is without a word | 0.08 ms on an M4 Pro, with TAA 0.02 ms | 0.02 ms, with TAA 0.01 ms | A clean picture |
| `warmth`, `vivid`, `contrast` | Their neutral values | Nothing that can be measured | Nothing that can be measured | The colours as they are |
| [Shadows of lamps](#shadows-of-lamps) | No `lamp_shadows` in the stock | 0.08 ms for 32 lamps that stand still | 0.06 ms for the same 32, in a street at night | The light of the lamps, which then comes through walls |

The numbers of the Radeon but those of the last row are what the town from above, with everything on, saves when one row is left out. With the first seven rows and the haze left out it takes 0.36 ms instead of 0.78 ms, with TAA 0.36 ms instead of 0.74 ms, and the game holds 240 MiB of the card's memory instead of 322 MiB. An M4 Pro, which takes about 2.2 times as long as an M4 Max, needs 0.69 ms instead of 1.84 ms, and with TAA 1.62 ms instead of 2.80 ms.

A part that is left out is not in the paint at all. A game that leaves one out from its first picture draws with the full paint for a moment, so it does not start later, and the [exact one](Look.md#what-a-look-holds) takes over. The sky behind everything has no word of its own. It is drawn last and only where nothing stands in front of it.

The words of a [style](#style) cost this much, each alone, on the Radeon. The town is seen from above with 110 lamps, and the plain look takes 0.78 ms there. A word at its neutral value costs nothing.

| Word | Graphics time |
| --- | --- |
| `shade` at full opacity | 0.011 ms less. Two painted tones take the place of the light of the sky |
| `shade` and `sunlight`, both at full opacity | 0.034 ms less |
| `sunlight` | 0.015 ms |
| `edge` | 0.012 ms |
| `soft` | 0.013 ms, and as much with `steps` |
| `wrap` | 0.016 ms. More of each round thing asks for its shadow |
| `rim` | 0.012 ms |
| `lift` | 0.009 ms |
| `fog_low`, `fog_high` | 0.006 ms |
| `fog_from` | 0.009 ms |
| `darks`, `middles`, `brights`, `corners` | 0.005 ms together |

0.006 ms of each row but the last is the price of the first word, and the next ones do not pay it again. The painted afternoon above takes 0.013 ms less than the plain look, and a grey one with an `edge`, a hard `soft`, thick fog and a tint 0.022 ms less. The full paint, which draws for a moment after a change, takes 0.058 ms more than the plain look. With [TAA](Game.md#taa) the last touch is worked out for nine pixels in place of one. There a tint or a colour for `corners` takes 0.047 ms, any of `warmth`, `vivid` and `contrast` 0.033 ms, and the two groups together 0.083 ms.

`wrap` costs the most of these words, and a street pays more for it than a view from above. On the Radeon, at 2560 by 1440 with four samples, a picture with `wrap` alone takes 2.0 to 2.3 % more than the plain look when the town is seen from above, by day and at night, and 3.2 % more in a street at night, with 8 lamps as with 32. The painted afternoon as a whole takes 1.4 to 1.8 % less than the plain look.

On an M4 Pro the plain look takes 1.84 ms there. `wrap` adds 0.03 ms, which is 1.5 %, `soft` 0.01 ms and `lift` less than that, and the painted afternoon takes 0.01 ms less than the plain look.

A form with holes costs more than one without, on Apple's chips above all. Such a chip first finds out what each pixel shows and then runs one shader for it. Where a form may have a hole it has to run the shader to know, so leaves behind leaves cost their share. The world therefore draws the models of a form with holes nearest first, and most of what stands behind is left out by its depth.

A chip like the Radeon does not find that out by itself: it lights every surface that is nearer than all drawn before it. For such a chip the world draws the forms without holes nearest first too. It orders the forms by how far away their models are, and within a form that can cover much of the picture it orders the models, in groups of eight neighbours. Without that the town costs the Radeon 0.69 ms from above and 0.63 ms in a street. To find the order takes the processor 1 to 3 µs in the town and up to 12 µs for 20,000 small things in view. An Apple chip has no use for it, so there the models are drawn as they lie in memory and nothing is ordered. [`Viewport.near_first`](Look.md#rules-for-the-shaders) says which of the two it is. Films, stills and captures leave it off, so a model keeps its place in the list from one tick to the next. Where two surfaces have exactly the same depth, the one drawn last is seen, so a single pixel there can show the other one.

On an M4 Pro, whose graphics take about 2.2 times as long as those of the M4 Max, a garden of 36 trees and 44 fence panels draws in 0.89 ms with whole cards and in 1.17 ms with holes. A wood of 1,000 trees with 48,000 leaf cards draws in 1.16 ms and in 1.71 ms, and one of 20,000 trees in 2.62 ms and in 5.3 ms. The shadow maps take part in that only in pictures in which the sun turns: 0.12 ms more for the garden either way, and for the wood of 1,000 trees 0.12 ms more with whole cards and 0.75 ms more with holes. A Radeon RX 7900 XTX draws the garden in 0.26 ms and 0.32 ms, a hedge that fills half the screen in 0.33 ms and 0.48 ms, and the wood in 0.38 ms and 0.47 ms.

Glass costs by the pixels that it covers. On the Radeon a pane that fills the screen adds 0.09 ms to the town, four of them behind one another 0.35 ms and ten small windows 0.01 ms. On the M4 Max they add 0.15 ms, 0.59 ms and 0.04 ms. A game without glass compiles none of its shaders.

[Shadows of lamps](#shadows-of-lamps) add this to a street at night at 2560 by 1440. The first time is that of the graphics, the second that of the processor:

| Lamps with a shadow | 1 | 8 | 32 |
| --- | --- | --- | --- |
| Radeon, all stands still | 0.04 and 0.00 ms | 0.04 and 0.00 ms | 0.06 and 0.00 ms |
| Radeon, people walk past them | 0.03 and 0.03 ms | 0.06 and 0.03 ms | 0.09 and 0.05 ms |
| Radeon, every lamp swings | 0.05 and 0.03 ms | 0.10 and 0.10 ms | 0.25 and 0.26 ms |
| M4 Max, all stands still | 0.07 and 0.00 ms | 0.08 and 0.01 ms | 0.08 and 0.00 ms |
| M4 Max, people walk past them | 0.08 and 0.03 ms | 0.10 and 0.05 ms | 0.11 and 0.06 ms |
| M4 Max, every lamp swings | 0.08 and 0.04 ms | 0.10 and 0.12 ms | 0.13 and 0.29 ms |

They take 33 MiB of the Radeon's memory, and up to 43 MiB while something moves near a lamp. On the M4 Max the whole game takes 51 to 66 MB more.

In a browser they cost the graphics as much as in a window. With 12 lamps and people who walk past them a picture takes 0.53 ms more in Chromium and 0.43 ms more in a window, which is 55 % and 54 % of the picture without them. There the Radeon ran at a low clock, because 60 pictures a second leave it idle most of the time. The processor takes 0.08 ms more in the page.

Lamps that stand close together cost more, because each point is lit by many of them. In the same street with 1,000 lamps, 3 metres apart and with a reach of 11 metres, the picture takes 1.4 ms on the Radeon without shadows, 2.9 ms with them and 3.2 ms while every lamp swings. On the M4 Max it takes 1.3 ms, 2.3 ms and 2.6 ms, and 3.1 ms while people walk past the lamps. Of these 1,000 the nearest 128 shine and the nearest 64 cast a shadow.

[Light through glass](#light-through-glass) adds this to the same street with ten coloured windows of 1.6 metres, graphics and processor:

| | Radeon | M4 Max |
| --- | --- | --- |
| By day | 0.02 and 0.00 ms | 0.03 and 0.00 ms |
| By day, the windows move in every picture | 0.04 and 0.02 ms | 0.08 and 0.02 ms |
| At night, 8 lamps with shadows | 0.04 and 0.00 ms | 0.05 and 0.00 ms |
| At night, 32 lamps with shadows | 0.04 and 0.00 ms | 0.05 and 0.01 ms |
| The 8 lamps swing | 0.05 and 0.01 ms | 0.08 and 0.02 ms |
| The 32 lamps swing | 0.05 and 0.01 ms | 0.09 and 0.02 ms |

On the M4 Max a camera that walks past windows that stand still costs no more than one that stands. The two pictures take 82 MiB of the Radeon's memory as soon as glass is near a light, and on the M4 Max the whole game takes 85 to 92 MB more. A street without glass takes the same time and memory with the word as without it.

A game without glass and lamp shadows does not pay for them while it plays, but its page holds their code and shaders all the same. Compressed, lamp shadows are 9 KB of it and glass is 6 KB.

## How right it is

`Surface`, `beam` and `sky` in [light.blood](../pkg/world/shaders/light.blood) are ordinary Blood functions, so they also run on the processor. A white ball under an even sky gives back all light it gets, within 3 %, and white metal within 6 %. The light of the sky on a matt side is within 0.03 of the sum over the whole sky. The same frame gives the same bytes twice on one computer.

Models that the chip moves look like the same models placed by the game. On Metal no pixel differs by more than 0.004 in light, in daylight, with a lamp, with a lens and with a form's own shader. [light.blood](../pkg/world/shaders/light.blood) writes the last step of both out in full, because Metal rounds in another way when two functions share it.

Beside a path tracer, a lawn with three balls and a block has the right brightness on each of them within 2 %. The mean difference from point to point is 2 % on the lawn, 3 % on the block, 4 % on a white ball and 9 % on a gold one, which does not mirror its neighbours.

The shade in corners is compared with the same path tracer. The mean brightness under a table is within 1 %, in a room within 3 % and beside a marble within 11 %. The bottom of a narrow street is 30 % too bright.

This shade is worked out in a small picture of at most 480 rows, with four rays for each of its points. The points are of 32 kinds, so 128 different rays meet in the mean of 32 neighbours. The neighbours form a wheel that holds each kind once wherever it lies. Only points of the same surface count, flat or round. Beside an edge the wheel loses a half, and with it half of the kinds. There a block of eight by four points takes its place, which lies against the edge and holds each kind once too. The rows next to the edge count more in it, so a corner stays as dark as it is. A point with hardly any neighbour on its own surface, as on a small leaf, takes what lies about as far away.

A point of the big picture then reads the mean of its four nearest points, and beside an edge only of those on its own surface. A pixel that two surfaces share takes the shade of both, each by its part of the pixel. So the edge of a window in a dim wall is smooth. The axes of the rays turn with the camera and not with the world, so no wall stands where they jump.

`START` and `STRIDE` in [light.blood](../pkg/world/shaders/light.blood) say which 128 rays they are. They are the best of about 770 sets tried against 8,192 rays in a room, a court, a street, a hall, under a lintel and under a balcony, and they held in five views that were not part of the choice. In a dim hall 99.9 % of a plain wall is within 4 steps of 255 of those rays, at 1080, 1440 and 2160 rows, still and walking. The rest lies beside its corners and is off by up to 6 steps. Eight rays for each point would bring all of the wall within 4 steps, for 0.02 to 0.05 ms more at 1440 rows on the Radeon.

## Known limits

- The nearest 128 lamps in view shine and the nearest 64 of them [cast shadows](#shadows-of-lamps). A square with more lamps than that is darker far away than it should be, and there light comes through walls. A lamp is a point, so its shadow is as sharp far from the wall as close to it.
- Where the sun grazes a large round crown, its shadow map can leave very faint stripes on the lit side.
- While the sun turns, the edges of shadows tremble by up to 0.3 of a pixel at 1,080 rows for each tenth of a degree.
- The shade in corners sees what the camera sees, and roofs from above. A wall without a roof that stands outside the picture gives none. It ends 119 metres from the camera. Only what stands still counts as a roof, so the shade at the feet of a figure changes a little when it stops, by at most 0.03 of the light that a display shows.
- Without [the word for bounced light](#bounced-light), light does not take on the colour of the walls that it comes from.
- One triangle that is far longer than the sun's nearest shadow map reaches, as in a floor or a roof of 300 metres made of two, is missing in that map. The sun shines through it, and [coloured glass](#light-through-glass) behind it tints the light in front of it. Build such a thing from parts of at most 60 metres.
- [Glass](#forms) casts no shadow, neither of the sun nor of a lamp, and does not bend the light. The colour of [light through glass](#light-through-glass) lies on surfaces and not in the fog. A thing that moves between two coloured panes, such as a person between two windows, takes the colours of both. Where the light passes the edge of one and then the edge of the other, it shows a line of mixed colour about one cell wide. Two panes that cross each other are drawn one after the other as a whole, so one of them lies in front along its whole length. Glass that moves is drawn after all glass that stands still, so a bottle carried behind a window looks as if it were in front of it.
- A texel of a form with holes is there or not. Leaves let no light through.
- [Movies](Capture.md) blend the places and the joints between two ticks only while both ticks show the same models. When one enters or leaves the picture, a shadow map is cast again, or a moving lamp with a [shadow](#shadows-of-lamps) comes near another model, the pictures up to the next tick show the first of the two. So a film of such a lamp can move in steps of a tick.
- Without [the word for mirrors](#mirrors), metal mirrors the sky and the colour of the ground, not its neighbours.
