# Glyphs

`aion.glyphs` reads TrueType outlines and turns them into 8-bit coverage. Its coverage, metrics, character maps and kerning have the bits fontdue 0.9.5 gives, because games compare HUD pixels with stored digests. The player HUD and games share this one rasterizer.

## Read a font

`Face.open(data)` reads the table offsets of a font file, or of the first font in a collection, and fails with an `Error` that names the missing table. A `Face` holds offsets only. `face.over(data)` joins it with the file's bytes again and costs nothing, so a game can map a system font, keep the map and the `Face`, and read outlines only when it needs a new glyph. Nothing is copied out of the file.

A `Font` answers `glyph(code)`, `advance(glyph)`, `kern(left, right)` and `units()` in font units, and `outline(glyph)` calls a closure with each point and the transform that places it. Glyph 0 means the font has no such character.

## Draw a glyph

`Raster.trace(font, glyph)` takes the outline from a font. `begin(units)` and `dot(point)` take it from anywhere else, such as the player HUD's committed points. After either one, `draw(em)` gives the `Metrics` at one pixel size and `coverage` calls a closure with the column, the row and the value of each pixel, row by row. The same trace can be drawn at many sizes. A `Raster` keeps its buffers, so a glyph no larger than an earlier one allocates nothing.

## What it reads

Outlines come from `glyf`, with nested and transformed composites. Offsets can be short or long. Character maps are the Unicode ones in format 4 and format 12, at most four of them, and a later map wins. Pairs come from the first horizontal format 0 table in `kern`, in either the OpenType or the Apple layout.

fontdue also applies a font's Macintosh maps as if they were Unicode, which gives the wrong glyph for characters such as `·` in Helvetica. `aion.glyphs` reads Unicode maps only.

## A font for tests

`aion.glyphs.sample` builds a small font in memory, so a test needs no font file and no system font. It is a collection with short offsets, both character map formats, kerning pairs, and nested, scaled and rotated composites. Two of its characters, `·` and `’`, have no glyph.
