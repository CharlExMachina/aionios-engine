# Vulkan on Wayland

[`aion.vulkan`](../pkg/vulkan/live.blood) opens the Linux window, reads its input and draws with Vulkan 1.3. It has three entry points.

| Type | Use |
| --- | --- |
| [`SceneWindow`](../pkg/vulkan/live.blood) | The [scene player](Present.md)'s window. It draws the frames of `aion.scene` |
| [`Host`](../pkg/vulkan/host.blood) | A window for a game that draws one triangle mesh with many instances. Its GPU work runs on a worker |
| [`Offscreen`](../pkg/vulkan/offscreen.blood) | Development builds only. It draws a scene frame without a window and returns linear light |

Running needs a Wayland session with xdg-shell, `libwayland-client.so.0` 1.20 or later, `libxkbcommon.so.0`, `libvulkan.so.1`, and a Vulkan 1.3 device with dynamic rendering, a graphics queue that can present to the window and an sRGB surface format. When the device, the format or something else that the session offers is missing, `open` fails with an `Error` whose `format` names it.

A program that draws is linked to these libraries, as any C program is, and calls their functions by name. So it cannot start without them. The [starter](Player.md#the-starter-on-linux) that a game ships in front of it looks for them first and says what to install.

Building needs their development files: `libvulkan-dev`, `libwayland-dev` and `libxkbcommon-dev` on Debian, `vulkan-icd-loader`, `wayland` and `libxkbcommon` on Arch, `vulkan-loader-devel`, `wayland-devel` and `libxkbcommon-devel` on Fedora. A Vulkan command that the loader does not export by name [cannot be used](VulkanBindings.md#what-is-generated).

## Services

The entry provides one of two bundles. Each holds the libraries of the system and the layers that differ between builds. A window also waits with `std.sys.Poll`, which the entry provides from the standard library. A game on [the engine's player](Player.md#native-programs) puts `aion.vulkan.player.Stage` inside it and opens no window itself.

| Bundle | For |
| --- | --- |
| `Production` | Shipped builds. Measurement layers do nothing |
| `Development` | [Development builds](Build.md). Adds the probes, traces, GPU timing and readback |

The [shaders](Shaders.md) are the engine's Blood shaders. Provide `aion.shade.Shaders` with the translated words in shipped builds, or with the translator in development.

## Scene window

```blood
let live = aion.vulkan.SceneWindow.open("my-game", "My game", (1280, 720), aion.present.Preferences.default())?
defer live.close()
let ready = std.sync.Channel.new(1)
defer ready.release()
let resources = scope {
    let loading = fork { aion.scene.texture.deliver(assets, ready) }
    defer loading.join_ok()
    defer ready.close()
    live.prepare(assets, ready)?
}
while running {
    live.wait([], { move event => events.push(event) })?
    if live.ready() { let _ = live.present(resources, frame)? }
}
```

`wait` sleeps until the compositor, the display schedule or one of the file descriptors in the list has news, then passes on the input. It does not read them, so the caller reads each one that it lists, [a controller's](Input.md#gamepads) for example, or the next `wait` returns at once. `present` returns false when no image was available.

`prepare` uploads a scene and returns a token. It takes the pictures from the channel while another thread [decodes them](Player.md#how-a-scene-loads). The old scene stays usable until the first `present` with the new token, so a scene that fails to load leaves the current one on screen. The window holds at most two scenes.

When the device or the surface is lost, `wait` or `present` fails with `DeviceLost` or `SurfaceLost` and the tokens are spent. Call `prepare` again to rebuild. The window stays open.

The scene is drawn with [the number of samples that the game asks for](Game.md#smooth-edges) into a half-float image. That is four without a word from the game. The samples are resolved, and the light is mapped to the window's image in [standard colours or in HDR](#high-dynamic-range). The values in `Offscreen` and in the window come from the same pass. [Capture](Capture.md#hdr-output-and-measurement) reads the half-float values, so highlights above one reach an HDR export even on an SDR display.

A scene with a [look](#looks) is drawn by the game's own shaders into the same image. A [player program](Player.md#native-programs) does not call `SceneWindow` itself. It provides the bundle `aion.vulkan.player.Stage`. The [layers](../pkg/vulkan/layers.blood) in it put the window and the offscreen stage behind the player's services.

## Plain models

A scene without a look draws the models of [`draw_model`](Player.md#drawing-models) in the order in which the game names them. The game does nothing for what follows.

| In the scene | In Vulkan |
| --- | --- |
| The models of a picture | One copy into a buffer in the [card's memory](#ownership). The shader reads each model as the attributes of an instance |
| Models that name the same mesh one after another | One indexed draw with an instance for each model |
| All draws that show the same texture | One `vkCmdDrawIndexedIndirect` that reads them from the same buffer |
| Joints | One copy of `frame.joints` into a storage buffer. A model holds the number of its first joint, so models with joints join the same draws |
| A model whose vertices change | A draw and a vertex buffer of its own |

The card keeps the order of the draws and of the instances in them, so the picture is the same as with a draw for each model.

A picture of 10,000 models that all move and show one mesh takes 0.13 ms of processor time and 0.14 ms of the card, measured on a Ryzen 9 7950X with a Radeon RX 7900 XTX. With one joint in each model the processor takes the same. With 20 joints in each it takes 0.68 ms, nearly all of it to copy the matrices.

## Looks

[look.blood](../pkg/vulkan/look.blood) draws the [look](Look.md) of a game. Its shaders are the game's Blood shaders, translated to SPIR-V when the game is built.

| In the look | In Vulkan |
| --- | --- |
| A pass | One dynamic rendering. A smooth pass has [several samples](Game.md#smooth-edges) that live only while it draws, in tile memory where the card has it. With one sample it draws straight into its picture. [FXAA](Game.md#smooth-edges) adds two passes at the end, in [smooth.blood](../pkg/vulkan/smooth.blood) |
| A picture | An image, made for the first frame that draws into it and again when the size of the screen changes its own. Until then one texel stands in for it. It can [share memory](#ownership) with the samples of a smooth pass |
| The `depths` of a pass | The card takes them from the first of the samples when the pass ends. With one sample the pass draws them straight into their picture. The depth image of the samples is made for the first frame, and made again when a later frame is the first one whose passes read the depths. From then on shaders may read it. Mesa's driver for Radeon packs any other depth image in a form that only the depth test reads and would unpack all of it before it takes the depths. At 2560 by 1440 on a Radeon RX 7900 XTX that took 0.10 ms, and now it takes 0.03 ms. An image that shaders may read makes the depth test 0.01 ms slower, so a look that reads no depths does not get one |
| A picture with `smaller` copies | It has as many as the look asks for, or as its size allows. Each one is blitted from the one before it, right after the pass, so a texel is the mean of the four above it. These commands are recorded when the picture is made and replayed in every frame |
| A `Relief` | A depth image of 16 bits, the same as on macOS. Its pass has no colour, and its pipeline has a fragment shader only for forms with [holes](Look.md#holes). A sampler that `compares` gives the share of four texels that a depth passes |
| A pass with `keep` | Left out of the command buffer in a frame that draws nothing in it |
| A `reversed` pass | Its depth starts at 0, and the test is `GREATER_OR_EQUAL` |
| A crowd of models | One indexed draw with an instance for each place. The places of a frame lie in one buffer in the [card's memory](#ownership) |
| The figures of a form | One indexed draw as well. An instance brings its place and the number of its first joint. All joints of a frame lie in one storage buffer in the card's memory. Only a look that bends has these two buffers |
| The figures that play a clip | One indexed draw as well. An instance brings one number, which says the figure of the frame. The figures lie in one storage buffer, 48 bytes each, and the clips beside the meshes in the card's memory. Only a look with clips has these buffers |
| A paint | One pipeline and one descriptor set with its pictures, both made when the scene opens. A paint that shows the texture of the mesh has a set for each such texture. The pipelines of a scene compile on every core while its pictures upload |
| A paint with `display` | Drawn straight into the image of the window, by the commands that end a picture. Its pipeline fits the format of that image. A frame with sprites in front draws it into the light of the screen |
| A block | A place in one buffer, at an offset that the card's alignment allows. Two draws that name the same block share the bytes. A block that the [shader compiler](Shaders.md) made push constants is turned back, so that no number of a frame is part of the [commands](#ownership) |
| Streams and nets | One buffer in the [card's memory](#ownership) with everything that keeps still, and one with the live streams that the processor writes straight into |
| The `Overlay` | An sRGB image that the last shader lays over the picture, in standard colours and in [HDR](#high-dynamic-range) |

Every card that opens the window draws a look, because Vulkan 1.3 promises all that it takes. Five things are extra:

| Missing | What happens |
| --- | --- |
| Anisotropic filtering, or a driver that does it right | Pictures on slanted surfaces look softer. The report for `AnisotropicFiltering` says so and names the reason |
| `VK_EXT_image_compression_control` | Small pictures stay compressed. The report for `ExactPictures` says so |
| `textureCompressionBC`, or a graphics card | [Packed pictures](Player.md#packed-pictures) are opened before they are uploaded. They look the same and take four times the memory. The report for `PackedPictures` says so |
| A linear filter for depths of 16 bits | A shadow map is compared one texel at a time, and the edges of shadows show small steps. The report for `SmoothShadows` says so. Mesa's driver for the Raspberry Pi is such a one |
| `multiDrawIndirect` or `drawIndirectFirstInstance` | The renderer names each draw of [plain models](#plain-models) itself. They look the same, and thousands of single models take more of the processor. The report for `DrawLists` says so |

The first one is also about a fault of one driver. On a computer without a graphics card, Mesa draws with its software driver. In Mesa 25.0, which Debian 13 comes with, the filter of that driver divides by zero where a surface reads the same point of a picture for many pixels, and the colour is lost. The renderer knows this release by the driver's ID and version text and leaves the filter out there. Older releases and Mesa 25.1 and later keep it, because they do not have the fault.

The second one is about a fault of some cards. A Radeon RX 7900 XTX with Mesa 26.3.1 compresses the pictures that a pass draws into. In a picture with 2 or 4 bytes a texel, one or two texels then sometimes keep the surface that lies behind the nearest one, so two draws of the same frame differ in a few points. In a map of the sun's shadow that happened in about one of a hundred draws, and never in 9,600 draws without the compression. Pictures of 8 bytes a texel do not have the fault, so they stay compressed.

## Scaled displays

A window is opened with a size in points, and the desktop's scale says how many pixels a point has. The picture always has the pixels that its place on the display covers, so nothing stretches it. `size` returns pixels. At a scale of 1.25 a window of 1280 by 720 points draws 1600 by 900 pixels.

| The compositor offers | Scale of the picture |
| --- | --- |
| `wp_fractional_scale_v1` and `wp_viewporter` | The display's exact scale |
| Neither, or only one of them | The next whole scale, through `wl_surface.set_buffer_scale`. The compositor shrinks the picture when the display's scale lies between two whole ones |

Without the exact scale, the compositor names the whole one from version 6 of `wl_compositor` on. An older compositor does not, and the window takes the largest scale of the displays it is on.

When the scale changes or the window moves to a display with another one, the next picture has the new size. The compositor learns the scale in the same commit as that picture.

## High dynamic range

`SceneWindow.open` takes the game's [wishes](Game.md#wishes-and-answers). It asks for HDR unless the wish for `HdrOutput` is `.Off`. `Host` stays in standard colours. With HDR, light above the reference white of the desktop looks brighter than white, up to what the display can show.

The window talks to the compositor through `wp_color_management_v1`. It asks which range the display has, applies the [common rule](Present.md#hdr-output-selection) and describes its own picture: PQ codes with BT.2020 primaries, the desktop's reference white and the brightest light of the picture. The Vulkan surface uses `VK_COLOR_SPACE_PASS_THROUGH_EXT`, so the driver adds no description of its own. The picture has ten bits per colour then, and eight in standard colours. The shader rounds to the ten-bit code itself, because a graphics card can turn the value into a half float first and cut it there, which makes some bright codes one too low. The engine's title bar goes through the same encoding.

A compositor that is not told the brightest light has to expect 10,000 cd/m² and can darken the picture to make room for it. The driver's own path, a swapchain in `HDR10_ST2084`, needs `vkSetHdrMetadataEXT` to tell it. The Vulkan loader exports no such function, and the [rules](../AGENTS.md) allow no call through an address. The window therefore does not use that path.

The compositor says when the range changes, for example when the window moves to another display or somebody switches HDR on. F10, or the game's own `Bright` [control](Player.md#native-programs), changes the wish of the game while it runs. From one range to another only the description and the encoding change, with the same picture. Between HDR and standard colours the swapchain is made again. `SceneWindow.answers` gives the game a new report each time.

The window makes its swapchain when it knows the range, so the first picture is already right and a game that requires HDR stops before it draws. The range and the size both come with the compositor's first messages.

| Missing | What happens |
| --- | --- |
| `wp_color_management_v1`, or PQ and BT.2020 in it | Standard colours |
| A ten-bit and an eight-bit format with `VK_COLOR_SPACE_PASS_THROUGH_EXT` | Standard colours |
| A display with more range than its reference white | Standard colours |
| A wish for HDR, or F10 took it back | Standard colours, and the window sends no description |
| `set_luminances` in the compositor | HDR with a reference white of 203 cd/m², which PQ implies |
| `set_mastering_display_primaries` in the compositor | HDR. The compositor learns only the brightest light |

The tests cover the negotiation and compare the codes that the GPU writes with the reference transform. [The HDR chart](Present.md#the-hdr-chart) repeats the comparison in a window on a real display, and lets a person judge the picture.

In KDE Plasma 6.8 on two HDR displays, every patch of the chart had the exact ten-bit code, apart from [channels that should be black](Present.md#prove-the-codes). KWin converts the picture for the display itself, so an HDR window is never scanned out directly there.

## Title bar

KDE Plasma and most compositors draw the title bar. GNOME and Weston draw none, so there the window draws a plain one itself, with the title and a button that closes. It is 32 points high and stands above the picture of the game, which keeps the size that the game asked for. In full screen the bar is gone.

| Pointer | Effect |
| --- | --- |
| Pressed on the bar | Moves the window |
| Pressed within 6 points of an edge, or near a corner | Resizes the window. A maximised window has no such edges |
| Pressed and released on the cross | Quits, as `WindowEvent.Quit` |

The compositor carries out the move and the resize. The game sees none of these presses. Where the compositor offers `wp_cursor_shape_v1`, the pointer shows the direction at an edge.

`zxdg_decoration_manager_v1` decides who draws. The window asks for the compositor's bar and draws its own when the protocol is missing or the compositor answers that the window must do it, also while the game runs. The bar is a picture made on the CPU when its size, the focus or the state of the button changes, and one more draw for each frame. A window that the compositor frames makes neither.

## Keys of the window

The window answers these keys itself. The game sees neither the press nor the release, and holding a key does nothing more.

| Key | Effect |
| --- | --- |
| F11, or Alt and Return | Fills the display, and returns to the window |
| Control and Q | Quits, as the close button does |
| F8 | Changes [VSync](#display-schedule) |
| F10 | Turns [HDR](#high-dynamic-range) off and on again |

The player answers F6, which steps through [the picture quality](Present.md#picture-quality), and F7, which steps through [the ways to smooth edges](Present.md#antialiasing). At a start and after a resize the samples and their depth are made with the next picture. A refusal there [steps down](Present.md#antialiasing), and so does a refused submit: Mesa's Radeon driver reports full memory there as `ERROR_OUT_OF_HOST_MEMORY`. On a computer with ordinary memory to spare a full card alone refuses nothing there: with 30 MiB of a Radeon RX 7900 XTX free, a start with 8 samples and the step to them both worked, because the kernel moved the memory of other programs off the card.

`SceneWindow` passes full screen on as `WindowEvent.Fullscreen` and the player answers with `Windows.toggle_fullscreen`. `Host` does it alone, and `set_fullscreen` lets the game ask for it as well. When the desktop fills the display or ends it, the next press does the opposite.

## Typed text

`WindowEvent.Key` says which key was pressed and what it typed. `key` is the place on the keyboard and does not depend on the layout, so movement keys stay where they are. `text` follows the person's layout: the key that is `KeyZ` types "y" on a German keyboard.

The compositor hands over its keymap, and `libxkbcommon` turns each press into text with it, with Shift, AltGr and Caps Lock. Another layout chosen while the game runs counts from the next key on. Keys that write nothing, such as Return, Escape or a letter with Control, have an empty `text`.

The window reads the keymap and the Compose table when it first gets the keyboard, so neither delays the first picture. Until then the reports for `KeyboardLayout`, `ComposedText` and `KeyRepeat` say so.

A held key types again and again, after the delay and at the rate that the desktop is set to. The compositor sends each repeat itself from version 10 of `wl_seat` on, so the window keeps no clock. KWin 6.8 and mutter 51 do that. An older compositor names the rate in `wl_keyboard.repeat_info` and leaves the timing to each program. The [rules](../AGENTS.md) let nothing wait on a clock, so a held key types once there, and `KeyRepeat` gives the reason. Keys for movement need no repeat, because the game knows that they are held.

Dead keys and Compose sequences use the table of the locale, which `LC_ALL`, `LC_CTYPE` or `LANG` names, or the person's own `~/.XCompose`. The keys of a sequence have an empty `text`, and the last one carries the character. A sequence ends when the window loses the focus.

| Missing | What happens |
| --- | --- |
| A keymap from the compositor that can be read | The system's default layout types |
| That one too | Keys type no text. Their places still arrive |
| A Compose table for the locale | Dead keys type nothing. The letter after one arrives without its accent |
| A compositor that repeats held keys | A held key types once |

## Mesh host

`Host` keeps the game loop free while the driver works. The GPU objects live on one task and the loop talks to it through a channel. The caller owns that task.

```blood
let desk = aion.vulkan.Painter.desk()
defer aion.vulkan.Painter.clear(desk)
scope {
    let painting = fork { aion.vulkan.Painter.work(desk) }
    defer painting.join_ok()
    let host = aion.vulkan.Host.open("my-game", "My game", (1280, 720), vertices, lighting, desk)?
    defer host.close()
    while running {
        host.wait([], { move event => events.push(event) })?
        let _ = host.draw_if_ready({ target => {
            target.clear([0.0, 0.0, 0.0])
            target.draw(material, instances)
        } })?
    }
}
```

`draw_if_ready` calls the closure only when a redraw is wanted and an image is free. Otherwise it returns `Idle` or `Deferred` and keeps the request. Several calls to `request_redraw` make one frame. A frame holds at most 16,384 instances. A frame with more fails with `Capacity`, and the next one starts empty.

`close` waits for the driver call in progress and then ends the worker. A lost device arrives as one `HostEvent.Lost`, and the worker rebuilds from the mesh and lighting it was given. The game keeps its own state.

`can_lock_pointer` says whether the compositor supports pointer locking and relative motion. `lock_pointer` asks for it, and `pointer_locked` changes when the compositor confirms. Without both protocols, look motion comes from the pointer inside the window.

## Display schedule

F8 changes the saved VSync choice, which is off at first. `status` separates the choice from what the display does, with the reason for each fallback.

| VSync | First choice | Fallback |
| --- | --- | --- |
| Off | Immediate, which can tear | Mailbox on demand, then FIFO |
| On | Mailbox, paced by the compositor's frame callback | FIFO, paced the same way |

A window that is hidden or has no size draws nothing and keeps the request. Moving to another output, a new size, full screen and resume make the renderer ask the surface again what it supports.

The renderer asks for an image without waiting. If none is free, it asks the compositor for a callback and sleeps. It asks again as soon as the compositor reports that a newer picture replaced one before it could be shown, because the replaced picture's image is free then. That report comes within a fraction of a millisecond. The callback comes with the next refresh and is what remains when no picture was replaced. Each callback carries a ticket, so a late one cannot start a frame after a change. A compositor that stands still for longer than the session's [longest gap](Session.md) therefore interrupts play: the missed time is dropped and the player continues with a key. KWin 6.8.3 did so with an Aurorae window decoration made of SVG files: most runs had a stop of 0.3 to 1 second when a window was maximised or restored, whatever program owned the window.

| Feature | Without it |
| --- | --- |
| Presentation feedback | Frames are not timed, and a window without a free image waits for the next refresh |
| A monotonic presentation clock | Intervals are measured, absolute times are left out |
| `VK_KHR_swapchain_maintenance1` or its EXT form | The old swapchain is kept until an image of the new one comes back |
| Pointer lock and relative motion | Motion inside the window |
| Fractional scales with a viewport | The next whole scale |
| Anisotropic filtering that works, and small pictures without compression | [Softer slopes, and a few points that differ between two draws](#looks) |
| A linear filter for shadow maps | [Small steps in the edges of shadows](#looks) |
| Timestamps on the graphics queue, development | Frames have no GPU time |
| Server-side decoration | The window draws its own [title bar](#title-bar) |
| The compositor's keymap | Text follows the [system's default layout](#typed-text) |
| A Compose table for the locale | Dead keys type nothing |
| Version 10 of `wl_seat` | A held key [types once](#typed-text) |
| A display, a compositor and a driver with HDR | [Standard colours](#high-dynamic-range) |

Both windows list these in `status` with the reason for each one that is missing. Pointer lock is listed by the mesh host alone, because the scene player has no pointer. A development build prints the list at every change of the display when `AION_VULKAN_TRACE` is set.

## Ownership

Every Vulkan object that must be destroyed is a `linear` value, so a path that forgets one, or destroys it twice, does not compile. A command buffer is a `Recording` from its begin call until `finish` turns it into a `Recorded`, which `submit` takes. A draw command needs the first and a submission the second.

The commands of a picture are recorded once and submitted for as long as they still say the right thing. A scene with a look keeps them in a [`Reel`](../pkg/vulkan/recording.blood) with a `Script`: the draws, blocks and batches of the frame they came from. Numbers, vertices and matrices lie in buffers that every frame writes, so a frame with the same draws needs no new command. `Scene.record` records again when the draws differ, when a buffer or an image that the commands name was made anew, and for a frame that repaints a sheet. The commands that bring the picture to the window are a second, short recording for each image of the swapchain, which `Stage.forget` drops when the window, the scene, the title bar or the light of the display changes. In Whisker Crackers at 60 pictures a second, three pictures out of five reuse all commands. With VSync off nearly all do, and a picture takes 58 µs of processor time where recording each one takes 95, measured on a Ryzen 9 7950X with a Radeon RX 7900 XTX.

Inside a render pass the `Recording` is held by a [`Pass`](../pkg/vulkan/pass.blood), and `end` gives it back. The `Pass` remembers the pipeline, pictures, vertex buffers, indices and blocks that are bound, and records a new one only when it differs from the last. It starts with nothing bound, and `use` takes only pipelines with the layout that the pass began with. So a binding is never taken over from another pass or another command buffer. Models that share a mesh or texture cost the least when they follow each other in the frame.

The compositor's events arrive in a list in C memory that belongs to the `Window`. Nothing outside the `Window` knows its address: the stage or worker that draws only presents, and the `Window` asks for the frame callback and the feedback before that. If there is no memory for an event, the list keeps what it holds and the window fails with a reason.

Structures for Vulkan are laid out in a `Stack` of C memory, and the addresses it gives out are plain numbers. The compiler does not check how long they are used, because Blood refuses to pass a structure that holds a view to a C function. Each address therefore goes straight into the structure of the next call, before anything clears the `Stack`.

Meshes and rest poses live in the card's memory. Where the processor reaches all of that memory, which the firmware calls resizable BAR, it writes them there itself. Otherwise they go through the [loader's buffers](../pkg/vulkan/loader.blood) and a copy on the card, so they never take the small window that such a processor has. The loader makes a buffer of 4 MB when the first bytes need one and a second when that is full, so the [further meshes](Player.md#how-a-scene-loads) of a running game ask for neither where the processor writes them itself. The CPU keeps no copy of them, and textures are uploaded one at a time with [all their levels](Player.md#how-a-scene-loads) and dropped after that. A text mask is uploaded as one byte per texel and sampled as white with that coverage. A model that returns to its rest pose is restored with a copy on the GPU, and the frame waits for that copy.

The samples of a smooth pass take more of the card's memory than any other image, and nothing reads them after the pass. `Look.turn` finds the images of a look that a frame needs only before the smooth passes or only after them: the depth of a shadow, the picture of the screen before it is shown, the words over it. `Gpu.lodge` places these in the memory of the samples, each group from its start, so two images share bytes only when their times in the frame are apart. `Recording.take` lets the passes before finish before such an image begins with new contents. An image that does not fit, needs another kind of memory, or belongs to a pass that can rest (`keep`) gets memory of its own. The screen of a game with a look, at 1280x720 on a Radeon RX 7900 XTX, holds 21.6 MiB less this way.

The vertices that frames change, which are the poses of models, the places of [crowds](Player.md#drawing-models) and the live streams of a look, lie in memory of the card that the processor can write. A frame writes its changes straight into place. That is safe because the frame before has left the card by then. It needs no copy command, and that matters for smooth play: Mesa's driver for AMD builds a small program for each new size and alignment of a buffer copy when a game first asks for it, which takes about a millisecond. Where the card has no such memory, or it is full, they lie in ordinary memory and the card reads them from there.

Once a scene has been shown, `wait` and `present` allocate nothing on the heap in a turn without a key press. The lists for the compositor's events have room for 64 events from the start and grow when one turn brings more. Tests hold this with `@budget(max_heap_allocs: 0)`.

## Measurement

These need the `Development` bundle.

| Variable | Effect |
| --- | --- |
| `AION_VULKAN_TRACE` | When set, prints the device, extent, schedule, acquire spans, GPU times and feedback |
| `AION_VULKAN_PROBE=native` | The normal choice |
| `AION_VULKAN_PROBE=fifo` | VSync on uses FIFO alone, which no schedule chooses |
| `AION_VULKAN_PROBE=callback-fifo` | VSync on uses FIFO and waits for a frame callback, as it does without Mailbox |

`Host.metrics` returns counters and the last samples. `Target.readback` asks for the pixels of a frame and `Host.take_readback` returns them. `SceneWindow.capture` presents a frame and returns its pixels. Leave readback off while comparing pacing. Both windows time each frame on the GPU. The player's window gives the times to [`aionios profile`](Profiling.md#games-on-the-engines-player).

To compare settings, use the same scene and inputs and match records by frame number. [Timing](Present.md#timing) explains the fields. The interval between two shown frames comes from the compositor's clock, and a change of output or size starts a new series. A callback, a submission count or a fence does not prove that a frame reached the screen.

FIFO alone is slow on RADV. Measured on a Radeon RX 7900 XTX with Mesa 26.3.1 and KWin 6.8.3 at 240 Hz, for eight seconds each, twice, in a window and full screen:

| VSync on | Shown each second | Longest interval |
| --- | --- | --- |
| Mailbox with callbacks | 239.9 | 4.17 ms |
| FIFO with callbacks | 239.9 | 4.17 ms |
| FIFO alone | 103 to 118 | 20.84 ms |

When no image is free, the renderer commits the surface once more to get a callback. That commit carries no FIFO barrier, and the compositor then drops the pictures still queued before it. Without the commit FIFO alone also showed 239.9. With callbacks nothing is queued when the renderer asks, so no picture is lost.

The [standard look](World.md) with a harbour town, at 2560 by 1440 on the same card and driver. The town has 10,021 models, of which 1,000 move, and 4.92 million triangles are in view, which the [thinner versions](World.md#large-scenes) of far models make 1.4 million. Nothing waits for a display, and one picture is on its way at a time. Each number is the median of five rounds of 800 pictures.

The driver chooses the clock of the card, here 2.3 to 2.4 GHz.

| | Models move | The camera walks too | Nothing moves | In a street |
| --- | --- | --- | --- | --- |
| Time on the card | 0.72 ms | 0.71 ms | 0.69 ms | 0.70 ms |
| The look and the renderer on the processor | 0.10 ms | 0.12 ms | 0.07 ms | 0.10 ms |
| Pictures each second | 1,289 | 1,254 | 1,369 | 1,321 |

[What it costs](World.md#what-it-costs) has the part of each effect. The game holds 331 MiB of the card's memory. 33 MiB of it are for `contact`, 5 MiB for `glow` and 18 MiB for what moves, and `blur` adds 15 MiB. In full shape the card has drawn the first picture 24 ms after the scene starts to open, and after 57 ms when the driver has no compiled pipelines of an earlier run. The effects make no difference there, because the pipelines of all of them are made when the scene opens.

[Figures](World.md#figures) on the same card, in the light of the standard look with shadows and without `contact`, which adds 0.07 ms to the empty floor, 0.10 ms to 1,000 figures and 0.18 ms to 10,000. Each of the 1,000 has 4,988 triangles and 40 joints, and all of them stand on an empty floor. The camera sees 909. The time in which the game makes the poses is not in the numbers.

| | Time on the card | The look and the renderer on the processor |
| --- | --- | --- |
| The floor alone | 0.22 ms | 0.01 ms |
| 1,000 figures that [play a clip](World.md#clips) | 1.24 ms | 0.04 ms |
| 1,000 figures between two clips | 1.45 ms | 0.04 ms |
| 1,000 figures with a new [pose](World.md#figures) in every picture | 1.16 ms | 0.28 ms |
| 1,000 figures that hold their pose | 0.68 ms | 0.25 ms |
| 1,000 models without joints that move, every triangle drawn | 1.22 ms | 0.04 ms |
| The same models with their thinner versions | 0.50 ms | 0.04 ms |
| 10,000 figures that play a clip | 6.45 ms | 0.26 ms |
| 10,000 figures between two clips | 8.20 ms | 0.31 ms |
| 10,000 figures with a new pose in every picture | 5.93 ms | 2.79 ms |

A figure that moves is drawn into up to three shadow maps, so the 1,000 make 18 million triangles in each picture. The points are bent again in each map. A clip costs almost nothing beside the triangles themselves: the same models without joints are 0.02 ms faster. A form with a skin has no thinner versions, so a far figure still costs all its triangles.

## Tests

`blood test pkg/vulkan` runs everywhere. Off Linux it covers the schedule, input and swapchain choices. On Linux it also draws, with a software driver if there is no GPU. The window tests need Weston 14 or later. On Debian 13 these packages have everything:

```sh
sudo apt-get install clang lld libvulkan-dev libwayland-dev libxkbcommon-dev libasound2-dev \
    mesa-vulkan-drivers vulkan-validationlayers weston
blood pkg fetch
blood test pkg/vulkan
```

`blood pkg fetch` downloads the official packages the lock file names. The tests themselves use no network.

The GPU tests start themselves again as a child with the Khronos validation layer and its synchronization checks, and fail on any message. Each Wayland protocol is also tested against [a small compositor](../pkg/vulkan/fake_tests.blood) in Blood, which speaks the protocol to the real `libwayland-client`, offers what a test names and writes down what the window asks for. It shows nothing. The tests of typed text bring small German, French and US keymaps and a Compose table of their own, so they do not depend on what the machine has installed. The window tests start Weston without a screen in a private folder. The folder is gone when Weston ends, whether the test passed, failed or could not start it. Weston draws with OpenGL there, because a hardware driver presents through `linux-dmabuf` and Weston's default headless renderer does not offer it. Weston without a screen tells its times in `CLOCK_MONOTONIC_RAW`, but Mesa asks it to show each picture at a time in `CLOCK_MONOTONIC`. The two drift apart while a machine stays on, so each picture would wait for the difference. The tests set `MESA_VK_WSI_DEBUG=nowlts`, and Mesa then asks for no times. GNOME and KDE tell their times in `CLOCK_MONOTONIC`. Weston also forgets a request to leave full screen that comes before the first full screen picture is on the display, so the tests wait until it is shown. The tests go through every probe, compare what reached the window with `Offscreen`, change to full screen and back, break the device and recover.

[The starter's tests](Player.md#the-starter-on-linux) hide each library and hold what a player reads then.

The offscreen test compares digests of five pictures with recorded ones. Digests depend on the driver, so it does so only on Mesa's software driver with LLVM 19.1.7 on an ARM machine, as in Debian 13. On every other driver it checks the colours of chosen pixels.

The test of the [standard look](World.md) holds every driver to one picture, [toys.png](../pkg/world-toys/toys.png), and [the test of macOS](../pkg/player-metal/world_tests.blood) uses the same one. It has 64 by 64 pixels in sRGB, and no channel of any pixel may be more than 2 of 255 away from it. A Radeon, Mesa's software driver and an M4 Max differ by 0.9 at most. When the test fails, it leaves the picture that it drew in `target/toys.png`. If the look was meant to change, look at that file and put it in the place of the held one.
