# Gameplay capture

Run `aionios capture` inside a trusted game checkout. The CLI finds the nearest `aionios.json` or accepts `--project DIR`. Each game declares its own scenes, quality levels, events and adapter. Aionios schedules frames, checks the stream, runs local codecs, tracks jobs and reviews evidence. Only the adapter knows how to open the game, render it, produce sound and verify gameplay.

## Install the tools

A developer can install the tool without adding any dependencies to the shipped game. On macOS and Linux use Rust 1.99.1, Git, FFmpeg with AAC and ffprobe. Use FFmpeg with libx265 or HEVC VideoToolbox and Main 10 support for HDR. Include libx264 for SDR fallback. Install the launcher once per machine. It is the only manual step.

```sh
cargo install --locked --force --root "$HOME/.local" \
  --git https://github.com/CharlExMachina/aionios-engine.git \
  --features capture,profile,experiments aionios-cli
command -v aionios
aionios toolchain path
```

This puts the launcher in `~/.local/bin`, which must be on PATH. `--force` replaces whatever launcher is already there, a symlink into an installed toolchain included. `command -v aionios` must print `~/.local/bin/aionios`; if it names another file, that older launcher comes first on PATH and must be removed. Run in a game checkout, `aionios toolchain path` must print a directory. A launcher from before this command existed answers `Unknown or disabled module` instead.

A game pins one engine revision. Its manifest names it as `"toolchain": {"revision": "<40 hex digits>"}`, the same revision its Rust dependencies use. When the launcher's own revision differs, it runs `~/.local/share/aionios/toolchains/<revision>/bin/aionios` with the same arguments. It does so for its modules and for any command it does not know, so a module that a later revision adds, or one this launcher was built without, still reaches the pin. If that directory has no `aionios`, the launcher first prints one line on stderr and installs the revision, the way rustup installs a pinned Rust toolchain. A directory holding only `aionios`, as a revision older than `aion-check` does, still runs.

- It runs `cargo install --locked --git https://github.com/CharlExMachina/aionios-engine.git --rev <revision>` for `aionios-cli` with `capture,profile,experiments`, then for `aion-check`. `CARGO` selects the Cargo executable, as it does for Cargo's own subprocesses. Otherwise the launcher uses `cargo` from PATH, then the one `rustup which cargo` names. Without either it names the rustup command that installs Rust.
- Both install into `<revision>.partial` beside the final directory, which is renamed into place only when both succeed. A failed install removes `<revision>.partial`. One interrupted by a kill leaves it until the next install of that revision, which removes it first. Neither leaves a partial toolchain in the final directory.
- An exclusive lock on `toolchains/<revision>.lock` serializes concurrent launches. A launch that waited on the lock finds the finished toolchain and uses it.

The first use of a revision needs network access and builds for a few minutes. Later uses are offline. `aionios toolchain path [--project DIR]` needs both tools. It installs the project's pin the same way when either is missing and prints its `bin` directory, so a script or test runs the pinned checker as `"$(aionios toolchain path)/aion-check"`. Never install a pinned revision by hand.

The command runs the configured adapter as a local process with the game's permissions. Review unfamiliar game projects before using them. No daemon, editor or desktop recorder is involved.

Each adapter, encoder and probe runs as a worker in its own process group. Cancellation kills every live group, so an interpreter behind a language version manager stops too, and the owner's blocked pipe reads and writes end with it. Nothing in the supervisor runs on a timer. A worker's process ID stays registered until the worker has exited and before it is reaped, so a cancellation never signals a reused ID. A worker that crashes closes its pipes, one that exits reports its status, and one that sends a malformed or out-of-order record fails the take. A worker that never answers is a bug in the game. Stop it with Ctrl-C, SIGTERM or `aionios capture cancel`. A stopped worker never leaves a file named as the finished movie.

## Commands for agents

The capture command runs to completion. It prints its ID on stderr as soon as the job exists. Stdout contains one JSON object. Use a second process to check progress or cancel a running job. Here `$id` represents the returned ID.

