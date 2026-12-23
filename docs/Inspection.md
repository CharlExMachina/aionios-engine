# Inspecting light and color

Run the analyzer on a saved frame without launching an editor. A successful command exits 0. A failed quality threshold exits 1 and retains the images and JSON. Invalid arguments, unreadable files and missing valid data exit 2. Never interpret a missing check as a pass. Use a fresh directory and check the process status.

```sh
blood build pkg/inspect --release --lto full -o target/aion-inspect
inspect=target/aion-inspect
out=artifacts/chamber
"$inspect" lab "$out" --size 320 --reference-spp 2048 --candidate-spp 128
"$inspect" hdr "$out/display-2020.exr" "$out/signal" --encoding linear2020 \
    --paper 203 --peak 1000 --probe 160,40 --max-over 0
"$inspect" gi "$out/indirect.exr" "$out/candidate.exr" "$out/bounce" \
    --mask "$out/guard.png" --previous "$out/previous.exr" \
    --max-leak 0.000001 --max-nrmse 0.08 --max-flicker 0.01
```

The thresholds above are example policies for this room. Every project must declare its own acceptance criteria and reference captures. Keep the engine revision, graphics device, camera, game tick, viewport, exposure, temporal history, render path and output transform alongside the images.

## Choosing and testing output

Keep lighting in a floating-point target until the final transform. Offscreen tests request [`View::hdr`](../crates/aion-color/src/output.rs) explicitly without making a claim about the monitor; the platform host picks the view for a surface.

`View` transforms resolved, linear Rec.709 values. For artwork calibrated to SDR, the transform treats 1 as paper white and preserves linear values through that point. Above it, a shared RGB gain compresses highlights toward the selected peak. PQ converts primaries to Rec.2020 and limits components to the target range. scRGB retains negative values for downstream gamut handling. SDR preserves the original sRGB appearance and clips excess highlights. This calibration is a starting point for painted materials. Other content may need a different rendering transform before the display conversion.

