# Build kinds

[aion-build](../crates/aion-build/src/lib.rs) separates dev builds from production builds at compile time. A dev build is the one a developer plays: it is labelled and keeps diagnostics such as the last run. A production build is what anyone else gets, and dev-only code is not in it at all, not merely switched off.

## The Dev token

The crate's `dev` Cargo feature is the only switch. With it, `aion_build::Dev` is a zero-sized token and `aion_build::dev()` returns `Some(Dev)`. Without it, `Dev` is an empty enum, so no value of it can exist, and `dev()` returns `None`. Every dev-only API in the engine takes a `Dev` by value, so code that has not obtained one cannot call it, and in a production build nothing can obtain one:

```rust
let title = aion_build::dev().map_or_else(|| base.to_string(), |dev| aion_build::title(dev, base));
```

In a production build the closure that calls `title` is statically dead. The crate also gives the dev-only functions a production body of `match dev {}`, so their strings exist only under the feature. There is no runtime build kind, environment variable or URL setting. `debug_assertions` is not the switch either: packaged builds are release builds, and a release build can be a dev build.

- `title(dev, base)` is `base` followed by ` (debug)`, for the window or document title.
- `label(dev, details)` is `Debug build · ` followed by `details`, for the corner label. The engine supplies the details, for example the device line.
- `dev()` keeps the string `aionios-build=dev` in every artifact that calls it, so a dev build can be recognised even when it shows no title or label.
- `Slot<T>` keeps a dev-only value in a struct that exists in both kinds. `Slot::default()` is empty, `put(dev, value)` takes the token, and `get()` gives the value back, or `None`. In a production build a `Slot` is zero-sized and has no drop code, so a struct with a `Slot<T>` field holds no trace of `T`.

The engine's dev-only APIs that take the token are `aion_metal::device::describe`, `Window::show_label`, `Window::label` ([Native Metal](Metal.md#debug-label)), `Window::offscreen` and `display::offscreen` ([offscreen windows](Metal.md#offscreen), which `Window::open` selects only with a token) and the [last-run store](#last-run).

## Browser

`web/dev.mjs` (package metadata `web-dev`) is the browser half, for dev pages only. `probe({navigator, gl})` returns the device record the page can know, with a reason for each part a browser withholds: the model and the CPU are never exposed, the memory is `navigator.deviceMemory` as a lower bound when the browser has it, and the GPU is the `WEBGL_debug_renderer_info` renderer of the WebGL context the page passes. `line(device)` gives the same text as `Device::line`. `mount({document, device})` appends ` (debug)` to `document.title` and adds one fixed element at the bottom right, 8 pixels from both edges, with `Debug build · ` and the line. Like the native label it is never wider than the viewport less 8 pixels on each side and wraps between words, so the start of the text stays on screen in a narrow page. It takes no pointer input and carries `aionios-build=dev`. A production page never imports the module, so its strings stay out; the page builder's production scan proves it. `tests/web.test.mjs` runs under Node through `tests/web.rs`.

## Last run

`aion_build::run::Store` keeps the run a developer just played, so an agent can read it later from a fixed path. It exists on every target except `wasm32`, and only a `Dev` opens one, so a production build cannot reach it.

- `Store::open(dev, app)` on macOS uses `$HOME/Library/Application Support/<app>/Dev` and creates it. `app` must be one plain folder name, for example `Whisker Crackers`. `Store::at(dev, dir)` uses any folder.
- `keep(replay)` makes `replay` the new `last-run.aion` in that folder and the old one, if any, `previous-run.aion`. Nothing older is kept. The replay is self-describing, so no metadata file sits next to it.
- Failures are values, never panics: `Off` says why there is no store (`NoHome`, `App`, `Create`) and `KeepError` why a run was not kept. Each displays a reason the host prints.

`keep` writes in this order and never removes `last-run.aion` first:

1. Refuse an empty replay (`KeepError::Empty`) and write nothing.
2. Create a fresh hidden `.last-run.<pid>.<n>.part` in the same folder, write the replay and `sync_all` it (`Write`).
3. Open the folder and take an exclusive advisory lock on it with `File::lock` (`Lock`). Keeps from other threads and from other processes, such as two instances of the game quitting together, wait here, so each rotates and publishes in turn and the two newest runs survive. The lock goes when `keep` returns.
4. If `last-run.aion` exists, hard-link it to a hidden `.previous-run.<pid>.<n>.part`, rename that over `previous-run.aion` and remove the hidden name if it is still there (`Rotate`). It is still there when `previous-run.aion` already was the same file as `last-run.aion`, after a failure at step 5, because a rename between two names for one file does nothing.
5. Rename the new file over `last-run.aion` (`Publish`).
6. Sync the folder, so the renames survive a power loss (`Unsynced`).

Every rename is in one folder, so `last-run.aion` is at every instant either the complete old run or the complete new one. A failure at steps 1 to 5 removes the new file and leaves `last-run.aion` byte for byte as it was. Only `Unsynced` comes after the new run is in place, and its reason says so. On a failure at step 5, `previous-run.aion` already holds the same bytes as `last-run.aion`. The lock is advisory: it orders keeps, not other programs that write into the folder.