```sh
aionios capture list
aionios capture --scene orbit --profile draft
aionios capture --scene orbit --color hdr --profile master
aionios capture review "$id" --event Apex --around 250ms
aionios capture render "$id" --profile master --fps 30
aionios capture verify "$id"
aionios capture status "$id"
aionios capture wait "$id"
aionios capture cancel "$id"
```

- `list` reports what this game has registered. An omitted scene uses `defaultScene`. Quality defaults to the first listed value.
- `--profile draft` gives 960 × 540 at base CRF 21. The default `review` gives 1920 × 1080 at base CRF 16. `master` gives 3840 × 2160 at base CRF 12. The x264 path uses the base CRF, x265 adds one and VideoToolbox uses a size-dependent bitrate. `--size WIDTHxHEIGHT` overrides dimensions. Use even dimensions from 16 through 4096, up to 4096 × 2160 pixels. The adapter handles `--fit pad` or `--fit reframe` and records what it drew. A game can reject unsupported modes or dimensions.
- `--replay FILE` opens an existing game recording. `render ID` makes a linked offline take using the parent's replay and original tick window. A shorter selection can override its start and length. A child that reaches the parent's end must match its gameplay digest. Rendering a live take reconstructs the game under the offline camera and clock. To see the original performance, use `review`.
- `review` defaults to the first occurrence within the shot. Select another with `--occurrence 2`. The answer identifies the exact original frame, its two neighbours if the event fell between frames, or `unavailable` if the images cannot establish it. Previews of pending inputs and interpolated images cannot prove an exact match. The clip is a re-encoded excerpt, and PNGs come from decoded original frames. Indices are zero-based and the end of `sourceFrames` is exclusive.
- `verify` checks archived file hashes, the index, decoded video times and decoded audio against the source. It preserves the original gameplay verdict. Use `render` to run gameplay again. Integrity checks detect accidental damage and do not authenticate a maliciously altered archive.

## HDR output and measurement

Every take defaults to `--color auto`. A movie has its own signal and can be captured in HDR even when the current screen only supports SDR. Changing quality, frame rate or camera never opts out of HDR. Read `output.signal`, `output.encoder`, `output.reason` and `output.lightMetadata` in the result.

| Request | Selection |
| --- | --- |
| `auto` | Prefer 10-bit PQ in Rec.2020. Use sRGB on explicit lack of adapter or encoder support and report why. |
| `hdr` | Require the same HDR path. Fail if unavailable. Recommended for regression tests. |
| `sdr` | Opt out. Write H.264, limited-range BT.709 with sRGB transfer. |

