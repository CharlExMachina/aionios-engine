# Drawing a world

Start with [the block](../samples/empty/game.blood). Build meshes in `stage`, then draw them by index in `frame`.

- Fill every `draw_instances` transform. Buffers retain data.
- Keep the mesh inside `draw_animated_instances` bounds or it can vanish.
- Keep instance and lamp order stable for shadow reuse and TAA.
- Split roofs and floors every 60 m to stop light leaks. Stay above `ground`. Leave 1 mm between parallel surfaces.
- Power-of-two textures load fastest. For parallel JPEG decoding use `jpegtran -restart 1`.
- Use `Material.fur`, `Mesh.set_hair` or `Assets.add_fur` on rigged models.
- `World.occlusion_culling` defaults on for dense rigid meshes at all levels. Hair culls separately.
- Set `Mesh.label` to find a mesh in `aionios profile gpu --explain -- --workload` on Metal.
- Rebuild older packs for edition 16.

## Lighting

- Soft shadows need `ShadowSettings.new().with_area_shadows()` and `LightShape.new(radius)` with a positive radius.
- Adjust color with `world.environment.set_saturation(1.1)`.
- Check `aion.graphics.supports_global_illumination(view)` and call `world.environment.set_gi(strength)` (0 to 1). Lower `world.gi_budget` for slower updates. Light can leak through thin walls.
- High keeps 128 lights, Medium 32 and Low 8. Medium omits reflections. Low also omits GI.
- Transparent meshes cast no shadows and do not refract. They sort whole, moving first. `Mesh.with_alpha_mask()` gives full coverage or none.
- Ambient occlusion sees the camera view and roofs.
- Clouds repeat every 12.8 km. Water and polished surfaces reflect the sky.
