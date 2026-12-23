# Aionios Engine

A modular Rust runtime for games you can step, measure and replay without a window.

The default build runs a game on the CPU. A game chooses a fixed tick rate and provides one state transition. Workers run independent worlds. Each world has one writer. Rendering, sampling, UI, input devices and wall time live outside that transition.

## Start here

Use Rust 1.99.1 or a compatible newer stable toolchain. The repository lockfile pins the tested dependency graph.

```sh
cargo test --locked
cargo run --locked --example replay -p aion-core
cargo test --locked -p aion-inspect --test lighting
```

The first two commands run without graphics dependencies. `cargo test --locked` also builds the `aion-build` example for `wasm32-unknown-unknown` to prove production builds hold no dev strings, so it needs `rustup target add wasm32-unknown-unknown`. It also runs the browser debug label's Node suite, so it needs Node. The lighting test builds the optional image tools, renders a diffuse test room, and checks known good and deliberately bad frames.

## Install the tools

Install the command line once per machine. It is the only manual tool step.

```sh
cargo install --locked --force --root "$HOME/.local" \
  --git https://github.com/CharlExMachina/aionios-engine.git \
  --features profile,experiments aionios-cli
command -v aionios
aionios toolchain path
```

This puts the launcher in `~/.local/bin`, which must be on PATH. `--force` replaces whatever launcher is already there, a symlink into an installed toolchain included. `command -v aionios` must print `~/.local/bin/aionios`; if it names another file, that older launcher comes first on PATH and must be removed. Run in a game checkout, `aionios toolchain path` must print a directory. A launcher from before this command existed answers `Unknown or disabled module` instead.

In a game checkout `aionios` reads the engine revision that the game's `aionios.json` pins. When that revision is missing, the launcher installs it with `aion-check` under `~/.local/share/aionios/toolchains/` and then runs it. A command the launcher does not know goes to the pinned revision too, so a launcher never needs reinstalling for a module a later revision adds. Scripts and tests reach the pinned tools through `aionios toolchain path`, which prints the pinned `bin` directory, as in `"$(aionios toolchain path)/aion-check"`. [Install the tools](docs/Capture.md#install-the-tools) gives the details.

## Compose the game

