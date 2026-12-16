# Presentation records

[aion-present](../crates/aion-present/src/lib.rs) holds the parts of presentation that do not depend on a GPU API or a window system. Each native backend talks to its own platform (Metal and AppKit on macOS, Vulkan and Wayland on Linux) and fills these records, so a game, a proof run or a profile reads the same shape everywhere. The crate depends on `aion-color`, `half` and `serde` only.

`aion-metal` re-exports every item that moved here at its earlier path (`aion_metal::frames::FrameTime`, `aion_metal::display::Preferences`, `aion_metal::present::{Overlay, SignalCheck}`, `aion_metal::window::{Phase, Timed}`), so existing code compiles unchanged.

## Timing

`frames::FrameTime` is one frame's GPU span with per-pass `PassTime`s. `frames::decode` turns resolved timestamp pairs into it and explains a missing span with a stable `SpanError::code`. [Profiling](Profiling.md) describes the contract.

`frames::PresentTime` records when a frame left the queue (`queue_ops_end_ns`) and when its first pixel was scanned out (`first_pixel_out_ns`), the refresh period, `wp_presentation`-style flags (`vsync`, `hw_clock`, `hw_completion`, `zero_copy`) and whether the frame was discarded. All of its timestamps share one `TimeDomain`. `source` says where the numbers came from:

- `hardware`: a hardware clock, for example Vulkan present timing with hardware flags, checked against the kernel's vblank times.
- `compositor`: the compositor or window server without hardware evidence, for example `wp_presentation` alone or a Metal drawable's `presentedTime`.
- `estimated`: derived by the engine. Never evidence of presentation.

`PresentTime::ordered` checks that GPU end, queue-operations end and first pixel out follow each other.

## HDR output selection

Every backend uses the same rule in `hdr::select`. Paper white lands on the system's reference white. Highlights reach `min(headroom, peak / paper)` times that white. The headroom is EDR potential headroom on macOS and target peak `T` over reference luminance `R` on Wayland. A headroom at or below 1.001 selects SDR with a reason. `hdr::smallest_headroom` picks the headroom for a window spanning several outputs. Unknown on any output makes it unknown.

| Reference `R` | Target peak `T` | Result |
| --- | --- | --- |
| 200 | 200 | SDR: `no HDR headroom (peak 200 = reference 200 cd/m²)` |
| 200 | 400 | PQ, paper 200, peak 2× (400 cd/m²) |
| 200 | 1015 | PQ, paper 200, peak capped at 1000/203 ≈ 4.93× (985 cd/m²) |
| 54 | 1015 | PQ, paper 54, peak 4.93× (266 cd/m²) |

`hdr::OutputReport` is the record of the choice: output name, `signal` (`sdr-srgb`, `extended-linear-srgb` or `pq-bt2020`), reference and target luminances when the platform reports them, the headroom used, paper and relative peak, and every reason in the order it was found. `OutputReport::from_luminances` runs the whole rule for a backend that reports luminances. Apart from the HDR opt-out, which decides alone, it records every failed check in a fixed order: surface format, headroom, then the requested levels. With `R = T = 200` and no PQ format the report carries both reasons. `hdr::select` rejects requested levels that are not finite and positive with peak at or above paper (`Decline::InvalidLevels`) before computing the ratio, so an invalid preference cannot select the full headroom. Backends apply their own checks afterwards with `OutputReport::downgrade_to_sdr(reason)`, which resets the signal, paper and peak to SDR and replaces the acceptance line. On Wayland that is KDE's `high_dynamic_range = false` when `T > R` from software dimming. The report serialises to JSON for proof and profile runs.

## Capability reports

`capability::CapabilityReport` has one `Capability` per optional feature: its stable ID, what the game `wanted` (`off`, `preferred` or `required`), the `selected` path (or none), whether that path `satisfied` the request and the reasons. IDs name the capability, never a platform API, so a game asks for `upscale` and the Metal backend reports `metalfx_spatial` as the path. Platform-only features still fit without a shared list because IDs are strings. Common IDs are in `capability::feature` (`hdr_output`, `present_timing`, `anti_lag`, `descriptor_heap`, `upscale` and others).

A backend records a path that provides the feature with `Capability::select` and a path that only keeps the game running with `Capability::fallback`. `CapabilityReport::unmet` lists required features that have no path or only a fallback, whatever the fallback is called. A host exits cleanly with their reasons. A preferred feature on a fallback keeps running, and a missing preferred feature never stops the game. A record read from JSON without `satisfied` counts as not satisfied.

```json
{"backend":"vulkan","features":[
  {"feature":"descriptor_heap","wanted":"preferred","selected":"descriptor_indexing",
   "satisfied":false,"reasons":["VK_EXT_descriptor_heap not supported"]}]}
```

