# Glyphs

`aion.glyphs` reads TrueType outlines and turns them into 8-bit coverage. Its coverage, metrics and character maps have the bits fontdue 0.9.5 gives, because games compare HUD pixels with stored digests.

## Read a font

`Face.open(data)` reads the table offsets of a font file, or of the first font in a collection, and fails with an `Error` that names the missing table. A `Face` holds offsets only. `face.over(data)` joins it with the file's bytes again and costs nothing, so a game can map a system font, keep the map and the `Face`, and read outlines only when it needs a new glyph. Nothing is copied out of the file.

A `Font` answers `glyph(code)`, `advance(glyph)`, `kern(left, right)` and `units()` in font units, `joined(glyphs)` with the one glyph that stands for several, such as `fi`, or 0, and `outline(glyph)` calls a closure with each point and the transform that places it. Glyph 0 means the font has no such character.

## Draw a glyph

`Raster.trace(font, glyph)` takes the outline from a font. `begin(units)` and `dot(point)` take it from anywhere else, such as [packed letters](#pack-the-letters-of-a-game). After either one, `draw(em)` gives the `Metrics` at one pixel size and `coverage` calls a closure with the column, the row and the value of each pixel, row by row. The same trace can be drawn at many sizes. A `Raster` keeps its buffers, so a glyph no larger than an earlier one allocates nothing.

## Pack the letters of a game

`pack(data, codes)` turns a TrueType file into the letters that [the interface](Ui.md) and [marks](Marks.md) read. It keeps the characters in `codes`, their joined letters, the space between each two and the four shapes of the interface. Overlapping parts of a letter become one outline, so a letter that shines through has no seam. Run it once and keep the bytes with the game:

```blood
let letters = aion.glyphs.pack(std.sys.Fs.read("title.ttf")?, codes)?
std.sys.Fs.write("pkg/game/title.bin", letters)?
```

The packed letters are small, because they leave out all that a TrueType file repeats. The 202 characters of `aion.font.LETTERS` take 10.3 KB of a packed page instead of 12.6. Their points are the points of the file. Only a new corner, where two parts of a letter cross, goes to the nearest whole unit of the font, which is a 1,000th or a 2,048th of the size of the letters. A character that is not among them shows as `?`.

`Sheet.open(letters)` reads them at the start and answers `sign(code)`, `advance(sign)`, `kern(left, right)` and `outline(sign)`. [player-fonts](../pkg/player-fonts/main.blood) takes the letters from one TrueType file, draws four arrows and packs both with `Packer`.

## What it reads

Outlines come from `glyf`, with nested and transformed composites. Offsets can be short or long. Character maps are the Unicode ones in format 4 and format 12, at most four of them, and a later map wins.

The space between two letters comes from the pairs that the feature `kern` names in `GPOS`, where today's fonts keep them. Every lookup it names counts, whatever the script, and in each the first table that knows the pair. A font without them is asked for the first horizontal format 0 table in `kern`, in either the OpenType or the Apple layout. Joined letters come from the feature `liga` in `GSUB`.

It reads no rule that looks at more than two neighbours, places no marks over letters and sets every line from left to right. So scripts that need full shaping, such as Arabic, Hebrew with points, Devanagari and Thai, are not supported yet.

fontdue also applies a font's Macintosh maps as if they were Unicode, which gives the wrong glyph for characters such as `·` in Helvetica. `aion.glyphs` reads Unicode maps only.
