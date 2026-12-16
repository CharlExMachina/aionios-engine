# Aionios Engine

A modular Rust runtime for games you can step, measure and replay without a window.

The default build runs a game on the CPU. A game chooses a fixed tick rate and provides one state transition. Workers run independent worlds. Each world has one writer. Rendering, sampling, UI, input devices and wall time live outside that transition.

## Start here

Use Rust 1.99.1 or a compatible newer stable toolchain. The repository lockfile pins the tested dependency graph.

```sh
cargo test --locked
cargo run --locked --example replay -p aion-replay
sh tools/check-lighting.sh
cargo run --release --locked -p aion-render3d --example light_lab -- artifacts/gpu
```

The first two commands run without graphics dependencies. The lighting script builds the optional image tools, renders a diffuse test room, and checks known good and deliberately bad frames. The last command needs a working wgpu adapter. It reads back the shader's output and checks PQ encoding, bounced light, light leakage and rejection of a broken shader.

## Compose the game

| Crate | Use it for |
| --- | --- |
| [aion-core](crates/aion-core/src/lib.rs) | Fixed ticks, ordered inputs, deterministic random streams and bounded batches. No third-party dependencies. |
| [aion-math](crates/aion-math/src/lib.rs) | Checked Q32.32 scalar and vector operations. Integer roots and ties-to-even rounding. |
| [aion-replay](crates/aion-replay/src/lib.rs) | Versioned recordings, exact per-tick verification, checkpoint restore and first-divergence comparisons. |
| [aion-recovery](crates/aion-recovery/src/lib.rs) | Pause interactive play on display loss, reject stale callbacks and gate explicit resume. |
| [aion-color](crates/aion-color/src/lib.rs) | Reference sRGB, PQ, relative luminance, D65 gamut transforms, CIEDE2000 and HDR output selection. |
| [aion-inspect](docs/Inspection.md) | EXR and PNG inspection, frame sequences, shape comparisons and a CPU lighting reference. |
| [aion-render3d](crates/aion-render3d/src/lib.rs) | Optional wgpu device setup, indexed meshes, full-screen draws, SDR and HDR transforms, validation scopes and windowless readback. |
| [aion-capture](docs/Capture.md) | Optional developer CLI. Record a replay to MP4, observe a live run, and review frames by gameplay event. |

Depend directly on the crates your game uses. A 2D game can use simulation and replay without the 3D crate. Bounds, actions, the tick order, asset bindings, and the choice of a physics solver belong to the game. [An executable example](crates/aion-replay/examples/replay.rs) shows the complete simulation contract.

## Record a take

Install the CLI with just the capture feature. The included CPU example needs Python 3 and FFmpeg with libx264, AAC and ffprobe. It has no graphics or game dependencies.

```sh
cargo install --locked --path crates/aionios-cli --features capture
aionios capture list --project tools/capture-test
aionios capture --project tools/capture-test --size 640x360
```

The command prints a JSON result with a capture ID and local movie path. [The integration guide](docs/Capture.md) explains how a game registers its own renderer and replay reader, how to pin a tool version independently of gameplay, and how to inspect an event.

## Verification

- [Playback and checkpoints](docs/Replay.md) define which bytes have to agree, including ordered events.
- [Image inspection](docs/Inspection.md) describes the capture formats, units, heatmaps, thresholds and negative controls.
- `cargo test --locked --workspace` exercises all CPU contracts. Run `cargo clippy --workspace --all-targets --locked -- -D warnings` before publishing.
- `rustup target add wasm32-unknown-unknown` and `cargo check --locked --target wasm32-unknown-unknown -p aion-render3d` check the web graphics build.
- [The Linux test image](tools/linux.Dockerfile) includes the Rust toolchain and Mesa software Vulkan. It accepts Docker's CPU and memory limits.

This is an early runtime. The lighting example is an offscreen one-bounce experiment. Passing it says nothing about an OS compositor, a physical panel or a game's frame rate. The renderer does not yet provide production display HDR, a full real-time GI system or a general scene editor. Game content lives in separate repositories.
