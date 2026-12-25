# Presentation records

[aion.present](../pkg/present/display.blood) holds the parts of presentation that do not depend on a GPU API or a window system. Each native backend talks to its own platform (Metal and AppKit on macOS, Vulkan and Wayland on Linux) and fills these records, so a game, a proof run or a profile reads the same shape everywhere. The package depends on `aion.color` and asks for no capability. Simulation packages never import it, and nothing in it feeds back into simulation state.

## VSync

**VSync is Off by default.** Press F8 in an interactive player to toggle it. `set_vsync` of a window's [Metal player](../pkg/mac/player.blood) or [Vulkan host](../pkg/vulkan/host.blood) gives a menu the same control. Fullscreen, simulation rate, input timestamps and replay rules are independent of the setting. Existing games adopt the player when they update their engine pin and rebuild. An earlier hardcoded presentation mode leaves the preference unset.

[Metal](Metal.md), [Vulkan on Wayland](Vulkan.md) and the [browser host](WebPlayer.md) share one [`Driver`](../pkg/present/driver.blood), which decides when a frame is due. Call `request_redraw` for a changed scene and draw after servicing input and simulation. `DrawOutcome.Deferred` keeps the request and arms a wake. `Idle` means no visible work is due. A hidden window drops old opportunities. A restored window requests one new frame. The [browser player](WebPlayer.md) drives the same scene lifetime from a single browser animation callback.

`status().requested` holds the player's explicit choice. `pending` stays true until the driver applies a new plan. `active` reports the current path, pacing, delivery and capability reasons. A refresh period is present only when known. Each opportunity has a ticket. Reconfiguration and visibility changes invalidate prior tickets. Repeated requests coalesce and consuming a ticket once prevents a stale callback from triggering a second draw.

- **Off** asks for immediate presentation and adds no refresh wait. The OS, compositor or GPU can still limit delivery. Higher power use and tearing are possible.
- **On** asks for synchronized delivery. Metal takes the drawable from a display link. Wayland paces Mailbox by the compositor's frame callback, and FIFO the same way where Mailbox is missing. A missed refresh never adds an extra render.
- **Browser managed** preserves the requested setting and reports the browser's control of presentation.

[aion.settings](../pkg/settings/settings.blood) keeps the choice. It is its own package, so only the window packages get file and environment access. Native players read `Aionios/<app_id>/vsync` below `~/Library/Application Support` on macOS and below `$XDG_CONFIG_HOME` or `~/.config` on Linux. The file holds `on` or `off` and is created only on an explicit choice. `Settings.adopt_vsync` can import a prior user choice once. An unreadable record is left alone and the session reports a warning. Browsers store the choice per origin and application ID. Captures, offscreen proofs and deterministic replay bypass these preferences.

## Timing

`FrameTime` is one frame's GPU span with per-pass `PassTime`s. `FrameTime.decode` turns resolved timestamp pairs into it and explains a missing span with a `SpanError`, whose name is stable. [Profiling](Profiling.md) describes the contract.

A GPU interval belongs to the frame that submitted it. Pass durations are never added up to estimate the frame: passes may overlap, and queue bubbles between passes are part of the frame's elapsed time.

`decode` reads one 16-byte record per pass name: begin and end counters as little-endian `u64`. `period` is nanoseconds per counter tick, and `complete` is false when the frame ran out of queries. The difference of two counters is taken before it is converted to nanoseconds, so a large counter keeps its low bits. The same bytes give the same result on every backend.

- `PassTime.nanoseconds` is the pass's own interval, or `.None` when its record is missing, unordered, holds a counter with all bits set or is below one nanosecond. It is never zero. A pass whose begin equals its end has no interval, but its counters still bound the frame span.
- `FrameTime.span_ns` runs from the earliest begin to the latest end. It covers the instrumented passes only, not CPU staging or scanout. `span_error` is set exactly when `span_ns` is missing.
- `FrameTime.idle_ns` is the part of the span in which none of the passes ran, and 0 without a span. A pass that draws into the image of a window waits there until the display gives that image back.
- `FrameTime.work_ns()` is the span without that part. Compare this one with the budget of a frame.

