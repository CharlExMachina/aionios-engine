# What a shader has to know

The translator refuses what a graphics chip cannot run and names the line. It lets these pass.

- `shade.soft` holds values up to about 100. Give a normal the length 1 before it goes into a `soft` field, or a very small or very large model leaves its range.
- Return from a vertex function only what the pixels read. A Mac keeps it in memory for every corner of the picture.
- Give a loop constant bounds and at most 8 turns. A browser gets such a loop written out. Every loop that stays costs extra in Safari.
- Read textures in a small function and work out the rest before the call. Vulkan and the browser get such a function once for each texture.
- What `raise` and `take` give back changes from run to run. Only the end result may depend on it.
- A kernel with `shade.wait_for_group()` also runs threads past the edge of its grid. Give it whole groups.
