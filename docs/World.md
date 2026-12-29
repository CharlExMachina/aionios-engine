# Drawing a world

- Fill every transform from `draw_instances`. Buffers retain old data.
- Keep the mesh inside `draw_animated_instances` bounds or it can vanish.
- Keep instance and lamp order stable to reuse shadows and avoid TAA smears.
- Split floors and roofs every 60 meters to prevent light leaks. Keep everything above `ground` and parallel surfaces a millimeter apart.
- Power-of-two textures load fastest. All cores can decode JPEGs made with `jpegtran -restart 1`.
- Use `Material.fur`, `Mesh.set_hair` or `Assets.add_fur` on rigged models.
- `World.occlusion_culling` defaults on for dense rigid meshes at all detail levels. Hair culls separately.
- Set `Mesh.label` to find a mesh in `aionios profile gpu --explain -- --workload` on Metal.
- Rebuild older packs for edition 16.

## Lighting

- Soft shadows need `ShadowSettings.new().with_area_shadows()` and `LightShape.new(radius)` with a positive radius.
- Set color intensity with `world.environment.set_saturation(1.1)`.
- Check `aion.graphics.supports_global_illumination(view)` and call `world.environment.set_gi(strength)` (0 to 1). Lower `world.gi_budget` to spread updates over more frames. Light settles slowly and can leak through thin walls.
- High keeps 128 lights, Medium 32 and Low 8. Medium omits reflections. Low also omits GI.
- Transparent meshes neither cast shadows nor refract. They sort as whole objects, moving ones first. `Mesh.with_alpha_mask()` gives full coverage or none.
- Ambient occlusion sees the camera view and roofs.
- Clouds repeat every 12.8 km. Water and polished surfaces reflect the sky.
