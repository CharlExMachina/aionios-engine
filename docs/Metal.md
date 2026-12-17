# Native Metal

[aion-metal](../crates/aion-metal/src/lib.rs) is the macOS presentation layer: a safe API over Metal itself through `objc2-metal`, an AppKit window whose content view is backed by a `CAMetalLayer`, EDR negotiation, the final present pass and GPU pass timing. No browser, WebView or GL context is involved. API-neutral records (timing, HDR selection, output reports, portable events, the CPU reference and pixel checks) live in [aion-present](Present.md), and games use them from there. Simulation crates never import aion-metal. Presentation consumes sealed views of a tick and may be omitted, recreated or fail.

## Device

`device::Gpu::new` takes the system default Metal device and one command queue. There is no other API to fall back to. `Gpu::info` names the device. `Gpu::timestamps` says whether the device samples the `timestamp` counter set at stage boundaries. Shaders are Metal Shading Language source compiled at run time by `Gpu::library` with the default compile options. No offline `metal` compiler and no shader translator is involved.

Resources are created from the `Gpu` and are cheap to clone:

- `buffer` and `buffer_with` make private-storage buffers. Sizes and write offsets are multiples of 4.
- `texture` makes a private 2D texture from a `TextureDesc` (size, `format::Format`, mip levels, 1 or 4 samples) that can be sampled and rendered to. Shapes outside 1 to 16384 pixels, other sample counts or more levels than the size allows are refused before Metal sees them.
- `sampler` makes a linear, mipmapped sampler that repeats or clamps, with an anisotropy limit.
- `render_pipeline` builds a pipeline from a `PipelineDesc`: vertex and fragment function names, the color format, an optional blend (`Blend::Normal` is straight alpha, `Blend::Premultiplied` premultiplied), an optional `Depth32Float` test (less-or-equal, with or without writes), the sample count and back-face culling with counter-clockwise front faces. `compute_pipeline` builds a kernel.

New buffers read as zero and new color textures as transparent black, as in WebGPU. `write` and `write_texture` copy bytes into a staging buffer at once and apply them on the GPU before the next submitted command buffer, so a write is ordered after all earlier submissions and before all later ones, whenever its encoder was created. `write_texture` fills one whole mip level with tightly packed rows.

`Gpu::encoder` starts a command buffer. `Encoder::render` opens a pass from a `Pass`: one color `Target` (texture, optional resolve texture for a multisampled target, clear or keep, store or not), an optional depth texture that is cleared to 1 and not stored, and optional `timing::Timestamps`. The pass binds a pipeline, buffers, textures and samplers by Metal index, sets a viewport with a matching scissor and draws triangles, indexed by `u32` or not. Vertex data is fetched by the shaders from buffers, so there are no vertex descriptors. `Encoder::compute` dispatches a kernel. `Encoder::fill` sets a buffer's leading bytes. `read_buffer` and `read_texture` copy into a shared buffer and return a `Readback` whose `bytes` waits for the command buffer and fails when it failed. `Gpu::submit` returns a `Completion` that reports `Running`, `Done` or `Failed` and can wait. `Gpu::wait` blocks until all submitted work finishes and is for capture, tests and teardown only.

Binding indices and buffer offsets are checked against Metal's limits and the buffer's size before the call. What a shader reads inside a bound buffer is the shader's contract.

## Window

`window::Window::open` must run on the main thread. It creates the application with the regular activation policy, one titled, closable, resizable window and its layer, and makes the view the layer's delegate, because AppKit's EDR bookkeeping finds the hosting window and screen through it. The game owns the loop and calls `poll` each frame, so no callback re-enters rendering.

`Window::configure` applies a `display::Configuration` to the layer: the device, pixel format, EDR flag, color space, drawable size, three drawables, no drawable timeout, display sync and an opaque layer. The layer stays readable (`framebufferOnly` off), so presented drawables can be verified. `Window::acquire` returns `Acquire::Occluded` without asking for a drawable while the window is not visible, because a drawable from an occluded window waits for a display refresh that does not come. Otherwise it returns `Acquire::Ready` with a `Drawable`, or `Acquire::Timeout`. `Drawable::texture` is the drawable's target, and `Drawable::present` schedules it for display after all submitted work.

