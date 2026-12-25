# Models from a file

A game opens a model that an artist exported from Blender or another 3D program, and it stands in the [world](World.md) like any other form. The file is a glTF 2.0 file in one piece, a `.glb`. Put it into `files` of `aionios.json` and write one line in `stage`:

```blood
pub fn stage(mut files: aion.scene.Files) -> Art fails { aion.scene.Error } {
    let stock = aion.world.Stock.new([], [])
    let street = stock.open(mut files, "street.glb")?
    Art { stock, street }
}
```

`street` is an `aion.world.Model`, a small value that the view copies beside its world. Every picture then draws it where the game wants it, as often as it wants:

```blood
world.draw_model(street, aion.world.at([0.0, 0.0, 0.0]))
```

A stock may hold forms of its own and several models. The forms of the game keep their numbers.

| System | Opens models |
| --- | --- |
| macOS, Linux | Yes |
| Browser | No. `aionios build --web` refuses a game with a `.glb` in its `files` and says so |

## A slider for a material

`stuff` finds a material by the name it has in the file and changes it while the game runs. The change shows in the next picture and costs nothing beyond it.

```blood
world.stuff(street, "Bricks") { mut finish =>
    finish.rough = 0.4
    finish.tint = [255, 220, 200, 255]
}?
```

A `Finish` has `rough`, `metal`, `glow`, `deep` and `tint`. It starts with what the file says. Where the material has a picture for roughness and metal, `rough` and `metal` multiply it. `glow` is how much light the material gives off, and 0 turns it off. `deep` is how steep its bumps are. A name that the file does not have is refused with the names that it has.

## Motions

A motion is found once by the name it has in the file, in `stage`, and played as often as the game wants:

```blood
let fox = stock.open(mut files, "fox.glb")?
let run = stock.cycle(fox, "Run")?
let leap = stock.once(fox, "Leap")?
```

```blood
world.play_model(fox, place, [(run, t)])
```

`cycle` begins again when it is over, and `once` stays at its last moment. `run.seconds` is how long it takes. A name that the file does not have is refused at the start of the game with the names that it has. `draw_model` shows the model at rest, as the file shows it.

A file often keeps the motions of separate parts apart, such as a door and a fan. Give all that shall play at the same time. A part that none of them moves rests, and a part that two of them move follows the later one:

```blood
world.play_model(house, place, [(open, t - since), (turn, t)])
```

`world.blend_model(fox, place, (walk, t), (run, t), share)` goes from one motion to another as [`blend`](World.md#clips) does. A model that plays costs the processor and the graphics chip what a [clip](World.md#clips) costs, and takes as much memory: 48 bytes for each joint and moment. All motions of a file may take 128 MiB, and the build says so when they take more.

A motion has a moment at every key of the file, so a pose that an artist set is drawn as it was set. A key that jumps has two, one before it and one after. Between two keys the chip goes in a straight line. Where a fast turn or a curve would leave that line by more than 0.2 % of the length of what moves, the build adds moments. Where keys come more than 24 times a second, it leaves out those that the straight line meets as closely.

## What a file may hold

- Many materials on one mesh, and parts without a material, which get the plain one of glTF.
- Colour pictures as PNG, JPEG or WebP, with a colour for the whole material and colours for each corner.
- See-through parts as holes: `MASK` with its cutoff. `BLEND` is drawn as holes too: far away it is as thin as its alpha says, and close by it ends where it is half there. A material that is less than half there as a whole, such as the glass of a window, is not drawn at all. The alpha of the colours of single corners is not drawn.
- Both sides of a surface, where the material asks for them.
- Nodes in nodes, turned, moved, scaled and mirrored. A mesh that stands in several places is held once and drawn in each of them, when that saves more than 64 KiB.
- Points in floats or packed whole numbers, sparse columns, and pictures that are moved, turned or scaled on their surface.
- Pictures of roughness and metal, normal maps, which the engine calls [bumps](World.md#forms), and pictures of glow, with the colour and the strength that the material gives them.
- Skins, and motions of joints and of whole nodes, in steps, straight or along curves. A corner may hang on four joints. Of more it keeps the four strongest.

What glows lights nothing around it, so put a [`lamp`](World.md) there. Shapes that change into other shapes keep their first one.

What a file asks for and the engine does not draw is one line in the report that the program prints at its start, with the names of the materials or nodes. It never stops the game. A file that is broken is refused by `aionios run` and `aionios build`, with the name of the file and what is wrong with it.

## The pack

The program that ships does not hold the `.glb`. `aionios` turns it into a [pack](../pkg/pack/table.blood) with everything ready for the graphics chip, so that a start only reads, unpacks and hands over:

- Pictures of 512 by 512 texels or more, with sides that are multiples of 4, are BC7 with all their smaller sizes. Others keep their texels.
- Each material is one shape. A shape of more than 16,384 triangles is cut into parts by place, so that the parts out of view are not drawn. No triangle is left out and none is changed.
- The levels of all pictures up to 512 texels lie together at the front with the shapes, and the larger ones behind them, each in a block of its own.
- Everything lies in pieces of 256 KiB, each pressed with zstd where that makes it smaller. Every core opens some of them.

The packs lie in the build cache of the game, one for each file. A file that did not change costs nothing at the next build. In a file that did change only the changed pictures are made again. The same file gives the same bytes. A game that lists no `.glb` holds nothing that reads a pack.

The first start of a new game on a Mac takes longer, because macOS reads the whole program once before it runs: about half a second for every 100 MB. Every later start is as fast as the pack allows.

A program of a game's own provides [`aion.scene.Shelves`](Packages.md#what-a-game-writes): `aion.scene.NoShelves`, or `aion.pack.disk.Disk` when it opens models.