The CPU example provides a real 10-bit input. A GPU game should use resolved linear pixels, preserving highlights through compositing. [Rust reference](../crates/aion-color/src/video.rs) and [GPU output](../crates/aion-color/web/output.mjs) use 203 cd/m² reference white, a shared highlight gain toward a 1,000 cd/m² mastering target, D65, BT.2020 non-constant-luminance Y′CbCr and [PQ](https://www.itu.int/rec/R-REC-BT.2100/en). The reference white follows [BT.2408](https://www.itu.int/pub/R-REP-BT.2408). Encode exactly once. An SDR screenshot with PQ metadata fails the source contract.

With `--color sdr` or an adapter that declares `hdr: false`, Aionios selects SDR without querying FFmpeg. Otherwise it tries libx265 first offline, VideoToolbox first live. It encodes and decodes a four-step PQ ramp at the requested size, checks sample levels, profile, 10-bit pixel format, tags and chroma position before asking the game to draw. For live HDR, the host gives FFmpeg one private black P010 picture while the adapter warms up. The [trim filter](https://ffmpeg.org/ffmpeg-filters.html#trim) removes it before encoding, and the real first picture starts at zero. The preflight checks the decoded ramp, frame count and first timestamp. The live fixture exercises six distinct pictures at uneven intervals and rejects a disagreement between the transport and final index. An explicit adapter preflight refusal can trigger one SDR retry in auto. A malformed signal, missing picture or encoder failure during a take fails the job. No mid-shot downgrade occurs.

| `output.reason` | Cause |
| --- | --- |
| `disabled by --color sdr` | The request opted out. |
| `project adapter only supplies sRGB` | The adapter declares `hdr: false`. |
| `no Main 10 encoder available` | FFmpeg lists neither libx265 nor `hevc_videotoolbox`. |
| `Main 10 output probe failed (<encoder>: <error>, …)` | Every listed encoder failed the ramp probe. |
| the adapter's `hdrUnavailable` text | The adapter refused HDR in its preflight. |

An SDR fallback encodes with libx264 offline and lets the adapter encode H.264 live. With `--color hdr` each of these reasons fails the job instead. VideoToolbox marks centered chroma as left-sited in its HEVC sequence header, so its output passes through the `hevc_metadata` bitstream filter with `chroma_sample_loc_type=1`.

For HDR, inspect `luminance.json` and `heatmap.png`. The tool decodes all frames of the actual encoded picture stream before remuxing it without video transcoding. `verify` repeats the scan on the final MP4, including its decoded BLAKE3. MaxCLL is the maximum linear RGB component, MaxFALL the highest frame mean of per-pixel maximum RGB, both rounded up. The histogram, brightest pixel position and false-color map use linear Rec.2020 luminance Y. Counts above reference white and counts above the mastering target are distinct. `boundsNits` gives the inclusive upper bound of each color up to the overflow bin. Chroma is reconstructed per centered 2×2 block. A 65,537-entry inverse-PQ table limits decoding cost. The scan splits each frame into fixed row bands and reduces them in a fixed order, so sums and the brightest-pixel position are identical for any worker count. Ties for the brightest pixel resolve in 2×2 chroma-block order. Frames under 500,000 pixels are scanned on the calling thread. For large frames the scanner requests a [one-packet output queue](https://www.ffmpeg.org/ffmpeg.html#Advanced-options) on [FFmpeg 6](https://github.com/FFmpeg/FFmpeg/blob/n6.0/fftools/ffmpeg_opt.c#L1436) or newer. [Earlier builds](https://github.com/FFmpeg/FFmpeg/blob/n5.1.6/fftools/ffmpeg_opt.c#L3569) retain the default queue. These are signal estimates and cannot certify the light emitted by a panel. Compare original linear buffers with [the inspection tools](Inspection.md) when investigating clipping.

Where FFmpeg exposes both mastering and content-light options, Aionios writes and verifies target and measured light metadata. Otherwise `lightMetadata` is false and measurements remain available beside the file. Output always requires correct HEVC Main 10, hvc1, limited range, centered 4:2:0, BT.2020 primaries and matrix, and ST 2084 tags. Review clips keep the transfer function and use an explicit rational encoder time base: `1:fps` on a fixed clock, `1:1000000` on an observed clock. Preview and review PNGs are tone-mapped for ordinary displays: the top quarter of the range is compressed with one scalar per pixel, which preserves chromaticity.

## Clocks and evidence

**Offline** is the default. For a fixed simulation frequency `hz` and output `fps`, frame `i` shows the committed state after tick `first + i × (hz / fps)`. Run every tick in `[first, end)`, including the last unsampled ticks. Advance camera, pose and cue history even on ticks without pictures. The encoder can take as long as necessary per frame. A 60 fps movie makes no claim about live speed.

The default output is 60 fps. Choose an integer rate of 1–240 that divides the tick rate exactly. With audio, the tick rate must divide 48,000. Set `--from-tick T` plus either `--frames N` or `--duration 3.25s`. A duration rounds up to whole frames and reports `roundedUp`. The end must fit inside the source. If an implicit range has a fractional final frame, choose a shorter range explicitly. Limit 216,000 frames per job.

**Live** requires an adapter with `live: true`. `aionios capture --mode live --overlay fps` records actual draw timestamps and committed ticks. For live SDR the adapter owns real-time H.264 encoding. For live HDR it delivers timed P010 pictures and Aionios encodes them and restores each observed timestamp. Preserve gaps and raise a recording failure for missing pictures. The CLI reports observed draws per second, tick intervals and timing anomalies. Each host must document where its measurements occur. Draws per second cannot establish actual panel refresh.

Find files in `artifacts/captures/<id>/`. The manifest records tool revision, game identity, request, clock, checks and BLAKE3 hashes. The replay, presentation, events, JSONL frame index and original PCM stay alongside the MP4 and preview. Offline frames have a raw pixel hash and may have a game-supplied pose hash. Audio is optional mono AAC.

Exit code 0 means the requested operation succeeded. Check `verified.gameplay` separately. A null verdict means there was no scenario assertion. A failed gameplay assertion retains a complete movie with `ok: false` and exits 1. A failed or cancelled capture exits 1 and preserves available evidence. Invalid requests and command errors exit 2. Background workers are terminated on cancellation. While a take runs, its owner holds an advisory lock on `owner.lock` in the job folder. `wait` blocks on that lock and then returns the final status. `cancel` sends the owner SIGTERM while it holds the lock, after it checks that the recorded owner ID is a single process other than PID 1, and refuses any other ID. If the owner has already exited, `cancel` says so on stderr and returns the final status. Both report an owner that stopped before it wrote a final status. Ctrl-C ends `wait` without a JSON result.

## Native render targets

A project may use different renderers for different scenes. The ordinary adapter remains the default. An optional `sceneAdapters` entry inside `modules.capture` selects another command for a named scene. Declare that name in `scenes` too. Each entry lists its own `qualities` and `hdr`, and optionally `live` and operating systems. `aionios capture list` reports these as `sceneOverrides`, with availability for this OS. Renders of a prior take keep that take's scene. An unavailable platform, quality or mode fails before starting a job.

```json
{
  "sceneAdapters": {
    "demo": {
      "adapter": ["./bin/native-render", "--record"],
      "qualities": ["max"],
      "hdr": true,
      "live": false,
      "platforms": ["macos"]
    }
  }
}
```

The host can use `aion-capture-gpu` to record without opening a window. Supply a resolved single-level `Rgba16Float` scene in linear Rec.709, where 1 is diffuse white. Bind the source once with `Tap::new(gpu, scene, format)` on the renderer's `aion_metal` device, then call `Tap::write` once per scheduled picture. `Tap` exists on macOS only; `Format` and its sizes are portable. The kernels are Metal Shading Language in [video.metal](../crates/aion-capture-gpu/src/video.metal). The default `Format::P010` applies the same shoulder as the CPU reference, converts to PQ Rec.2020 and packs limited-range 10-bit 4:2:0 with centered chroma, each sample in the top ten bits of a little-endian word. Chroma is averaged over each 2×2 block in code space before rounding. `Format::Rgba` applies the SDR view as opaque sRGB bytes in RGBA order. Include the requested picture size in the render target, with any padding already drawn.

This path intentionally waits for the encoder. It uses one output buffer and one readback buffer, allocated once with the tap, each holding a four-byte fault word followed by one packed picture. Any kernel thread that reads nonfinite or out-of-range light stores 1 into the fault word with a relaxed atomic store. P010 runs a luma kernel with one thread per pair of luma samples and a chroma kernel with one thread per 2×2 block, and `Format::Rgba` one thread per pixel. Each thread writes one word of its plane at its row-major grid position, which aion-metal checks against the bound plane before the dispatch. Recording from the live loop would change the measured performance. Nonfinite scene light, failed command buffers and truncated writes fail the take. The command line, codecs and GPU are all optional dependencies outside simulation.

For frame comparisons, call `Tap::confirmed()` once after creating the tap. Prepare the game state, camera, sounds, temporal history and uniforms once for a picture. Then call `ConfirmedTap::write(gpu, |encoder| draw_full_scene(encoder), sink)`. The draw closure may only re-encode the same frozen scene, including any clears. This path keeps one additional host picture. It sends a single packed frame after two consecutive byte-identical readbacks and reports the number of draws used. Five draws without agreement fail the picture. Use the returned counts in the capture receipt. This costs at least two renders per picture, so keep it out of live profiling. Compare independent exports by tick and frame hash as a separate check. Confirmation alone cannot establish cross-device pixel identity.

The signal check runs on Metal and only on macOS, where a missing device fails it. It sends linear half-float textures through both pipelines, compares the results to the double-precision color reference within one code value, and exercises unaligned widths, primaries, negative and very bright light, invalid light and interrupted writes. A second check spreads NaN and infinite light over several blocks and threadgroups in both formats, expects every take to fail without output, and then expects the clean frame again. It forces the draw sequence A, B, A, A, which must send exactly one copy of A, and a persistent alternation, which must fail within `ConfirmedTap::MAX_DRAWS` with no partial output.

```sh
cargo test --locked -p aion-capture-gpu --test pixels -- --nocapture
```

## Adapter protocol, schema 1

The [test project](../crates/aionios-cli/tests/capture/aionios.json) is a minimal manifest and the [test adapter](../crates/aionios-cli/tests/capture/orbit.rs) a minimal CPU implementation. The test adds the adapter entry, which launches the test program itself. The test uses a toy tape. A game should use independently verified replay bytes and identify its build, rules and assets.

The adapter runs from the project root using an executable and argument array. Use newline-delimited UTF-8 JSON over stdin and stdout. Flush each message, send diagnostics to stderr, and keep binary picture data on stdout immediately after its header. No shell expansion occurs.

Every project sets `modules.capture.hdr`, and every `sceneAdapters` entry sets its own `hdr`: `true` when the adapter supports the HDR protocol below, `false` when it supplies sRGB only. A manifest without it is rejected. An adapter with `hdr: false` records sRGB with the reason `project adapter only supplies sRGB`.

1. Read `{schema,id,directory,settings,replay,parent}`. The last two fields may be null. If `settings.output.signal` is `pq2020`, verify the source target and send `{"signal":"pq2020","format":"p010le"}` first, or send `{"hdrUnavailable":"reason"}` and exit before observing gameplay. Open the named scene or supplied tape. Write `replay.aion` into `directory`. Return `{schema:1,first,end,hz,audio,identity}`. A live adapter collects its observations first and adds `observed:{frames,durationUs}`. In live HDR send each `{index,tick,pts,bytes}` header and P010 picture after preflight, before this source record.
2. Read the [schedule](../crates/aion-capture/src/timeline.rs). Fixed clocks include `fps` and `stride`. Observed clocks include `durationUs`. Both include `first,end,hz,frames,samples,roundedUp`. Replay warm-up from a trusted starting state. Derive the expected gameplay digest through `end-1`.
3. Send `{schema:1,through,digest,width,height,quality,color,events,presentation,gameplay}`. Use the negotiated `pq2020` or `srgb` signal. Events are ordered `{tick,name,data?}` records. Include actual renderer, transform, camera and asset information in `presentation`. Set `gameplay` to true, false or null.
4. Offline, send exactly `frames` headers `{index,tick,bytes,pose?}`, each followed immediately by `width × height × 4` opaque top-down RGBA bytes for sRGB. HDR uses `width × height × 3` bytes of top-down P010. Put limited-range Y codes 64–940 first, then interleaved centered CbCr 64–960 at half width and height. Each sample uses the top ten bits of a little-endian 16-bit word with zero low bits. The host consumes one image at a time and the pipe applies backpressure. For live SDR, write `pictures.tmp.mkv` with H.264 and microsecond timestamps. Both live paths then send one JSON array of `{index,tick,pts,pending,interpolated}` records. The first live timestamp is zero. Fixed index PTS is in frames. Live index PTS is in microseconds.
5. For sound, write exactly `samples` little-endian mono float32 samples to `audio.f32` at 48 kHz. Return `{through,digest,expectedSound,details}` from the actual presentation run, close stdout and exit successfully. Send `{"error":"reason"}` instead of a JSON record on failure.

Run the black-box suite from the engine root with `cargo test --locked -p aionios-cli --features capture --test capture`. It exercises a second project, rejection of a manifest without `hdr`, an adapter that declares `hdr: false`, negative controls, frame and audio checks, event review, cancellation, an owner that dies during a take, a `cancel` that refuses owner IDs 0, 1 and 4294967295 without signalling, a `cancel` that finds its owner gone, linked renders, a toolchain without a Main 10 encoder and live HDR timestamps. Built without the `capture` feature, or on a host whose `ffmpeg` lacks `aac`, `libx264` or a Main 10 encoder (`libx265` or `hevc_videotoolbox`), or without `ffprobe`, it prints why it skipped. `AIONIOS_CLI_REQUIRE=1` turns that skip into a failure, and any value other than unset, `0` or `1` fails the test.
