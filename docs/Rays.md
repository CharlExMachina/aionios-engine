# Rays through a scene

[`aion.rays`](../pkg/rays/tree.blood) finds the first surface that a ray meets. Bounced light, mirrors and sound ask the same trees, so a form is kept once for all of them. The package needs no graphics chip with rays of its own and calls none.

The walk is one Blood file, [`aion.rays.walk`](../pkg/rays/shaders/walk.blood). A program calls it on the processor, and [`aion.shade`](Shaders.md) translates the same file for the chip. No other file of the package is a shader.

## Trees, stands and the yard

| Word | Is |
| --- | --- |
| `Piece` | Corners, triangles and a place. A tree is built from one or more of them |
| `Tree` | Boxes around the triangles of its pieces, and the triangles themselves on a grid of its own |
| `Wood` | All trees of a scene, one after the other in the same lists |
| `Stand` | A tree and the place where it stands |
| `Yard` | The boxes around all stands. It is the only list that changes when a model moves |

```blood
let wood = aion.rays.Wood.new()
let town = wood.add(aion.rays.Tree.of(pieces))
let bus = wood.add(aion.rays.Tree.of([piece]))
let stands = [aion.rays.Stand { tree: town, place: still, open: false }, aion.rays.Stand { tree: bus, place, open: false }]
let yard = wood.yard(stands)
```

Put every model that stands still and appears once into one tree. In Sponza that made 393 models one stand, and a chip then follows half again as many scattered rays a second as with a tree for each model, because their boxes overlap. A form that appears often, or that moves, gets a tree of its own and one stand for each place. A stand costs 64 bytes and the boxes above it.

`open` says that a form is seen from both sides, as `aion.scene.Mesh.open` does. It holds for a whole stand, so open and shut forms go into different trees.

`mark` is a number of the caller's own that the shader finds beside the stand, such as which form it is. It has 31 bits. The colour of the place lies in the lane after it.

Once a chip holds the lists, `wood.hollow()` keeps only what a yard needs, 17 KB a tree at most. A yard without stands is right too, and every ray leaves it.

A form that reaches across a whole town would make every ray walk its tree, wherever the ray goes. So the yard opens large trees: it takes the boxes inside them in place of the box around them, the largest first, up to 1,024 boxes more than there are stands. The answers keep every bit. In a town of 120 forms that each reach across it, with 2.5 million triangles, one core of an M4 Pro then follows 1.8 times as many scattered rays a second and 2.1 times as many toward the sun. A yard with a single stand is left as it is.

When a model moves, build the yard again and leave the trees alone. That took 0.45 ms on the same core for this town, and 0.5 ms for 393 stands.

## Asking

```blood
let met = aion.rays.walk.nearest(yard, wood.nodes, wood.blocks, ray, 0, false)
if met.side != aion.rays.walk.NOTHING {
    let found = wood.found(stands, yard, met)
    let up = aion.rays.walk.normal(yard, wood.blocks, met)
    let share = aion.rays.walk.shares(wood.blocks, met)
}
```

| Part of `Ray` | Means |
| --- | --- |
| `from` | Where it starts. The last lane is the least distance that counts |
| `toward` | Where it goes. The last lane is the greatest distance that counts |

Distances are in lengths of `toward`, so give it the length 1 to get metres. It may be any length but zero.

The number after the ray says which faces count: 0 for all, 1 for those whose front the ray sees, 2 for those whose back it sees. The front of a triangle is the side from which its corners run against the clock. The last argument is `true` when any hit will do, such as for a shadow or to learn whether two places hear each other. The walk then ends at the first one it finds.

| Part of `Met` | Means |
| --- | --- |
| `far` | The distance, or the greatest one when nothing was met |
| `side` | The triangle in the lists of the wood, or `NOTHING` |
| `stand` | Which stand of the yard. `Wood.found` gives its place in the list of stands |
| `u`, `v` | Where on the triangle. `shares` turns them into one share for each corner of the mesh's own triangle |

`across` is `normal` with the length of twice the triangle's size in the world, in square metres. A shader that picks one of the smaller copies of a picture asks for it.

To go on behind a surface, ask again with the same ray and a least distance just above `far`. To follow a bounce, start at the hit and lift the start a little off the surface along `normal`.

`Wood.found` names the stand, the piece of its tree and the triangle of that piece, counted as in `indices`. From there a caller reads whatever it keeps for a triangle, such as a colour or how much sound the material swallows.

