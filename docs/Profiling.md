# GPU frame budgets

An agent can ask how much GPU time a game used and recheck the same samples against another frame budget. The game owns the workload and its connection to GPU timers. Aionios owns target selection, validation, percentiles and pass criteria. Profiling is optional. The simulation and a headless game have no dependency on this module.

## Commands

[Install the launcher](Tool.md#install-the-launcher) once. A game pins the tool revision in its manifest, and the launcher installs that revision on first use. The commands live in [aion.profile](../pkg/profile/commands.blood). Pass `--scene ID` to select a scene. The tool passes the ID to the game through `AIONIOS_PROFILE_SCENE`.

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

Register targets under `modules.profile` in `aionios.json`. Platform keys are `macos` and `linux`. Here a macOS session always selects Metal unless an agent explicitly asks for a different target.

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

## Games on the engine's player

A development program with [`aion.player.studio`](Player.md#native-programs) already is an adapter. Its action `profile` plays one scene in the window and writes `measurement.json`, so the manifest needs only a target:

```json
"profile": {
  "defaultTarget": "desktop",
  "targets": { "desktop": { "adapter": ["./player", "profile"], "description": "The game in its window" } }
}
```

A game whose program `aionios` [writes](Game.md) has no `./player`. Its adapter is `["aionios", "run", "--dev", "--", "profile"]`.

```sh
aionios profile gpu --scene docks --fps 120 --require-budget -- --demo --frames 600
```

| Option after `--` | Effect |
| --- | --- |
| `--frames N` | Times N frames. Without it 240 |
| `--demo` | Plays the scene's demo. Without it nobody gives input. A demo that ends before the last frame is refused |

The run draws 60 frames first, which `draws` counts and `gpuNs` leaves out, then the timed ones, then three more so that the last times arrive. Each frame moves the scene one tick, whatever the speed of the display, so two runs draw the same pictures. Keys, controllers and focus do nothing. A window that is closed early gives no measurement, and a window that is hidden waits until it can be seen.

On Linux the time of a frame runs from its first command to its last one and covers the scene, the output transform and the [title bar](Vulkan.md#title-bar), so its scope is `frame`. On macOS it is the time in which at least one pass ran. It covers the scene and the output transform, so its scope is `frame` too. The pass that draws into the window waits until the display gives back an image, and that wait is not counted. A graphics chip without times for each pass gives a report that says `none`, and the verdict is `unavailable`. The capability report then names the reason under `gpu_timestamps`.

A graphics chip with little to do runs slower, so a light picture takes longer in a window than right after heavy work. Compare two profiles only when both drew at the same pace, and read `intervalP95Ms` to see whether frames came late.

`context` holds what is not GPU time. `workP95Ms` is how long the program took from the start of a frame until it handed the picture over, and `intervalP50Ms` and `intervalP95Ms` are the times between two frames. `unresolved` counts the frames without a time and `reasons` names why. `details` holds the size of the picture in pixels and under `window` the machine, the version number of the driver (0 on macOS, where the driver belongs to the system and has no number) and the [capability report](Present.md#capability-reports), with the presentation path, the colours and the reason for each feature that is missing.

## In the browser

A page built with `aionios build --web --dev` times each picture with `EXT_disjoint_timer_query_webgl2`. The last line of the settings window sums up sixty frames, for example `Graphics: 2.43 ms a frame, 4.58 ms at most, from 60 of the last 60 frames.` An agent reads the newest time, in nanoseconds, from `data-gpu` on the element `#game`. The commands above do not run a page.

- The time covers every WebGL command of the frame. [Extended output](WebOutput.md) copies the picture to a second canvas with WebGPU, and that part is not in it. The browser's own work to put the page together is not in it either.
- There are no times for single passes. One timer runs around the whole frame.
- A time comes one or two frames later. At most eight frames wait for theirs, and those in between go untimed and are counted. A clock that the system disturbed gives no time.
- Without the extension the line gives the reason, and so does the game's [answer](Game.md#wishes-and-answers) for `GpuTimestamps`. Not every browser has it.
- In software drawing the numbers mean nothing. The label in the corner names `SwiftShader` then.

A production page asks for no timer and holds none of this code.

## Evidence

The host writes `artifacts/profiles/ID/summary.json`. `inspect` verifies the saved measurement's BLAKE3 digest before recalculating. It never starts a renderer or overwrites the first summary. The digest detects accidental edits to the sample file. It does not authenticate a game or attest to the driver's accuracy.

## Verify the contract

```sh
blood test pkg/profile
```

The [command tests](../pkg/profile/commands_tests.blood) give the commands a scripted adapter in an in-memory project. They check unknown devices, unavailable and incomplete data, target mismatches, artifact damage and independent re-analysis. One [adapter test](../pkg/profile/adapter_tests.blood) starts a real process, and a [parity test](../pkg/profile/parity_tests.blood) holds the exact bytes of one analysis. Each real adapter should also run a known injected GPU workload, an uninstrumented control and context recovery tests.

## A crowd of models

[aion.swarm.measure.debug](../pkg/swarm_measure_debug/main.blood) measures [crowds](Player.md#drawing-models) on macOS with the native player's renderer and without a window. Every bird of the flock has its own place, turn and tint in every picture. The picture has 1920 by 1080 pixels with 4 samples each.

```sh
blood build --release aion.swarm.measure.debug.main -o target/swarm_measure
yes "" | target/swarm_measure crowd 1000000 120
yes "" | target/swarm_measure single 10000 500
target/swarm_measure count 1000000
target/swarm_measure picture crowd 10000 flock.raw
```

- `crowd` draws all birds with one `draw_many`, and `single` each bird with a `draw_model`. The program prints `begin` after ten pictures, waits for a line, draws the number of pictures you gave, prints one line of JSON and waits for another line. The two waits are there so that a script can read the processor time and the memory of the process at both ends.
- `wallMs` is the time from picture to picture with at most two on their way. `moveMs` is the time in which the drawing thread waits for the movement, `drawMs` its time in the renderer, and `chipMs` the time from the start to the end of one picture on the graphics chip. Two pictures overlap there, so `chipMs` can be longer than `wallMs`.
- `count` proves that no model is left out. It draws the crowd in the same way, but puts each model on one sample of a pixel of its own. Then it reads the picture back and prints how many models lit their own pixel and how many other pixels are lit.
- `picture` writes the first picture as half floats in linear light, four for each pixel.

## A town

[aion.town](../pkg/town/town.blood) reads a harbour town of 10,021 models from `town.bin` and `art.png` in a folder, moves 1,000 of them and draws all with [the standard look](World.md) through its public interface. The two files are not part of this repository. [aion.town.vulkan.debug](../pkg/town_vulkan_debug/main.blood) measures it on Linux with the native player's renderer and without a window, at 2560 by 1440 pixels.

```sh
blood build --release aion.town.vulkan.debug.main -o target/town
target/town picture FOLDER 12 standing noon.png
yes "" | target/town measure FOLDER 16.2 standing moving 1 1000
target/town first FOLDER suite
```

- `picture` takes the hour and the camera (`standing`, `walking` or `street`) and writes the first picture as a PNG.
- `measure` also takes whether the models move, the strength of the glow and the number of pictures. It prints `begin` after 60 pictures, waits for a line, draws, prints one line of JSON and waits for another line. `wallMs` is the time from picture to picture. `moveMs` is the movement, which is the game's own work. `showMs` is the standard look on the processor and `drawMs` the renderer. `cardMs` is the median time from the start to the end of one picture on the graphics card. One picture is on its way at a time.
- `first` prints the time from the start of the renderer to the first picture on the card, with the standard look (`suite`) or as a flat crowd without a look (`plain`). The shaders are translated before that, as they are in a packed game. Then it waits for a line, so that a script can read the memory of the process.

## Native Metal

Only the macOS player needs [aion.metal](Metal.md). It drives Metal directly. Its AppKit window supplies the layer, focus events, the current drawable size and per-screen EDR information. On focus loss stop interactive input, cancel held actions and suspend interactive time. A standalone headless replay can continue.

Negotiate the display at launch and again when screens or available HDR headroom change. The default output is extended linear sRGB on a half-float EDR drawable. The SDR fallback records its reason. `Output.report` returns the API-neutral [output report](Present.md#hdr-output-selection). The [drawable check](Present.md#drawable-checks) compares the presented drawable, read back with `Gpu.read`, with the CPU reference from `Output.target` before the OS composites it, so other backends are accepted by the same arithmetic. Physical panel luminance needs independent measurement.

Create a [GpuTimer](../pkg/metal/timing.blood) only when profiling. For each draw:

1. Call `begin` with a unique frame ID. If the ring is full, draw normally and record a missing sample.
2. Supply `pass` timestamps to every render pass in submission order, then call `resolve` and submit the frame's encoders.
3. Poll `collect` once per frame. Join results to frames by ID. At the end call `drain`. A failed command buffer, incomplete coverage or invalid counter cannot yield a successful frame budget.

`Gpu.timer` fails with why timing is off (`Off`: no stage-boundary timestamps, a pass count outside 1 to `MAX_PASSES`, or a counter sample buffer Metal refused). Record the reason and keep drawing untimed.

The total spans the first GPU start and last GPU end. `FrameTime.work_ns()` leaves out the time in which no pass ran, such as the wait for an image of the window. Never sum individual timings. Tile-based hardware may start several passes together. To measure each in isolation, encode the same passes one at a time and call `Gpu.wait` on each ticket. Keep this second run out of the frame budget. Each in-flight slot owns its own counter sample buffer. Counters are read only after GPU completion because resolving in the drawing command buffer can read stale fragment counters.

`FrameTime`, `PassTime` and `SpanError` are defined in [aion.present](Present.md#timing). If a query returns a frame without a usable interval, store the name of `FrameTime.span_error` with its submission ID. A `nonEnclosingStart` or `nonEnclosingEnd` means the first or last stamp fell inside the measured work. Individual durations may remain useful. Keep the total null. A pass omitted from the query reports `incomplete`, and invalid counters, periods and unrepresentable durations have separate codes. Track absent submissions (no returned ID) and unavailable timers independently. Missing samples count against coverage.

Run the hardware control on a Mac with GPU timestamp support.

```sh
blood run --release aion.metal_measure.main -- timing
blood run --release aion.metal_measure.main -- timing --isolate
```

The first pass has a variable shader workload. The second stays fixed. Both commands validate every interval and increasing workload. The isolated run additionally checks that a heavier first pass does not inflate the second one. Report the device and driver with results.
