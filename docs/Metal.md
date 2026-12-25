# Native Metal

[aion.metal](../pkg/metal/package.blood) drives Metal from Blood: devices, buffers, textures, pipelines, passes, GPU timestamps, the present pass and the `CAMetalLayer`. The AppKit window, its player, EDR negotiation and the fatal path belong to the window sections below. No browser, WebView or GL context is involved. API-neutral records (timing, HDR selection, output reports, portable events, the CPU reference and pixel checks) live in [aion.present](Present.md), and games use them from there. Simulation code never imports aion.metal. Presentation consumes sealed views of a tick and may be omitted, recreated or fail.

## Device

`Gpu.open` takes the system default Metal device and makes one Metal 4 command queue (`MTL4CommandQueue`), one compiler and one residency set. There is no other API to fall back to. `Gpu.info` names the device. `Gpu.describe` fills the [device record](Present.md#device-record): the model from `sysctl hw.model`, the CPU from `sysctl machdep.cpu.brand_string`, the memory from `NSProcessInfo.physicalMemory` (always `Exact`) and the GPU from `Gpu.info`. A sysctl that returns no name gives `Unknown` with the sysctl's name in the reason.

Every `Gpu`, buffer, texture, sampler, library, pipeline, encoder and drawable is a linear value. A program that forgets to release one, releases it twice or uses it afterwards does not compile. Each value records the `Gpu` that made it, and using it with another `Gpu`, whose command queue is not ordered with its own, is an error.

All calls to Metal go through one private service in [native.blood](../pkg/metal/native.blood). The package lists its symbols in its manifest, uses no `std.Unsafe` and hands out no raw object except the layer, the device and the drawable that the window package needs.

## Shaders and pipelines

Shaders are written in Blood and translated by `aion.shade`. `Gpu.library` compiles the text at run time as Metal Shading Language 4.0, with relaxed math (`MTLMathMode.relaxed`). Language 4.1 draws the same picture at the same speed, but Metal translates to it more slowly. On the first start of a game with `aion.world` on an M4 Pro, the four texts take 765 ms with 4.1 and 421 ms with 4.0. On an M4 Max the 18 texts of a planted marble take 3.7 s and 1.3 s, and one of 9,400 bytes takes 0.194 s and 0.095 s. So a newer language needs a first start measured beside the old one. The compiler may reassociate and contract arithmetic, but NaN and infinities still propagate, and `isnan`, `isinf` and `isfinite` keep their meaning. A self-comparison such as `x != x` may be folded away, so a shader tests finiteness with the exponent bits.

This freedom also lets two vertex functions with the same arithmetic round a corner differently. A look with [kept models](Look.md#models-in-a-look), or with a paint that fills `Cut` or `Within`, is therefore compiled with steady positions (`invariant`): a model has the same bytes whether it is kept or drawn.

`Gpu.render_pipeline` builds a pipeline from a `Recipe`: vertex and fragment function names, the color format (never a depth format), an optional blend (`Normal` is straight alpha, `Glass` adds the first colour that the fragment function returns to what is there times the second and leaves alpha and depth alone, and `Stain` multiplies what is there with the colour and keeps the greater alpha), an optional depth test, the sample count, back-face culling with counter-clockwise front faces and the vertex function's `streams`. With `covers` it writes only depths, and the alpha that the fragment function returns says how many samples of the pixel take them. A stream is a buffer slot that the function reads once per vertex or once per instance. `Gpu.compute_pipeline` builds a kernel with the buffer slots it reads or writes once per grid thread. `Gpu.write_pipeline_later` builds a vertex function that draws nothing and only writes buffers, with the slots it reads or writes once per run. Any other pipeline whose functions write a buffer is refused.

Compiling a shader for the first time takes tens of milliseconds, and the thread that asks waits for it. `Gpu.library_later`, `Gpu.render_pipeline_later` and the other calls that end in `_later` return a `Later` at once, and Metal compiles them side by side on threads of its own, 16 at a time on an M4 Max. `Later.is_ready` says whether it is done and never waits. `Later.library`, `Later.pipeline` and `Later.write_pipeline` give the result, or the reason why there is none.

A kernel could write the same buffers, but the first kernel of a program adds about 160 MiB to [its memory](#memory). A vertex function adds nothing.

Both keep Metal's reflection of what each function uses: every buffer slot with its element size and alignment, and every texture and sampler slot. A function that uses anything else, such as a multisampled, array or writable texture, is refused. A slot that compares depths takes only a relief.

`Gpu.cast_pipeline_later` builds a pipeline without colour from a `CastRecipe`. It draws only depths, for a shadow map. A `fragment` function in it can throw pixels away. `GreaterEqual` counts a greater depth as nearer, and `Replace` writes whatever was there before. `Gpu.comparer` is a sampler that compares: it gives 1 where the depth it is asked about is at least the stored one. `Gpu.picker` is a sampler that mixes nothing: it gives the nearest texel as it is.

`Gpu.sampler` makes a linear, mipmapped sampler that repeats or clamps, with an anisotropy limit.

### Pictures that repeat

A Mac GPU shades in blocks of two by two pixels, and it may shade the block that two triangles of one draw share only once. A shared pixel then gets its colour from either triangle, and a slope such as `shade.dfdx` compares two triangles, so a sampler picks another mip level near the edge. Which blocks are joined depends on what else the GPU is doing, so two draws of the same frame can differ in a few pixels.

Put `aion.shade.APART` before the source that `Gpu.library` compiles to give every triangle its own blocks:

```blood
let library = gpu.library("${aion.shade.APART}${aion.shade.Shaders.text(.Metal, name)?}")?
```

Every fragment function then asks for its place between the corners of its triangle, which no two triangles share. It works for any pipeline of that library, blended or not. Alpha to coverage does not replace it: it separates the triangles too, but in Whisker Crackers the slopes still changed from draw to draw, a whole screen tile at a time.

It costs GPU time along the edges inside a mesh. The offscreen player uses it for movies, stills and checks. The window does not, because nothing compares its frames.

## Buffers

A `Buffer<T>` is shared memory that holds elements of `T`. `Gpu.zeroed` fills it with zeros, `Gpu.buffer` copies a slice into it, and `Gpu.buffer_of` copies a slice of one element type into a buffer of another, such as rows into a uniform struct. Sizes and write offsets are multiples of 4 bytes. A size above the device's `maxBufferLength` is refused. `Gpu.indices` makes an immutable buffer of indices for a stated vertex count and checks every index against that count. It takes them as `u32` and stores them in 2 bytes each when there are at most 65,535 vertices. `Gpu.write_indices` is for indices that a program makes as it goes. Its body pushes them in pieces straight into the buffer, each piece is checked the same way, and a buffer that got too few or too many is an error. No list of all the indices is ever needed.

`Buffer.write` changes the contents at once. When the GPU may still read them, the write goes to another copy of the buffer, and the bytes outside the written range come along. A draw therefore sees the contents as they were when it bound the buffer. A buffer keeps as many copies as there are frames in flight, and no more. `Gpu.encode` borrows the `Gpu` while its body runs, so write the frame's buffers before you encode it.

`Buffer.extend` writes behind everything that the buffer has been given so far. No draw that is under way reads there, so the write needs no other copy and does not wait. It suits a buffer that only grows, such as the places of models that [stand still](World.md#districts-that-stand-still). A write into the part that is already filled is an error.

`Buffer.read` copies bytes back. Reading a buffer that submitted work still uses is an error, and so is touching a buffer that a kernel may still write. Call `Gpu.wait` on that work first. `Buffer.is_idle` says whether the work is over, and never waits.

`Gpu.scratch` makes a `Scratch<T>`, private memory that only vertex functions use. A pass that `Encoder.write` opens writes into it, and later passes read it there. It has no `write` and no `read`, so the program never touches it. It starts as zeros. A render pass clears it ahead of the next submission. On an M4 Max the processor would need 12 ms for 256 MB, and a compute pass would make the driver take 170 MB of memory.

`Gpu.answers` makes a buffer of zeros that vertex functions write and the program reads, for example the numbers of a draw that the GPU decides. The program may write or read it while no work uses it. Fragment functions and kernels cannot bind one.

## Textures

`Gpu.texture` makes a private 2D texture from a `Shape` (size, format, mip levels, and 1, 2, 4 or 8 samples). Every level starts as transparent black, so an unwritten overlay composites as nothing. Shapes outside 1 to 16384 pixels, other sample counts and more levels than the size allows are refused before Metal sees them.

`Gpu.upload` makes a private texture from pixels. Its body calls `Upload.rows` until every row of every level is written. A row left unwritten is an error and makes no texture. The rows go straight into one staging buffer, a render pass draws them into the texture, and the staging buffer is freed when that pass completes. A caller can decode an image a few rows at a time and never hold it whole. The pass keeps every number and both infinities of a half-float texture. A NaN arrives as a NaN, but its payload may change. `Gpu.upload_halved` takes only the rows of level 0 and draws each smaller level from the one above it, as the mean of four texels rounded to a whole byte. With `colors` the texels are sRGB colours, and the mean is the mean of their light. It accepts byte formats whose sides are even at every level or 1. `Gpu.in_light` gives a second view of a texture of sRGB colours, through which a sampler turns the bytes into light before it mixes them. It takes no memory of its own.

`Gpu.blocks` makes a read-only texture from pixels that are already packed as BC7 blocks. Its body gives whole rows of blocks to `Blocks.rows`, with their level and the row of texels they start at, in any order. Rows that do not fit, or a level without all of its rows, are an error and make no texture. A block holds 4 by 4 texels in 16 bytes, so a packed texture takes a quarter of the memory of RGBA8. The processor writes it where the GPU reads it: there is no staging buffer and no pass. Every Mac reads BC7. A packed format is not a color target and cannot be read back.

The passes that clear and fill textures, or clear a scratch, wait in one encoder and go to the GPU ahead of the next submission. No more than 16 MiB of staged pixels wait: past that, they are sent at once. A texture is therefore safe to draw from as soon as it exists, and a program that opens many textures submits them together. `Gpu.flush` sends the waiting passes without a submission. The window player calls it when its window is open and the player without a window before it builds its pipelines, because the driver prepares itself during the first pass, and that then happens while the game still loads.

`Gpu.transient` makes a multisampled color target and `Gpu.depth` a depth target. `Gpu.sample_counts` lists the sample counts that the chip draws, and another count is refused with a reason. An M4 Max has 1, 2 and 4. Both live in tile memory only and take none of the process's footprint. A `Transient` can only be cleared and resolved. A `Depth` is cleared to 1 and never stored. Neither can be read, so no code can ask for contents that were never kept.

`Gpu.relief` makes a depth picture that stays in memory and can be read, with 16 bits or 32 a texel. It starts at depth 0, which is farthest when a greater depth is nearer.

## Passes

`Gpu.encode` opens an encoder, runs its body and submits the work. When the body fails, the encoder is discarded and nothing reaches the GPU. `Gpu.encoder`, `Gpu.submit` and `Gpu.discard` are the same steps apart. An encoder that is neither submitted nor discarded does not compile.

`Encoder.render` opens a pass and closes it when its body returns. A `Pass` names one color target, an optional `Depth` of the same size and sample count, and optional timestamps. `Texture.stored` keeps what the pass drew. `Texture.resolved` and `Transient.resolved` resolve the samples into a single-sample texture of the same size and format. With `relief`, the first of their depths goes into a 32-bit relief. A pass with one sample draws its depths straight into the relief. With `reversed`, the depth starts at 0 and a greater depth is nearer, which keeps far distances exact.

`Encoder.shrink` fills every smaller level of a drawn picture from the one above it. Each texel is the mean of the texels it covers. `Gpu.shrinker` makes the pipeline for one format, and `Texture.steps` names the levels of one picture. Make both once and keep them.

`Encoder.cast` opens a pass that draws only depths into a relief. It starts flat at a depth, or keeps what is there and adds to it. With `clamps`, what lies outside the depths from 0 to 1 is drawn at the nearer end and not cut off.

The body binds a pipeline whose format, sample count and depth match the pass, buffers by element, single-sample textures and samplers by slot. It can set a viewport with a matching scissor inside the target, or the scissor alone. It draws triangles, from `Indices` or not. `draw_indexed` takes the number of instances. `draw_indexed_part` draws a run of one index buffer, so many objects can share it. A pass remembers what is bound: binding the same pipeline, buffer, texture or sampler again costs a comparison, and a buffer bound at another element changes only its address. A renderer therefore binds everything a draw needs and leaves the sorting out. Vertex data is fetched by the shaders from buffers, so there are no vertex descriptors. `Encoder.write` opens a pass without a picture. Its `run` calls a write pipeline a number of times, and each run sees all that the runs before it wrote. `draw_indexed_told` draws as many instances as the graphics chip wrote into a buffer: a row of `TOLD` numbers that Metal takes as the arguments of an indexed draw. `Encoder.compute` dispatches a kernel over an exact grid of threads in threadgroups the kernel accepts. `Encoder.read` copies a texture into a `Readback` that `Gpu.readback` made for its size and format, and `Readback.take` gives its rows once the work is done. The copy is a pass that draws into shared memory. It returns every number and both infinities of a half-float texture bit for bit. A NaN stays a NaN, but its payload may change.

A slot number is a type with a range, `Slot` below 31 and `SamplerSlot` below 16, so a literal outside the range does not compile. Every draw and dispatch is checked before Metal sees it. A pipeline is bound, and every buffer, texture and sampler slot its functions use is bound. Each bound buffer offset is a multiple of the slot's alignment. The bytes from the offset to the end of the buffer hold the slot's element, or for a stream one element per vertex, instance or grid thread. An indexed draw counts the vertices its indices were checked against.

A stream access indexes its slot by the vertex index, the instance index or the thread's position in the grid, row by row. Any other access to a buffer reads a fixed element. Bounding other variable-length accesses, such as a joint index into a palette, is the shader's and its data's contract: the game validates such data once when it loads.

A submission returns a `Ticket`. `Gpu.progress` reports `Running`, `Done` or `Failed` for it, and `Gpu.wait` blocks until it completes and fails when it failed. `Gpu.finish` waits for all earlier work. Waiting is for uploads, captures and teardown, never for the interactive loop. Work that nobody asks about is forgotten once it completes.

A frame that writes buffers, draws and dispatches allocates no heap memory.

### Order

Metal 4 does not track which pass reads what another one wrote. [order.blood](../pkg/metal/order.blood) is the one place that does. Pixels are always drawn in order: each pass ends with a barrier, and the fragment stage of every later pass waits there for the pixels and the dispatches of the passes before it. The barrier stands at the end of the pass that writes. At the start of the pass that reads it would hold back a pass with millions of triangles while the picture before it is still on the GPU: a million birds then took 4.7 ms a picture instead of 3.6. Vertex functions and kernels wait only when they need to. Every buffer and every texture carries the number of the pass that wrote it last and of the pass that used it last, and a texture shares its numbers with its views. When a vertex function binds a buffer that a kernel wrote, or a kernel binds something that an earlier pass used, the engine makes that stage wait, once for each pass, because Metal ends such a wait with the pass that sets it. Work that the GPU has finished needs none. The vertex work of a picture therefore overlaps the pixels of the picture before it. A pass that `Encoder.write` opens has three barriers, all between vertex functions: its first run waits for the passes before it, each run waits for the one before it, and the passes after it wait for its last run. A submission without such a pass has none of them. A game names no barrier.

### Recorders

A submission is recorded into a `Recorder`: a command allocator, a command buffer, one argument table for vertex functions and kernels and one for fragment functions. When the GPU has finished with a recorder, the next submission takes it again. A program therefore makes as many as it has submissions under way at once, and each costs about 2.3 MB of memory.

### Resources in use

Metal 4 reads only memory that a residency set names. Each `Gpu` keeps one set for everything that is in use. What was made since the last submission goes into a new set of its own, which joins the queue with the next submission and is emptied into the lasting set once that work is done. This keeps the thread that loads free: Metal prepares the memory of a new set in the background, but the memory of a set that is already in use at once, on the thread that asks, and 64 MiB then take 1.7 ms. A queue holds 32 sets, so after 16 new ones that still wait for their first work the engine moves their memory over early. A released resource leaves every set and is freed when the submissions that may use it are done. Memoryless pictures need no entry, and the images of a window are in a set of their layer.

## Memory

A Metal process pays for the driver before it pays for the game. On an Apple M4 Max with macOS 27.2, the first completed render pass adds about 231 MiB to the process's footprint, whatever its size. The first copy or compute dispatch would add about 160 MiB more, so the engine draws in place of every copy. The process cannot free either while it keeps drawing. A program that opens a scene and submits nothing pays for neither.

The rest is up to the game:

- Draw with `transient` and `depth` targets. At 3456 by 2234, a stored 4x half-float target costs about 250 MB. A transient one costs nothing.
- Dispatch compute only when it saves more than the memory it costs.

`aion.metal_measure` runs a frame of that size with a 4096 by 4096 texture. Its peak footprint is about 515 MB, and it is the same after 120 frames as after 3000. 64 MB of that are the staging buffer of the texture: the GPU still draws from it when the frame's targets come in.

```sh
blood build --release aion.metal_measure.main -o target/metal_measure
/usr/bin/time -l target/metal_measure memory
```

### Freed memory

macOS keeps the pages of a freed block of more than 2 MiB with the process, so that the next block of that size starts faster. They stay in its footprint. `malloc_zone_pressure_relief` does not return them, and a waiting process does not lose them. A picture of 4096 by 4096 texels, decoded once, costs 64 MiB until the program ends.

The environment variable `MallocLargeCache=0` makes `malloc` return such a block at once. It is read before `main`, so a program cannot set it for itself. An app declares it in its `Info.plist`, and Finder, the Dock and `open` pass it on:

```xml
<key>LSEnvironment</key><dict><key>MallocLargeCache</key><string>0</string></dict>
```

Apple documents `LSEnvironment` but not this variable. A macOS version that does not know it ignores it, and the app then uses the memory it would use without the line. A program started from a terminal needs the variable in its environment. On Linux [the starter sets the variable of the C library](Player.md#freed-memory-on-linux).

## Layer

`Layer.new` makes a `CAMetalLayer` for the window package to attach. `Layer.configure` sets its device, size, format, color space and EDR flag from a `Surface`. `Layer.next_drawable` blocks for the next `Drawable` and says why when the layer gives none. A player that acquires drawables on its own thread calls `acquire` there and hands the result to `Layer.adopt`, which drops a drawable whose size or format is out of date. A submission that draws into a drawable waits on the GPU until the display has given its image back. `Gpu.present` takes the drawable, so it is presented once, when the work submitted before it is done. Its last argument says whether the picture is shown as soon as it is done or takes [its place in the refreshes](#two-ways-to-present).

`Offscreen` gives the same frames without a layer: one texture of the configured `Surface`, one live frame at a time, and each new frame waits for the work of the last one.

## Window

The window host is [aion.mac](../pkg/mac/package.blood). A game provides `aion.mac.Live`, or `aion.mac.Debug` in a development entry, and `Window.open(title, width, height)` opens a window of a positive, finite size in points. The host's services are not shareable, so a task that reaches an AppKit call does not compile. Providing them off the main thread fails with `aion.objc.OffMainThread`.

`Window.open` creates the application with the regular activation policy, one titled, closable, resizable window and its layer, and makes the view the layer's delegate, because AppKit's EDR bookkeeping finds the hosting window and screen through it. It centers the window, requests activation and calls `orderFrontRegardless`, so the window opens front-most and visible even though cooperative activation leaves another app active. A game launched from a terminal opens front-most but not key: keys go to the terminal until the user clicks the window. The game owns the loop and calls `poll` each frame, so no callback re-enters rendering. In a development build, a process that another program drives opens an [offscreen window](#offscreen) instead.

`Window.configure` applies a `Surface` to the layer and keeps the selected sync setting. Display sync starts Off. `Window.display_changed` is true once after AppKit reports a change of the display, the backing properties, the size or fullscreen. Read the size and negotiate the output again when it returns true.

For interactive play, open one `window.player(app_id)` and follow the [shared display rules](Present.md#vsync). Poll the window, do the game's work, then ask `player.next_turn(window, gpu)`:

```blood
match move player.next_turn(mut window, mut gpu)? {
    .Draw(frame) => {
        let drawn = try gpu.encode() { mut encoder => pass.draw(mut encoder, frame.target(), scene, .None, .None)? }
        match drawn {
            .Ok(_) => player.present(mut window, mut gpu, frame)?
            .Err(error) => player.abandon(mut window, frame, error)?
        }
    }
    .Deferred => .Deferred
    .Idle => .Idle
}
```

A `Frame` is linear, so a turn ends in `present` or `abandon`, once. `player.wait(window)` asks for the next drawable and runs the main run loop until a drawable, input, a wake or Quit arrives. `player.wait_or_hear(window, fds)` also returns when one of these descriptors has bytes to read, and leaves them unread. `player.ready(window)` says whether a frame can be drawn now. `player.waker()` gives a copyable `Waker` that another thread may call. A display change drops the held drawable, and the next turn sees the new size. The window's subtitle shows F8, the setting and any storage warning. F8 toggles the setting and is not passed on to the game. `Player.release` gives the window back.

A serial dispatch queue calls `nextDrawable`. The only objects that cross threads are a retained layer used for that one acquisition and the retained drawable handed to the main thread once. The queue admits one request at a time. The player counts each drawable it presents until the window server reports it shown or dropped, and asks for no more while six are out. When [pictures have a place in the refreshes](#two-ways-to-present) it asks by [another rule](#when-a-picture-starts). `CAMetalLayer` does not keep to its own three: while the window server holds on to all of them, `nextDrawable` waits for a second and from then on makes a new texture at every call. It holds on to them when a window in full flow is pushed off the screen until only a piece of the title bar shows, and it returns old pictures only for new ones. AppKit still calls such a window visible. The player calls it hidden as soon as its content is beside the screen, so that an image is left to go on with when the window comes back. A player that is released while a request is blocked does not wait for it: the late drawable is dropped by the queue. Sync On and Off take the same way. A drawable that arrives for an old request, or in an old size or format, is dropped before anything is drawn. No timer runs and no wait has a deadline. A frame of an unchanged window allocates nothing on Blood's heap in either mode.

In development builds `FrameWatch.report` gives submission and delivery counts, the last acquisition duration and the last `Timing`. A presented handler reads Metal's host-time value and counts a zero value as a discard. The result is compositor evidence. It cannot establish physical scanout. Offscreen work installs no handler.

Proof and profile paths can use `Window.acquire` when no player owns the window. An occluded window gives `Acquire.Occluded`. Otherwise `Canvas.target` lends a readable frame, and `Window.present` or `Window.put_back` consumes it. A layer that cannot supply a drawable reports the device, extent or allocation failure.

`Window.wait_while_occluded` lets a frame loop sleep while nobody can see the window. A loop calls it each frame after `poll`. On screen it blocks only when the window is open and hidden or occluded, no event waits in the AppKit queue and no quit request is pending. It then runs the main run loop in its default mode with no deadline and returns once one input source has fired: an event such as an unhide or a click on the Dock icon, an occlusion change, a `quit` Apple event, a signal or a controller. The window server's news of an occlusion or display change can arrive as a block of the run loop, and a block alone does not end such a run. So the window's listener also sends the main queue an empty item, which does. The loop polls, gets `Acquire.Occluded` while the window stays covered, and waits again, so it never spins and never wakes on a clock. An offscreen window is never occluded, so the call returns at once. `Window.wait_for_event` is the same wait for a visible window that has nothing to draw. `Window.wait_for_signal` waits once whatever the window's state, offscreen included, and is for a program that only waits for its quit request.

A program that measures a window or takes a picture of it cannot leave it to the desktop that the window is seen. In development builds `Window.keep_in_front` puts the window above other applications' windows and menus on every space, and holds an activity that keeps the display on until `Front.release`. It fails when the display is already asleep. An offscreen window needs nothing. `Window.wait_until_occluded(wanted)` then waits for the window to be covered or seen, drops the input that arrives meanwhile and returns when the window closes.

`Window.toggle_fullscreen` sends the window `toggleFullScreen:`, so it enters or leaves the full screen of macOS, on a space of its own. AppKit animates the change and `Window.display_changed` reports it. An offscreen window has no screen to fill, so the call does nothing.

`Window.poll` drains pending AppKit events without blocking and gives each to its closure as an `aion.present.Timed` window event:

- Key events carry the physical `Key` from the [key codes](#key-codes), the virtual key code as `native`, OS auto-repeat on down edges and the characters produced without modifiers. Key events are consumed: forwarding them would make AppKit beep for unhandled keys. Command-Q and Command-W are reported as `Quit`. Control-Command-F is reported as one `Fullscreen` for each press, however long it is held. The release of F still arrives as a key event.
- Every `flagsChanged` event is translated by `Modifiers`, so left and right Shift, Control, Option and Command each report their own press and release.
- The left mouse button reports `Pointer` with `Down`, `Drag` and `Up` in view points from the top left.
- `Focus` reports each change of the window being active, key and visible. On focus loss the held modifiers are forgotten without releases: the host cancels its active actions, and keys still held on return are reported by their next `flagsChanged`.
- `Quit` also follows the window closing.
- `Quit` also follows every request to end the process that AppKit or the system makes: Quit from the Dock or the app menu, logout, restart and shutdown, `osascript` and Activity Monitor's Quit, and SIGINT or SIGTERM. `poll` reports the requests recorded since its last pass as one `Quit`, so requests that arrive close together can give a single `Quit`, and a second `quit` Apple event answers the first one early. The process keeps running, so the game can save before it closes the window and returns from `main`.

`at_us` is the event's own AppKit timestamp in microseconds since system start, the Mach uptime domain. Focus, close and termination requests use the observation time. `aion.mac.host_time_us` reads the same clock. Every other event goes on to the application for window management. Translating a typed key, a modifier or a mouse event allocates nothing on Blood's heap.

### Two ways to present

With sync Off the player presents a picture in one of two ways, because the window server shows a window in two ways.

- **Free.** Nothing else on the screen moves, or the game fills it. Each picture is shown as soon as it is done, hundreds a second, about 4 ms after the game sent it. `present` is made for this.
- **Composed.** Something else on the screen moves too. The window server takes one picture a refresh, and only one that the GPU has finished. With `present` a game then shows 60 to 80 pictures a second on a 120 Hz display, because the images come back too late. `presentAfterMinimumDuration:` with zero gives the picture a place in the refreshes, and the window server returns its images a refresh sooner: 120 pictures a second. In a free window it would hold the game at 120.

No call says which of the two holds, but the times at which the pictures reached the glass do. In a composed window each of them stands on a step of the display. In a free window most of them lie in between. A step is half the shortest refresh, since a display with a variable rate moves in such steps. The player starts with `present`. After 60 pictures that all stood on a step it gives the next ones a place in the refreshes.

From then on it sends a single plain picture every 120 to look whether the window is free. A composed window shows it like the others. In a free window it upsets its neighbors: the picture before it never reaches the glass, or it comes a refresh late itself, or one of the pictures after it stands between two steps. The player then looks a second time at once, and goes back to `present` only when that shows a sign too. So a free window is noticed within two seconds, and one late picture changes nothing. A new size keeps the way and looks at once. Another display and F8 start again with `present`. A picture that started early because the one before it was late is never sent plain, because with four under way a composed window drops the picture before a plain one as well.

The GPU waits for the display to give the image back in both ways. Without this wait the window server shows pictures that the GPU has not finished. Only the passes from the first one that draws in the image have to wait. The passes before them are sent on their own and start at once.

With sync On every picture gets a place in the refreshes, whatever the window is, and `displaySyncEnabled` keeps the game that fills the screen from tearing. The player sends no plain picture and looks for nothing.

### When a picture starts

A picture with a place in the refreshes starts when at most two before it have not reached the glass. After a late picture the next ones do not wait for the glass: each starts as soon as it has its image, until the GPU finishes one in time. A picture is late when the GPU finishes it more than a refresh after the newest picture that was on the glass when it began. A sixteenth of a refresh is allowed on top, because a picture starts a little after the glass that lets it start.

The window server takes a Metal 4 picture only when it is finished, and shows it at the earliest about 14 ms later. Three pictures under way leave the processor and the GPU about 8 ms together for each, so a light game shows a picture about 25 ms after its start on a 120 Hz display. Under heavy pictures the wait for the glass would leave the GPU without work, and there the second half of the rule keeps it busy. One heavy picture among light ones costs about two refreshes. With Metal 3 it was one, because the window server took a picture that was still being drawn.

Both times come from Metal: `presentedTime` of the drawable and `GPUEndTime` of the commit. `aion.metal` compares them when the GPU reports the picture, and wakes the main run loop only for a late one.

Every comparison here, and in the look for a free window, is between times that Metal reported for pictures that are already over, never with the present time. It only decides when and how the next picture goes out. The game waits for the report itself, from the glass or from the GPU, and no time has to pass for it to go on.

Each picture is known by the number that the layer gave its drawable (`drawableID`). The newest one that came back settles all before it, so a report that is left out is made good by the next. Metal also reports a picture that never reached the glass, with the time 0. It can hold back the last report or two of a hidden window until the window is shown again or the next picture goes out. Apple does not promise a report for every picture, so any change of the window, be it size, place, screen, hidden or shown again, ends the wait for all pictures under way.

## Termination

Without an application delegate, AppKit's `terminate:` ends the process at once and the game is never told. `Window.open` therefore installs one terminator object for the process: it becomes the application delegate, and handles the core `quit` Apple event in place of AppKit's own handler. `Window.open` also reports SIGINT and SIGTERM as `Quit`, on screen and offscreen. The object lives as long as the process, because AppKit holds the delegate weakly and the Apple event manager does not retain its handler.

- `terminate:` (the app menu's Quit) asks the delegate, which records the request and answers `NSTerminateCancel`. Answering `NSTerminateLater` would be wrong here: AppKit then runs a nested modal run loop inside `terminate:` until it gets a reply, so the game's loop, which is waiting for that call to return from `poll`, could never save.
- The `quit` Apple event, which the Dock, loginwindow at logout, restart and shutdown, `osascript` and Activity Monitor send, is suspended rather than answered, and the request is recorded. `Window.close` resumes it with an empty reply after its last poll, so the sender sees the application agree to quit and a logout goes on. AppKit's own handler would ask the delegate and reply `userCanceledErr` (-128), which cancels a logout. A second `quit` event answers the first before it is suspended.
- SIGINT and SIGTERM each get a dispatch signal source on a global queue, made once per process. `Window.open` waits on a semaphore until both sources are registered with the kernel. Only then does it install the process signal handler. The source's handler records the request and then wakes the main run loop, so a game blocked in `wait_while_occluded` returns. The record comes before the wake, so the `poll` that follows always sees it. The process signal handler does nothing, because the source already sees every signal. It is installed with `SA_RESETHAND`, so a second signal ends the process the default way even when the main thread is stuck.

`poll` reports any recorded request as one `Quit` after it drains the event queue. The window stays open until the game closes it. SIGKILL, a crash and Force Quit end the process without any of this.

`Window.pixels` keeps the layer's contents scale in step with the backing store when the window moves between screens. `Window.layer_state` reports what the layer carries after it was configured, with the raw `MTLPixelFormat` (115 is RGBA16Float, 80 is BGRA8Unorm). `Window.screen_edr` reports AppKit's current, potential and reference EDR values for the window's screen, with no screen name.

## Fatal path

When a game launched from Finder, the Dock or `open` dies with a non-zero exit, the player sees an alert that explains it and the developer finds the run's standard error in that run's own log in `~/Library/Logs/<App>/`. When a store launcher reads the game's standard error, the player gets the alert and the launcher keeps the output. A game calls `aion.fatal.guard` first in its `main` and `aion.fatal.stopped` when it fails. [Fatal path](Fatal.md) says what arms it, what the log holds and what the player sees.

## Offscreen

Offscreen windows exist only in a development build. `aion.mac.Debug` provides `Backstage.Live`, which needs `aion.build.Dev`, and `aion.mac.Live` provides `Backstage.Off` ([Build kinds](Build.md#the-dev-token)). So a production build holds no offscreen window, no selection, no driver watch and none of their strings. In a development build, `Window.open` opens an offscreen window when the environment variable `AIONIOS_OFFSCREEN` names the running executable, compared after resolving symbolic links. A program that drives a game sets it to the path of the binary it starts. That run gets no `NSApplication`, no window and no Dock icon, so nothing reaches any screen and no window server is needed. A game writes no offscreen code. That binary must be a development build. Every other launch has no such variable and opens a real window, so the same binary shows its window when a person starts it. The rest of the window API answers as follows, so a game's frame loop, captures and proof reports run unchanged:

- `configure` records the surface. `acquire` then gives `Acquire.Ready`, never `Occluded`, with a frame that is a private texture of the configured size and pixel format. It is made at the first `acquire` after each `configure` and is not cleared, like a drawable. Every frame of one configuration is that same texture, so a game holds one frame at a time: `acquire` fails while the last frame is still live, until it is presented or put back.
- `Window.present` takes the frame, as it does for a drawable. The next `acquire` waits for the work that drew it and fails if that failed, so frames step as fast as the GPU finishes them, with no vsync or sleep.
- `layer_state` reports the configured EDR flag, pixel format and colour space, which is what a configured layer reports, and a contents scale of 2. `scale` is 2, the Retina backing scale, `points` is the opened size and `pixels` is twice it.
- `screen_edr` has current and potential headroom 16, which is what Apple's XDR displays report as their potential, reference 0 (unknown) and the name `offscreen`. `Output.negotiate` then selects EDR whenever the game asks for HDR, on every Mac and in CI, and `Output.report` names the output `offscreen`, so a proof report says that it ran offscreen and which values it used.
- `occluded`, `hidden` and `focused` are false, and `wait_while_occluded` returns at once. `poll` emits no `Focus`. It emits `Quit` for SIGINT or SIGTERM, as on screen ([Termination](#termination)). A [debug label](#debug-label) is not shown, because there is no window to label.
- A player keeps no VSync setting: it asks for Off, ignores `set_vsync` and F8, and reads and writes no file.

A frame drawn offscreen is byte for byte the frame the same pass draws into a drawable of the same configuration, so captures and digests do not depend on which way the game ran.

The program that started the run is its driver: the process's parent when `Window.open` runs. An offscreen run never outlives it. `Window.open` starts a dispatch process source for the parent and then checks that the parent is still its parent, so a driver that exited first is caught. When the driver exits for any reason, SIGKILL included, the source's handler prints `aion-metal: offscreen run ends: its driver, pid <pid>, exited` on stderr and ends the process with `_exit(1)`, wherever the main thread is. `_exit` runs no `atexit` handler and no C++ destructor, which would otherwise run beside a main thread that may still be inside Metal. A run whose parent is already launchd, because its driver exited first, fails to open. A driver therefore starts the binary itself: a shell in between would be the parent. A driver that clears the environment passes `AIONIOS_OFFSCREEN` on, or the run opens a real window.

## Debug label

`Label.show(window, details)` attaches one small label at the bottom right of the window, 8 points from the right and bottom edges, reading `aion.build.Kind.label` of the machine's `Device.line`: `Debug build · Mac16,5 · 36 GB RAM · CPU Apple M4 Max · GPU Apple M4 Max`. It is a `CATextLayer` of 11-point white type on a translucent black backing, added as a sublayer of the window's `CAMetalLayer`, so the window server composites it over the presented drawable. Nothing draws it into the drawable: the game's HUD, its layout and camera framing are the same in both builds, and drawable readback and GPU captures never see it. It takes no input. The label is never wider than the window less 8 points on each side. When the text is wider, it breaks between words onto more lines, keeping each ` ·` with the field before it, and nothing is cut off. `CATextLayer` cannot measure its own wrapped text, so the label measures each candidate line itself. `poll` lays it out again whenever the window's width has changed, and its autoresizing mask keeps it at the bottom right in between. `pixels` keeps its contents scale with the layer's when the window moves between screens, and implicit animations are off for its bounds, position, contents and scale, so it never lags or fades. A second call replaces the label. `Label.state` reports the text as drawn, one line per row, the distances from all four edges and the contents scale. The window title of a development build comes from `aion.build.Kind.title`, which ends in ` (debug)`.

`aion.mac.Live` provides `Label.Off`, whose calls do nothing, so a production window has no path to the label and its binary holds none of its code. `aionios build` reads the finished binary for the marks of its kind ([Check C12](Build.md#check-c12)).

## Dialogs and clips

A development tool can ask its user for a file or a few words. `aion.mac.Dialogs` is a service. `Dialogs.Live` shows AppKit's own panels and needs `DialogKit`. A program provides both beside `aion.mac.Live` or `aion.mac.Debug`, which check the main thread. Neither bundle holds them, so a game that asks nothing links no panel.

| Call | Answer |
| --- | --- |
| `Dialogs.save(name)` | Where to write a file that starts with that name. |
| `Dialogs.open(message)` | One existing file, no folder. |
| `Dialogs.agree(question)` | Whether the first button ended the alert. |
| `Dialogs.fill(question, field)` | The text of one field, or nothing when the second button ended the alert. |

`Picked.Nothing` means that the user cancelled, and `Picked.Elsewhere` that the choice is not a file on this Mac. Each call runs AppKit's modal loop and returns with the answer, so the game must pause first. The window reports the change of focus at its next `poll`.

`Clips.load(files)` takes whole sound files, such as WAV, and gives nothing when AppKit cannot read one of them. `clips.play(i)` starts that clip from its beginning, also while it still plays, and is false when no output device takes it. Different clips sound together. `clips.silence()` stops them all, and `clips.release()` does the same before it frees them. A program provides `SoundKit` beside the window's bundle. It is for a program with a window of its own. A game on the engine's player plays its files and tones with [aion.audio](Audio.md), on every system.

## Modifier keys

AppKit reports modifier keys only as `flagsChanged` events carrying the changed key's virtual code and the whole `modifierFlags` word. The device-independent bits say whether any key of a group is down. The device-dependent low bits (IOKit `NX_DEVICE*KEYMASK`) say which side. `Modifiers.flags_changed` emits one `Edge` per physical key whose state changed, releases before presses, each in the order Shift, Control, Option, Command, left before right. The group bit decides: when it is clear, every key of the group is up. When it is set, the side bits decide. When an event carries the group bit without any side bit (synthetic or remote events), keys already down stay down, and if none was, the key named by the event's code is taken as pressed, or the left key for a code outside the group. Caps Lock and Fn are not tracked. `Edge.event` is the portable key event, with no text and never a repeat.

## Key codes

`aion.mac.key_at` maps every macOS virtual key code (`kVK_*` in Carbon's `Events.h`, as `NSEvent.keyCode` delivers it) that has a physical key to a `Key`, once each, using the correspondence browsers use for `KeyboardEvent.code` on macOS. The codes are ANSI positions; see [Keyboard layouts on macOS](Input.md#keyboard-layouts-on-macos) for ISO keyboards. Codes with no physical key stay unmapped and arrive as `Key.Unidentified`.

## Display

`Output.negotiate` chooses the drawable from the screen's `ScreenEdr` (`Window.screen_edr`) and the preferences. Run it again when the window changes screens or the reported headroom changes. HDR is the first choice: an RGBA16Float drawable in extended linear sRGB (`Signal.Extended`), where 1.0 is reference white and the OS maps values above 1 into the live headroom. The selection rule is `Preferences.select` on the potential headroom, with paper at the requested level. The fallback is an 8-bit BGRA sRGB drawable (`Signal.Standard`). The output records one reason: the EDR potential, current headroom and shoulder, or why SDR was chosen (HDR disabled by option, no reported headroom, headroom at reference white, invalid paper and peak levels). A headroom that is not finite, and a reference of 0, are unknown. Metal always offers both drawables, display-synced presentation and readback, so these are not probed. `Output.surface` turns an output and a pixel size into the layer's `Surface` and refuses a size outside 1 to 16384 pixels. `Output.target` is the API-neutral reference for [drawable checks](Present.md#drawable-checks), and `Output.report` the [output report](Present.md#hdr-output-selection), with the potential headroom as a ratio and no luminances.

## Present pass

`Gpu.present_pass` builds the final output transform. The scene is relative linear Rec.709 light where 1.0 is reference white, in an RGBA16Float texture of the drawable's size. An optional sRGB-encoded overlay of the same size, with straight or premultiplied alpha (`aion.present.Overlay`), is composited in linear light. Without an overlay the scene reaches the display unchanged. The shader tests each channel's exponent bits and maps NaN and both infinities to 0, so neither reaches the display. Negative light is a colour outside Rec.709. The extended signal keeps it, and sRGB codes end at 0.

For `Signal.Standard` the pass writes sRGB codes. For `Signal.Extended` it writes extended linear sRGB with the shared-gain shoulder from `aion.color` up to the negotiated peak. The shader is written in Blood and belongs to `aion.shaders`. `PresentPass.draw` draws into a drawable or any single-sample texture of the output format, and refuses a scene or overlay whose size differs from the target's. `PresentPass.configure` changes the signal and the overlay when the display is negotiated again. `Gpu.read` copies a single-sample texture back to the CPU and blocks. It is for offline capture and verification, never the interactive loop.

[FXAA](Game.md#smooth-edges) takes the place of this pass in the player. [smooth.blood](../pkg/player-metal/smooth.blood) draws the scene with one sample, writes the codes of the screen into a picture of 4 bytes a pixel, or 8 on a bright display, and smooths them onto the drawable in the same pass that lays the overlay over them.

## Timing

`GpuTimer` records GPU pass timestamps without stalling the frame loop. `Gpu.timer` fails with an `Off` reason when the pass count is zero or above `MAX_PASSES` (`Passes`) or Metal refuses a counter heap (`Allocation`) or a fence (`Fence`). The caller records `Off.message` and draws untimed.

Each frame takes one of 16 counter heaps. A burst of eleven present submissions can precede the first readback on a ProMotion display, and 16 slots bound that backlog. When no slot is free, `begin` returns false and the frame is skipped. `pass` gives the timestamps for one render pass: the start of its vertex stage and the end of its fragment stage. It also records the encoder that will write them, so a frame split over several submissions tracks every one. A pass beyond the declared count gets no timestamps and marks its frame incomplete. `resolve` closes the frame. Calling `begin` again without `resolve` abandons the open frame.

A frame's total runs from the start of its first timed pass to the latest end of any pass. The engine orders the pixels of two passes but not their vertex work, so without more the GPU may start a later pass first, and the total then has no valid start. Each timer therefore owns one `MTLFence`. The frame's first timed pass updates it after its vertex stage, and every later timed pass waits for it before its own vertex stage. The vertex work of a later pass still overlaps the pixels of an earlier one.

A slot is free again only after every submission that wrote to it has completed, failed or been discarded. Counters are read on the CPU only then, because Metal's end-of-fragment counter can still hold the previous sample when read inside the same command buffer. `collect` reports every frame whose submissions all completed, even when several finish between polls, and reads only the pairs that frame registered, so a reused slot never reports an older sample. A frame with a failed or discarded submission, or an abandoned frame, is never reported, so a missing frame ID is a gap. A sample with all bits set (`MTLCounterErrorValue`) gives its pass no interval and the frame an invalid counter. The counters tick at the rate that the device names, 24 MHz on an M4 Max, so a time is a multiple of 41.67 ns.

`drain` waits for the GPU and is for capture teardown. To keep other work out of a pass's interval, encode that pass alone and wait for its ticket. That is a diagnostic, not a frame-pacing benchmark. See [Profiling](Profiling.md#native-metal) for how a player uses the records.

## Measurement

```sh
blood run --release aion.metal_measure.main -- timing
blood run --release aion.metal_measure.main -- cost
```

[aion.metal_measure](../pkg/metal_measure/main.blood) needs a Mac and opens no window. `timing` shows that the timer sees a known fragment load. `cost` reports the CPU time and the heap allocations of a frame that draws a mesh, sprites, a compute kernel and every present signal.
