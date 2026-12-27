# Aionios Engine

A game engine in [Blood](https://github.com/anomalyco/blood). The same game runs on macOS with Metal, Linux with Vulkan and Wayland, and the web with WebGPU. Record a run, replay it exactly or render it as an HDR movie.

## License

Sell your game and keep its source private. The [engine](pkg/core/LICENSE.txt) uses [MPL 2.0](LICENSE). [Starters and generated code](pkg/0BSD.txt) use 0BSD. The name and logo are separate.

Each build includes licenses and source directions. If you ship a changed engine, give players access to that exact engine source under MPL 2.0. Set `creditEngine` to `false` in `modules.game` to omit the optional credit.

## Start

Install Git and Blood 0.0.23.

- **Linux** needs a Vulkan 1.4 driver and a Wayland desktop. On Debian and Ubuntu: `sudo apt-get install clang lld libvulkan-dev libwayland-dev libxkbcommon-dev libasound2-dev mesa-vulkan-drivers xz-utils`
- **macOS** needs version 27, an Apple chip and Xcode 26.4 or later, or its command line tools.

```sh
git clone https://github.com/CharlExMachina/aionios-engine.git
cd aionios-engine
blood pkg fetch
blood run aion.install.main
```

With `~/.local/bin` on your PATH:

```sh
aionios new my-game
cd my-game
aionios run
```

This is a ground, a block and a key, in [one file](pkg/world-empty/game.blood).

`aionios` without words lists everything else: websites, takes, movies, measurements and experiments.

## Learn from the samples

Try `aionios new my-game marble`.

| Word | Shows |
| --- | --- |
| [marble](pkg/world-sample/sample.blood) | A world with sun, lamps, glass, grass, sparks, sound, a best that stays, a save and a shader of its own |
| [sample](pkg/game-sample/sample.blood) | Two plain scenes with sprites and models |
| [swarm](pkg/swarm/sample.blood) | A flock that the graphics chip moves |

Start with [aion.player](pkg/player), [aion.world](pkg/world), [aion.ui](pkg/ui) and [aion.audio](pkg/audio).

To update the engine, change its revision in `package.blood` and run `blood pkg lock`.

Read about [worlds](docs/World.md) and [shaders](docs/Shaders.md).

## Work on the engine

[AGENTS.md](AGENTS.md) has the rules and the commands that check them.