`Window::poll` drains pending AppKit events without blocking and emits each as an `aion_present::Timed` window event:

- Key events carry the physical `Key` from the [keycode table](#key-codes), the virtual key code as `native`, OS auto-repeat on down edges and the characters produced without modifiers. Key events are consumed: forwarding them would make AppKit beep for unhandled keys. Command-Q and Command-W are reported as `Quit`.
- Every `flagsChanged` event is translated by `modifiers::Modifiers`, so left and right Shift, Control, Option and Command each report their own press and release.
- The left mouse button reports `Pointer` with `Down`, `Drag` and `Up` in view points from the top left.
- `Focus` reports each change of the window being active, key and visible. On focus loss the held modifiers are forgotten without releases: the host cancels its active actions, and keys still held on return are reported by their next `flagsChanged`.
- `Quit` also follows the window closing.

`at_us` is the event's own AppKit timestamp in microseconds since system start, the Mach uptime domain. Focus and close use the observation time. `window::host_time_us` reads the same clock. Every other event goes on to the application for window management.

`pixels` keeps the layer's contents scale in step with the backing store when the window moves between screens. `layer_state` reports what the layer carries after it was configured, with the raw `MTLPixelFormat` (115 is RGBA16Float, 80 is BGRA8Unorm). `screen_edr` reports AppKit's current, potential and reference EDR values for the window's screen.

The AppKit and Metal calls that Rust marks unsafe sit in small functions named for their contract. In `window.rs` they are `new_titled_window` (a window created on the main thread that AppKit does not release on close), `make_view_the_layer_delegate` and `dequeue_pending_event`. In `device.rs`, `encode.rs` and `timing.rs` they are the staging, copy, binding, draw, readback and counter calls, each a straight-line block behind the checks above. `tests/reach.rs` maps each to the test that reaches it: `tests/render.rs` draws an indexed, textured, multisampled quad into a viewport with depth, blends a full-screen triangle, packs the result with a kernel and reads it back. The window tests need the main thread, which the Rust test harness never provides, so `tests/appkit.rs` is a test target without the harness (`harness = false`) whose `main` runs on the main thread: it opens a window, posts key, modifier, mouse and Command-Q events, polls once per millisecond until Command-Q arrives, because AppKit moves posted events into the queue on a later run-loop pass, and checks their translation and timestamps. It then negotiates SDR and the screen's own choice in turn, configures the layer, checks `layer_state`, draws a mid-grey scene through the present pass into an acquired drawable, reads the drawable back against `Output::target`, presents it and closes the window.

## Modifier keys

AppKit reports modifier keys only as `flagsChanged` events carrying the changed key's virtual code and the whole `modifierFlags` word. The device-independent bits in `modifiers::flags` (`SHIFT`, `CONTROL`, `OPTION`, `COMMAND`) say whether any key of a group is down. The device-dependent low bits (IOKit `NX_DEVICE*KEYMASK`) say which side. `Modifiers::flags_changed` emits one `Edge` per physical key whose state changed, releases before presses, each in the order Shift, Control, Option, Command, left before right. The group bit decides: when it is clear, every key of the group is up. When it is set, the side bits decide. When an event carries the group bit without any side bit (synthetic or remote events), keys already down stay down, and if none was, the key named by the event's code is taken as pressed, or the left key for a code outside the group. Caps Lock and Fn are not tracked. `Edge::event` is the portable key event, with no text and never a repeat.

## Key codes

`keycode::TABLE` maps every macOS virtual key code (`kVK_*` in Carbon's `Events.h`, as `NSEvent.keyCode` delivers it) that has a physical key to a `Key`, once each, using the correspondence browsers use for `KeyboardEvent.code` on macOS. `keycode::key` reads it and `keycode::code` inverts it. The codes are ANSI positions; see [Keyboard layouts on macOS](Input.md#keyboard-layouts-on-macos) for ISO keyboards. Codes with no physical key stay unmapped and arrive as `Key::Unidentified`.

## Display

`display::negotiate` chooses the drawable from the screen's `ScreenEdr` (`Window::screen_edr`) and the preferences. Run it again when the window changes screens or the reported headroom changes. HDR is the first choice: an RGBA16Float drawable in extended linear sRGB (`Signal::Edr`), where 1.0 is reference white and the OS maps values above 1 into the live headroom. The selection rule is `aion_present::hdr::select` on the potential headroom, with paper at the requested level. The fallback is an 8-bit BGRA sRGB drawable (`Signal::Sdr`). The output records one reason: the EDR potential, current headroom and shoulder, or why SDR was chosen (HDR disabled by option, no reported headroom, headroom at reference white, invalid paper and peak levels). A headroom that is not finite, and a reference of 0, are unknown. Metal always offers both drawables, display-synced presentation and readback, so these are not probed. `configuration` turns an output and a pixel size into the layer `Configuration`. `Output::target` is the API-neutral reference for [drawable checks](Present.md#drawable-checks), and `Output::report` the [output report](Present.md#hdr-output-selection), with the potential headroom as a ratio and no luminances.

## Present pass

`present::PresentPass` is the final output transform. The scene is relative linear Rec.709 light where 1.0 is reference white, in an RGBA16Float or RGBA32Float texture of the drawable's size. An optional sRGB-encoded overlay of the same size, with straight or premultiplied alpha (`aion_present::Overlay`), is composited in linear light. NaN and negative light never reach the display. For SDR the pass writes sRGB codes. For EDR it writes extended linear sRGB with the shared-gain shoulder from `aion-color` up to the negotiated peak. The shader is [present.metal](../crates/aion-metal/src/present.metal). `PresentPass::draw` draws into a drawable or any texture of the output format. `present::read` copies a single-sample texture back to the CPU and blocks. It is for offline capture and verification, never the interactive loop.

## Timing

`timing::GpuTimer` records GPU pass timestamps without stalling the frame loop. `GpuTimer::new` is `None` when the device lacks stage-boundary timestamps or the pass count is zero or above `MAX_PASSES`. Each frame reserves a pair of samples per pass in one of 16 counter sample buffers: the start of the pass's vertex stage and the end of its fragment stage. A burst of eleven present submissions can precede the first readback on a ProMotion display, and 16 slots bound that backlog. When every slot is in flight, `begin` returns false and the frame is skipped. A pass beyond the declared count gets no timestamps and marks its frame incomplete. `resolve` ties the slot to the frame's last command buffer. Counters are read on the CPU only after that command buffer completes, because Metal's end-of-fragment counter can still hold the previous sample when read inside the same command buffer. `collect_with` reports every completed frame, even when several finish between polls. A failed command buffer drops its frame, so a missing frame ID is a gap and a slot never reuses an older sample. Timestamps are nanoseconds on Apple GPUs; Intel GPUs tick every 83.333 ns. `drain` waits for the GPU and is for tests and capture teardown. `finish_isolated_pass` submits one pass at a time for diagnostics, so no other pass's work overlaps its interval. It is not a frame-pacing benchmark. `examples/timing.rs` checks that a known fragment load is measured. See [Profiling](Profiling.md#native-metal) for how a player uses the records.

## Verification

```sh
cargo test --locked -p aion-metal
cargo check --locked --target aarch64-apple-darwin -p aion-metal -p aion-input --all-features --all-targets
```

On Linux the display selection, configuration, format, key-code and modifier tests run. These run only on a Mac: the `appkit` test target (opens a small window), the `render` test, the device, encoder and timer unit tests, among them `timer_is_absent_without_timestamps_or_passes` and `a_full_ring_skips_frames_and_an_extra_pass_marks_the_frame_incomplete`, which needs stage-boundary timestamps.
