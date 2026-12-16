# Gameplay capture

Run `aionios capture` inside a trusted game checkout. The CLI finds the nearest `aionios.json` or accepts `--project DIR`. Each game declares its own scenes, quality levels, events and adapter. Aionios schedules frames, checks the stream, runs local codecs, tracks jobs and reviews evidence. Only the adapter knows how to open the game, render it, produce sound and verify gameplay.

## Install a specific version

A developer can install the tool without adding any dependencies to the shipped game. On macOS and Linux use Rust 1.99.1, Git, FFmpeg with libx264 and AAC, and ffprobe. The test adapter also needs Python 3. Run this from an engine clone to pin its current commit.

```sh
rev=$(git rev-parse HEAD)
prefix="$HOME/.local/share/aionios/toolchains/$rev"
cargo install --locked --git https://github.com/CharlExMachina/aionios-engine.git \
  --rev "$rev" --root "$prefix" --features capture aionios-cli
export PATH="$prefix/bin:$PATH"
aionios --version
aionios capture list --project tools/capture-test
aionios capture --project tools/capture-test --size 640x360
```

A game can set `"toolchain": {"revision": "<40 hex digits>"}` in its manifest. A capture-enabled CLI uses the executable in that revision's directory when its own revision differs. Missing installations fail with setup instructions. Opening a project never implicitly fetches or installs software. Record the approved tool revision separately from the game's Rust dependencies so upgrading the recorder leaves the simulation lockfile and old replays intact.

The command runs the configured adapter as a local process with the game's permissions. Review unfamiliar game projects before using them. No daemon, editor or desktop recorder is involved.

## Commands for agents

The capture command runs to completion. It prints its ID on stderr as soon as the job exists. Stdout contains one JSON object. Use a second process to check progress or cancel a running job. Here `$id` represents the returned ID.

```sh
cd tools/capture-test
aionios capture list
aionios capture --scene orbit --profile draft
aionios capture review "$id" --event Apex --around 250ms
aionios capture render "$id" --profile master --fps 30
aionios capture verify "$id"
aionios capture status "$id"
aionios capture wait "$id"
aionios capture cancel "$id"
```

- `list` reports what this game has registered. An omitted scene uses `defaultScene`. Quality defaults to the first listed value.
- `--profile draft` gives 960 × 540 at CRF 21. The default `review` gives 1920 × 1080 at CRF 16. `master` gives 3840 × 2160 at CRF 12. `--size WIDTHxHEIGHT` overrides dimensions. Use even dimensions from 16 through 4096, up to 4096 × 2160 pixels. The adapter handles `--fit pad` or `--fit reframe` and records what it drew. A game can reject unsupported modes or dimensions.
- `--replay FILE` opens an existing game recording. `render ID` makes a linked offline take using the parent's replay and original tick window. A shorter selection can override its start and length. A child that reaches the parent's end must match its gameplay digest. Rendering a live take reconstructs the game under the offline camera and clock. To see the original performance, use `review`.
- `review` defaults to the first occurrence within the shot. Select another with `--occurrence 2`. The answer identifies the exact original frame, its two neighbours if the event fell between frames, or `unavailable` if the images cannot establish it. Previews of pending inputs and interpolated images cannot prove an exact match. The clip is a re-encoded excerpt, and PNGs come from decoded original frames. Indices are zero-based and the end of `sourceFrames` is exclusive.
- `verify` checks archived file hashes, the index, decoded video times and decoded audio against the source. It preserves the original gameplay verdict. Use `render` to run gameplay again. Integrity checks detect accidental damage and do not authenticate a maliciously altered archive.

## Clocks and evidence

**Offline** is the default. For a fixed simulation frequency `hz` and output `fps`, frame `i` shows the committed state after tick `first + i × (hz / fps)`. Run every tick in `[first, end)`, including the last unsampled ticks. Advance camera, pose and cue history even on ticks without pictures. The encoder can take as long as necessary per frame within the progress timeout. A 60 fps movie makes no claim about live speed.

