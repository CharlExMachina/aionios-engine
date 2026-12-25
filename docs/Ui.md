# The interface of a game: words, controls, windows and settings

`aion.ui` is the engine's own interface. A game says what its screen shows, anew for every picture, in the order it reads. The engine keeps the last screen, compares, and touches only what differs. It works with a mouse, a finger, a keyboard and any number of controllers. The [player](Player.md#the-interface) holds it, hands it the input and shows the pause window with it.

A game that names `aion.ui` in its sources gets the interface. A game that does not name it gets a program without it: no code, no letters and no shaders of it.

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
| `picture(picture)` | A picture of `Assets.textures`. Say the sizes of the pictures once with `ui.know` |
| `space()` | Nothing, and it takes the room that is left |
| `button(words, action)` | A button that orders `action` from the game |
| `ask(words, wish)` | A button that asks the player for `Resume`, `Pause`, `Restart`, `Next`, `Help`, `Quit`, `Sound` or `Bright`. The last two are switches that show how things stand. A game without `aion.audio` has no sound, so there `Sound` shows nothing |
| `set(words, mut value, to)` | A button that gives a value of the screen another one, for example to open a window |
| `toggle(words, mut on)` | A switch |
| `slider(words, mut value, low, high)` | A track with a knob, and the value beside it. `slider_as` takes a `Scale` with steps or doubling, and a unit |
| `choice(words, mut value)` | One of the names of an enum that derives `std.Name` and `std.Variants`, with an arrow on each side |
| `choice_of(words, mut at, names)` | One of the `names`, by its place |
| `field(words, mut text)` | A line to type in |
| `page(words, mut text)` | Four rows to type in. `page_as` says how many. A longer text scrolls |
| `close(words)` | A button that closes the window it stands in |

These hold others:

| Call | Holds |
| --- | --- |
| `row`, `column` | Things side by side, or below each other |
| `panel` | A column on a ground of its own |
| `pick(mut chosen, to)` | Things that together are one button. A press gives `chosen` the value `to`, and the one that is chosen stands out |
| `scroll` | A column that scrolls where it finds no room. A window scrolls by itself |
| `list_by(items, high, key)` | A row of the height `high` for each item. `key` says what stays the same about an item when the list changes its order |
| `at(place)` | Things at one of nine places of the screen |
| `over(point)` | Things over a point of the scene, through the camera of `ui.look(eye)` |
| `player(slot, of)` | The part of the screen of one player, played with that player's controller |
| `menu(title)`, `window(title, mut open)` | A window in the middle. It takes the input as long as it is there |
| `paused(title)`, `help(title)` | The window while play is paused, and the one for the keys. Without them the player shows its own |

## How it looks

Every call has a second form that ends in `_as` and takes a `Look` first. A `Look` says only what differs:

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

