# The interface of a game: words, bars, buttons and windows

`aion.ui` is the engine's own interface. A game says what its screen shows, anew for every picture, in the order it reads. The engine keeps the last screen, compares, and touches only what differs. It works with a mouse, a finger, a keyboard and any number of controllers. The [player](Player.md#the-interface) holds it, hands it the input and shows the pause window with it.

A game that lists `aion.ui` in its package gets the interface. A game that does not list it gets a program without it: no code, no letters and no shaders of it.

```blood
impl aion.ui.Screen<Art, Order> for View {
    fn screen(mut p: Self, _stage: Art, _view: aion.scene.Viewport, mut ui: aion.ui.Ui<Order>) {
        ui.at(.TopLeft) { mut ui =>
            ui.panel() { mut ui =>
                ui.row() { mut ui =>
                    ui.shape(.Star)
                    ui.text("${p.stars} / 14")
                }
            }
        }
        ui.at(.BottomLeft) { mut ui => ui.bar(p.life) }
        ui.paused("Paused") { mut ui =>
            ui.toggle("Shake the screen", mut p.shake)
            ui.button("Play again", .Again)
            ui.ask("Resume", .Resume)
        }
    }
}
```

`Order` is the command of the game: what a press can order. There are no ids, no handles and nothing to remove. What the function does not say is gone in the next picture.

## What can stand on a screen

| Call | Shows |
| --- | --- |
| `text(words)` | A text. It breaks into lines where its room is limited |
| `bar(share)` | A bar that is filled from 0 to 1 |
| `shape(shape)` | A `Star`, `Heart`, `Arrow` or `Tick`, sharp at any size |
| `picture(picture)` | Pass an `aion.ui.Picture`. Its `at` is the index in `Assets.textures`, counting from 0. The optional `edge` keeps the corners of a `nine` picture from stretching. Give the sizes once with `ui.know` |
| `space()` | Nothing, and it takes the room that is left |
| `button(words, action)` | A button that orders `action` from the game. The command type needs `Copy` and `Eq` |
| `ask(words, wish)` | A button that asks the player for `Resume`, `Pause`, `Restart`, `Next`, `Help`, `Quit`, `Sound` or `Bright`. The last two are switches that show how things stand. `Sound` stays hidden without sound and `Quit` stays hidden where the player cannot quit, as in a browser |
| `set(words, mut value, to)` | A button that gives a value of the screen another one, for example to open a window |
| `toggle(words, mut on)` | A switch |

These hold others:

| Call | Holds |
| --- | --- |
| `row`, `column` | Things side by side, or below each other |
| `panel` | A column on a ground of its own |
| `at(place)` | `TopLeft`, `Top`, `TopRight`, `Left`, `Middle`, `Right`, `BottomLeft`, `Bottom` or `BottomRight` |
| `over(point)` | Things over a point of the scene, through the camera of `ui.look(eye)` |
| `player(slot, of)` | The part of the screen of one player, played with that player's controller |
| `menu(title)`, `window(title, mut open)` | A window in the middle. It takes the input as long as it is there |
| `paused(title)`, `help(title)` | The window while play is paused, and the one for the keys. Without them the player shows its own |

## How it looks

To change how one item looks, add `_as` to the call and pass a `Look` first. Leave the title out of `window_as(look, mut open)`. There is no `_as` form of `space`, `at`, `over`, `player`, `menu` or `help`. Set only the fields you want to change.

```blood
const LIFE: aion.ui.Look = aion.ui.Look { fill: [230, 70, 80, 255], width: .Units(80.0), height: .Units(8.0) }
ui.bar_as(LIFE, cat.life)
```

| Field | Says |
| --- | --- |
| `fill`, `ink`, `rim`, `line` | The ground, the words, the rim and its width |
| `size`, `least` | The size of the letters, and how small they may become before a text breaks into lines |
| `pad`, `gap`, `round` | The room inside, between things and the radius of the corners |
| `width`, `height` | `.Hug` the content, `.Fill` the room that is left, `.Units(n)` or `.Share(part)` of the holder |
| `side` | `.Start`, `.Middle` or `.End` |
| `nine` | A picture whose corners keep their size while the rest stretches |
| `fade`, `turn` | How much of it shows, and an angle in radians |
| `off` | A control that is seen and cannot be pressed |