The default output is 60 fps. Choose an integer rate of 1–240 that divides the tick rate exactly. With audio, the tick rate must divide 48,000. Set `--from-tick T` plus either `--frames N` or `--duration 3.25s`. A duration rounds up to whole frames and reports `roundedUp`. The end must fit inside the source. If an implicit range has a fractional final frame, choose a shorter range explicitly. Limit 216,000 frames per job.

**Live** requires an adapter with `live: true`. `aionios capture --mode live --overlay fps` records actual draw timestamps and committed ticks. The adapter owns real-time encoding. Preserve gaps and raise a recording failure for missing pictures. The CLI reports observed draws per second, tick intervals and timing anomalies. Each host must document where its measurements occur. Draws per second cannot establish actual panel refresh.

Find files in `artifacts/captures/<id>/`. The manifest records tool revision, game identity, request, clock, checks and BLAKE3 hashes. The replay, presentation, events, JSONL frame index and original PCM stay alongside the MP4 and preview. Offline frames have a raw pixel hash and may have a game-supplied pose hash. Output is H.264 8-bit SDR with BT.709 primaries and matrix, sRGB transfer, limited range and optional mono AAC. Use [linear inspection](Inspection.md) for HDR measurements.

Exit code 0 means the requested operation succeeded. Check `verified.gameplay` separately. A null verdict means there was no scenario assertion. A failed gameplay assertion retains a complete movie with `ok: false` and exits 1. A failed or cancelled capture exits 1 and preserves available evidence. Invalid requests and command errors exit 2. Background workers are terminated on cancellation or a 120-second progress timeout. `wait` reports a stale job if its owner stops updating for five minutes.

## Adapter protocol, schema 1

Copy the [minimal manifest](../tools/capture-test/aionios.json) and [CPU implementation](../tools/capture-test/adapter.py) into a new project to experiment. The test uses a toy tape. A game should use independently verified replay bytes and identify its build, rules and assets.

The adapter runs from the project root using an executable and argument array. Use newline-delimited UTF-8 JSON over stdin and stdout. Flush each message, send diagnostics to stderr, and keep binary picture data on stdout immediately after its header. No shell expansion occurs.

1. Read `{schema,id,directory,settings,replay,parent}`. The last two fields may be null. Open the named scene or supplied tape. Write `replay.aion` into `directory`. Return `{schema:1,first,end,hz,audio,identity}`. A live adapter collects its observations first and adds `observed:{frames,durationUs}`.
2. Read the [schedule](../crates/aion-capture/src/timeline.rs). Fixed clocks include `fps` and `stride`. Observed clocks include `durationUs`. Both include `first,end,hz,frames,samples,roundedUp`. Replay warm-up from a trusted starting state. Derive the expected gameplay digest through `end-1`.
3. Send `{schema:1,through,digest,width,height,quality,color:"srgb",events,presentation,gameplay}`. Events are ordered `{tick,name,data?}` records. Include actual renderer, transform, camera and asset information in `presentation`. Set `gameplay` to true, false or null.
4. Offline, send exactly `frames` headers `{index,tick,bytes,pose?}`, each followed immediately by `width × height × 4` opaque top-down RGBA bytes. The host consumes one image at a time and the pipe applies backpressure. Live, write `pictures.tmp.mkv` with H.264 and microsecond timestamps, then send one JSON array of `{index,tick,pts,pending,interpolated}` records. The first live timestamp is zero. Fixed index PTS is in frames. Live index PTS is in microseconds.
5. For sound, write exactly `samples` little-endian mono float32 samples to `audio.f32` at 48 kHz. Return `{through,digest,expectedSound,details}` from the actual presentation run, close stdout and exit successfully. Send `{"error":"reason"}` instead of a JSON record on failure.

Run the black-box suite from the engine root with `cargo build --locked --release -p aionios-cli --features capture` and `python3 tools/capture-test/check.py target/release/aionios`. It exercises a second project, negative controls, frame and audio checks, event review, cancellation, and linked renders.
