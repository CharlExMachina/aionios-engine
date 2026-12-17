# Native Metal

[aion-metal](../crates/aion-metal/src/lib.rs) is the macOS presentation layer: a Metal-only wgpu device, an AppKit window whose content view is backed by a `CAMetalLayer`, EDR negotiation, the final present pass and GPU pass timing. No browser, WebView or GL context is involved. API-neutral records (timing, HDR selection, output reports, portable events, the CPU reference and pixel checks) live in [aion-present](Present.md), and games use them from there. Simulation crates never import aion-metal. Presentation consumes sealed views of a tick and may be omitted, recreated or fail.

## Device

`device::instance` creates an instance restricted to the Metal backend. Debug-layer flags still follow the `WGPU_*` environment variables. `Gpu::new` picks the high-performance Metal adapter compatible with the surface (or any Metal adapter for offscreen work), requests its full limits and fails when the adapter is not Metal: there is no fallback to another API. `Gpu::timestamps` says whether `TIMESTAMP_QUERY` was granted. `Gpu::wait` blocks until submitted work finishes and is for capture and teardown only.

## Window

`window::Window::open` must run on the main thread. It creates the application with the regular activation policy, one titled, closable, resizable window and its layer, and makes the view the layer's delegate, because wgpu and AppKit's EDR bookkeeping find the hosting window and screen through it. The game owns the loop and calls `poll` each frame, so no callback re-enters rendering.

`Window::surface` creates the wgpu surface on the window's layer. wgpu's Metal surface retains the layer, so the surface and the window drop in any order and a game needs no unsafe code.

`Window::poll` drains pending AppKit events without blocking and emits each as an `aion_present::Timed` window event:

