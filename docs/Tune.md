# Tune

[aion.tune](../pkg/tune/tune.blood) makes one list of the values that a maker turns by hand, such as how high a cat jumps or how thick the mist is. A panel of sliders and an editor read the same list. Each value is said once, in the struct that holds it.

```blood
@derive(Copy, aion.tune.Tune)
pub struct Feel {
    @aion.tune.Tune(eye: "How high the cat jumps", from: "0.5", to: "6", unit: "m")
    pub apex: f32 = 2.4
    @aion.tune.Tune(eye: "The cat may jump once more in the air")
    pub twice: bool = false
    @aion.tune.Tune(eye: "The colour of the dust under its paws")
    pub dust: [u8; 4] = [200, 180, 150, 255]
    @aion.tune.Tune(eye: "What the cat does while it waits")
    pub waits: Dance = .Sway
}

@derive(Copy, aion.tune.Tune)
pub enum Dance { Still, Sway, Spin }
```

The game reads `feel.apex` as before. The struct stays plain data, and a game that never asks for the list holds none of it.

## What a field says

| Word | Says | Without it |
| --- | --- | --- |
| `eye` | One sentence for the person who turns it: what changes on the screen | The build stops |
| `from`, `to` | The range of a number, in quotes: `"0.5"` | 0 to 1 |
| `unit` | The unit of a number, such as `m` | No unit |
| `doubling` | `true` when equal steps of a slider should double the value and not add to it, as with brightness. The range has to begin above 0 | `false` |

The build stops when a number starts outside of its range and when a range does not fit the type. The message names the field and the reason.

| Type of the field | Kind of the value |
| --- | --- |
| `f32` | `Number` |
| `u8`, `u32`, `i32` | `Number`, and the row says `whole`. The range ends at 16,777,216 at most |
| `bool` | `Switch` |
| `[u8; 4]` | `Colour`: red, green, blue and alpha as in a picture |
| An enum of bare names that derives `Tune` | `Choice`: the position of the name in the row's `names` |
| A struct that derives `Tune` | One row for each of its fields, named with a dot: `air.mist`. The field itself says nothing |
| An `Option` of such a struct | A `Switch`, and the rows of the struct while it is on. Each of its values starts at the default, or without one at the end of its range nearest to 0 |

## The list

`start` is the value that a row goes back to: the defaults, a preset, or what the game says itself. So a field needs no default.

| Function | Does |
| --- | --- |
| `list(values, start)` | Returns a `Row` for each value: its name, what it is now, its start, range, names, unit, sentence and whether it doubles |
| `refresh(values, start, mut rows)` | Brings a list that is kept up to date. It asks for no memory while the list shows the same struct and the names have 23 letters at most. A list of another struct becomes the right one |
| `set(mut values, name, to)` | Changes one value |
| `take(mut values, changes)` | Changes several values, all of them or none |

A change that does not fit fails with `Refused`, which holds the name and the reason, and nothing changes: a number outside of the range or none at all, a part of a whole number, another kind, an unknown name, a name said twice.

A whole panel is one loop over the list. It never names a field, so a new field in `Feel` shows up by itself:

```blood
aion.tune.refresh(feel, Feel {}, mut p.rows)
for row in p.rows {
    let to: aion.tune.Value = match row.value {
        .Number(now) => .Number(my_slider(row.name, now, row.low, row.high, row.whole, row.unit)),
        .Switch(on) => .Switch(my_switch(row.name, on)),
        .Colour(ink) => .Colour(my_colour(row.name, ink)),
        .Choice(at) => .Choice(my_menu(row.name, at, row.names)),
    }
    if to != row.value { aion.tune.set(mut feel, row.name, to)? }
}
```

A game with [`aion.ui`](Ui.md#turning-the-values-of-a-game) has this panel ready: `ui.tune(mut p.feel)`.

## As text

`write(rows)` gives one line for each row, and `read(text)` gives the changes that `take` makes. A file, a message from another program and a person all write the same:

```text
apex = 2.6
twice = on
dust = #c8b496
waits = Spin
```

```blood
aion.tune.take(mut feel, aion.tune.read(text)?)?
let changed = [row.clone() for row in aion.tune.list(feel, Feel {}) if row.value != row.start]
let text = aion.tune.write(changed)
```

A colour is `#rrggbb`, or `#rrggbbaa` with its alpha, in hexadecimal digits. Every number comes back as it was, to the last bit.

Values that decide what happens in a game belong to its state, so a change of them has to come in as a [command](Session.md). Otherwise a replay does not repeat it.
