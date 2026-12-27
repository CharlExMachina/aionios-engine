# Drawing a world

- Fill every transform from `draw_instances`. The buffer can hold earlier frames.
- Give `draw_animated_instances` bounds that cover the mesh at its drawn size. When the bounds leave the view, the mesh vanishes.
- Keep instance order stable. Reordering can redraw every shadow and smear TAA.
- Keep floor and roof sections under 60 meters. Longer triangles can leak sunlight. Nothing belongs below `ground`.
- Leave a millimeter between parallel surfaces.
- Textures with power-of-two sides load fastest. All cores can decode a JPEG prepared with `jpegtran -restart 1`.
- Grow strands with `Material.fur`, supply a groom with `Mesh.set_hair` or use `Assets.add_fur` on a model with bones.
- `World.occlusion_culling` defaults to true. Dense rigid meshes can use it with automatic levels of detail. Hair chooses visible strands separately.

## Lighting

- Set `world.environment.gi = 1.0` for bounced light. Lower `world.gi_budget` to spread updates across more frames. Light takes time to settle and can leak through thin walls.
- Check `aion.world.supports_global_illumination(view)` for renderer support. GI defaults to zero.
- High keeps up to 128 lights, Medium 32 and Low 8. Medium omits `environment.reflections`. Low also omits GI.
- Transparent meshes cast no shadow and do not refract. Crossing meshes sort as whole objects, moving ones first.
- `alpha_mask` gives each pixel full coverage or none.
- Ambient occlusion sees the camera view and roofs.
- Clouds repeat every 12.8 km. Water and polished surfaces reflect the sky.
