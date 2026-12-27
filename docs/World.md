# What a world leaves to you

[aion.world](../pkg/world/world.blood) lights, shades and simplifies what a game draws. Nothing warns you about these.

- `draw_instances` lends transforms that still hold what an earlier frame left there. Write all of them.
- `draw_animated_instances` trusts the bounds that you give it. An instance outside them vanishes when they leave the view. Give the mesh the size at which it is drawn, because the world does not see what the function makes of it.
- Draw the instances of a mesh in the same order in every frame. In another order every shadow is cast again and TAA smears.
- Build a floor or a roof from parts of at most 60 meters. The sun shines through one triangle that is much longer. `ground` has no end, so put nothing under it.
- Leave a millimeter between flat things that lie on each other.
- A texture is ready soonest when its sides are powers of two. Every core then decodes a JPEG that went through `jpegtran -restart 1`.

These are its limits:

- The nearest 128 lights in view shine, and the nearest 64 of them cast shadows. Light comes through walls from the others.
- Light does not take on the color of the walls that it comes from. Only smooth surfaces reflect their neighbors, and only with `environment.reflections`.
- Glass casts no shadow. Glass with a thickness bends what stands behind it once where the light enters and once where it leaves, but not the glass behind it. Two panes that cross lie one in front of the other, and glass that moves lies in front of glass that stands.
- A mesh with `alpha_mask` is there or not at each pixel, and lets no light through.
- Ambient occlusion knows what the camera sees, and roofs. A wall outside the frame gives none.
