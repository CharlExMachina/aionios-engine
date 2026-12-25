# Extended-range web output

The page draws scene-linear Rec.709, where 1 is diffuse white. On a display that can show more, it asks the browser for a canvas in half floats with extended tone mapping. The system and the panel decide the physical brightness, so the page makes no claim about luminance at the screen.

[output.blood](../pkg/web/output.blood) holds the question and the answer. The page has one canvas for both displays and only changes how that canvas is configured. So nothing is copied between two canvases, and a display that changes takes effect with the next picture.

## What decides

The page asks for extended output when the media query `(dynamic-range: high)` matches, the HDR setting is on and the game is not in reduced graphics. F10 changes the HDR setting. The page decides again when one of them changes and after a lost graphics device. The plain picture stays visible while the browser is asked.

The question goes to a canvas of its own that nobody sees:

1. It is configured with `rgba16float`, `srgb-linear` and extended tone mapping. A browser that knows no `srgb-linear` is asked for `srgb` instead.
2. `getConfiguration` says whether the browser kept the extended tone mapping. One that does not know it leaves it out without an error.
3. The canvas has to give a texture. An error of the device arrives a moment later, through an error scope.

A browser that refuses is not asked again until one of the three wishes changes, and the page keeps the reason.

| Condition | Reason the page shows |
| --- | --- |
| The HDR setting is off | Extended output is disabled. |
| Graphics were restored at reduced resolution | Reduced graphics mode uses SDR. |
| The media query does not match | The browser reports a standard dynamic range display. |
| The canvas has no extended tone mapping | The browser keeps the page to standard dynamic range. |
| The browser refuses the format, the colour space or the texture | The browser's own words |
| The graphics memory has no room for a picture of the bright display | Could not load the scene into graphics memory |

Every refusal draws the next picture for a plain display, with `Viewport.hdr` false.

## A frame

A plain display gets the format that `getPreferredCanvasFormat` names, and the last pass writes sRGB bytes onto it. A bright display gets linear light with `srgb-linear`, and the same pass writes the transfer function where the browser takes only `srgb`. After a bright canvas is set up or gets a new size, the page lowers its CSS `dynamic-range-limit` to `standard` and lifts it to `no-limit` at once. Safari 27.2 tells the system the range of the canvas only when that limit changes ([WebKit bug 332339](https://bugs.webkit.org/show_bug.cgi?id=332339)). Without it the system takes the canvas for a film of unknown range and shows white at 58 percent. Safari shows the same dark picture while the display reports a headroom of exactly 1, no room above white, because the system reads a written 1 as an unknown range. A page sees neither the number nor the fault. The picture is right as soon as the headroom rises above 1, and F10 draws for a plain display. Light above white is bent toward 1,000 cd/m² at a white of 203. The Mac's window has the same curve and ends it at the range of its display, which a page cannot read.

[A look](Look.md) has one set of shaders. The game reads `Viewport.hdr` and leaves light above white in its last picture. The pipelines that write onto the bright canvas are made when the first bright picture is wanted. The plain picture stays until they are ready, so a run that has begun is not held up.

## Profiling and movies

[A development page](Profiling.md#in-the-browser) times the whole picture in one queue, on both displays. Movies come from [capture](Capture.md), never from the page's canvas, so a display switch changes neither a recording nor the simulation.