- Key events carry the physical `Key` from the [keycode table](#key-codes), the virtual key code as `native`, OS auto-repeat on down edges and the characters produced without modifiers. Key events are consumed: forwarding them would make AppKit beep for unhandled keys. Command-Q and Command-W are reported as `Quit`.
- Every `flagsChanged` event is translated by `modifiers::Modifiers`, so left and right Shift, Control, Option and Command each report their own press and release.
- The left mouse button reports `Pointer` with `Down`, `Drag` and `Up` in view points from the top left.
- `Focus` reports each change of the window being active, key and visible. On focus loss the held modifiers are forgotten without releases: the host cancels its active actions, and keys still held on return are reported by their next `flagsChanged`.
- `Quit` also follows the window closing.

`at_us` is the event's own AppKit timestamp in microseconds since system start, the Mach uptime domain. Focus and close use the observation time. `window::host_time_us` reads the same clock. Every other event goes on to the application for window management.

`pixels` keeps the layer's contents scale in step with the backing store when the window moves between screens. `layer_state` reports what the layer carries after the surface was configured, with the raw `MTLPixelFormat` (115 is RGBA16Float, 80 is BGRA8Unorm). `screen_edr` reports AppKit's current, potential and reference EDR values for the window's screen.

The AppKit and wgpu calls that Rust marks unsafe sit in four functions named for their contract: `new_titled_window` (a window created on the main thread that AppKit does not release on close), `make_view_the_layer_delegate`, `dequeue_pending_event` and `surface_retaining_layer`. `tests/reach.rs` maps each to the test that reaches it. The window tests need the main thread, which the Rust test harness never provides, so `tests/appkit.rs` is a test target without the harness (`harness = false`) whose `main` runs on the main thread: it opens a window, posts key, modifier, mouse and Command-Q events, polls once per millisecond until Command-Q arrives, because AppKit moves posted events into the queue on a later run-loop pass, and checks their translation and timestamps, creates a surface and closes the window before dropping the surface.

## Modifier keys

AppKit reports modifier keys only as `flagsChanged` events carrying the changed key's virtual code and the whole `modifierFlags` word. The device-independent bits in `modifiers::flags` (`SHIFT`, `CONTROL`, `OPTION`, `COMMAND`) say whether any key of a group is down. The device-dependent low bits (IOKit `NX_DEVICE*KEYMASK`) say which side. `Modifiers::flags_changed` emits one `Edge` per physical key whose state changed, releases before presses, each in the order Shift, Control, Option, Command, left before right. The group bit decides: when it is clear, every key of the group is up. When it is set, the side bits decide. When an event carries the group bit without any side bit (synthetic or remote events), keys already down stay down, and if none was, the key named by the event's code is taken as pressed, or the left key for a code outside the group. Caps Lock and Fn are not tracked. `Edge::event` is the portable key event, with no text and never a repeat.

## Key codes

`keycode::TABLE` maps every macOS virtual key code (`kVK_*` in Carbon's `Events.h`, as `NSEvent.keyCode` delivers it) that has a physical key to a `Key`, once each, using the correspondence browsers use for `KeyboardEvent.code` on macOS. `keycode::key` reads it and `keycode::code` inverts it. The codes are ANSI positions; see [Keyboard layouts on macOS](Input.md#keyboard-layouts-on-macos) for ISO keyboards. Codes with no physical key stay unmapped and arrive as `Key::Unidentified`.

## Display

`display::negotiate` chooses the drawable for one surface, screen and OS setting. Run it again when the window changes screens or the reported headroom changes. HDR is the first choice: an RGBA16Float drawable in extended linear sRGB (`Signal::Edr`), where 1.0 is reference white and the OS maps values above 1 into the live headroom. The selection rule is `aion_present::hdr::select` on the potential headroom, with paper at the requested level. The fallback is an 8-bit BGRA sRGB drawable (`Signal::Sdr`). The output records one reason: the EDR potential, current headroom and shoulder, or why SDR was chosen (HDR disabled by option, no reported headroom, headroom at reference white, invalid paper and peak levels). wgpu's Metal backend always offers both drawables, FIFO presentation and readback, so these are not probed. `configuration` always requests `COPY_SRC` so the presented drawable can be verified. `Output::target` is the API-neutral reference for [drawable checks](Present.md#drawable-checks), and `Output::report` the [output report](Present.md#hdr-output-selection), with the potential headroom as a ratio and no luminances.

## Present pass

`present::PresentPass` is the final output transform. The scene is relative linear Rec.709 light where 1.0 is reference white, in an RGBA16Float or RGBA32Float texture of the drawable's size. An optional sRGB-encoded overlay of the same size, with straight or premultiplied alpha (`aion_present::Overlay`), is composited in linear light. NaN and negative light never reach the display. For SDR the pass writes sRGB codes. For EDR it writes extended linear sRGB with the shared-gain shoulder from `aion-color` up to the negotiated peak. The pipeline is created inside a validation error scope, whose result is ready as soon as creation returns on native backends. `present::read` copies a single-sample texture back to the CPU and blocks. It is for offline capture and verification, never the interactive loop.

## Timing

`timing::GpuTimer` records GPU pass timestamps without stalling the frame loop. `GpuTimer::new` is `None` when the device lacks timestamps or the pass count is zero or larger than a query set holds. Each frame reserves a pair of queries per pass in one of 16 slots. A burst of eleven present submissions can precede the first readback on a ProMotion display, and 16 slots bound that backlog. When every slot is in flight, `begin` returns false and the frame is skipped. A pass beyond the declared count gets no timestamps and marks its frame incomplete. Counters resolve only after the frame's GPU work completes, because Metal's end-of-fragment counter can still hold the previous sample when read inside the same command buffer. Results map asynchronously. `collect_with` reports every ready frame, even when several finish between polls. A failed map, after a lost device, drops that frame, so a missing frame ID is a gap and a slot never reuses an older sample. `drain` waits for the GPU and is for tests and capture teardown. `finish_isolated_pass` submits one pass at a time for diagnostics, so no other pass's work overlaps its interval. It is not a frame-pacing benchmark. See [Profiling](Profiling.md#native-metal) for how a player uses the records.

## Verification

```sh
cargo test --locked -p aion-metal
cargo check --locked --target aarch64-apple-darwin -p aion-metal -p aion-input --all-features --all-targets
```

On Linux the display selection, configuration, key-code, modifier and timer map-result tests run. These run only on a Mac: the `appkit` test target (opens a small window), `surface_outlives_every_other_reference_to_its_layer`, and the timer tests `timer_is_absent_without_timestamps_or_passes`, `a_full_ring_skips_frames_and_an_extra_pass_marks_the_frame_incomplete` and `a_lost_device_drops_pending_measurements`.