## Window and input events

`event::WindowEvent` carries key, pointer, focus and quit events. Each backend translates its native events at the edge. `event::Key` names a physical key position. Its variants and `Key::code` strings are the W3C `KeyboardEvent.code` values, and `Key::hid_usage` gives the USB HID keyboard usage that defines each position. The browser reports these strings directly, and every OS documents a mapping from its scan codes to HID usages, so each backend needs one table. A binding table keyed by `Key` therefore serves native and web players. Characters produced by a key travel separately as `text`, because they depend on the layout.

`event::Timed` pairs an event with `at_us`, microseconds in the host's `TimeDomain`: `CLOCK_MONOTONIC` on Linux, Mach uptime on macOS, `performance.now()` in browsers. A backend's `host_time_us` reads the same clock, so "now" and event times compare directly. Timestamps order local input only and never enter simulation state.

A `TimeDomain` is a normalised result: the adapter converts every stamp into it before labelling it. On Linux that takes work:

- Wayland input events carry 32-bit milliseconds with an undefined base that wrap after about 49.7 days. Widening them loses order at the wrap. `event::WrappingMillis` extends them to a continuous count, and the adapter maps that to `CLOCK_MONOTONIC` by an offset measured on receipt, or uses the observation time.
- `wp_presentation` feedback uses the clock its `clock_id` event names, and Vulkan present timing reports a time domain per result. `TimeDomain::from_clock_id` accepts only `CLOCK_MONOTONIC`. A stage in any other clock is converted, or left `None` in `PresentTime` with a reason.

`PresentTime::ordered` accepts missing stages, so a proof also checks that the stages it relies on are present and that `source` is `hardware`.

`Key::from_hid_usage` also accepts HID usage 0x32 (Non-US #) as `Backslash`, as the W3C table does; `Key::hid_usage` always gives 0x31.

On macOS, `aion_metal::keycode` maps virtual key codes to `Key` and `Window::poll_portable` drains portable events. It translates each AppKit `flagsChanged` event with `aion_metal::modifiers` before Shift is merged, so left and right Shift, Control, Option and Command each report their own press and release, and held modifiers are forgotten on focus loss. `Event::portable` converts one event of the legacy stream, where both Shift keys are already merged under code 56 and the other modifiers are absent. The AppKit host cannot yet query whether the keyboard is ISO, so ISO keyboards report `Backquote` and `IntlBackslash` swapped. `keycode::key_on` applies the ISO swap for a host that knows the layout, and the native code is always kept.

## Drawable checks

`verify::Reference` is the transform a present pass must apply: an `Encoding` and the `aion_color` view that defines the highlight shoulder. It is built with `Reference::from_view` (or `Reference::SDR`), which derives the encoding from the view, so the two cannot disagree. `verify::decode` turns a row-pitched readback (RGBA16F, RGBA32F, RGBA8, BGRA8 or packed 10-bit RGB) into floats. `verify::check` compares the presented image with the CPU transform of the scene readback and an optional RGBA8 overlay. It passes within 1 code for 8-bit SDR, 4 half-float steps for extended linear output and 1 code of 1023 for PQ. It also reports the worst pixel (zero-based), the peak relative to reference white and how many pixels exceed it. For PQ a pixel exceeds white when its stored code is above the code nearest to paper white, so quantised paper white is never counted as a highlight.

The check is strict, so a proof cannot pass on missing or corrupt output. Empty readbacks, a zero width, a pixel count that is not a whole number of rows and readbacks of different lengths are a `CheckError`. A non-finite written value, or a PQ value outside 0–1, gives its pixel an infinite error and fails the check. Non-finite or negative scene values still count as 0. `aion_metal::present::check` uses the same strict check; valid readbacks give the same result as before.

## Verification

```sh
cargo test --locked -p aion-present
cargo tree --locked -p aion-present -e normal
cargo test --locked -p aion-metal
cargo check --locked --target aarch64-apple-darwin -p aion-metal -p aion-input --all-features --all-targets
cargo rustdoc --locked -p aion-present -- -W missing-docs
```

The tests cover the HDR rule in the table above, the 1.001 threshold and degenerate inputs, invalid preferences, the collected SDR reasons and the KDE downgrade, report and capability serialisation, fallbacks against required features, present-time ordering, wrapping input stamps and clock IDs, key code uniqueness and round trips, HID and ISO fixtures, the macOS key table, per-side modifier sequences, readback decoding and checks against PQ, extended linear and SDR references with negative controls for empty, malformed and non-finite readbacks and for quantised PQ paper white. The macOS window host is type-checked from Linux, not run.