The game decides what the run is and when to keep it. It calls `keep` once, when the interactive loop ends for any reason, including an error or a panic, and never in proof, profile, capture or tape modes. At tick zero, or when the recording was truncated past its limit, it does not call `keep`, so the last run stays, and prints the reason. Quit delivery in [Native Metal](Metal.md) gives the loop that chance for Dock Quit, logout, SIGINT and SIGTERM. SIGKILL, a forced quit and power loss before the write still lose the run.

A page cannot write to a fixed path that an agent can read, so the browser keeps no last run. `web/dev.mjs` exports `lastRun`, a capability record for `last_run` whose selected path is `manual_export`, the game's own replay download, and which is not satisfied, with that reason.

## Wiring a game

The game's player crate declares `dev = ["aion-build/dev"]` and puts `dev` in its default features, so local builds are dev builds. Every production packaging path builds that crate without default features and names the features it wants. Library crates take a `Dev` as a value and declare no feature of their own. Their tests that need a token get it from a dev-dependency on `aion-build` with `features = ["dev"]`. Cargo unifies a dev-dependency's features only when it builds tests, examples or benchmarks, never into a plain build of the binary, so this does not make the packaged player a dev build. A game's tests open their windows [offscreen](Metal.md#offscreen) only when the binaries they start are dev builds, so the player crate declares one more line, whatever its features:

```toml
[dev-dependencies]
aion-build = { git = "https://github.com/CharlExMachina/aionios-engine.git", rev = "<engine revision>", features = ["dev"] }
```

With resolver 2 or 3 this makes every binary that `cargo test` builds a dev build, with or without `--no-default-features` and in `--release`, while `cargo build`, `cargo run` and `cargo build --release` stay production builds. After `cargo test`, `target/<profile>/<name>` is the dev build until the next plain build, and a person who launches it gets a real window, because only a Cargo test selects offscreen. A packaging path that took that file would ship a dev build, and its production scan refuses it. C9 counts a dev-dependency on `aion-build` with the `dev` feature as used, because the dependency is what turns the switch on, even when no source names `aion_build`.

## Check C12

`cargo test --locked` runs the source rule in both repositories:

- `feature = "dev"` may appear in a `cfg`, `cfg_attr` or `cfg!` predicate, whichever of `()`, `[]` or `{}` delimits the macro, only inside `crates/aion-build` of the engine. Everywhere else dev code is reached through the token, which is what makes the strings below present exactly when dev code is reachable.
- A manifest feature named `dev` must enable `aion-build/dev`.

The artifact rule reads built bytes. `aion_check::scan_build(artifact, Build::Production)` reports a C12 finding for each dev string the file holds: `aionios-build=dev`, ` (debug)` and `Debug build`, then the offscreen strings `CARGO_BIN_EXE_` and `aion-metal: offscreen run ends`. `scan_build(artifact, Build::Dev)` reports each of the three dev strings the file lacks; the offscreen strings are only in dev builds that open a window, so the dev scan does not require them. The finding's line is the string's position in that list, 1 to 5. The command line form is `aion-check build <artifact> <dev|production>`, which exits non-zero on any finding. A production packaging path runs the production scan on the executable or Wasm module and page it is about to ship and refuses to produce the artifact on a finding; a dev scan of the matching dev build is the positive control that the strings are still the ones the engine writes.

## Verification

```sh
rustup target add wasm32-unknown-unknown
cargo test --locked
cargo test --locked -p aion-build --features dev
```

`aion-build` is a default workspace member, so plain `cargo test --locked` at the root runs its production tests, including the strip proof below. That proof builds for `wasm32-unknown-unknown`, so the root test run needs that Rust target, and `tests/web.rs` needs Node. The second command runs the crate's tests as a dev build, which the root run never does. The `linux` job in `.github/workflows/checks.yml` runs the root test run, so the strip proof, and then both `aion-build` test runs and `cargo check --locked -p aion-build --tests --features dev --target wasm32-unknown-unknown`.

`tests/strip.rs` builds `examples/title.rs` four times with `--release`: for the host and for `wasm32-unknown-unknown`, each with and without `dev`, in separate target directories. Each dev artifact must hold every dev string and each production artifact none. A `dev()` that leaks `aionios-build=dev` into production, or a dev build that drops it, fails the test. It needs the `wasm32-unknown-unknown` Rust target. `tests/kind.rs` checks the token, title, label and `Slot` in whichever kind it is built as. `tests/run.rs` runs with `dev` on every target but `wasm32`. In any folder it checks that two keeps give `last-run.aion` and `previous-run.aion` and a third rotates them, that a folder where `previous-run.aion` is taken (after writing) leaves `last-run.aion` byte-identical, that a keep after a failed publish leaves no hidden older run, that two threads keeping at once leave the two newest runs, in either order, for 50 rounds, that an empty replay writes nothing, and that a folder that cannot be made turns the store off. On Unix it also checks that a read-only folder (before writing) and a file-size limit that stops the write (`ulimit -f` in a child, with SIGXFSZ ignored) leave both files byte-identical with no stray files. On macOS it re-runs itself with `HOME` set to a fresh folder and then without `HOME` to check `Store::open` and that bad app names turn the store off. `tests/web.rs` runs the browser module's Node suite and needs Node. `crates/aion-check/tests/plants.rs` plants each C12 source finding and its controls and scans artifacts made of known bytes.
