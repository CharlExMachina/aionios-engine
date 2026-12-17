# Extended-range web output

The color module consumes scene-linear Rec.709. A value of 1 is diffuse white. The display path negotiates an extended RGBA16F WebGPU canvas and tests its final pixels with a 3× highlight and two midtones. The test catches clamping or a second transfer curve. The OS and panel still determine physical brightness. A passing digital test makes no claim about the measured luminance at the screen.

## Host integration

Use the `web-output` entry in the package metadata for `aion-color`. Enable extended display by default when the user has enabled HDR and the current media query advertises high dynamic range. Listen for changes to the query and the graphics device. The host owns its canvas and its recovery generation.

Call `extendedDisplay(displayCanvas, onLoss, half, gl)` with a separate WebGPU display canvas. Pass a WebGL 2 source context with alpha, linear output and an opaque final composite. The fourth argument is optional. The resolved object provides the following methods.

- `prepare(width, height)` returns true if the current frame can use the float canvas transfer. Render into the default framebuffer, then pass the WebGL canvas to `draw(canvas, width, height)` in that same task. A non-preserved drawing buffer can clear before the next task. Keep stock WebGL pixel orientation.
- When `prepare` returns false, draw into a renderable float attachment, read its RGBA words and call `draw(pixels, width, height)` with bottom-up float data. Pass a Uint16Array containing binary16 when half is true, otherwise a Float32Array. Reuse the allocation. Both routes use the same extended output shader.
- `ready()` awaits submitted queue work for a recovery barrier. Ordinary frames need no CPU wait.
- `close()` releases resources and restores the source buffer format. Retire an old presenter before using its replacement. Drop callbacks from older device generations.

For the faster path the engine [allocates a floating-point drawing buffer](https://registry.khronos.org/webgl/specs/latest/1.0/) and [copies the external image](https://www.w3.org/TR/webgpu/#dom-gpuqueue-copyexternalimagetotexture) in linear sRGB. It tests distinct scanlines on a two-pixel surface before accepting a browser. The probe accepts up to two binary16 steps of rounding on every channel of both scanlines, since a clipped or flipped copy is unusable. A failed copy negotiation selects float readback and retains HDR. A failed extended presentation selects the host's SDR view. Inspect `info.transfer`, `info.transferReason` and `info.probe` when diagnosing a device.

| Condition | Result |
| --- | --- |
| No `navigator.gpu` | Rejects with `WebGPU unavailable for extended output`. The host uses SDR. |
| No adapter, no `webgpu` canvas context | Rejects with `No WebGPU display adapter` or `WebGPU canvas unavailable`. |
| Canvas configuration without extended tone mapping, RGBA16F or an sRGB colour space | Rejects with `Extended canvas mode unavailable`. |
| Final-pass readback outside 0.005 of the expected 3× highlight and midtones | Rejects with `Surface failed extended-range readback`. |
| Linear sRGB canvas accepted | `info.space` is `srgb-linear`. The shader writes linear values. |
| Linear sRGB canvas refused | `info.space` is `srgb`. The shader applies the sRGB transfer function. |
| No WebGL context passed | `transfer: 'readback'`, reason `Float canvas copy not requested`. |
| No `drawingBufferStorage`, no alpha, no probe context, no float colour buffer, wrong copied values | `transfer: 'readback'` with the matching reason. |
| `prepare` cannot allocate a float buffer at frame size | Returns false and switches to `readback` with `Float canvas allocation failed`. |

Every rejection releases the WebGPU device before it returns.

## Recording shader

`p010FragmentGLSL` packs the same relative linear Rec.709 source, overlay composite, highlight gain and PQ curve as `aion_color::output` and `aion_color::video` into P010 for the recorder. It renders into RGBA8 as a byte transport: each texel holds two little-endian P010 words, with no sRGB conversion, blending, dithering or multisampling. The first `height` rows are Y. The next `height / 2` rows are centered, interleaved CbCr. Row 0 of the target holds the top of the picture, which is the first row `readPixels` returns. The recording target is offscreen, so it is independent of the OS display setting, document visibility and the animation clock.

## Validation

1. Compare final float pixels from the copy and readback paths with a frozen camera. Test dark patches, midtones, highlights and vertical orientation. Measure differences before quantization to SDR.
2. Run `cargo test --locked -p aion-color`. Its `web` test runs `node --test crates/aion-color/tests/output.test.mjs`, which forces every row of the table above with a scripted WebGPU device and WebGL context. Node must be on `PATH`. On real browsers, exercise resizing, context loss, a rejected transfer, rapid output switches and explicit SDR. Preserve the committed tick, input state and pending events throughout.
3. Profile CPU and GPU work separately, including texture transfers and waits. WebGL and WebGPU use separate queues. Mark the GPU frame budget as partial unless a timer brackets the complete workload.
4. Capture movies from the independent scene-linear output. A display switch must never change the recording transfer or the simulation. See [Capture](Capture.md).
