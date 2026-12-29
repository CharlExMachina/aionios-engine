# Aionios Engine

Write a game in [Blood](https://github.com/anomalyco/blood) for macOS (Metal), Linux (Vulkan and Wayland) and the web (WebGPU). Rules advance in fixed ticks. Replay a run bit for bit or render it as an HDR movie.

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

Press Space to jump. In [`pkg/my_game/game.blood`](samples/empty/game.blood), change the jump speed in `step` or the color in `frame`. Look up a name with `blood show aion.graphics.World.draw --sig`.

Package it with `aionios build` or `aionios build --web`.

## Four islands

| Package | Use it for |
| --- | --- |
| [aion.core](pkg/core) | Rules, scenes, saves and replays |
| [aion.input](pkg/input) | Keys, mouse and controllers |
| [aion.graphics](pkg/graphics) | [Worlds](docs/World.md), [shaders](docs/Shaders.md) and UI |
| [aion.sound](pkg/sound) | Music and effects |

`aionios` brings all four. They share data in `aion.scene`. To omit sound in the first game, edit its `package.blood`. Set the dependency name to `aion.graphics` and path to `pkg/graphics`. Graphics brings core and input. Run `blood pkg lock`.

To upgrade, change `rev` in `package.blood` and follow the [name table](docs/names.md).

## Samples

Try `aionios new my-game marble` or replace `marble` with another starter.

- [marble](samples/marble/sample.blood) rolls through grass with sound, sparks and a saved best distance.
- [sample](samples/sample/sample.blood) switches between sprites and models.
- [swarm](samples/swarm/sample.blood) animates up to two million birds on the GPU.

[chart](samples/chart/chart.blood) checks HDR with color bars and lights.

## License

Sell your game and keep its source private. The [engine](pkg/core/LICENSE.txt) uses [MPL 2.0](LICENSE). [Starters and generated code](pkg/0BSD.txt) use 0BSD. The name and logo are separate.

Builds include notices and a source link. If you ship a changed engine, give players that exact engine source under MPL 2.0. Set `modules.game.creditEngine` to `false` to omit the credit.

[Engine rules and checks](AGENTS.md)
