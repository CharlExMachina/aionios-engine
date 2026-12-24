# Record and render gameplay

Open a scene in a development player and press **F9** to start a take. Press F9 again to save it. You can also use `aionios capture start` and `aionios capture stop` from another terminal. The browser development player downloads a take with its record button.

A take is a single `.aion` file containing the committed simulation history and presentation cues. Take it to a different checkout or computer with matching game content. Choose the resolution, frame rate, HUD and color when you make the movie. **Every export profile defaults to HDR10.** Only `--color sdr` requests SDR.

## Install the tools

[Install the launcher](Tool.md#install-the-launcher) once per machine. In a game checkout it installs and runs the revision the game pins. The project supplies one built player executable. See [Connect a game](#connect-a-game).

Play and recording work without codecs. Movie export needs FFmpeg with AAC, FFprobe and a GPU supported by the player. For HDR install MediaInfo and a Main 10 HEVC encoder in FFmpeg. The tool tests libx265 and then VideoToolbox when available. For SDR install libx264. On Linux a player needs a Vulkan 1.3 driver, and a window needs a Wayland compositor. Building one there also takes `clang`, `lld` and the development files of Vulkan, the Wayland client and ALSA, which Debian and Ubuntu call `libvulkan-dev`, `libwayland-dev` and `libasound2-dev`. Offscreen export runs without a window. macOS uses Metal and AppKit.

## Find a scene

```sh
aionios scenes --json
aionios capture list --json
aionios play --scene docks
```

Both commands read the same catalog. An exact ID selects one entry. For two scenes named `city/docks` and `lab/docks`, use the entire ID. Omitting `--scene` selects the catalog default. The capture list includes demo lengths, input modes, active sessions, saved takes and the result of the native readback and HDR encoder probes. The `color.hdr` and `color.sdr` entries each report availability, with the selected encoder or a reason for failure. A successful probe at small dimensions still requires the selected size to pass at export.

## Record once

From a second terminal, choose a session ID from `capture list` if several players are open.

```sh
aionios capture start --session 1234
aionios capture stop --session 1234
```

The player can also run without a window. A demo is optional. Use `--ticks` for a fixed length, `--input` for a command stream, or `--drive` to direct an interactive run. An existing destination is refused. With no `--out` the player writes a unique file under `artifacts/takes`.

```sh
aionios capture record --scene docks --out docks.aion
aionios capture record --scene lab/docks --ticks 120 --preview-fps 15 --out lab.aion
aionios capture record --scene lab/docks --input commands.json
aionios capture verify lab.aion
aionios capture verify lab.aion --tick 60
aionios capture review docks.aion --event Jump --occurrence 2
```

With `--preview-fps`, the player draws the selected frames and writes the final still. The `preview` object gives its size, rate, frame count and still path. Run the returned `next` command to encode the preview movie. To make another movie at the same size, change `--fps` in that command and keep the take path.

A command file uses the game's serialized commands. The following input fits a game with integer commands. Ticks begin at one. Batches must be nonempty and strictly increasing. An omitted tick receives no commands.

```json
{"ticks":120,"batches":[{"tick":1,"commands":[1]},{"tick":75,"commands":[0]}]}
```

A command that is an enum names its variant. An unnamed field is written as its value and several as a list, at any depth: `"Flip"`, `{"Move":127}`, `{"Swap":["Hook","Barrel"]}`, `{"Lift":{"load":"Barrel"}}`. States and events are printed in the same form.

For a live conversation over standard input and output, run `aionios capture record --scene lab/docks --drive`. Each JSON line gets one reply. Simulation time stands still between requests. The following sequence makes a slow-motion cut, draws a still and switches scenes.

```json
{"op":"state"}
{"op":"speed","rate":"1/2"}
{"op":"camera","center":[0.2,0],"zoom":1.5}
{"op":"hud","visible":false}
{"op":"advance","ticks":60}
{"op":"still"}
{"op":"switch","scene":"docks","demo":true}
{"op":"advance","event":"Jump","maxTicks":240}
{"op":"seal"}
```

Advance accepts a count or an absolute local `to` tick. A `commands` array applies once on the first tick of that request. An event search reports `reached` and the events it crossed. Use `restart` to restart the active scene. A rejected switch leaves the current session and recording in place. Each malformed line gets an error reply. If a save fails, retry with a fresh path using `{"op":"seal","out":"second.aion"}`. The player keeps the take until the save succeeds.

Camera centers use normalized screen coordinates, with [0, 0] at the center and positive Y up. Zoom ranges from 1 to 32. The crop must stay inside the image. Cropping changes model projection and sprite positions together. HUD layout uses the final viewport. Speed is a positive rational rate. Edits apply from the current tick until another edit or a scene cut.

A seal saves the committed history without advancing the game. Verification replays the commands and checks digests of state and events. Seek restores a checkpoint and advances to the requested tick. If history fills up, play continues. Begin a fresh take to anchor it at the current state.

## Make a movie

```sh
aionios capture --scene docks --profile draft
aionios capture render lab.aion --fps 60
aionios capture render docks.aion --profile master --fps 24000/1001
aionios capture render docks.aion --size 1080x1920 --fit reframe --hud off
aionios capture render docks.aion --from-tick 121 --duration 2.5s --color sdr
aionios capture render lab.aion --timing observed
```

| Profile | Size | Frames per second | HUD | Color |
| --- | --- | --- | --- | --- |
| `draft` | 960 × 540 | 30 | On | HDR10 |
| `share` (default) | 1920 × 1080 | 60 | On | HDR10 |
| `master` | 3840 × 2160 | 60 | Off | HDR10 |

`pad` preserves 16∶9 composition and fills unused space with black. `reframe` asks the presenter for the requested aspect ratio. Use even dimensions from 16 to 8192 with at most 35,389,440 pixels. For an 8K UHD frame use `--size 7680x4320`. The renderer and encoder each need to handle the requested size. Use `--frames N` for N complete frames or `--duration` for an interval with a possible partial final frame. The duration accepts milliseconds or seconds with up to three decimal places.

The movie result includes the decoded audio measurements. Check `audio.hasSignal` for a peak above 0.0001 of full scale, `audio.decodedPeak` for the measured level and `audio.samples` for the length. A silent interval can contain a full track of silent samples.

Movie frame zero uses `--from-tick`, which defaults to tick 1. The default fixed clock selects a half-open tick range. For a rate `p/q` and a take clock `H`, frame `i` samples `first + i × H × q / p`. A 120 Hz scene previewed at 15 FPS can export 60 distinct pictures per second from committed ticks. Subtick pictures interpolate continuous transforms, rig poses and camera motion, or hold a frame at discontinuities. Use `--exact` to refuse interpolation and holds. The 48 kHz mix follows absolute sample boundaries, including warm-up for voices that began before a cut.

Observed timing uses recorded submission times for a live window or preview. Each draw carries a submission time. A compositor reply identifies a presented or discarded frame. Presented timestamps stay in the clock domain reported by the device. Missing replies stay unconfirmed. Observed output skips discarded frames and preserves the submission intervals of the others. A submission timestamp alone cannot establish when a display showed a picture. Use fixed timing for portable edits with a requested frame rate.

Gameplay identity includes the resolved scene, rules, tick frequency, seed and options. A gameplay mismatch stops replay. An appearance mismatch permits gameplay verification. Restore matching assets for a faithful render or use `--restyle` to record both appearances in the output evidence. Moving from the browser to Vulkan or Metal records the renderer change.

The appearance of a scene with [a look](Look.md) covers every field of the look and of its meshes, except the rows that a game [pours](Look.md#pouring-a-large-stream) into a stream. A game whose poured rows can change puts them into the appearance bytes of its [stage](Player.md). A field that stands at its default leaves the appearance as it is, so an engine that gains a field keeps matching the takes that never set it. A field at another value is a mismatch.

In a scene with [models that the chip moves](Player.md#models-that-the-chip-moves), the appearance also covers the name of each mover and how many numbers it takes.

## Inspect the result

Standard output carries JSON. Standard error carries progress and the job ID. Each job owns its directory under `artifacts/captures`. Keep the manifest and its files together for verification. Replace `ID` with the returned identifier.

```sh
aionios capture status ID
aionios capture wait ID
aionios capture cancel ID
aionios capture verify ID
aionios capture render ID --size 1920x1080
aionios capture review ID --event Jump --around 250ms
```

The lock ties cancellation to the active job. A failed export preserves a sealed take. An incomplete movie stays out of the published results. The result separates media, presentation, replay and gameplay. An unasserted outcome is JSON `null`. An explicit negative outcome makes the command fail even when the movie passes verification.

## HDR output and measurement

To check a standalone delivery without changing it, run `aionios capture verify delivery.mp4 --color hdr > measurement.json`. A mismatch rejects the file. For a passing HDR10 delivery, read `luminance.peakYNits`, `luminance.maxCll` and `luminance.maxFall`. A movie without its source reports `sourceMatched` as `null`.

The native player reads resolved, linear Rec. 709 scene pixels before the monitor transform. It draws each picture twice and refuses a movie whose second draw differs. Its models use pipelines that [repeat](Metal.md#pictures-that-repeat). HDR maps 203 nits of reference white to a 1,000 nit master, then sends limited-range P010 to the encoder. An index binds each frame's time, pose, byte count and digest. Independent linear samples check the input plane and the decoded result. [aion.capture.pixels](../pkg/capture-pixels/package.blood) packs the P010 and RGBA planes on every core. It is a separate package, so a game that only records and replays takes needs no scheduler.

| Field | What it establishes |
| --- | --- |
| `signalValid` | HEVC Main 10, limited range, BT.2020, PQ, centered chroma, timing, and consistent mastering and light metadata in the MP4 track and HEVC stream. The checks use FFprobe, FFmpeg and MediaInfo. |
| `rangeDemonstrated` | Decoded light exceeds diffuse white. Dark scenes can pass signal validation without demonstrating highlights. |
| `sourceMatched` | Sampled decoded values agree with the recorded linear source under the declared transform. A standalone movie lacks source evidence and reports `null`. |

The exporter measures MaxCLL and MaxFALL on the encoded stream, writes the values into both the container and stream, verifies them and checks the decoded pixel digest. The luminance report and heatmap identify highlight locations. A review clip has its own measurements.

## Connect a game

A project with [`modules.game`](Game.md#the-game-in-aioniosjson) is connected: the commands build and start its development program. A game with a program of its own declares the command under `modules.player` in `aionios.json`. It runs relative to the project root. This example assumes the development executable has been built.

```json
{"player":{"command":["target/game-dev"]}}
```

The command is the game's [development program](Player.md#native-programs), which calls `aion.player.studio.ask(scenes, words)` and, for an action that needs the stage, `aion.player.studio.develop(scenes, stage, build, wishes, job)`. `scenes` is the game's catalog: each entry has a typed [scene](Replay.md), initial state, title, optional command tape and the presenter that its stage makes. The stage supplies assets, and the presenter supplies event names, sounds, a frame and an optional gameplay outcome. The same catalog serves [web builds](WebPlayer.md).

Every entry participates in discovery, live play, recording, seeking and export. Keep mutable actor state in the active session. Asset data can be shared. A stable `(mesh, instance)` key identifies one pose across draws. Supply full deforming spans after a fresh activation, a gap in visibility or a resource rebuild.

The tests of [aion.player.studio](../pkg/player-studio/movie_tests.blood) drive every action with a small game and a test layer that paints in place of the GPU. They hold answers, takes and movie streams to recorded digests, so a change to any byte fails a test.

### Test the command path

[The capture tests](../pkg/cli/capture_tests.blood) run the built `aionios` with [a small game](../pkg/orbit/orbit.blood) that has one scene without a demo and draws with the renderer of the system. They record, drive, render, review, verify and cancel takes, and break them on purpose. Its programs are also the shortest examples of a development program: [one for macOS](../pkg/orbit_debug/main.blood) and [one for Linux](../pkg/orbit_vulkan_debug/main.blood).

```sh
blood run aion.helper.main
blood test pkg/cli
```

They need a GPU, FFmpeg with libx264 and, for HDR movies, MediaInfo and a Main 10 encoder. `brew install ffmpeg media-info` or `apt-get install ffmpeg mediainfo` installs all of them. The tests set `HOME` to a folder of their own, so a MediaInfo that finds its libraries through `$HOME` does not start. A test fails and names what to install when a program is missing, so a run that passes has made and measured an HDR movie.

## Packages

| Package | What it holds | What it reaches |
| --- | --- | --- |
| [aion.capture](../pkg/capture/take.blood) | Takes, journals, schedules, the player protocol and linear samples | Nothing |
| [aion.capture.pixels](../pkg/capture-pixels/packer.blood) | CPU packing to P010 or RGBA | The thread pool |
| [aion.movie](../pkg/movie/command/command.blood) | The commands of `aionios capture`: record a scene, encode, tag, measure, verify and review | Files, processes, the clock and the thread pool |
| [aion.tap](../pkg/tap/tap.blood) | Conversion of a linear Metal picture to the same bytes on the GPU | The [Metal package](Metal.md) |

The host program calls `aion.movie.run(args, engine)` for `aionios capture` and `aion.movie.player(action, args, engine)` for the actions that go straight to the player. Both print their answer and return the exit code. It is 0 for success, 1 for an answer with `ok` false and 2 for a refused request.

FFmpeg, FFprobe, MediaInfo and the player are child processes in a scope. An interrupt, a hangup or a termination signal cancels the scope, which ends every child and its process group. A child has finished when its standard output ends, so a tool must keep that output open until it exits.

### Memory

Recording passes each picture from the player to the encoder in pieces of 64 KiB. The digest, the P010 check and the linear samples read the same pieces. Measuring a movie holds one decoded picture, and the heat map keeps four bits for each pixel. The capture process therefore peaks at about 38 MB for 3840 × 2160 and 126 MB for 7680 × 4320. The encoder and the player use their own memory beside it.

### Pictures from the GPU

`Tap.new(gpu, scene, format)` takes a resolved RGBA16F texture. `Tap.draw` encodes the caller's draw and the conversion in one command buffer and returns the BLAKE3 digest of the picture. `Tap.confirm` draws twice, refuses a second picture with other bytes and returns the digest. The shaders of the draw need [`aion.shade.APART`](Metal.md#pictures-that-repeat) to pass. `Tap.pour` hands the bytes of the last picture to a closure in pieces. A light value that is not finite, or beyond the half-float range, stops the picture. The first compute dispatch of a process costs memory in the driver, so keep the tap out of [live play](Metal.md#memory).

```blood
let tap = aion.tap.Tap.new(gpu, scene, .P010)?
defer tap.release()
let shown = tap.confirm(mut gpu, scene) { mut encoder => draw(mut encoder)? }?
tap.pour(mut gpu) { piece => encoder_input.write(piece)? }?
```
