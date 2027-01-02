# Aionios Engine

One [Blood](https://github.com/anomalyco/blood) game for macOS (Metal), Linux (Vulkan and Wayland) and the web (WebGPU). Replay fixed ticks bit for bit or render an HDR movie.

## Start

Use Git and [Blood 0.0.25](workspace.blood).

- **Linux** needs Wayland and a Vulkan 1.4 driver. On Debian and Ubuntu run `sudo apt-get install clang lld libvulkan-dev libwayland-dev libxkbcommon-dev libasound2-dev mesa-vulkan-drivers xz-utils`.
- **macOS** needs version 27, an Apple chip and Xcode 26.4 or later, or its command line tools.

```sh
git clone https://github.com/CharlExMachina/aionios-engine.git
cd aionios-engine
blood pkg fetch
blood run aion.tools.install.main
export PATH="$HOME/.local/bin:$PATH"
cd ..
aionios new my-game
cd my-game
blood check
aionios run
```

Jump with Space. Edit `step` or `frame` in [`pkg/my_game/game.blood`](samples/empty/game.blood). Try `blood show aion.graphics.World.draw --sig`.

Ship with `aionios build` or `aionios build --web`.

## Four islands

| Package | Use it for |
| --- | --- |
| [aion.core](pkg/core) | Rules, scenes, saves and replays |
| [aion.input](pkg/input) | Keys, mouse and controllers |
| [aion.graphics](pkg/graphics) | Worlds, shaders and UI |
| [aion.sound](pkg/sound) | Music and effects |

`aionios` brings all four. For graphics, core and input alone, use `aion.graphics` at `pkg/graphics` in `package.blood`. Change `rev` to upgrade. Run `blood pkg lock` after either edit.

## Samples

Try `aionios new my-game water`.

- [marble](samples/marble/sample.blood) rolls through grass and saves your best distance.
- [sample](samples/sample/sample.blood) switches between sprites and models.
- [swarm](samples/swarm/sample.blood) animates two million birds on the GPU.
- [water](samples/sample/water) switches scenes with V. Tune [Aurora](samples/sample/water/shaders/aurora.blood), tap water in the inspector and scrub the graph.

`scenes.add("port", "Port", rules, start) { scene => scene.water() }?` adds water. Only the active scene simulates it. `World.render` draws it. Read settings from `scene.game()`.

[chart](samples/chart/chart.blood) checks HDR with color bars and lights.

## License

Sell your game and keep its source private. The [engine](pkg/core/LICENSE.txt) uses [MPL 2.0](LICENSE). [Starters and generated code](pkg/0BSD.txt) use 0BSD. The name and logo are separate.

Builds include notices and a source link. If you ship a changed engine, give players that exact engine source under MPL 2.0. Set `modules.game.creditEngine` to `false` to omit the credit.

[Engine rules and checks](AGENTS.md)
