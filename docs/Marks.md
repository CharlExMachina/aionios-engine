# Marks: boxes, pictures and letters over a scene

A mark is one shape of a player interface: a box, a picture or a letter. All marks of a frame lie over everything else the frame shows. How much of each pixel a shape covers is worked out from the shape itself, so an edge is as clean at 2,000 pixels as at 10. Small letters that stand still are worked out once and kept.

[`aion.ui`](../pkg/ui/pen.blood) makes marks. [`aion.scene`](../pkg/scene/ink.blood) carries them in `Frame.ink`, and every renderer draws them.

```blood
let along = pen.line(mut letters, 0, "Lives", [20.0, 40.0], [1.0, 0.0], 24.0, [255; 4])
pen.put(aion.ui.box([30.0 + along, 22.0, 200.0 * health, 20.0], 6.0, 0.0, [230, 60, 60, 255], [0; 4]))
pen.hang(aion.ui.picture([20.0, 60.0, 64.0, 64.0], [0.0, 0.0, 1.0, 1.0], 8.0, [255; 4]), .Some(BADGE))
pen.lay(mut letters, mut frame.ink)
```

Places and sizes are pixels of the window, counted from its top left corner. `BADGE` is the place of a picture in `Assets.textures`. A later mark covers an earlier one.

| Word | Makes |
| --- | --- |
| `aion.ui.box(area, round, line, fill, rim)` | A box with corners of the radius `round` and a rim of the width `line` |
| `aion.ui.picture(area, source, round, color)` | A part of a picture, times a colour |
| `letters.load(font)` | The number of a font: `aion.font.LETTERS` or [letters of the game](Glyphs.md#pack-the-letters-of-a-game) |
| `pen.line(letters, face, words, at, way, size, color)` | A line of letters of the font `face` from `at` in the direction `way`. It answers how long the line is |
| `pen.lay(mut letters, ink)` | Hands the marks over and names those that differ from the last frame |

A game gets marks by listing `aion.ui` in its package. `aionios build` then puts their shaders into the program, and by them the renderer knows that marks can come. A game that draws marks and wants no [interface](Player.md#the-interface) of the player answers `Screen.is_own` with true.

## Colours

A colour is sRGB, as in any drawing program. Marks mix with the picture in light, so half white over black shows half the light of white. For this the picture under the marks is held to the range from black to white. A window on a bright display keeps the whole range, so a highlight shines through a see-through box. A still keeps it when `Ink.bright` is set.

The last pass writes the picture and the marks together. A window that shows no bright range and draws marks lets the graphics chip turn light into sRGB, which can move a colour by 1 of 255.

## Small letters

The strokes of a small letter are thinner than a pixel. Mixed in light alone, dark ones look pale and light ones look fat. So the shader bends the covered part `c` of a pixel to `c + w * c * (1 - c)`. The weight `w` follows the brightness of the letter: 1 for a dark one, 0 for a middle grey, -0.85 for a light one. Lines then carry as much ink as in a browser. The weight is whole up to a size of 16 pixels and fades out until 40. Larger letters keep the exact area. A pixel that is covered fully or not at all never changes.

## Small pictures

A picture may be drawn at any size. Smaller than it is, one read for each pixel would skip most of it, and a moving icon would sparkle. So the shader works out how many points of the picture lie under a pixel. Up to two in a row it reads 4 places, beyond that 16, spread over the pixel, from the smaller copy where at most four points in a row are left. It turns each into light before it adds them up. A picture at its own size or larger costs one read. A Radeon RX 7900 XTX fills 2560 by 1440 pixels with icons at an eighth of their size in 0.27 ms, against 0.09 with one read each.

Parts of one large picture need a gap between them, because a smaller copy mixes neighbours. A gap of 8 points is clean down to an eighth of the size.

## How a letter is drawn

`Letters` prepares an outline the first time a text needs it. Each curve is cut where it turns, and the pieces are sorted into bands. Overlapping parts became one outline when the letters were [packed](Glyphs.md#pack-the-letters-of-a-game). The exact area to the left of each piece, added up over the pieces a pixel touches, is what the letter covers of it. There are two ways to that sum:

| Letter | Way |
| --- | --- |
| Up to 64 pixels, level, on a whole row of pixels, at a size that has held for a picture | From memory: the processor works out the letter once, with 16 bits for each pixel, and the shader reads them |
| Larger, turned, moving, between two rows, or at a size that is new in this picture | From the curves: the shader works out each pixel in each picture |

Both give the same letter, to 2 of 255. A kept letter belongs to one size and is never stretched, so nothing blurs while a page zooms. Each size of a zoom is new, so its letters come from the curves, and the first picture that keeps the size has them from memory.

A level letter of up to 64 pixels on a whole row starts at the nearest eighth of a pixel, from memory or from the curves, so nothing jumps when a zoom stops. It stands at most a sixteenth of a pixel beside its exact place. All others stand exactly where they are asked to. [`aion.ui`](Ui.md) puts a text that stands still on whole rows and one that moves at its exact place.

A mark at the edge of a list that scrolls is cut there on a whole row of pixels. It carries how many rows at its top and bottom do not show.

At most 64 letters are worked out in one picture, the others come from the curves until their turn. On a Ryzen 9 7950X that takes 0.15 ms at a size of 12 pixels, 0.22 at 24 and 0.6 at 64. At most a million pixels are kept, in 2 MB. After that they start again from nothing.

`Frame.ink` holds the outlines and the kept letters in lists that grow at their end, so a renderer sends each letter once. Of the marks it sends those that changed. A frame whose marks stand still sends nothing.

A straight edge is exact, also where a box is thinner than a pixel. A round corner differs from the true area by at most 0.021 of a pixel from a radius of 4 pixels on, and by 0.041 at a radius of 2.

## Where they are drawn

| Target | Way |
| --- | --- |
| Metal | At the end of the pass that writes the window, through a view of it that takes light. [The shaders](../pkg/shaders/ink_metal.blood) let each pixel read its mark from the list, which a Mac does faster than handing the numbers over |
| Vulkan | At the end of the pass that writes the window. Where the display takes PQ codes, at the end of the light picture before it |
| WebGPU | At the end of the pass that writes the canvas. A game that wants marks draws every picture on a normal canvas through a view that takes light. A bright canvas holds light itself. Where a browser wants a bright canvas in sRGB codes, at the end of the light picture before it |

Smoothing by FXAA comes before the marks, so it never touches a letter.

## At the start

The marks have two shaders: one for all of them, and one without the curves for stretches of boxes, pictures and kept letters. A graphics driver compiles them once and keeps the result. No player waits for it: on macOS another core compiles them while the game loads, on Linux they are compiled beside the pictures, and a browser compiles them beside the other shaders of the page.
