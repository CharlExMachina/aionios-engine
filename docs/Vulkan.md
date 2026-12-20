# Vulkan on Wayland

[aion-vulkan](../crates/aion-vulkan/src/lib.rs) owns the native Linux window, input, graphics queue, swapchain and final composite. Only this boundary uses the [raw Vulkan bindings](VkSys.md). A game supplies a triangle mesh, lighting parameters and an ordered list of instanced draws. It never receives a queue, image or surface handle.

Build on Linux with `pkg-config`, the Wayland development files and `glslc`. The build compiles the native GLSL shaders for Vulkan 1.3. Running requires a Wayland session with xdg-shell, `libvulkan.so.1` and a Vulkan 1.3 device with dynamic rendering, swapchain support, a graphics queue that can present to the window and an sRGB surface format.

## Scene player

`SceneWindow::open` creates a Wayland window. Call `prepare` with the scene assets before switching. A preparation error leaves the active resources usable. Call `wait` with an optional control descriptor, process the returned events and call `present` when `ready` is true. Rebuild resources after device loss.

The live window and `Offscreen::draw` share the scene pass, depth comparison and per-instance geometry. The pass resolves a four-sample linear RGBA16F target. A presentation pass maps it to the SDR swapchain without CPU readback. Development exports read the linear image from the offscreen target in top-to-bottom row order. Values above one reach the [HDR encoder](Capture.md#hdr-output-and-measurement) even on an SDR display.

## Driving a window

Open `Host` with an application ID, title, initial window size, triangle list and `Lighting`. Use the [shared display interface](../crates/aion-present/src/display.rs) for the following loop.

1. Call `Host::wait` with an optional borrowed file descriptor for game work. The host dispatches input, display events and GPU worker replies. A game drains its own descriptor and services simulation and networking even if drawing is unavailable.
2. Mark scene changes with `request_redraw`. Pass the latest scene to `draw_if_ready`. The closure runs only when the host has both a drawing opportunity and an image. A deferred redraw remains pending. Multiple requests coalesce.
3. Inside the closure set the linear clear color, then issue `Target::draw` calls in scene order. `Material` supplies projection, depth range, lighting and atmosphere. `Instance` supplies a model transform, linear color and a grid flag. The limit is 16,384 instances per frame. A failed encode retires the reservation before the next draw.

`HostEvent::Window` supplies keys, focus and quit. Mouse buttons, wheel and look deltas are separate events. `can_lock_pointer` reports support for pointer constraints and relative motion. `lock_pointer` requests capture and `pointer_locked` changes on compositor confirmation. Without both protocols, look deltas come from motion inside the window. Fullscreen is independent of VSync. Leaving fullscreen restores the windowed extent when the compositor lets the client choose its size.

F8 changes the saved preference once per key press. `set_vsync` offers the same action programmatically. The default is Off. Check `warning()` for settings errors. `status()` distinguishes the requested value from the active mechanism, delivery, fallback reasons and pending changes. `DisplayChanged` reports an applied configuration. Output enter and leave, size changes, fullscreen and resume trigger another surface probe. Suspended surfaces retain the scene request.

| Preference | First available path | Fallback |
| --- | --- | --- |
| Off | Immediate with possible tearing | Mailbox on demand with synchronized delivery, then FIFO with backpressure |
| On | Mailbox paced by Wayland frame callbacks | FIFO with backpressure |

## Surface and queue ownership

A single worker owns the Vulkan objects. A command channel and wake descriptor connect it to the input loop. The worker keeps references to the display and surface until its Vulkan resources are destroyed. Quit can release the input loop while a driver call is pending.

After configuration the host grants one initial opportunity. For callback pacing the worker arms the next callback just before presentation. Optional [Wayland presentation feedback](https://wayland.app/protocols/presentation-time) is attached to the same frame. [Vulkan commits the image](https://docs.vulkan.org/spec/latest/chapters/VK_KHR_surface/wsi.html). The worker cancels the requests on failed presentation. Each callback carries a generation ticket so a stale callback cannot draw after reconfiguration.

[Image acquisition](https://docs.vulkan.org/refpages/latest/refpages/source/vkAcquireNextImageKHR.html) uses a zero timeout. The worker waits for the acquisition fence only after Vulkan returns an image. If no image is available it commits a callback request without attaching a buffer. The scheduler parks until that callback or a configuration change. A suboptimal image can be used once before a fresh probe. An out-of-date chain triggers reconfiguration. Device or surface loss sends one `Lost` event and rebuilds from the retained mesh and lighting. The game keeps its own match state.

Two submission slots own command buffers, upload storage and fences. [Present semaphores belong to swapchain images](https://docs.vulkan.org/guide/latest/swapchain_semaphore_reuse.html). The worker drains device work before replacing the chain and waits for [present fences](https://docs.vulkan.org/refpages/latest/refpages/source/VkSwapchainPresentFenceInfoKHR.html) when swapchain maintenance is available. On devices without those fences it [retains the previous chain and its pending semaphores](https://docs.vulkan.org/samples/latest/samples/api/swapchain_recreation/README.html) until an image presented on the new chain is reacquired. During shutdown those devices provide only the [device idle fallback](https://docs.vulkan.org/guide/latest/swapchain_semaphore_reuse.html). The worker passes the previous handle to [swapchain creation](https://docs.vulkan.org/refpages/latest/refpages/source/VkSwapchainCreateInfoKHR.html) and keeps the previous resources alive through the call.

## Measurement

Build the game with `cargo build --release --locked --features aion-vulkan/dev`. A [development build](Build.md) marks the window title and prints its device label. Set `AION_VULKAN_TRACE=1` to record device, extent, display status, driver overrides, acquisition spans, GPU query results, submissions and presentation feedback. `Host::metrics` keeps counters and the latest samples. `Target::readback` requests a development readback for `Host::take_readback` when the surface supports transfers. Leave readback off during a pacing comparison.

Use the same scene and inputs for each run on the affected RADV system. Record the graphics driver, compositor, output, refresh settings and overrides. Test each output in windowed and fullscreen mode. Keep an Off sample, then select On and compare these settings in separate runs.

| `AION_VULKAN_PROBE` | On path |
| --- | --- |
| `native` | The resolved path, normally callback-paced Mailbox |
| `fifo` | FIFO backpressure alone |
| `callback-fifo` | FIFO plus a callback before the next frame |

Match records by frame ID. [PresentTime](Present.md#timing) carries compositor evidence. Only `CLOCK_MONOTONIC` timestamps populate its absolute time field. Development traces also record a `PresentationInterval` between successive displayed frames in a single compositor clock domain. Configuration changes start a new series. Unknown values stay absent. Compare presentation intervals and discarded counts separately from acquisition and GPU durations. A callback, submission count or fence cannot establish physical scanout. The reported RADV slowdown remains open pending measurements on the affected machine.

## Verification

`cargo test --locked -p aion-vulkan` exercises scheduling and error handling. `cargo test --locked -p aion-vulkan --features wsi --test wsi` also needs Weston with its headless backend and systemd notification module, the Khronos validation layer and a Vulkan driver such as Mesa lavapipe. The test creates an isolated runtime directory, waits for compositor readiness, runs the built test executable, then reaps Weston. It exercises all three probe settings, samples scene, foreground and background pixels across VSync and fullscreen transitions and checks feedback and recovery from an encoding error. [The reach map](../crates/aion-vulkan/tests/reach.rs) connects Vulkan calls to this scene.
