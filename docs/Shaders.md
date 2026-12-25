# What a shader has to know

The translator refuses what a graphics chip cannot run and names the line. It lets these pass.

- Read a picture with `sample` before a branch that depends on the pixel, not inside it. Inside, one card draws what you meant and another draws dots. `sample_level` and `read` work anywhere.
- `shade.soft` holds values up to about 100. Give a normal the length 1 before it goes into a `soft` field, or a very small or very large model leaves its range.
- Return from a vertex function only what the pixels read. A Mac keeps it in memory for every corner of the picture.
- Give a loop constant bounds and at most 8 turns. A browser gets such a loop written out. Every loop that stays costs extra in Safari.
- Read textures in a small function and work out the rest before the call. Vulkan and the browser get such a function once for each texture.
