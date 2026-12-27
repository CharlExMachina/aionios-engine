# What a world leaves to you

[aion.world](../pkg/world/world.blood) lights, shades and simplifies what a game draws.

- Fill every transform from `draw_instances`. The buffer can hold earlier frames.
- Give `draw_animated_instances` bounds that cover the mesh at its drawn size. When the bounds leave the view, the mesh vanishes.
- Keep instances in the same order across frames. Reordering can redraw every shadow and smear TAA.
- Keep floor and roof sections under 60 meters. Longer triangles can leak sunlight. Nothing belongs below `ground`.
- Leave a millimeter between parallel surfaces.
- Textures with power-of-two sides load fastest. All cores can decode a JPEG prepared with `jpegtran -restart 1`.
- Set `Material.fur` to grow strands or supply a groom with `Mesh.set_hair`. Use `Assets.add_fur` on a model with bones.
- `World.occlusion_culling` defaults to true. Dense rigid meshes can use it with automatic levels of detail. Hair chooses visible strands separately.

## Limits

- The nearest 128 lights in view shine. The nearest 64 cast shadows. Others can shine through walls.
- Walls do not tint indirect light. Only smooth surfaces reflect nearby objects with `environment.reflections`.
- Transparent meshes cast no shadow and do not refract. Crossing meshes sort as whole objects, moving ones in front of static ones.
- `alpha_mask` gives each pixel full coverage or none.
- Ambient occlusion sees the camera view and roofs.
- Clouds repeat every 12.8 km. Water and polished surfaces reflect the sky.
