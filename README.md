# Aionios Engine

A game engine written in [Blood](https://github.com/anomalyco/blood). A game is one library: a state that moves in fixed ticks, and a view that draws it. The same source becomes an app for macOS with Metal, a program for Linux with Vulkan and Wayland, and a website with WebGPU. Every run can be recorded, played again to the last bit and rendered as an HDR movie.

## Start

You need Git and Blood 0.0.23, the version that [workspace.blood](workspace.blood) names.

- **Linux** needs a Vulkan 1.4 driver and a Wayland desktop. On Debian and Ubuntu: `sudo apt-get install clang lld libvulkan-dev libwayland-dev libxkbcommon-dev libasound2-dev mesa-vulkan-drivers`
- **macOS** needs version 27, an Apple chip and Xcode 26.4 or later, or its command line tools.

```sh
git clone https://github.com/CharlExMachina/aionios-engine.git
cd aionios-engine
blood pkg fetch
blood run aion.install.main
```

This puts `aionios` into `~/.local/bin`. Now make a game and play it:

```sh
aionios new my-game
cd my-game
aionios run
```

This is a ground, a block and a key, in [one file](pkg/world-empty/game.blood). Its folder, package, title and window carry the name you gave.

`aionios` without words lists everything else: websites, takes, movies, measurements and experiments.

## Learn from the samples

A word after the name begins with more, as in `aionios new my-game marble`.

| Word | Shows |
| --- | --- |
| [marble](pkg/world-sample/sample.blood) | A world with sun, lamps, glass, grass, sound and a shader of its own |
| [sample](pkg/game-sample/sample.blood) | Two plain scenes with sprites and models |
| [swarm](pkg/swarm/sample.blood) | A flock that the graphics chip moves |

Each folder in `pkg` is one package. A game takes them all with one line, [aionios](pkg/aionios), and a build holds only those that the game names. Begin with [aion.player](pkg/player), [aion.world](pkg/world), [aion.ui](pkg/ui) and [aion.audio](pkg/audio).

The engine's revision stands in that one line of the game's `package.blood`. This moves a game to another one, from the folder of the game:

```sh
blood pkg add https://github.com/CharlExMachina/aionios-engine.git --rev REVISION --path pkg/aionios --name aionios
```

Two short pages hold what no name and no error can tell you: [worlds](docs/World.md) and [shaders](docs/Shaders.md).

## Work on the engine

[AGENTS.md](AGENTS.md) has the rules. Three commands check them:

```sh
blood check
blood lint
blood run aion.check_tool.main -- . engine
```

A game takes the engine by Git, and Blood is stricter with a fetched package than with this workspace. So commit, plant a sample and play it:

```sh
blood run aion.game.plant.main -- ~/marble-try marble
```
