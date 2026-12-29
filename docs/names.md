# Upgrade a game

Keep `aionios` and update its `rev` in `package.blood`. Edit game code, shaders and shader names in strings. A trailing dot marks a prefix. Use the longest match once per name.

| Old | New |
| --- | --- |
| `aionios.Options` | `aion.core.Options` |
| `aion.session.Controls` | `aion.core.Controls` |
| `aion.session.MaxCommands` | `aion.core.MaxCommands` |
| `aion.player.Scenes` | `aion.core.Scenes` |
| `aion.player.Stage` | `aion.core.Stage` |
| `aion.player.Presenter` | `aion.core.Presenter` |
| `aion.player.Saves` | `aion.core.Saves` |
| `aion.core.Error` | `aion.core.sim.Error` |
| `aion.core.Digest` | `aion.core.sim.Digest` |
| `aion.core.Playback` | `aion.core.sim.Playback` |
| `aion.core.Runtime` | `aion.core.sim.Runtime` |
| `aion.core.Recorder` | `aion.core.sim.Recorder` |
| `aion.core.Recording` | `aion.core.sim.Recording` |
| `aion.core.Tape` | `aion.core.sim.Tape` |
| `aion.session.` | `aion.core.session.` |
| `aion.math.Error` | `aion.core.MathError` |
| `aion.math.` | `aion.core.` |
| `aion.linear.` | `aion.core.linear.` |
| `aion.libm.` | `aion.core.libm.` |
| `aion.player.Actions` | `aion.input.Actions` |
| `aion.player.Analog` | `aion.input.Analog` |
| `aion.player.Axes` | `aion.input.Axes` |
| `aion.player.AnalogActions` | `aion.input.AnalogActions` |
| `aion.player.Bindings` | `aion.input.Bindings` |
| `aion.player.Shortcut` | `aion.input.Shortcut` |
| `aion.session.Mapper` | `aion.input.Mapper` |
| `aion.session.Commands` | `aion.input.Commands` |
| `aion.session.Flow` | `aion.input.Flow` |
| `aion.scene.` | `aion.core.` |
| `aion.scene.Input` | `aion.input.Event` |
| `aion.scene.Sample` | `aion.input.Stamped` |
| `aion.scene.Control` | `aion.input.Control` |
| `aion.scene.Role` | `aion.input.Role` |
| `aion.scene.Button` | `aion.input.Button` |
| `aion.scene.Buttons` | `aion.input.Buttons` |
| `aion.scene.Controller` | `aion.input.Controller` |
| `aion.scene.WindowFraction` | `aion.input.WindowFraction` |
| `aion.scene.Keymap` | `aion.input.Keymap` |
| `aion.scene.key_name` | `aion.input.key_name` |
| `aion.present.Key` | `aion.input.Key` |
| `aion.present.PointerButton` | `aion.input.PointerButton` |
| `aion.present.PointerPhase` | `aion.input.PointerPhase` |
| `aion.present.Composition` | `aion.input.Composition` |
| `aion.present.` | `aion.core.present.` |
| `actions.press(...)?`, `hold`, `menu`, `analog` | Drop `?` from all four. Binding errors surface at startup. |
| `aion.world.uses.Grown` | `aion.graphics.Grown` |
| `aion.world.uses.UvTransforms` | `aion.graphics.UvTransforms` |
| `aion.world.` | `aion.graphics.` |
| `aion.ui.` | `aion.graphics.ui.` |
| `aion.land.` | `aion.graphics.land.` |
| `aion.shaders.limb.` | `aion.core.rays.limb.` |
| `aion.shaders.` | `aion.core.shaders.` |
| `aion.color.` | `aion.core.color.` |
| `aion.font.` | `aion.core.font.` |
| `aion.tune.` | `aion.core.tune.` |
| `Environment {}`, `env.saturation = x` | `Environment.new()`, `env.set_saturation(x)`. Use `set_` for each field. |
| `Mesh { vertices, indices, materials }` | `Mesh.new(move vertices, move indices, move materials)` |
| `mesh.shader = name`, `mesh.wrap = mode` | `mesh.with_shader(name)`, `mesh.with_wrap(mode)` |
| `alpha_mask: true`, `transparent: true` | `.with_alpha_mask()`, `.with_transparent()` |
| `dynamic: true`, `static_batch: true` | `.with_dynamic()`, `.with_static_batch()` |
| `Shading.Lit`, `.CameraLight(x)`, `.Unlit` | `Shading.lit()`, `Shading.camera_light(x)`, `Shading.unlit()` |
| `LightShape { radius, direction }` | `LightShape.new(radius).with_direction(direction)` |
| `ShadowSettings { light_shadows: true }` | `ShadowSettings.new().with_light_shadows()` |
| `area_shadows: true`, `colored_shadows: true` | `.with_area_shadows()`, `.with_colored_shadows()` |
| `aion.audio.SoundCone` | `aion.sound.Cone` |
| `aion.audio.` | `aion.sound.` |

Keep the result of `with_` calls. Run these in the game folder and try each control.

```sh
blood pkg lock
blood check
blood lint
aionios build
aionios run
```

Saves still load and recordings still verify. If renamed shaders cause "appearance changed" in `aionios capture render`, add `--restyle` for the same picture and sound.