`ui.style` holds the looks of everything that says nothing else. Change it once and the whole interface follows.

Sizes are units, not pixels. At the usual text size a desktop window is at least 1110 units wide and 620 high. A browser keeps a unit at least 0.8 CSS pixels wide when the stage is at least 352 CSS pixels high. A stage 800 CSS pixels wide can then fit at most 1000 units across. The stage of a phone is about 470 wide and as high as its shape gives, because letters and buttons have to be [read and touched](WebPlayer.md#input) there. Two groups in the top corners need to fit into that. `Host.text` makes everything larger for a player who wants that. Letters, corners and shapes come from their outlines and stay exact at any size, see [Marks](Marks.md). `ui.since(start, seconds)` runs from 0 to 1 for something that moves in.

## Input

The first window from the top takes the input of its player: the arrows, Tab, Enter, Space and Escape, or the stick, the cross and the buttons of a controller. The focus goes to the next control in the direction pressed. Without a window only the pointer reaches controls, and keys and controllers belong to the game.

- **A control is known by its action.** Its words, its place and its order may change in every picture, the focus and a press stay with it. Two controls with one action in one window are a mistake, and `ui.twins()` names them.
- **A press meets the screen the player saw.** It is matched by its time with the last picture shown, not with one that is still being made.
- **A press counts once** and comes in order of time with everything else that was heard. Values such as `mut p.shake` change inside the call that shows them.
- When a control goes away, the focus moves to its neighbour. When a window opens, the game hears a release for all that it held.

The player takes what was heard with `ui.take()`: an `Order` of the game, a `Wish` for the player, a `Pass` for input that is not the interface's, and a `Spare` for a key that no control wanted while a window is open.

## Without the player

A program that does not use [aion.player](Player.md) makes a `Ui` and draws it itself:

```blood
let ui: aion.ui.Ui<Order> = aion.ui.Ui.new()
ui.load(aion.font.LETTERS)?
```

Then, for each picture:

```blood
ui.start(aion.ui.Host { size: [width, height], time, paused })
screen(mut ui)
ui.finish(mut frame.ink)
```

`ui.shown(at_us)` says when the picture reached the display, and `ui.hear(input, at_us)` hands over input as it comes. A renderer draws marks when the program holds the shaders of [`aion.shaders.ink`](../pkg/shaders/ink.blood), on a Mac those of [`aion.shaders.ink_metal`](../pkg/shaders/ink_metal.blood).

## What it costs

Processor time of one picture on a Ryzen 9 7950X, in microseconds, the median of 3,000 pictures and then of 6 runs:

| Screen | Nothing changed | A clock ticks | A number changes its width | Everything moves |
| --- | --- | --- | --- | --- |
| A HUD: a star, two texts, two buttons and two bars | 0.23 | 0.55 | | 1.7 |
| A menu of 40 buttons, a switch and a clock | 0.47 | 1.1 | 1.1 | 8.8 |
| 100 rows of 9 texts, 1,000 elements | 4.1 | 4.4 | 6.4 | 175 |

The first picture of a screen takes 0.1 to 0.6 ms.

Nothing is asked from memory after the first pictures. A page grows by about 45 KB packed, 10 of them the letters, and a Linux player by 0.15 MB. [A game without the interface](Player.md#a-game-without-the-interface) gets none of it.

A Radeon RX 7900 XTX draws 1,000 marks in 0.001 ms at 2560 by 1440, 10,000 in 0.01 and 100,000 in 0.11. While a text changes its size its letters come [from their curves](Marks.md#how-a-letter-is-drawn), and 10,000 take 0.06 ms. An M4 Max draws 1,000 in 0.03 ms, 10,000 in 0.06 and 100,000 in 0.18, and 10,000 from their curves in 0.17.

## Reading a screen

Tools and agents ask the interface instead of a picture: `ui.words()` lists every text, `ui.place(words)` answers where it stands, `ui.focus()` what has the focus, and `ui.unreached()` which controls no arrow leads to.

## What it does not do yet

- Sliders, text fields, choices, lists and scrolling are not built.
- Texts that need full shaping, such as Arabic, are [not supported](Glyphs.md#what-it-reads).
