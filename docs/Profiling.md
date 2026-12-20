# GPU frame budgets

An agent can ask how much GPU time a game used and recheck the same samples against another frame budget. The game owns the workload and its connection to GPU timers. Aionios owns target selection, validation, percentiles and pass criteria. Profiling is optional. The simulation and a headless game have no dependency on this module.

## Commands

[Install the launcher](Capture.md#install-the-tools) once. A game pins the tool revision in its manifest, and the launcher installs that revision on first use. From an engine checkout, `cargo install --locked --path crates/aionios-cli --features profile` includes GPU profiling. Pass `--scene ID` to select a scene. The tool passes the ID to the game through `AIONIOS_PROFILE_SCENE`.

```sh
aionios profile list
aionios profile gpu --fps 60 --require-gpu
aionios profile gpu --target desktop --scene docks --fps 120 --require-budget -- --quality max
aionios profile inspect ID --fps 30 --require-budget
```

Each command prints one JSON object. `--project DIR` works from outside the checkout. Options after `--` pass directly to the game adapter as individual arguments. Run adapters only in trusted projects. The host does not invoke a shell, download a toolchain or substitute a different renderer on failure.

The reported `fps` is a budget target. Changing it leaves the simulation rate, driver and display alone. For example, 120 FPS gives each frame 8.333… ms. An in-budget GPU can still be paired with a slow CPU, a blocked presentation queue or a 60 Hz screen. Check the adapter's cadence and latency data separately.

| Request | Exit 0 requires |
| --- | --- |
| Default report | Valid evidence. A result of `unavailable` is useful evidence. |
| `--require-gpu` | Hardware timing with at least 30 valid samples and at least 95% of attempted queries resolved in **every** section. A partial GPU measurement must be labelled. |
| `--require-budget` | All hardware checks, full frame scope and each section's p95 GPU time at or below its own frame budget. |

Exit 3 indicates a failed gate. Exit 2 indicates a tool, adapter or evidence error. Read `verdict` to distinguish `within-budget`, `over-budget`, `partial`, `software`, `unidentified-device`, `unavailable` and `insufficient`. Thresholds are screening rules. The adapter should measure long enough to characterize slow frames, run multiple trials, and report uncertainty for performance claims.

## Add a game

Register targets under `modules.profile` in `aionios.json`. Platform keys match Rust's `std::env::consts::OS`. Here a macOS session always selects Metal unless an agent explicitly asks for a different target.

```json
{
  "schema": 1,
  "project": "Example",
  "modules": {
    "profile": {
      "defaultTarget": "desktop",
      "platforms": { "macos": "metal" },
      "targets": {
        "desktop": { "adapter": ["./player", "profile"], "description": "Desktop GPU" },
        "metal": { "adapter": ["./player", "profile", "--metal"], "description": "macOS Metal" }
      }
    }
  }
}
```

Aionios starts the adapter at the project root. The process receives `AIONIOS_PROFILE_TARGET`, `AIONIOS_PROFILE_FPS` and an empty job directory at `AIONIOS_PROFILE_DIR` apart from the redirected standard output file `adapter.log`. Progress goes to stderr. Write any driver traces there and finish with `measurement.json`. An unsupported timer is a successful report with no samples. Renderer initialization failure or a different backend than requested is an adapter failure.

This abbreviated example deliberately contains too few samples for a gate.

```json
{
  "schema": 1,
  "target": "metal",
  "backend": "Metal",
  "device": "Example GPU",
  "deviceKind": "hardware",
  "timer": "timestamp",
  "scope": "frame",
  "sections": [
    { "name": "busy", "draws": 8, "gpuNs": [7631021, null, 8105431, 7820043],
      "context": { "cpuP95Ms": 2.4, "unresolved": 1 } }
  ],
  "details": { "render": [1920, 1080], "signal": "extended", "trace": "raw.jsonl" }
}
```

- Read the actual device. Set `deviceKind` to `hardware`, `software` or `unknown`. Report actual quality, resolution, signal, driver, asset and build identity, warm-up, test scenario and active passes in `details` or referenced traces.
- `timer` accepts `elapsed`, `timestamp`, `command-buffer` and `none`. CPU time, fence waits, redraw rate and query latency have different meanings. Record them separately in `context`.
- `scope` is `frame` only for an interval bracketing all timed rendering of a frame on the GPU. If a second queue presents HDR outside that interval, report `partial`. Record the excluded work. Never add overlapping passes or per-queue p95s. Use `none` with `timer: none` when unavailable.
- Give every required workload a unique section. `draws` includes intentionally unsampled draws. `gpuNs` has one entry for **every scheduled whole-frame query**, including failures. Valid readings are positive integer nanoseconds. Record `null` for disjoint, stale, reversed, lost, dropped or unresolved results. Reject zeroes. Report the reason in context.
- The host sorts valid samples, linearly interpolates at index `(n - 1) × q` and compares without rounding. A per-section count of samples over budget accompanies p50, p95 and p99. One slow section cannot be hidden by many idle frames.

The host writes `artifacts/profiles/ID/summary.json`. `inspect` verifies the saved measurement's BLAKE3 digest before recalculating. It never starts a renderer or overwrites the first summary. The digest detects accidental edits to the sample file. It does not authenticate a game or attest to the driver's accuracy.

## Verify the contract

```sh
cargo test --locked -p aion-profile
cargo test --locked -p aionios-cli --features profile --test profile
```

The [CLI test](../crates/aionios-cli/tests/profile.rs) runs the `aionios` binary against a scratch project and launches itself as the game adapter. It checks unknown devices, unavailable and incomplete data, target mismatches, artifact damage and independent re-analysis. Built without the `profile` feature it prints why it skipped. `AIONIOS_CLI_REQUIRE=1` turns that skip into a failure, and any value other than unset, `0` or `1` fails the test. Each real adapter should also run a known injected GPU workload, an uninstrumented control and context recovery tests.

## Native Metal

Only the macOS player needs [aion-metal](Metal.md). It drives Metal directly. Its AppKit window supplies the layer, focus events, the current drawable size and per-screen EDR information. On focus loss stop interactive input, cancel held actions and suspend interactive time. A standalone headless replay can continue.

Negotiate the display at launch and again when screens or available HDR headroom change. The default output is extended linear sRGB on a half-float EDR drawable. The SDR fallback records its reason. `Output::report` returns the API-neutral [output report](Present.md#hdr-output-selection). The [drawable check](Present.md#drawable-checks) compares the presented drawable, read back with `aion_metal::present::read`, with the CPU reference from `Output::target` before the OS composites it, so other backends are accepted by the same arithmetic. Physical panel luminance needs independent measurement.

Create a [GpuTimer](../crates/aion-metal/src/timing.rs) only when profiling. For each draw:

1. Call `begin` with a unique frame ID. If the ring is full, draw normally and record a missing sample.
2. Supply `pass` timestamps to every render pass in submission order, then call `resolve` and submit the frame's encoders.
3. Poll `collect_with` asynchronously. Join results to frames by ID. At the end call `drain`. A failed command buffer, incomplete coverage or invalid counter cannot yield a successful frame budget.

`GpuTimer::new` returns why timing is off (`timing::Off`: no stage-boundary timestamps, a pass count outside 1 to `MAX_PASSES`, or a counter sample buffer Metal refused). Record the reason and keep drawing untimed.

The total spans the first GPU start and last GPU end. Never sum individual timings. Tile-based hardware may start several passes together. To measure each in isolation, repeat the same commands with `finish_isolated_pass` after each pass. Keep this second run out of the frame budget. Each in-flight slot owns its own counter sample buffer. Counters are read only after GPU completion because resolving in the drawing command buffer can read stale fragment counters.

`FrameTime`, `PassTime` and `SpanError` are defined in [aion-present](Present.md#timing). If a query returns a frame without a usable interval, persist `FrameTime.span_error.map(SpanError::code)` with its submission ID. A `nonEnclosingStart` or `nonEnclosingEnd` means the first or last stamp fell inside the measured work. Individual durations may remain useful. Keep the total null. A pass omitted from the query reports `incomplete`, and invalid counters, periods and unrepresentable durations have separate codes. Track absent submissions (no returned ID) and unavailable timers independently. Missing samples count against coverage.

Run the hardware control on a Mac with GPU timestamp support.

```sh
cargo run --locked --release -p aion-metal --example timing
cargo run --locked --release -p aion-metal --example timing -- --isolate
```

The first pass has a variable shader workload. The second stays fixed. Both commands validate every interval and increasing workload. The isolated run additionally checks that a heavier first pass does not inflate the second one. Report the device and driver with results.