| `SpanError` | Name | Meaning |
| --- | --- | --- |
| `Incomplete` | `incomplete` | The frame ran out of queries or a pass record is missing. |
| `InvalidPeriod` | `invalidPeriod` | The counter period is not finite and positive. |
| `InvalidCounter` | `invalidCounter` | A counter is zero or has all bits set (the value Metal writes for a sample it could not take, `MTLCounterErrorValue`), or a pass ends before it begins. |
| `NonEnclosingStart` | `nonEnclosingStart` | The first pass's begin is not the earliest counter. |
| `NonEnclosingEnd` | `nonEnclosingEnd` | The last pass's end is not the latest counter. |
| `OutOfRange` | `outOfRange` | The span is below one nanosecond or does not fit in `u64`. |

`Timing` records when a frame left the queue (`queue_ops_end_ns`, Vulkan `QUEUE_OPERATIONS_END`) and when its first pixel was scanned out (`first_pixel_out_ns`: Vulkan `IMAGE_FIRST_PIXEL_OUT`, `wp_presentation` `presented`, Metal `presentedTime`), the refresh period, `wp_presentation`-style flags and whether the frame was discarded. `frame` is the same ID as the matching `FrameTime`. All of its timestamps are nanoseconds in one `TimeDomain`. A value the backend could not observe is `.None`, never zero, and a discarded frame has no first pixel out.

The flags are `vsync` (synchronised to the refresh, no tearing), `hw_clock` (the timestamp comes from the display hardware clock), `hw_completion` (completion was signalled by hardware) and `zero_copy` (the buffer was scanned out without a compositor copy). A flag the backend cannot observe stays `false`.

`source` says where the numbers came from. Proof runs accept only `hardware` for latency and pacing claims.

- `hardware`: a hardware clock, for example Vulkan present timing with hardware flags, checked against the kernel's vblank times.
- `compositor`: the compositor or window server without hardware evidence, for example `wp_presentation` alone or a Metal drawable's `presentedTime`.
- `estimated`: derived by the engine (a prediction, `now()` or a stamp that failed the vblank check). Never evidence of presentation.

`Timing.ordered(gpu_end_ns)` checks that GPU end, queue-operations end and first pixel out follow each other for every pair that is present, and that a discarded frame claims no first pixel. `gpu_end_ns` must be in the record's domain, for example GPU timestamps mapped through calibration.

## HDR output selection

Every backend uses the same rule in [`Preferences.select`](../pkg/present/hdr.blood). Paper white lands on the system's reference white. Highlights reach `min(headroom, peak / paper)` times that white. The headroom is EDR potential headroom on macOS and target peak `T` over reference luminance `R` on Wayland, which `aion.present.headroom(R, T)` computes; it is `.None` unless both are finite and positive. A headroom at or below `HEADROOM_THRESHOLD` (1.001) selects SDR. The margin absorbs rounding in reported luminances, so an SDR output reporting `T = R` never counts as HDR.

`Preferences` is what the game asks of the output: `hdr` (`false` opts out for a deliberate SDR session), `paper_nits` and `peak_nits` in cd/m². The defaults are HDR on, paper 203 and peak 1000.

`prefs.select(headroom, signal, paper_nits)` takes the `aion.color` signal the backend encodes with and the cd/m² paper white is encoded at. macOS EDR passes `prefs.paper_nits`, because the OS rescales relative values. A PQ surface on Wayland passes the compositor's reference white `R`, or 203 when the compositor takes no reference white. `select` does not read `prefs.hdr`; the backend checks the opt-out and its surface formats first. It declines, in this order, with:

1. `Decline.Unknown` when the output reports no headroom.
2. `Decline.NoHeadroom(h)` when the headroom is NaN or at or below the threshold.
3. `Decline.InvalidLevels` when paper and peak are not finite and positive with peak at or above paper. This comes before the ratio, so an invalid preference can never select the full headroom.
4. `Decline.InvalidLevels` when the resulting levels do not form a valid `aion.color` view, for example a peak above 10,000 cd/m² or a flat shoulder with peak equal to paper.

A `Selection` carries the headroom it was chosen for, the relative peak, paper and peak in cd/m² and the `aion.color` view. `Selection.reference` is the drawable reference for that view.

| Reference `R` | Target peak `T` | Result |
| --- | --- | --- |
| 200 | 200 | SDR: `output headroom 1.000x: it cannot show values above reference white` |
| 200 | 400 | PQ, paper 200, peak 2× (400 cd/m²) |
| 200 | 1015 | PQ, paper 200, peak capped at 1000/203 ≈ 4.93× (985 cd/m²) |
| 54 | 1015 | PQ, paper 54, peak 4.93× (266 cd/m²) |