The trees and the answers have the same bits on every processor, because they are made of sums, products, quotients and square roots alone. So a replay hears the same echoes. A graphics chip may round the last bits of a distance its own way.

## What it costs

Measured on an M4 Pro. Sponza has 262,267 triangles.

| | Sponza | A street of 6,836 triangles |
| --- | --- | --- |
| Trees and yard | 7.6 MiB, 30.5 bytes a triangle | 0.19 MiB, 29.6 bytes a triangle |
| Building, one core | 54 ms | 1.1 ms |
| Rays from the eye, one core | 2.4 million a second | 5.0 million a second |
| Scattered rays, one core | 1.7 million a second | 3.8 million a second |
| Any hit toward the sun, one core | 3.5 million a second | 5.7 million a second |

Measured on a PC, in million rays a second. The hall is one of 223,368 triangles, nearly all in one tree. The town has 10,021 stands of 24 forms and 6.8 million triangles. Both pictures ask 1920 by 1080 rays.

| | Hall, one core of a Ryzen 9 7950X | Town, the same core | Hall, Radeon RX 7900 XTX | Town, the same card |
| --- | --- | --- | --- | --- |
| Rays from the eye | 2.6 | 1.9 | 1,645 | 1,571 |
| Scattered rays | 2.6 | 2.0 | 1,308 | 901 |
| Any hit toward the sun | 5.3 | 3.7 | 3,247 | 3,003 |

The walk sorts the boxes of a node and the sides of a block in four lanes. The lesser of two single numbers has to be right for a number that is none, which takes a processor about ten steps and a branch. For four lanes at once it is one step.

`Tree.of` reads nothing but its arguments, so several can be built at once on different threads.

## How a tree is kept

All lists hold rows of four `u32`, because a shader reads such a list at any place on every target.

A node takes four rows. The first three hold the lower and upper bounds of its four boxes along x, y and z, 16 bits each. The fourth names the children. The highest three bits say what a child is: 0 for a node, 1 to 3 for that many blocks, 7 for a stand. `NOTHING` marks an empty place.

A block takes two rows. It holds two triangles that share an edge, or one alone. Each of its four corners has 21 bits for each axis on the grid of the tree, so a tree 30 metres wide places a corner to 0.015 mm. The last four bits say how the two triangles were turned.

The yard begins with four rows that say how the world becomes its grid and where the walk starts. With a single stand that is the stand itself. The nodes over the stands follow, then the stands. A stand takes four rows: three that turn a place in the world into one on the grid of its tree, and one that names the first node, the stand and whether it is open. An opened stand takes four rows for each box that it was opened into, and they differ in the first node alone.

The walk keeps up to 96 children for later. The builder never makes a tree or a yard that needs more, whatever the shape of the forms.

## No ray slips between two triangles

Rays that leave a closed room carry light and sound through its walls, so the walk promises that none does.

It lays the four corners of a block on a plane across the ray and asks for each side on which hand the ray passes. Two neighbours store the same numbers for a shared corner. Seen from the other triangle a side runs the other way, which turns the sign of the answer and changes nothing else, so a ray that is outside one of them is inside the other. A ray that meets the side itself hits both.

That needs every product to be rounded on its own. On the processor it always is, and on a chip [`shade.unfused`](Shaders.md) says so. The distance to the surface may be rounded in any way, because it does not decide what is hit.

The boxes must not lose such a ray either. The start of a ray is rounded when it is brought onto the grid of a tree, so each box is one step of the fine grid wider than its triangles before it is rounded outward to 16 bits, and a tree leaves one step of 16 bits free around itself.

A closed box of twelve triangles was asked with 2,073,600 rays from its inside toward its sides. None left it on a Ryzen 9 7950X, with Vulkan on a Radeon RX 7900 XTX, or with WebGPU in Chromium and Firefox on the same card. Both browsers gave the answers of Vulkan to the last bit. None left it on an M4 Pro either: on one core, with Metal in each of its three ways to compile, or with WebGPU in Safari's engine and in Chromium. Without `shade.unfused` 3,965 rays left the box in each browser on the PC.

Two things are not promised:

- Two stands have a grid each. Walls that must be shut together belong into one tree.
- A small model far from the middle of the world has a fine grid, and the 32 bits of a ray's start are coarser than that. Its outline is then off by as much, which was up to 0.07 mm for models 500 metres from the middle. Its surfaces stay shut.