For web presentation, [the extended display helper](../crates/aion-color/web/output.mjs) probes a WebGPU RGBA16F canvas in [extended mode](https://developer.chrome.com/blog/new-in-webgpu-129#hdr_support_with_canvas_tone_mapping_mode). Feed it bottom-up, linear Rec.709 float pixels. It prefers a [linear sRGB canvas](https://developer.chrome.com/blog/new-in-webgpu-155-156). The extended sRGB alternative applies the transfer function itself. It tests the final surface with a 3× highlight and two midtones before binding the result to a viewer. The game host also checks display support, respects user controls and re-evaluates on mode or device change. A physical brightness reading requires an instrument.

[Movie capture](Capture.md#hdr-output-and-measurement) measures the decoded 10-bit signal across the full take. Use its per-frame index and brightest frame to choose which original linear captures to diagnose.

The display host must handle encoding exactly once. A GPU that can render floating-point pixels has demonstrated only an intermediate format.

### Reference functions

`aion-color` holds CPU reference functions for display, capture and inspection. The simulation never uses them.

- `to_srgb` and `from_srgb` follow IEC 61966-2-1. The linear segment extends below zero so negative diagnostic values survive a round trip.
- `from_pq` is the BT.2100 PQ EOTF in cd/m². It returns NaN for a code outside `[0,1]`, infinities included, so a malformed signal never passes a check. `to_pq` does the same for light outside 0–10,000 cd/m².
- The Rec.709, P3 and Rec.2020 matrices share a D65 white. `gamut_2020` names the smallest of the three triangles that contains a Rec.2020 colour and allows for matrix round-off at the primaries. Brightness limits are a separate check.
- `output::Signal::Srgb` is encoded sRGB, meant for a plain UNORM attachment so nothing encodes twice. `Signal::Pq2020` is full-range PQ with Rec.2020 primaries. `Signal::ScRgb` is linear Rec.709 with 1.0 at 80 cd/m².
- `View::SDR` keeps SDR code values unchanged up to 1. Its levels are relative, since the nits of an SDR display are unknown. `View::hdr` rejects an sRGB signal, a paper white below 1, a peak above 10,000 cd/m², non-finite levels and any peak that is not above paper white after narrowing to `f32`, so a GPU shoulder never divides by zero.
- `video` converts to BT.2100 non-constant-luminance Y′CbCr, ten-bit limited range, D65. Chroma is averaged over each 2×2 cell in nonlinear code space before quantization, for centered 4:2:0. Decoding keeps the overshoot that legal-range PQ can produce at chroma edges. The mastering target is a creative choice, independent of the display's brightness.
- `difference` computes D65 CIELAB and CIEDE2000 with unit weights for matched SDR images. Both inputs are encoded sRGB in `[0,1]` with the same white; no D50 or chromatic adaptation is applied. Hue angles are in degrees, including the discontinuity at 180°. HDR signals are compared in their original luminance domain instead.

## Capture contract

Declare the encoding explicitly. Linear modes and GI require floating-point RGB OpenEXR. PQ accepts 16-bit RGB PNG or float EXR. Use 8- or 16-bit RGB PNG for sRGB. The tools reject ordinary screenshots labeled as HDR. For light measurements alpha is ignored. Supply composited or separate opaque passes, with no premultiplication left to undo. The reader does not inspect ICC profiles or infer a transfer function. JPEG, video-range PQ and HLG need external decoding first. An OpenEXR file is one flat part of scan lines or tiles in half, float or integer samples, stored raw or compressed with RLE, ZIPS or ZIP. Export PIZ, PXR24, B44 and DWA files as ZIP first. An image is at most 16,384 pixels on a side and 36 million pixels in all.

| Encoding | Input values | Measurement |
| --- | --- | --- |
| `srgb` | Full-range sRGB code values in a PNG | Relative linear Rec.709 luminance, with white at 1 |
| `scene709` | Untonemapped linear Rec.709 in EXR | Scene units. Default paper 1 and peak 16 are visualization levels |
| `linear709`, `linear2020` | Linear RGB components expressed in cd/m² | Display signal targets |
| `pq2020` | Full-range normalized PQ in Rec.2020 | Decoded display signal targets in cd/m² |
| `scrgb` | Extended linear Rec.709 with 1.0 at 80 cd/m² | Nominal Windows scRGB signal targets |

Use `--roi x,y,width,height` and repeat `--probe x,y` for individual pixels. The origin is the upper left of the source image. The output includes original component values, linear components, Y and stops relative to paper white. A crop affects aggregate metrics. Probe coordinates always refer to the source.

### Reading an HDR report

- `metrics.json` contains mean, nearest-rank percentiles, maximum Y, maximum channel, their locations, levels above the target and per-channel ceiling counts. A channel at its code limit is evidence to investigate. It does not prove highlight detail was destroyed. Compare pre- and post-transform passes.
- `luminance.png` shows dark blue shadows, green paper white, yellow and orange highlights, off-white pixels over the peak, purple negative Y and magenta invalid pixels. The highlights use a logarithmic ramp. `limits.png` flags each channel reaching the configured peak in its own color.
- `gamut.png` shows the smallest containing D65 RGB triangle. Green is Rec.709, blue is P3, orange is Rec.2020, red is outside and magenta is invalid. This chromaticity test is independent of peak brightness.
- `waveform.png` and `parade.png` plot Y and RGB against horizontal position. The vertical scale extends from 12 stops below paper to two stops above peak. Gold and red guides locate paper and peak. The JSON histogram bins four samples per stop from −12 to +12, with end bins absorbing underflow and overflow.
- `proof.png` is a convenience SDR preview. For absolute and scene signals it uses a simple shoulder and clips out-of-gamut colors to sRGB. Calculate metrics from the original float data.
- Invalid samples fail the check. Apply `--max-over`, `--max-outside` or `--max-negative` for explicit channel, gamut and sign budgets in pixels. Valid wide-gamut scRGB can contain negative values, so negative channels have a separate policy.

### Find the brightest frame

```sh
"$inspect" sequence "$out/flash" --encoding linear2020 --peak 1000 \
    --frame "$out/display-2020.exr" --frame "$out/over-peak.exr" --max-over 0
```

This deliberately fails on the second frame. Each entry in `result.json` records the two brightest pixel locations, for Y and for the largest RGB component. The summary identifies the frame of each maximum, the highest mean Y, the highest mean of per-pixel maximum RGB, and the largest absolute change in mean Y. Frame numbers start at zero in command order. `peak-envelope.png` plots the maximum component at each pixel over time, normalized to peak. The analyzer keeps the running map, 64 decoded rows of the current frame and compact statistics for each input.

Use `--max-frame-average` to bound the mean of per-pixel maximum RGB and `--max-mean-step` to check adjacent mean Y changes. Large changes can be legitimate at a cut. Declare cut boundaries outside this test. The measurements describe the supplied frames and units. They cannot certify metadata for unseen frames or establish photosensitivity safety.

### Check the painted result and silhouette

```sh
"$inspect" compare reference.png candidate.png artifacts/comparison \
    --max-p95 2 --max-silhouette 0.005
```

Use matched size, lighting, camera and sample locations. The inputs are 8-bit sRGB PNGs. Supply straight-alpha RGBA for silhouettes. A pixel belongs to a subject at alpha 128 or above. The tool measures CIEDE2000 on their shared foreground in D65 Lab. It reports mean, median, p95, p99, maximum, worst pixel coordinates and the count above 2. The red and cyan pixels in `coverage.png` are missing and added coverage. The silhouette score is those pixels divided by the union. `delta-e.png` maps 0–5 units to the heat scale. Empty overlap is an error. Use a separate capture of the foreground to prevent a large static background from hiding an error.

### Inspecting indirect illumination

The lab writes untonemapped direct, indirect, combined, albedo, normals and depth EXRs plus a visibility image and a guard mask. The scene has a finite area emitter, diffuse surfaces, colored walls, two occluders and a completely separated compartment. Integration uses explicit emitter sampling with shadow rays and one cosine-distributed bounce. Each secondary ray starts at a point already offset along the surface normal and applies no second near cutoff, so a blocker where two surfaces meet still occludes. A high-sample CPU solution still has sampling error. Only the sealed compartment has a known zero solution. The emitter and wall tests are intentionally separate. `display-2020.exr` is a synthetic display-linear Rec.2020 signal: the lab maps the beauty pass to 203 cd/m² paper white with headroom up to 1,000 cd/m². That exposure is a choice for the test and says nothing about a measured display.

Use matched **indirect-only** images for GI. The analyzer assumes scene-linear Rec.709 components in the same units, geometry, view and exposure. Compare EXR values before tonemapping. Inspect the other passes to distinguish a missing surface or normal from a lighting defect.

| Output | Meaning |
| --- | --- |
| `error.png` | Per-pixel RMS component residual. `--heat-scale` sets the upper level in scene units |
| `bias.png` | Orange excess Y or blue missing Y |
| `leaks.png` | Positive luminance excess inside the optional guard mask. White mask areas must be known dark or protected |
| `temporal.png` | RMS change against an optional previous candidate, for a locked scene or externally reprojected history |
| `result.json` | Pass status, numerical failures, coordinates, maximum errors, mean bias, absolute RGB RMSE, normalized error, percentiles and mask coverage |

The normalized RGB error is the square root of total squared component differences divided by total squared reference components. It is undefined if the whole reference is black. `--max-nrmse` fails closed in that case. `--max-bias` limits absolute mean signed Y error. Requesting `--max-leak` without a populated mask or `--max-flicker` without a previous capture cannot pass. The temporal test measures noise plus any scene change. It does not infer motion or solve ghosting automatically.

## Reproduce the acceptance tests

`blood test pkg/inspect` runs both positive and negative controls, including a single over-peak pixel and an injected light leak, and checks that each bad frame fails its gate and the mislabeled SDR capture is refused as bad input. It needs only a CPU and writes to a file system in memory. Each command's files are held to a digest, so a change to any report, image or EXR sample fails the test. The tracer adds samples in a fixed order and calls no platform math library, so every machine is held to the same digests.

This suite can validate a signal in GPU memory. To certify output, also verify the surface format, OS color space and metadata, monitor transitions, reference-white settings, power and peak headroom. Use calibrated physical instrumentation to measure what the panel emits. Test SDR fallback separately. No pixel metric here certifies those stages.

## Reading and writing images

`pkg/raster` holds the image code. `Frame.open` checks a PNG or OpenEXR file against size limits. `Frame.rgb`, `Frame.rgba` and `Frame.luma` then fill the rows a caller asks for, so a tool never holds a whole frame in floating point. An OpenEXR file stays compressed until a row needs it, and a PNG is inflated once at its own bit depth. `png.Encoder` takes rows as they are drawn and `exr.encode` writes 64×64 RLE tiles in increasing order.

Each command reads 64 rows, measures them in parallel and adds the results row by row in scan order. Sums of floating-point values therefore do not depend on the number of cores.

## References

[Sharma, Wu and Dalal](https://hajim.rochester.edu/ece/sites/gsharma/papers/CIEDE2000CRNAFeb05.pdf) describe the color difference algorithm and supply numerical tests. [Microsoft's HDR10 metadata description](https://learn.microsoft.com/en-us/windows/win32/api/dxgi1_5/ns-dxgi1_5-dxgi_hdr_metadata_hdr10) distinguishes pixel and frame-average light levels.

The [Unity HDR debug views](https://docs.unity.com/en-us/engine/6000.0/manual/materials-and-shaders/graphics-color/hdr/hdr-in-urp/hdr-output-debug-views-urp) motivate gamut and headroom checks. [Unreal exposure diagnostics](https://dev.epicgames.com/documentation/unreal-engine/auto-exposure-in-unreal-engine?lang=en-US) illustrate luminance probes and histograms. [Lumen technical views](https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-technical-details-in-unreal-engine) and [Unreal Path Tracer](https://dev.epicgames.com/documentation/en-us/unreal-engine/path-tracer-in-unreal-engine) inform the separation of geometry, indirect light and reference rendering. The transfer functions use [ITU-R BT.2100](https://www.itu.int/rec/R-REC-BT.2100/en). The 203 cd/m² patch follows [ITU-R BT.2408](https://www.itu.int/pub/R-REP-BT.2408).
