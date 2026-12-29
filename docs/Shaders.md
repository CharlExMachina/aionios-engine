# What a shader has to know

Start with [marble’s fur](../samples/marble/shaders/fur.blood) for a lit surface or [its meadow](../samples/marble/shaders/meadow.blood) for motion. The translator catches unsupported code. These details are up to you.

- `shade.soft` holds values up to about 100. Give a normal the length 1 before it goes into a `soft` field, or a very small or very large model leaves its range.
- Return from a vertex function only what the pixels read. A Mac keeps it in memory for every vertex of the frame.
- Give a loop constant bounds and at most 8 turns. A browser gets such a loop written out. Every loop that stays costs extra in Safari.
- Read textures in a small function and work out the rest before the call. Vulkan and the browser get such a function once for each texture.
