# Aionios Engine

A game engine written in [Blood](https://github.com/anomalyco/blood). A game is one library: a state that moves in fixed ticks, and a view that draws it. The same source becomes an app for macOS with Metal, a program for Linux with Vulkan and Wayland, and a website with WebGPU. Every run can be recorded, played again to the last bit and rendered as an HDR movie.

## License

Sell your game and keep its source private. The [engine](pkg/core/LICENSE.txt) uses [MPL 2.0](LICENSE). [Starters and generated code](pkg/0BSD.txt) use 0BSD. The name and logo are separate.

Builds include notices and a source link. If you ship a changed engine, give players that exact engine source under MPL 2.0. Set `modules.game.creditEngine` to `false` to omit the credit.

## Start

You need Git and Blood 0.0.25, the version that [workspace.blood](workspace.blood) names.

- **Linux** needs a Vulkan 1.4 driver and a Wayland desktop. On Debian and Ubuntu: `sudo apt-get install clang lld libvulkan-dev libwayland-dev libxkbcommon-dev libasound2-dev mesa-vulkan-drivers xz-utils`
- **macOS** needs version 27, an Apple chip and Xcode 26.4 or later, or its command line tools.

```sh
git clone https://github.com/CharlExMachina/aionios-engine.git
cd aionios-engine
blood pkg fetch
blood run aion.tools.install.main
```

This puts `aionios` into `~/.local/bin`. Now make a game and play it:

```sh
aionios new my-game
cd my-game
aionios run
```

This is a ground, a block and a key, in [one file](samples/empty/game.blood).

Run `aionios` for all commands. Try `aionios profile gpu --explain` or `aionios profile --help`.

## Learn from the samples

A word after the name begins with more, as in `aionios new my-game marble`.

| Word | Shows |
| --- | --- |
| [marble](samples/marble/sample.blood) | A world with sun, lamps, glass, grass, sparks, sound, a best that stays, a save and a shader of its own |
| [sample](samples/sample/sample.blood) | Two plain scenes with sprites and models |
| [swarm](samples/swarm/sample.blood) | A flock that the graphics chip moves |

A game can name every package in `pkg`, and a build holds only those it names. Begin with [aion.core](pkg/core/player), [aion.graphics](pkg/graphics/world), [aion.graphics.ui](pkg/graphics/ui) and [aion.sound](pkg/sound/mix).

To move a game to another revision of the engine, write it in the game's `package.blood` and run `blood pkg lock`.

Two short pages hold what no name and no error can tell you: [worlds](docs/World.md) and [shaders](docs/Shaders.md).

## Work on the engine

[AGENTS.md](AGENTS.md) has the rules and the commands that check them.