Sizes are units, not pixels. A window is at least 1110 units wide and 620 high, whatever its pixels, so one layout fits a small window and a 4K display. The stage of a phone is about 470 wide and as high as its shape gives, because letters and buttons have to be [read and touched](WebPlayer.md#input) there. Two groups in the top corners need to fit into that. `Host.text` makes everything larger for a player who wants that. Letters, corners and shapes come from their outlines and stay exact at any size, see [Marks](Marks.md). `ui.since(start, seconds)` runs from 0 to 1 for something that moves in.

## The picture beside the words

`view.free` is the part of the picture that no panel of the game covers. Its `left`, `top`, `right` and `bottom` are shares of the picture, from 0 at the top left to 1. A game that keeps something in sight measures nothing itself:

```blood
let low = (1.0 - view.free.bottom) * 6.0
p.world.look([x, 2.6 - low, 9.0], [x, 1.4 - low, 0.0])
```

Each panel at an edge or a corner takes the strip that costs the picture the least, so a line in a corner takes a strip along the top and not a column. What stands in the middle, over a point of the scene or in a window takes nothing, and neither do the player's own words. The part glides to its new size in about half a second when a panel comes or goes, so a camera can use it as it is. It is the whole picture in a still or movie without words, in a game without the interface and in the parts of a screen that `player` shares out.

[The marble](../pkg/world-sample/sample.blood) lifts its picture above the hint at the bottom this way.

## Lists and text

```blood
ui.field("Search", mut p.search)
ui.list_by(p.songs, 36.0, { song => song.id }) { mut ui, song =>
    ui.pick(mut p.chosen, song.id) { mut ui => ui.text(song.name) }
}
```

A list makes only the rows that can be seen, so 100,000 of them cost no more than the 20 on the screen. The wheel scrolls it, a finger drags it and lets it glide, the bar at its side can be pulled, and the focus takes it along. The arrows go from row to row where each holds a `pick`. Page Up, Page Down, Home and End turn it further, and the focus stays in the list, at its place on the screen.

A field takes the letters before any key of the game or the player gets them. The arrows, Home and End move the caret, with Shift they mark, and Control, Option or Command take a word or all of it. A click sets the caret, a double click marks a word and a drag marks what it passes. Control or Command with `A`, `C`, `X` and `V` marks everything, copies, cuts and pastes. In a window Enter presses the button after the field, so a field and an `Open` need no more, and Escape closes the window. Outside of a window both leave the field. In a `page` Enter begins a new line.

## Settings

One line shows the settings that every game needs. Another line opens them:

```blood
ui.set("Settings", mut p.settings, true)
ui.settings(mut p.settings)
```

The window has rows for the picture quality, the smooth edges, VSync, the bright display, the full screen, the sound, the loudness of everything and of each [group of sounds](Audio.md#groups) that the game played, and the keys. A row whose thing this game or this computer does not have is not there. The player carries out what is chosen, and keeps the quality, the edges, VSync, the loudness and the keys for the next start, and in a native window the sound too. A page starts without sound, because a browser asks for a press first. The bright display is on again at the next start. The [pause window](Player.md#the-interface) of a game that writes none has a button for it.

A game adds rows of its own, takes single rows into a window of its own, or leaves the whole thing out:

```blood
ui.settings_with(mut p.settings) { mut ui => ui.toggle("Shake the screen", mut p.shake) }

ui.window("Sound", mut p.sound) { mut ui =>
    ui.setting(.Loudness)
    ui.setting_as(aion.ui.Look {}, "The band", .Music)
}
```

`ui.keys()` shows each control with its keys as buttons. A press on one waits for the next key, and that key then does what the old one did. The two change places, so no control is left without a key. `Usual keys` brings back what the game says. The game hears its own keys as before and knows nothing of it.

## Turning the values of a game

A struct that derives [`aion.tune.Tune`](Tune.md) gets a panel in one line:

```blood
ui.tune(mut p.feel)
```

Each number is a slider with its range and unit, each `bool` a switch, each enum a choice and each colour unfolds into red, green, blue and alpha, with the sentence of the field below it. A new field shows up by itself. Outside of a window the panel stands at the top right, inside of one it is part of it. `Back to the start` brings back the defaults of the struct, and `ui.tune_from(mut p.feel, start)` those of a preset.

## Input

The first window from the top takes the input of its player: the arrows, Tab, Enter, Space and Escape, or the stick, the cross and the buttons of a controller. The focus goes to the next control in the direction pressed. On a slider and a choice Left and Right change the value, and on a toggle Left is off and Right is on. Without a window only the pointer reaches controls, and keys and controllers belong to the game.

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

Processor time of one picture on a Ryzen 9 7950X, in microseconds, the median of 3,000 pictures and then of 3 runs:

| Screen | Nothing changed | A clock ticks | A number changes its width | Everything moves |
| --- | --- | --- | --- | --- |
| A HUD: a star, two texts, two buttons and two bars | 0.33 | 0.71 | | 2.1 |
| A menu of 40 buttons, a switch and a clock | 0.59 | 1.0 | 1.3 | 6.0 |
| 100 rows of 9 texts, 1,000 elements | 4.6 | 5.0 | 7.1 | 174 |

| Screen | Nothing changed | It is used |
| --- | --- | --- |
| A window of six sliders, four switches, a choice, a field and a page | 0.51 | 1.5 while a slider moves |
| A list of 100,000 rows, 20 of them on the screen | 0.92 | 17 while it scrolls |
| A tune panel of eight values | 1.1 | 2.0 while a value changes |

The first picture of a screen takes 0.1 to 0.6 ms.

Nothing is asked from memory after the first pictures, except by a tune panel, which asks 16 times for each one. A page grows by about 79 KB packed, 10 of them the letters, and a Linux player by 0.3 MB. [A game without the interface](Player.md#a-game-without-the-interface) gets none of it.

A Radeon RX 7900 XTX draws 1,000 marks in 0.001 ms at 2560 by 1440, 10,000 in 0.01 and 100,000 in 0.11. While a text changes its size its letters come [from their curves](Marks.md#how-a-letter-is-drawn), and 10,000 take 0.06 ms. An M4 Max draws 1,000 in 0.03 ms, 10,000 in 0.06 and 100,000 in 0.18, and 10,000 from their curves in 0.17.

## Reading a screen

Tools and agents ask the interface instead of a picture: `ui.words()` lists every text, `ui.place(words)` answers where it stands, `ui.focus()` what has the focus, and `ui.unreached()` which controls no arrow leads to.

## What it does not do yet

- An [input method](WebPlayer.md#input), as for Chinese or Japanese, does not write into a field, and a phone shows no keyboard for it.
- What is copied in a window of macOS or Linux can be pasted in the same game, and not in another program. A page copies to other programs and pastes from them.
- The buttons of a controller cannot be changed, only the keys.
- All rows of a list have one height.
- Texts that need full shaping, such as Arabic, are [not supported](Glyphs.md#what-it-reads).