| Crate | Use it for |
| --- | --- |
| [aion-build](docs/Build.md) | The dev build kind: a `Dev` token that exists only with the `dev` feature, the debug title and label, the last-run store, and the C12 check that production artifacts hold no dev strings. |
| [aion-core](crates/aion-core/src/lib.rs) | Scenes, prefabs, fixed ticks, ordered input, deterministic randomness, checkpoints and verified [replay](docs/Replay.md). |
| [aion-input](docs/Input.md) | Timestamp queues, axis calibration, button ownership, Apple Game Controller and browser gamepad, keyboard and pointer adapters. |
| [aion-math](docs/Math.md) | Checked Q32.32 scalar and vector operations. Integer roots and ties-to-even rounding. |
| [aion-experiments](docs/Experiments.md) | Reproduce variant tests, open a project playtest with recorded feedback and verify the production choice. |
| [aion-session](docs/Session.md) | One deterministic interactive session host for any game: tick clock and rate, timed device samples or untimed commands with one overflow rule that never leaves a control held, paused-edit previews, per-tick hooks, atomic commits, digest chain, right-sized recording, pauses, focus loss and device-loss recovery. Builds for Wasm. |
| [aion-wasm](docs/Wasm.md) | The engine-owned browser boundary with four exports and module-owned buffers. |
| [aion-recovery](crates/aion-recovery/src/lib.rs) | Pause interactive play on display loss, reject stale callbacks and gate explicit resume. |
| [aion-color](crates/aion-color/src/lib.rs) | Reference sRGB, PQ, relative luminance, D65 gamut transforms, CIEDE2000 and HDR output transforms. Includes WebGPU extended-range presentation and 10-bit video transforms. |
| [aion-inspect](docs/Inspection.md) | EXR and PNG inspection, frame sequences, shape comparisons and a CPU lighting reference. |
| [aion-present](docs/Present.md) | A shared, opt-in VSync setting, redraw scheduling and presentation records including frame and present timing, HDR output selection with reasons, capability reports, portable window events and physical key codes, and drawable checks over raw readback bytes. No GPU or windowing dependency. |
| [aion-vulkan](docs/Vulkan.md) | Wayland windows, input and a safe Vulkan scene renderer with asynchronous image acquisition and presentation feedback. |
| [aion-scene and aion-web](docs/WebPlayer.md) | A portable scene interface, an engine-owned browser player, and `aionios web build` for packaging a game outside its repository. |
| [aion-metal](docs/Metal.md) | AppKit window and `CAMetalLayer`, a safe API over Metal with MSL compiled at run time, EDR and SDR presentation, drawable readback and optional GPU timestamps. Fills the `aion-present` records. Gives every game the [fatal path](docs/Fatal.md): an alert and a log when a launched game dies. |
| [aion-profile](docs/Profiling.md) | Optional GPU budget checks, per-section timings and offline re-analysis. |
| [aion-player](docs/Capture.md#connect-a-game) | Play the same scene catalog in a native window or browser. Bind assets, input, poses, HUD and sound once. |
| [aion-capture](docs/Capture.md) | Record portable takes, edit timing and presentation, render HDR10 or SDR and inspect movies by gameplay event. |

Depend directly on the crates your game uses. A 2D game can use simulation and replay without any graphics crate. Bounds, actions, the tick order, asset bindings, and the choice of a physics solver belong to the game. [An executable example](crates/aion-core/examples/replay.rs) shows the complete simulation contract.

## Run an experiment

Enable `experiments` on `aionios-cli` and register a game adapter. Run `aionios experiments list`, then `aionios experiments open NAME` for a playable experiment or `aionios experiments verify NAME` for headless checks. A personal pick never changes a shipped build. The [guide and working example](docs/Experiments.md) cover offline playtesting, promotion and rollback.

## Record a take

Build your game's development player and run these commands in the game checkout.

```sh
aionios scenes --json
aionios play
```

Press F9 to start and again to save. Pass the saved file to `aionios capture verify` or `aionios capture render`. A take can cross machines with matching game content. Every export profile defaults to HDR10. Choose `--color sdr` for an SDR movie. [Record and render gameplay](docs/Capture.md) covers prerequisites, automation, event review and the scene interface.

## Profile a game

Enable the CLI's `profile` feature and run `aionios profile list` in a game project. Use `aionios profile gpu --fps 60 --require-budget` to test every scene the game adapter registers. A missing timer, partial frame or software device cannot pass that gate. [Profiling](docs/Profiling.md) explains the adapter and timing contract.

## Verification

- [Playback and checkpoints](docs/Replay.md) define which bytes have to agree, including ordered events.
- [Fixed-point math](docs/Math.md) defines how simulation arithmetic rounds and fails.
- [Image inspection](docs/Inspection.md) describes the capture formats, units, heatmaps, thresholds and negative controls.
- [Flaky tests](docs/Flaky.md) are defects. The page explains how they are caught and how to fix one from its `flaky` issue.
- GitHub tests on Linux only. Before a merge, run `cargo test --locked -p aion-metal` and `cargo test --locked -p aion-player --features native,dev` on a Mac.
- `cargo test --locked --workspace` exercises simulation, player and export contracts. On Linux install the [native dependencies](docs/Capture.md#install-the-tools) and Vulkan validation layers. Run `cargo clippy --workspace --all-targets --locked -- -D warnings` before publishing. The colour output test and the Wasm boundary test need Node, and the Wasm boundary test also needs `rustup target add wasm32-unknown-unknown`; it builds `aion-session` and a sample module for `wasm32-unknown-unknown` and checks the module's export table.
- [The Linux test image](tools/linux.Dockerfile) includes the Rust toolchain with the `wasm32-unknown-unknown` target, Node, Mesa software Vulkan, the validation layers and Weston. Use `--cap-drop DAC_OVERRIDE` when running Docker as root so read-only test directories stay read-only. Run `cargo test --locked --workspace` and then `cargo test --locked -p aion-vulkan --features wsi --test wsi` for the headless display check. It accepts Docker's CPU and memory limits. Build it with `docker build -t aionios-linux - < tools/linux.Dockerfile`. Reading the file from stdin sends no build context, so no game data reaches the image builder.

HDR display and recording negotiate independently. [Web output](docs/WebOutput.md) verifies the extended float surface, its transfer and the final display pass. Native window setup and physical display calibration remain host responsibilities. The lighting example is a one-bounce experiment. It cannot establish performance in a game or certify a panel. Game content lives in separate repositories.
