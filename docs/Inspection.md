# Inspecting light and color

Run the analyzer on a saved frame without launching an editor. A successful command exits 0. A failed quality threshold exits 1 and retains the images and JSON. Invalid arguments, unreadable files and missing valid data exit 2. Never interpret a missing check as a pass. Use a fresh directory and check the process status.

```sh
cargo build --locked --release -p aion-inspect
inspect=target/release/aion-inspect
out=artifacts/chamber
"$inspect" lab "$out" --size 320 --reference-spp 2048 --candidate-spp 128
"$inspect" hdr "$out/display-2020.exr" "$out/signal" --encoding linear2020 \
    --paper 203 --peak 1000 --probe 160,40 --max-over 0
"$inspect" gi "$out/indirect.exr" "$out/candidate.exr" "$out/bounce" \
    --mask "$out/guard.png" --previous "$out/previous.exr" \
    --max-leak 0.000001 --max-nrmse 0.08 --max-flicker 0.01
```

The thresholds above are example policies for this room. Every project must declare its own acceptance criteria and reference captures. Keep the engine revision, graphics device, camera, game tick, viewport, exposure, temporal history, render path and output transform alongside the images.

## Capture contract

Declare the encoding explicitly. The input reader accepts RGB PNG or OpenEXR. Alpha is ignored. Supply composited or separate opaque passes, with no premultiplication left to undo. The reader does not inspect ICC profiles or infer a transfer function. JPEG, video-range PQ and HLG need external decoding first.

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

### Inspecting indirect illumination

The lab writes untonemapped direct, indirect, combined, albedo, normals and depth EXRs plus a visibility image and a guard mask. The scene has a finite area emitter, diffuse surfaces, colored walls, two occluders and a completely separated compartment. Integration uses explicit emitter sampling with shadow rays and one cosine-distributed bounce. A high-sample CPU solution still has sampling error. Only the sealed compartment has a known zero solution. The emitter and wall tests are intentionally separate.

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

`sh tools/check-lighting.sh` runs both positive and negative controls, including a single over-peak pixel and an injected light leak. `cargo run --locked --release -p aion-render3d --example light_lab -- artifacts/gpu` uses a separate WGSL implementation of the one-bounce renderer. It reads an RGBA16F target, checks 4,097 ramp samples and nine known PQ patches, verifies that invalid shaders cannot replace the active one, and compares GPU radiance against the CPU image. The result identifies the actual adapter. A software Vulkan adapter is suitable for correctness tests. Performance numbers must identify the hardware separately.

This suite can validate a signal in GPU memory. To certify output, also verify the surface format, OS color space and metadata, monitor transitions, reference-white settings, power and peak headroom. Use calibrated physical instrumentation to measure what the panel emits. Test SDR fallback separately. No pixel metric here certifies those stages.

## References

The [Unity HDR debug views](https://docs.unity.com/en-us/engine/6000.0/manual/materials-and-shaders/graphics-color/hdr/hdr-in-urp/hdr-output-debug-views-urp) motivate gamut and headroom checks. [Unreal exposure diagnostics](https://dev.epicgames.com/documentation/unreal-engine/auto-exposure-in-unreal-engine?lang=en-US) illustrate luminance probes and histograms. [Lumen technical views](https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-technical-details-in-unreal-engine) and [Unreal Path Tracer](https://dev.epicgames.com/documentation/en-us/unreal-engine/path-tracer-in-unreal-engine) inform the separation of geometry, indirect light and reference rendering. The transfer functions use [ITU-R BT.2100](https://www.itu.int/rec/R-REC-BT.2100/en). The 203 cd/m² patch follows [ITU-R BT.2408](https://www.itu.int/pub/R-REP-BT.2408).
