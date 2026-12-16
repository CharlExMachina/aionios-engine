# Extended-range web output

The color module consumes scene-linear Rec.709. A value of 1 is diffuse white. The display path negotiates an extended RGBA16F WebGPU canvas and tests its final pixels with a 3× highlight and two midtones. The test catches clamping or a second transfer curve. The OS and panel still determine physical brightness. A passing digital test makes no claim about the measured luminance at the screen.

## Host integration

Use the `web-output` entry in the package metadata for `aion-color`. Enable extended display by default when the user has enabled HDR and the current media query advertises high dynamic range. Listen for changes to the query and the graphics device. The host owns its canvas and its recovery generation.

Call `extendedDisplay(displayCanvas, onLoss, half, gl)` with a separate WebGPU display canvas. Pass a WebGL 2 source context with alpha, linear output and an opaque final composite. The fourth argument is optional. The resolved object provides the following methods.

- `prepare(width, height)` returns true if the current frame can use the float canvas transfer. Render into the default framebuffer, then pass the WebGL canvas to `draw(canvas, width, height)` in that same task. A non-preserved drawing buffer can clear before the next task. Keep stock WebGL pixel orientation.
- When `prepare` returns false, draw into a renderable float attachment, read its RGBA words and call `draw(pixels, width, height)` with bottom-up float data. Pass a Uint16Array containing binary16 when half is true, otherwise a Float32Array. Reuse the allocation. Both routes use the same extended output shader.
- `ready()` awaits submitted queue work for a recovery barrier. Ordinary frames need no CPU wait.
- `close()` releases resources and restores the source buffer format. Retire an old presenter before using its replacement. Drop callbacks from older device generations.

For the faster path the engine [allocates a floating-point drawing buffer](https://registry.khronos.org/webgl/specs/latest/1.0/) and [copies the external image](https://www.w3.org/TR/webgpu/#dom-gpuqueue-copyexternalimagetotexture) in linear sRGB. It tests distinct scanlines on a two-pixel surface before accepting a browser. A failed copy negotiation selects float readback and retains HDR. A failed extended presentation selects the host's SDR view. Inspect `info.transfer`, `info.transferReason` and `info.probe` when diagnosing a device.

## Validation

1. Compare final float pixels from the copy and readback paths with a frozen camera. Test dark patches, midtones, highlights and vertical orientation. Measure differences before quantization to SDR.
2. Exercise resizing, context loss, a rejected transfer, rapid output switches and explicit SDR. Preserve the committed tick, input state and pending events throughout.
3. Profile CPU and GPU work separately, including texture transfers and waits. WebGL and WebGPU use separate queues. Mark the GPU frame budget as partial unless a timer brackets the complete workload.
4. Capture movies from the independent scene-linear output. A display switch must never change the recording transfer or the simulation. See [Capture](Capture.md).
