# Tune

[aion.tune](../pkg/tune/tune.blood) makes one list of the values that a maker turns by hand, such as how high a cat jumps or how thick the mist is. A panel of sliders, an editor and a test all read the same list. Each value is said once, in the struct that holds it.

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

The written default is the value that a field starts with. The build also stops when a field has none, when a number starts outside of its range, and when a range does not fit the type. The message names the field and the reason.

| Type of the field | Kind of the value |
| --- | --- |
| `f32` | `Number` |
| `u8`, `u32`, `i32` | `Number`, and the row says `whole`. The range ends at 16,777,216 at most |
| `bool` | `Switch` |
| `[u8; 4]` | `Colour`: red, green, blue and alpha as in a picture |
| An enum of bare names that derives `Tune` | `Choice`: the position of the name in the row's `names` |
| A struct that derives `Tune` | One row for each of its fields, named with a dot: `air.mist`. The field itself says nothing |

## The list

| Function | Does |
| --- | --- |
| `list(values)` | Returns a `Row` for each value: its name, what it is now, its start, range, names, unit and sentence |
| `refresh(values, mut rows)` | Brings a list that is kept up to date. It asks for no memory while the list shows the same struct and the names have 23 letters at most. A list of another struct becomes the right one |
| `set(mut values, name, to)` | Changes one value and returns `true`. A number outside of the range becomes the nearest end, and a whole one is rounded. An unknown name, another kind and a number that is none return `false` and change nothing |

A whole panel is one loop over the list. It never names a field, so a new field in `Feel` shows up by itself:

```blood
aion.tune.refresh(feel, mut p.rows)
for row in p.rows {
    let to: aion.tune.Value = match row.value {
        .Number(now) => .Number(my_slider(row.name, now, row.low, row.high, row.unit)),
        .Switch(on) => .Switch(my_switch(row.name, on)),
        .Colour(ink) => .Colour(my_colour(row.name, ink)),
        .Choice(at) => .Choice(my_menu(row.name, at, row.names)),
    }
    if to != row.value { let _ = aion.tune.set(mut feel, row.name, to) }
}
```

`aion.tune.set(mut feel, row.name, row.start)` puts a value back to its start.

Values that decide what happens in a game belong to its state, so a change of them has to come in as a [command](Session.md). Otherwise a replay does not repeat it.
