# Aionios Engine

A modular game engine written in [Blood](https://github.com/anomalyco/blood). You can step, measure and replay its games without a window.

A game picks a fixed tick rate and writes one state transition, which runs on the CPU. Rendering, sound, UI, input devices and wall time live outside that transition. Each world has one writer, and workers run independent worlds.

## Start here

You need Git and Blood 0.0.20, the version that [workspace.blood](workspace.blood) names.

A Mac also needs Apple clang 21 or later, which `clang --version` prints. An older one compiles without an error, but the program then sends the wrong Objective-C messages and ends when it opens a window.

```sh
git clone https://github.com/CharlExMachina/aionios-engine.git
cd aionios-engine
blood pkg fetch
blood test pkg/core pkg/session pkg/inspect
```

`blood pkg fetch` downloads the official packages that [package.lock](package.lock) pins. The tests of those three packages need no graphics device. They play and replay a small game, drive an interactive session, and render a diffuse test room to check known good and deliberately bad frames.

[Verification](#verification) has the commands for the whole repository.

## Install the tools

Install the launcher once per machine. It is the only manual tool step.

```sh
git clone --depth 1 https://github.com/CharlExMachina/aionios-engine.git
cd aionios-engine
blood pkg fetch
blood run aion.install.main
```

The launcher goes to `~/.local/bin/aionios`, and `~/.local/bin` must be on PATH. In a game checkout it reads the engine revision that the game's `aionios.json` pins, installs that revision with `aion-check` when it is missing and runs it. A command the launcher does not know goes to the pinned revision too, so a launcher never needs reinstalling for a module a later revision adds. Scripts and tests reach the pinned tools through `aionios toolchain path`, as in `"$(aionios toolchain path)/aion-check"`. [The aionios tool](docs/Tool.md) covers the pin, the version, exit codes and what a script can rely on.

## Compose the game

A game depends on the packages it uses and on nothing else. A 2D game can use simulation and replay without any graphics package. Bounds, actions, the tick order, asset bindings and the choice of a physics solver belong to the game. [Make a game](docs/Game.md) shows how one library becomes a game for macOS, Linux and the browser, and [Taking the engine by Git](docs/Packages.md) what a manifest holds.

### Simulation

| Package | Use it for |
| --- | --- |
| [aion.core](docs/Replay.md) | Scenes, prefabs, fixed ticks, ordered input, deterministic randomness, checkpoints and verified replay |
| [aion.recording](docs/Replay.md) | Recording and verifying one world on several cores |
| [aion.session](docs/Session.md) | One interactive host for any game: tick clock and rate, timed input, paused edits, recording, focus loss and recovery from a lost display |
| [aion.math](docs/Math.md) | Checked Q32.32 scalars and vectors with integer roots and one rounding per operation |
| [aion.linear](docs/Linear.md) | `f32` and `f64` vectors, quaternions and matrices with fixed bits |
| [aion.libm](pkg/libm/package.blood) | Sines, exponentials, logarithms and powers with the same bits on every target |
| [aion.hash](pkg/hash/seal.blood) | Sealed BLAKE3 digests of recorded values |
| [aion.recovery](docs/Replay.md) | Pausing interactive play on display loss and gating an explicit resume |

### Play

| Package | Use it for |
| --- | --- |
| [aion.scene](docs/Look.md) | What one frame shows: a plain scene, or a look with the game's own shaders, shadow and glow |
| [aion.world](docs/World.md) | The standard look of a game with models: sun, soft shadows, sky light, materials, fog and glow without setup |
| [aion.player](docs/Player.md) | Playing one scene catalog in a native window or a browser. A game binds its assets, input, poses, HUD and sound once |
| [aion.game](docs/Game.md) | What a game says about itself and which optional features it wishes for. `aionios run` and `aionios build` write its program for macOS, Linux and the browser |
| [aion.input](docs/Input.md) | Timestamp queues, axis calibration and button ownership |
| [aion.gamepad](docs/Input.md) | Controllers on macOS and Linux |
| [aion.present](docs/Present.md) | VSync, redraw scheduling, HDR output selection, window events, key codes, capability reports and frame timing, with no GPU or window dependency |
| [aion.metal and aion.mac](docs/Metal.md) | The AppKit window and the Metal renderer on macOS, in HDR and SDR |
| [aion.vulkan](docs/Vulkan.md) | The Wayland window and the Vulkan renderer on Linux |
| [aion.start](docs/Player.md#the-starter-on-linux) | The small program that a Linux game ships in front of itself. It says which library is missing and what to install, and tells how the game ended |
| [aion.web](docs/WebPlayer.md) | The browser player for WebGPU and WebGL. |
| [aion.wasm](docs/Wasm.md) | The one boundary between a browser build and the page |
| [aion.shade](docs/Shaders.md) | Shaders written in Blood and translated for each GPU |
| [aion.glyphs](docs/Glyphs.md) | Text shaping and glyph pictures |
| [aion.ui](docs/Marks.md) | Boxes, pictures and letters over a scene, sharp at every size |
| [aion.settings](pkg/settings/settings.blood) | A player's saved settings |
| [aion.tune](docs/Tune.md) | One list of the values that a maker turns by hand, for panels and editors, made from the struct that holds them |
| [aion.fatal](docs/Fatal.md) | A message for the player and a log for the developer when a launched game dies, on macOS, on Linux and in the browser |

### Development

| Package | Use it for |
| --- | --- |
| [aion.build](docs/Build.md) | Dev builds and production builds, the debug title and label, and the store of the last run |
| [aion.capture](docs/Capture.md) | Portable takes, edited timing, and movies in HDR10 or SDR that you can inspect by gameplay event |
| [aion.experiments](docs/Experiments.md) | Playable variants of one question, recorded feedback and an explicit production choice |
| [aion.profile](docs/Profiling.md) | GPU budget checks, timings per section and later analysis of saved samples |
| [aion.inspect](docs/Inspection.md) | EXR and PNG inspection, frame sequences, shape comparisons and a CPU lighting reference |
| [aion.color](docs/Inspection.md#reference-functions) | Reference sRGB, PQ, gamut and HDR transforms and CIEDE2000 |
| [aion.check](docs/Check.md) | The rules in [AGENTS.md](AGENTS.md), checked over every tracked file of the engine or a game |

## Run an experiment

Register a game adapter in `aionios.json`. Run `aionios experiments list`, then `aionios experiments open NAME` for a playable experiment or `aionios experiments verify NAME` for headless checks. A personal pick never changes a shipped build. The [guide and working example](docs/Experiments.md) cover offline playtesting, promotion and rollback.

## Record a take

Run these commands in the game checkout.

```sh
aionios scenes --json
aionios play
```

Press F9 to start and again to save. Pass the saved file to `aionios capture verify` or `aionios capture render`. A take can cross machines with matching game content. Every export profile defaults to HDR10. Choose `--color sdr` for an SDR movie. [Record and render gameplay](docs/Capture.md) covers prerequisites, automation, event review and the scene interface.

## Profile a game

Run `aionios profile list` in a game project. Use `aionios profile gpu --fps 60 --require-budget` to test every scene the game adapter registers. A missing timer, partial frame or software device cannot pass that gate. [Profiling](docs/Profiling.md) explains the adapter and timing contract.

## Verification

Install what the tests need first.

- On macOS: `brew install ffmpeg media-info`. The tests of `pkg/mac` need an unlocked session on the console.
- On Debian 13: `sudo apt-get install clang lld libvulkan-dev libwayland-dev libxkbcommon-dev libasound2-dev mesa-vulkan-drivers vulkan-validationlayers weston ffmpeg mediainfo`. The window tests need Weston 14 or later, which Ubuntu 24.04 does not have.

GitHub tests on Linux only, in the [checks workflow](.github/workflows/checks.yml). Before a merge, run the same commands on a Mac.

```sh
blood pkg fetch
blood check
blood lint
blood run aion.helper.main
blood test
blood run aion.git_game.main
blood run aion.check_tool.main -- . engine
```

`aion.helper.main` builds the programs that some tests start. Run it again after an edit to one of them. Run the tests as a user that is not root, as GitHub does. Some expect the system to refuse a write to a read-only folder or to refuse another process, and root may do both. `aion.git_game.main` builds a game that takes the engine by Git. `aion.check_tool.main` checks the rules in [AGENTS.md](AGENTS.md).

- [Playback and checkpoints](docs/Replay.md) define which bytes have to agree, including ordered events.
- [Fixed-point math](docs/Math.md) defines how simulation arithmetic rounds and fails.
- [Image inspection](docs/Inspection.md) describes the capture formats, units, heatmaps, thresholds and negative controls. `blood test pkg/inspect` runs the lighting reference.
- [Flaky tests](docs/Flaky.md) are defects. The page explains how they are caught and how to fix one from its `flaky` issue.

HDR display and recording negotiate independently. [Web output](docs/WebOutput.md) verifies the extended float surface, its transfer and the final display pass. Physical display calibration remains the host's responsibility. [The HDR chart](docs/Present.md#the-hdr-chart) lets you judge HDR on your own display. The lighting example is a one-bounce experiment. It cannot establish performance in a game or certify a panel. Game content lives in separate repositories.
