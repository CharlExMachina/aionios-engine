# Extended-range web output

The page draws scene-linear Rec.709, where 1 is diffuse white. On a display that can show more, it negotiates an extended RGBA16F WebGPU canvas and tests that canvas with a 3× highlight and two midtones before it shows anything on it. The test catches clamping and a second transfer curve. The system and the panel still decide the physical brightness, so a passing test makes no claim about luminance at the screen.

[output.blood](../pkg/web/output.blood) holds the negotiation as a state machine and [screen.blood](../pkg/web/screen.blood) holds the WebGPU objects. Each answer from the browser is an event. An answer that belongs to an older negotiation is ignored, and a device that arrives late is destroyed.

## What decides

The page asks for extended output when the media query `(dynamic-range: high)` matches, the HDR setting is on and the game is not in reduced graphics. F10 changes the HDR setting. The page decides again when one of them changes and after a lost graphics context. The plain picture stays visible while the browser is asked.

A browser that refuses before the first extended frame is not asked again until one of the three changes, and the page keeps the reason. The question itself can cost the page its graphics context, so asking again would end the run. Extended output that was on the display and then lost its context is asked for again.

| Condition | Reason the page shows |
| --- | --- |
| The HDR setting is off | Extended output is disabled. |
| Graphics were restored at reduced resolution | Reduced graphics mode uses SDR. |
| The media query does not match | The browser reports a standard dynamic range display. |
| WebGL has no float colour buffer | Floating-point color is unavailable. |
| No `navigator.gpu` | WebGPU unavailable for extended output |
| No adapter | No WebGPU display adapter |
| No `webgpu` canvas context | WebGPU canvas unavailable |
| The canvas refuses extended tone mapping, RGBA16F or an sRGB colour space | Extended canvas mode unavailable |
| The final pass reads back more than 0.005 from the highlight and midtones | Surface failed extended-range readback |
| No `drawingBufferStorage` or no alpha | No floating-point canvas storage |
| No second WebGL context for the copy test | No probe context |
| The test context gives no float buffer | Float canvas unavailable |
| The copied rows are clipped, encoded or upside down | Float copy failed range, gamma or orientation probe |
| The canvas cannot become float at frame size | Float canvas allocation failed |
| A copy fails | The browser's own words |
| The device is lost | `display device lost` and the browser's own words |
| The graphics context is lost while the browser is asked | The browser lost its graphics connection when it was asked for extended output. |

Every refusal makes the frame again for a plain display in the same callback, with `Viewport.hdr` false, destroys the device and gives the WebGL canvas its RGBA8 storage back.

A canvas that accepts `srgb-linear` gets linear values. One that only accepts `srgb` gets the transfer function in the shader. Both are entry points of [aion.shaders.display](../pkg/shaders/display.blood).

## Browsers that refuse

Chromium 160 on Linux refuses extended output in two ways, on any page:

- With a graphics card it copies a floating-point WebGL canvas of 16 by 16 pixels into a WebGPU texture, and refuses one of 64 by 64. The copy test passes and the first frame fails.
- Without a graphics card it ends the WebGPU device when a page draws into any WebGPU canvas. The page's WebGL context is lost with it. The page pauses the run, restores its graphics at full resolution and offers Resume.

## A frame

1. The WebGL canvas becomes [floating point](https://registry.khronos.org/webgl/specs/latest/1.0/) at the frame's size, in linear sRGB.
2. The scene is drawn with the linear fragment shaders. [A look](Look.md) has one set of shaders. The game reads `Viewport.hdr` and leaves light above white in its last picture, and the page puts that picture on the canvas without a limit.
3. The canvas is [copied into a texture](https://www.w3.org/TR/webgpu/#dom-gpuqueue-copyexternalimagetotexture) in the same callback, because a drawing buffer that is not preserved can clear before the next one.
4. One WebGPU pass writes the second canvas. It bends light above white toward 1,000 cd/m² at a white of 203. The Mac's window has the same curve and ends it at the range of its display, which a page cannot read.

The page asks for the next frame only after the queue reports that this one is done.

A plain scene has the same shaders on both displays, so nothing is compiled when the display changes. Only [a browser without a graphics chip](WebPlayer.md#a-computer-without-a-graphics-chip) draws the plain picture with shaders of its own. It compiles the linear ones while the display is being tested. Where it offers `KHR_parallel_shader_compile`, the plain picture stays until they are ready, so a run that has begun is not held up. Without it, the first extended frame waits for them.

The copy is tested once per negotiation, on two rows of one pixel. It may differ from the source by two binary16 steps in each channel.

## Validation

`blood test pkg/web` forces every row of the table with a scripted device and context, and checks that the plain picture is drawn, that the reason is shown and that the device is destroyed. [The trial](WebPlayer.md#play-a-packaged-game-in-chromium) runs the whole path on a real WebGPU implementation in software.

Profile CPU and GPU work separately. WebGL and WebGPU use separate queues, so a GPU timing is partial unless a timer brackets both. Movies come from [capture](Capture.md), never from the page's canvas, so a display switch changes neither a recording nor the simulation.