`Encoding` is the signal written to the presented image:

- `sdr-srgb`: 8-bit sRGB codes. Paint values up to reference white pass unchanged.
- `extended-linear-srgb`: float, extended linear sRGB primaries, 1.0 at reference white. The OS maps values above 1 into the live headroom (macOS EDR).
- `pq-bt2020`: BT.2020 primaries and SMPTE ST 2084 (PQ), absolute cd/m² with paper white placed at the output's reference white.

Scenes are linear Rec.709 light, and a colour outside Rec.709 has a channel below zero. An HDR signal keeps it: `extended-linear-srgb` carries the negative channel and `pq-bt2020` turns it into a BT.2020 colour. In standard colours the channel ends at 0. A saturated BT.2020 colour has a Rec.709 channel that is higher than its own light, and the shoulder works on that channel, so such a colour reaches the peak of the display sooner than white does.

F10 turns HDR off and on again while a game runs, in a native window and in the browser. The game sees neither the press nor the release. The choice lasts until the game ends. In a game that wishes for no HDR the key does nothing.

`OutputReport` is the record of the choice on macOS: output name (a screen name, or `offscreen` for an [offscreen Metal window](Metal.md#offscreen)), `signal`, reference and target luminances when the platform reports them (macOS EDR reports only ratios), the headroom used, the cd/m² paper white is encoded at, the peak relative to paper white and every reason in the order it was found. An SDR report has paper 1 and relative peak 1. `OutputReport.sdr` starts one with no reasons. The report serialises to JSON for proof and profile runs. On Linux `hdr_output` in the [capability report](#capability-reports) holds the choice and its reason.

## Picture quality

F6 steps the picture quality through Automatic, High, Medium and Low in a native window, and the page has the same choice in [its settings](WebPlayer.md#fewer-effects-on-a-slow-chip). A notice in the picture names the step. It works at once: the next frame has the new [`Frame.tier`](Look.md#rules-for-the-shaders) and `Viewport.full` set. Automatic is High on macOS and Linux.

[aion.settings](../pkg/settings/settings.blood) keeps the choice for each game in the file `quality`, beside `vsync`. `Windows.kept` and `Windows.keep` read and write such a word by its name. Stills and movies are always High.

A game writes nothing for it, and [the report](#capability-reports) names the choice as `FullEffects`. The choice is there while the game asks for `Frame.tier` when it draws. In any other game nothing would change, so F6 is an ordinary key there.

## Antialiasing

F7 steps through the ways to smooth edges in a native window: Automatic, Off, FXAA, 2 samples, [TAA](Game.md#taa) in a scene that can join its last pictures, 4 samples and 8. It leaves out what the graphics chip cannot draw. Automatic is [what the game asks for](Game.md#smooth-edges). The page has the same choice in [its settings](WebPlayer.md#antialiasing) and leaves F7 to the browser. A notice in the picture names the step.

It works at once. The player makes the scene's pictures and programs again, and the game plays on from the same tick.

F7 makes the pictures of a heavier way, their depth among them, before it gives the old ones up. When there is no room for them, the old way goes on, the notice says for example "MSAA 8x is not possible now", and the next press of F7 goes on to the way after it. For a moment both ways need room.

When the graphics memory has no room for the way that is drawn, the player steps down by itself until one fits: 8 samples, 4, 2, FXAA, Off. TAA takes more memory than 2 samples and less than 4, and only a player or a game chooses it: below it come 2 samples. This happens at the start, when the window grows and when the first picture after F7 is refused, and for Automatic as for a choice. The notice names the way that is drawn, the error output says why, and the report has the reason. The lighter way stays until F7 or the end of the game. Only when a picture without smooth edges finds no room either does the game end with the error.

`Windows.smoothing` says what is drawn, what the player chose and what the computer offers. `Windows.smooth` takes another choice, and it is `true` when the scene has to be prepared again. When it fails, the old choice stands. After a refused picture `Windows.step_down` takes the next lighter way, and it is `false` when the refusal was not about memory or nothing lighter is left. The choice is kept for each game in the file `edges`, beside [`quality`](#picture-quality), once a picture with it was drawn. Stepping down leaves the file as it is, so the kept choice counts again at the next start, for example on a smaller display. It is read before the first picture, so nothing is made twice. A kept choice that another computer does not have becomes the nearest one that it has.

A game writes nothing for it, and [the report](#capability-reports) names the choice as `SmoothEdges`. In a game with `wish(.SmoothEdges, .Off)`, F7 is an ordinary key.

## Upscaling

F5 steps through [upscaling](Game.md#upscaling) in a native window: Automatic, Off, Ultra with 77 % of the rows and Quality with 67 %. Automatic is what the game asks for, which is Off without a word from it. The page has the same choice in [its settings](WebPlayer.md#upscaling). In a finished game [whose code does not name `upscale`](WebPlayer.md#what-a-page-leaves-out), in a scene that cannot be drawn with fewer pixels, and in a game that says `wish(.Upscale, .Off)`, F5 is an ordinary key.

It works as [the choice of antialiasing](#antialiasing) does: at once, with a notice, and kept for each game in the file `upscale`. `Windows.upscale` takes the choice and `Smoothing.upscaling` says what is drawn. While it is on it smooths the edges, so F7 changes nothing and the notice says so.

When the graphics memory has no room for it, the player steps down from 77 to 67 %. If that finds no room either, it goes back to a whole picture and from there down the ways to smooth edges.

## Capability reports

`CapabilityReport` has one `Capability` per optional feature: its ID, what the game `wanted` (`off`, `preferred` or `required`), the `selected` path (or none), whether that path `satisfied` the request and the reasons: why the path was chosen and every fallback taken, in order. `off` is reported so the record says the feature was deliberately off. `preferred` is the default. `required` stops a game that cannot have the feature. A game sets them as [wishes](Game.md#wishes-and-answers), and that page lists which features a player answers today.

IDs name the capability, never a platform API, so a game asks for `hdr_output` and macOS reports `extended-linear-srgb` as the path. The record has names for more features than any player offers, and a wish for one of those comes back with that reason. The IDs are the variants of [`Feature`](../pkg/present/capability.blood), and a report writes them in `snake_case`:

| ID | Feature, with example paths |
| --- | --- |
| `hdr_output` | `pq-bt2020`, `extended-linear-srgb`, fallback `sdr-srgb` |
| `color_description` | `own_description`, fallback `reduced_description` |
| `present_timing` | `present_timing`, `wp_presentation`, `drawable_presented_time` |
| `present_wait` | waiting for a previous present before sampling input |
| `anti_lag` | driver-side low-latency pacing (`VK_AMD_anti_lag`) |
| `calibrated_timestamps` | GPU timestamps mapped to the host clock |
| `gpu_timestamps` | GPU pass timestamps |
| `descriptor_heap` | `descriptor_heap`, fallback `descriptor_indexing` |
| `upscale` | `ultra`, `quality`, or `off` for a picture that is drawn whole |
| `frame_generation` | generated intermediate frames |
| `fractional_scale` | fractional output scale |
| `tearing` | immediate presentation |
| `vrr` | variable refresh rate |
| `vsync` | synchronized delivery |
| `relative_pointer` | pointer capture |
| `present_fences` | a fence for each present |
| `readback` | reading a presented frame back |
| `title_bar` | `zxdg_decoration_manager_v1`, fallback `engine` |
| `keyboard_layout` | `wl_keyboard.keymap`, fallback `system` |
| `composed_text` | `xkb_compose` |
| `key_repeat` | `wl_keyboard.key` |
| `anisotropic_filtering` | `sampler_anisotropy` on Vulkan, `max_anisotropy` on Metal, fallback `trilinear` |
| `exact_pictures` | `image_compression_control`, fallback `compressed` |
| `packed_pictures` | `bc7` on Metal, `texture_compression_bc` on Vulkan, fallback `texels` |
| `colored_glass` | `source1_color` on Metal, `dual_src_blend` on Vulkan, `dual-source-blending` in the browser, fallback `grey` |

A backend records a path that provides the feature with `Capability.select` and a path that only keeps the game running with `Capability.fallback`. Either replaces an earlier selection. `CapabilityReport.record` replaces an earlier record with the same ID in place, so a re-probe after an output change keeps the order. `CapabilityReport.unmet` lists required features that have no path or only a fallback, whatever the fallback is called; a record needs both `satisfied` and a selected path to count. `CapabilityReport.refusal` turns the first of them into one sentence with its reasons, and a player ends with it. A preferred feature on a fallback keeps running, and a missing preferred feature never stops the game. Every field is required when a record is read from JSON.

`CapabilityReport.brightness` says how bright the picture is while HDR is on: `white` is the light of reference white and `peak` the brightest light that the output shows, both in cd/m². It is `.None` in standard colours. A game that has to hit a certain brightness divides by `white`. On macOS and in the browser the system hides the real light, so both numbers are relative to a white of 203 cd/m².

```json
{"backend":"vulkan","features":[
  {"feature":"descriptor_heap","wanted":"preferred","selected":"descriptor_indexing",
   "satisfied":false,"reasons":["VK_EXT_descriptor_heap not supported"]}],
 "brightness":{"white":110.0,"peak":541.87}}
```

## Window and input events

`WindowEvent` carries key, pointer, focus, full screen and quit events. Each backend translates its native events at the edge: AppKit virtual key codes on macOS, evdev key codes on Wayland, `KeyboardEvent.code` in the browser. New variants may be added, so give a match a last arm for the rest.

- `Key` has the physical key, the backend's `native` code, `down`, `repeat` and `text`. The native code is for diagnostics only and never for bindings, because its meaning differs per platform. `repeat` is OS auto-repeat and is only ever true on a down edge. A repeat carries `text` like the first press. `text` holds the characters the key produced, without modifiers where the platform allows, and may be empty. With Control or Command it is empty. On Wayland it follows the keyboard's layout, [dead keys included](Vulkan.md#typed-text).
- `Pointer` is the primary pointer in logical points from the top left of the content area, with a `PointerPhase`: `Down` (primary button pressed), `Drag` (moved while held) or `Up` (released).
- `Focus(false)` tells the host to cancel active actions before it accepts new input.
- `Fullscreen` is the user asking to enter or leave full screen with the shortcut of the platform. It is a request: the window changes only when the host asks for it.
- `Quit` is the user or the system asking to close the window or end the application. The process keeps running until the host returns, so it can save first.

`Key` names a physical key position. The names of its variants are the W3C `KeyboardEvent.code` values, and `Key.hid_usage` gives the USB HID keyboard usage (page 0x07) that defines each position. The browser reports these strings directly, and every OS documents a mapping from its scan codes to HID usages, so each backend needs one table. The names are layout-independent: `KeyW` is the same key on QWERTY, AZERTY and Dvorak. A binding table keyed by `Key` therefore serves native and web players. Characters produced by a key travel separately as `text`, because they depend on the layout. `Key.Unidentified` stands for a native code without a mapping. `Unidentified` and `Fn` have no HID usage; `Fn` is handled in keyboard firmware on most hardware. On Mac keyboards `AltLeft` is Option, `MetaLeft` is Command, `Insert` is labelled Help on older models, `NumLock` is Clear on the keypad, `IntlBackslash` is the ISO § key, and `Lang1` and `Lang2` are Kana and Eisu on JIS layouts.

`Timed` pairs an event with `at_us`, microseconds in the host's `TimeDomain`: the event's own timestamp when the platform supplies one and the adapter has mapped it into that domain, otherwise the time it was observed. The domains are `CLOCK_MONOTONIC` on Linux, Mach uptime on macOS (`NSEvent.timestamp`, `NSProcessInfo.systemUptime`, `CACurrentMediaTime`) and `performance.now()` in browsers. A backend's `host_time_us` reads the same clock, so "now" and event times compare directly. Timestamps order local input only and never enter simulation state.

A `TimeDomain` is a normalised result: the adapter converts every stamp into it before labelling it. A raw platform stamp is not in a domain because its documentation mentions one. On Linux that takes work:

- Wayland input events carry 32-bit milliseconds with an undefined base that wrap after about 49.7 days. Widening them loses order at the wrap. `WrappingMillis` extends them to a continuous count: the first stamp is returned unchanged, and each later stamp is placed within ±2³¹ ms of the newest stamp seen so far, so a stamp just after a wrap lands after it and a late, older stamp lands before it without moving the newest. The adapter maps that count to `CLOCK_MONOTONIC` by an offset measured on receipt, or uses the observation time.
- `wp_presentation` feedback uses the clock its `clock_id` event names, and Vulkan present timing reports a time domain per result. Only `CLOCK_MONOTONIC` (clock ID 1) is the `Monotonic` domain; `CLOCK_REALTIME`, `CLOCK_MONOTONIC_RAW` and `CLOCK_BOOTTIME` are not. A stage in any other clock is converted, or left `.None` in `Timing` with a reason.
- DRM vblank timestamps and Vulkan timestamps calibrated to `CLOCK_MONOTONIC` are in the domain as they are.

`Timing.ordered` accepts missing stages, so a proof also checks that the stages it relies on are present and that `source` is `hardware`.

On macOS, `poll` of an [aion.mac](../pkg/mac/window.blood) window drains these events. It maps virtual key codes with a table and translates each AppKit `flagsChanged` event, so left and right Shift, Control, Option and Command each report their own press and release, and held modifiers are forgotten on focus loss. ISO keyboards report `Backquote` and `IntlBackslash` swapped; see [Keyboard layouts on macOS](Input.md#keyboard-layouts-on-macos). The native code is always kept.

## Device record

`Device` names the machine a build runs on, for the debug label of [dev builds](Build.md): `model`, `memory`, `cpu` and `gpu`. Each field is a `Probe`: `Known` with the value, or `Unknown` with a fixed reason the backend defines, so a field never has neither. `memory` is a `Memory`: `Exact` bytes where the system reports physical memory, or `AtLeast` bytes where a platform only gives a lower bound, as a browser's `navigator.deviceMemory` does. The model is the hardware identifier (`Mac16,5` on a Mac), never the computer's name, which is personal and would appear in screenshots. A host can write the record as JSON next to diagnostics: `{"model": {"known": "Mac16,5"}, "memory": {"known": {"exact": 38654705664}}, …}`.

`Device.line` is the one format games and agents read: the model, the memory in GB of 2^30 bytes, an exact size rounded to the nearest tenth and a lower bound after `≥` rounded down to a hundredth, so a bound never claims more than the platform reported and keeps a browser's 0.25 GB bucket, then `CPU` and `GPU` with their names, joined by ` · `, for example `Mac16,5 · 36 GB RAM · CPU Apple M4 Max · GPU Apple M4 Max`. An unknown field reads `model unknown`, `RAM unknown`, `CPU unknown` or `GPU unknown`, and its reason stays in the record for diagnostics. On macOS [`Gpu.describe`](../pkg/metal/gpu.blood) fills the record. In the browser [label.blood](../pkg/web/label.blood) builds the same line.

## Drawable checks

A backend renders a scene (relative linear Rec.709 light) and optionally an RGBA8 sRGB-coded overlay onto its presented image, reads the scene and the presented image back, decodes the bytes and compares them. The expected value of every pixel comes from the `aion.color` reference transform in f64, so every backend is accepted by the same arithmetic.

[`Reference`](../pkg/present/reference.blood) is the transform a present pass must apply: an `Encoding` and the `aion.color` view that defines the highlight shoulder. It is built with `Reference.of` (or `Reference.SDR`), which derives the encoding from the view (sRGB to `sdr-srgb`, scRGB to `extended-linear-srgb`, PQ BT.2020 to `pq-bt2020`), so the two cannot disagree. `Reference.encode` gives exactly what the pass writes for one pixel before the image format's quantisation. `Overlay` says how the overlay is composited: `None` (overlay texels ignored), `Straight` alpha or `Premultiplied` alpha, passed to present shaders as 0, 1 and 2. A premultiplied texel with alpha 0 keeps its stored codes.

[`PixelFormat.decode`](../pkg/present/pixels.blood) turns a row-pitched readback into RGBA floats. It reads RGBA16F, RGBA8, BGRA8 (returned as RGBA) and packed 10-bit RGB (R in bits 0–9, G 10–19, B 20–29, A 30–31, Vulkan `A2B10G10R10_UNORM_PACK32`). UNORM codes become `code / max`, 8-bit sRGB formats included, and floats are returned exactly. Bytes after `width` texels in a row and after `height` rows are ignored. A buffer smaller than `pitch × height`, a row wider than `pitch` or byte counts that do not fit in 64 bits fail with `BadLayout`.

The checks run on every core, so they live in their own package, [aion.present.verify](../pkg/present-verify/package.blood), which is the only part that needs the scheduler.

`aion.present.verify.check` compares the presented image with the CPU transform of the scene readback and an optional RGBA8 overlay. It passes within 1 code for 8-bit SDR, 4 half-float steps for extended linear output (a GPU's `pow` and divide may differ from f64 by a few ulps before quantisation) and 1 code of 1023 for PQ. A pixel's error is the largest error of its three components in that unit, and `mean_error` averages those. It also reports the worst pixel (zero-based, row-major, the first with the largest error), the peak relative to reference white and how many pixels exceed it. For SDR and extended linear a pixel exceeds white when a component is above 1.0001, compared in f32. For PQ a pixel exceeds white when its stored code is above the code nearest to paper white, so quantised paper white is never counted as a highlight; the peak is decoded from the stored code, rounding included.

The check is strict, so a proof cannot pass on missing or corrupt output. Empty readbacks, a zero width, a pixel count that is not a whole number of rows and readbacks of different lengths fail with `BadReadback`. A non-finite written value, or a PQ value outside 0–1, gives its pixel an infinite error and fails the check. Non-finite scene values still count as 0. On macOS the reference is that of the window's selected output.

## The HDR chart

[aion.chart](../pkg/chart/chart.blood) is a game with two still scenes. `lamps` has four squares with a hidden word, patches at 0, 1, 10, 100, 203, 400 and 1000 cd/m² and at the peak, and a ramp over all 1024 codes. `bars` is the PQ full range test pattern of [ITU-R BT.2111-3](https://www.itu.int/rec/R-REC-BT.2111) (May 2025).

### Judge it by eye

Switch HDR on in the settings of the desktop. Then run this on Linux, in the engine's folder:

```sh
blood run aion.chart.vulkan.main
```

F10 switches between HDR and standard colours, and the picture says which of the two is showing. While HDR is on you can read the word HDR in the four squares. In standard colours they are empty. N shows the bars, F11 fills the display and Control and Q ends the program.

### Prove the codes

This program reads back what the window presented. It takes one word per line:

```sh
blood run --dev aion.chart.vulkan.debug.main -- FOLDER
```

| Word | Effect |
| --- | --- |
| `bars`, `steps` | Shows the bars, or the patches and the ramp |
| `full` | Fills the display, and returns to the window |
| `quit` | Ends the program |
| Any other word | Writes the picture to `FOLDER/WORD.rgb16` and its patches to `FOLDER/WORD.json`, and prints the largest error in codes of 1023 |

It prints a `report` line with the capability report at the start and after each change of the display. `FOLDER standard` starts it as a game that wishes for no HDR. `WAYLAND_DEBUG=client` shows what the window tells the compositor.

`WORD.rgb16` holds three little-endian 16-bit codes per pixel, row by row. `WORD.json` holds the size, the report and each patch as left, top, right and bottom on a picture of 3840 by 2160 and its BT.2020 light in cd/m². So the codes can be held against another implementation, here colour-science:

```python
import json, sys
import numpy as np
from colour.models import eotf_inverse_ST2084

name = sys.argv[1]
told = json.load(open(name + ".json"))
width, height = told["size"]
peak = told["report"]["brightness"]["peak"]
codes = np.fromfile(name + ".rgb16", "<u2").reshape(height, width, 3).astype(int)
worst = 0
for left, top, right, bottom, *light in told["patches"]:
    x0, x1 = ((x * width + 1920) // 3840 for x in (left, right))
    y0, y1 = ((y * height + 1080) // 2160 for y in (top, bottom))
    if x0 == x1 or max(light) >= peak:
        continue
    wanted = np.round(eotf_inverse_ST2084(np.array(light), 10000) * 1023)
    worst = max(worst, np.abs(codes[y0:y1, x0:x1] - wanted).max())
print("largest error", int(worst), "of 1023")
```

Patches that are brighter than the display are left out here. The program holds the grey ones among them to the peak.

A colour channel that should be black next to a bright one can be a few codes above 0. The scene lies in half floats of Rec.709 light, and a pure BT.2020 colour is the small difference of large numbers there. With white at 110 cd/m² the largest such error is 14 codes, which is 0.004 cd/m².

No program can measure the light that leaves the panel. That takes an instrument.
