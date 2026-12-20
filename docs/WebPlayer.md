# Browser player

A game supplies one ordinary Rust type that implements [aion_scene::Player](../crates/aion-scene/src/lib.rs) and `Default`. The engine owns the [Wasm boundary](Wasm.md), browser code, renderer and packaging. The game keeps its simulation, input mapping, camera, assets, poses and HUD content. No browser crate, JavaScript, HTML, Wasm or platform-specific conditional belongs in the game's source tree.

## Build

Install the Rust target with `rustup target add wasm32-unknown-unknown`. Add a `web` entry under `modules` in the project's `aionios.json`. The package's `scene` feature should enable `aion-scene` from the same engine revision as the project.

```json
{
  "appId": "canopy",
  "title": "Canopy",
  "manifest": "platform/Cargo.toml",
  "package": "canopy-platform",
  "feature": "scene",
  "entry": "canopy_platform::scene::Player"
}
```

Run `aionios web build` in the project, or pass `--project DIR`. It prints the directory of a static site. The default location is under `$XDG_CACHE_HOME/aionios/web` or `~/.cache/aionios/web`. Use `--out DIR` for an external deployment directory. Serve that directory over HTTP or HTTPS with JavaScript modules served as JavaScript and `game.wasm` as `application/wasm`. The page uses relative URLs. It never contacts an engine service.

[The packager](../crates/aion-web/src/package.rs) creates a small Rust library in the cache. It starts dependency resolution from the scene workspace lockfile, enables the scene feature with default features off and references the pinned engine. Builds for this checkout share a Cargo target directory and a file lock. Before publishing it checks the Wasm exports, scans for production-only build violations and checks the HTML. A failed check leaves the published directory intact. A directory containing unrelated files or another game's site is refused.

## Open and record a scene

Use the scene selector or pass `?scene=docks` in the page URL. The player opens the catalog default when no scene is requested. A switch prepares the destination with a fresh simulation and binds its assets before play resumes. A development build lets you record across switches. Stop recording to download a portable [take](Capture.md#record-once).

## Drawing and input

`assets` supplies controls, images and indexed meshes. `update` receives timestamped key and controller changes, advances simulation or handles a lifecycle event. `frame` prepares the current sealed tick for a specified viewport. It can provide sprite batches before and after depth-tested models. Each model carries a transform, a joint palette and changed vertex ranges. Request a full update on first use and after rebuilding resources.

A version 2 model carries a stable instance number. Two copies of a mesh must have different numbers in a frame. Each copy keeps its own deformation across delta frames. A full frame, absence or recovery clears that history. Supply every deformed span when a copy appears or returns.

The [packet format](../crates/aion-scene/src/packet.rs) begins with a little-endian 32-bit version and 32-bit JSON length. The UTF-8 header describes the aligned binary arrays that follow. Assets have their own copied storage. A frame borrows Wasm memory until the next call. The browser binds new views after each call, including calls that grow memory.

The WebGL 2 renderer draws the SDR scene. [Extended output](WebOutput.md) requires a successful WebGPU probe and a direct transfer to a separate canvas. If that path fails, SDR stays visible and the display panel explains why. The browser controls synchronization. F8 and the VSync button change the [saved request](Present.md#vsync), with Off as the default. Browser-managed delivery remains visible for either setting. Fullscreen has its own button.

The driver keeps one outstanding animation callback and one dirty scene. The simulation clock starts after the first frame's GPU fence. Subsequent busy frames can defer drawing while simulation and input continue. Hiding the page cancels callbacks and releases held controls. Showing it reanchors the clock. Context loss seals a recovery tick. The driver uploads a fresh full frame for that epoch, waits for completion and then offers Resume. A stale frame cannot resume play. A prior manual pause is preserved. If recovery is exhausted the player stops rendering and reports the condition.

Run `cargo test --locked -p aion-scene -p aion-web` with Node installed for the protocol, lifecycle, renderer, input and publication checks. These tests use small fixtures. The packaging command checks the actual shipped artifacts.
