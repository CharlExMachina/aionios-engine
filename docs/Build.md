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

A player crate can declare `dev = ["aion-build/dev"]`, so a build with that feature, such as `cargo run --features dev`, is a dev build to play. If `dev` is among its default features, every plain local build is a dev build too, and every production packaging path builds the crate without default features and names the features it wants. Library crates take a `Dev` as a value and declare no feature of their own. Their tests that need a token get it from a dev-dependency on `aion-build` with `features = ["dev"]`.

With resolver 2 or 3, Cargo turns a dev-dependency's features on for the whole build whenever that build includes a test, example or benchmark target. `cargo test`, with or without `--no-default-features` and in `--release`, and `cargo build --tests` make each binary they write a dev build: the binaries of every package that has integration tests or benchmarks. `cargo build --all-targets` writes every binary as a dev build, and `cargo build --examples` writes the examples in `target/<profile>/examples` as dev builds. A build without such targets, such as `cargo build`, `cargo run` or `cargo build --release`, leaves those features off, so it is a dev build only through a feature it enables itself. Under resolver 1 Cargo turns them on in every build, so a plain `cargo build --release` would be a dev build, and [C12](#check-c12) fails a game workspace that falls back to it.

The binaries a game's tests start open their windows [offscreen](Metal.md#offscreen) only when they are dev builds, and a test run must not rewrite the player binary as one, so they are separate binaries with names of their own. A proof package, for example one whose binary is `whisker-rooftops-proof` and whose `main` calls the game's entry point, holds the tests that start its binaries, and it is the only package that declares:

```toml
[dev-dependencies]
aion-build = { git = "https://github.com/CharlExMachina/aionios-engine.git", rev = "<engine revision>", features = ["dev"] }
```

The player package keeps no integration test or benchmark, because Cargo builds a package's binaries for those, and a `cargo test` of the workspace would build them with the proof package's features. After `cargo test --workspace`, in debug or release, `target/<profile>/<player>` is then still a production build and only `<bin>-proof` is a dev build, and a plain `cargo build` builds both as production builds unless the player crate enables `dev` by default. `cargo build --all-targets` still rewrites the player as a dev build, so a packaging path builds the player with its own `cargo build --release` right before it takes the file. A person who launches `<bin>-proof`, or any binary that a build with test targets wrote, gets a real window of a dev build, because only a Cargo test selects offscreen. C9 counts a dev-dependency on `aion-build` with the `dev` feature as used, because the dependency is what turns the switch on, even when no source names `aion_build`.

## Check C12

`cargo test --locked` runs the source rule in both repositories:

- `feature = "dev"` may appear in a `cfg`, `cfg_attr` or `cfg!` predicate, whichever of `()`, `[]` or `{}` delimits the macro, only inside `crates/aion-build` of the engine. Everywhere else dev code is reached through the token, which is what makes the strings below present exactly when dev code is reachable.
- A manifest feature named `dev` must enable `aion-build/dev`.
- In a game, every workspace root resolves features with resolver 2 or later: its `[workspace]` or `[package]` sets `resolver` to 2 or more, or, without that line, it is a root package of edition 2021 or later. A virtual workspace without the line and a root package of edition 2015 or 2018 fall back to resolver 1. The finding is on the `resolver` line, or on the workspace table when there is none.

The artifact rule reads built bytes. `aion_check::scan_build(artifact, Build::Production)` reports a C12 finding for each dev string the file holds: `aionios-build=dev`, ` (debug)` and `Debug build`, then the offscreen strings `CARGO_BIN_EXE_`, `aion-metal: offscreen run ends` and `the last offscreen frame is still live`. `scan_build(artifact, Build::Dev)` reports each of the three dev strings the file lacks; the offscreen strings are only in dev builds that open a window, so the dev scan does not require them. Either scan of a Mach-O executable inside an `.app` bundle, in `<App>.app/Contents/MacOS/`, also reports the [fatal path](Fatal.md)'s marker `aionios-fatal 1` when the file lacks it, or when any architecture slice of a universal file lacks it, because a player that ships without it would die without a word. The scan looks for the bundle in the artifact's path resolved against the working folder, so a path typed from inside `Contents/MacOS/` counts too, in the same file name in the folder that path resolves to and in the path the file system resolves the file to, so neither a symbolic link to the executable or to one of its folders, another casing of the bundle's folders nor a link inside a bundle to a file elsewhere, reached through a linked folder, hides a player. A finding names the artifact as it was given. A Mach-O file outside a bundle and a script inside one need no marker. The production scan of a bundled executable also reports a bundle that holds `Contents/Resources/project-notes.json`, the playtest notes of an [experiments review package](Experiments.md#open-from-a-checkout), because project feedback must never reach players. `scan_build(artifact, Build::Review)` is the scan of that private review package: it reports what the production scan reports, except that a bundle without the notes is the finding, so the review scan is the positive control that the notes still sit where the production scan looks. The dev scan ignores the notes. The finding's line is the string's position in that list, 1 to 7, and 8 for the notes. The command line form is `aion-check build <artifact> <dev|production|review>`, which exits non-zero on any finding. A production packaging path runs the production scan on the executable or Wasm module and page it is about to ship and refuses to produce the artifact on a finding; a dev scan of the matching dev build is the positive control that the strings are still the ones the engine writes.

## Verification

```sh
rustup target add wasm32-unknown-unknown
cargo test --locked
cargo test --locked -p aion-build --features dev
```

`aion-build` is a default workspace member, so plain `cargo test --locked` at the root runs its production tests, including the strip proof below. That proof builds for `wasm32-unknown-unknown`, so the root test run needs that Rust target, and `tests/web.rs` needs Node. The second command runs the crate's tests as a dev build, which the root run never does. The `linux` job in `.github/workflows/checks.yml` runs the root test run, so the strip proof, and then both `aion-build` test runs and `cargo check --locked -p aion-build --tests --features dev --target wasm32-unknown-unknown`.

`tests/strip.rs` builds `examples/title.rs` four times with `--release`: for the host and for `wasm32-unknown-unknown`, each with and without `dev`, in separate target directories. Each dev artifact must hold every dev string and each production artifact none. A `dev()` that leaks `aionios-build=dev` into production, or a dev build that drops it, fails the test. It needs the `wasm32-unknown-unknown` Rust target. `tests/kind.rs` checks the token, title, label and `Slot` in whichever kind it is built as. `tests/run.rs` runs with `dev` on every target but `wasm32`. In any folder it checks that two keeps give `last-run.aion` and `previous-run.aion` and a third rotates them, that a folder where `previous-run.aion` is taken (after writing) leaves `last-run.aion` byte-identical, that a keep after a failed publish leaves no hidden older run, that two threads keeping at once leave the two newest runs, in either order, for 50 rounds, that an empty replay writes nothing, and that a folder that cannot be made turns the store off. On Unix it also checks that a read-only folder (before writing) and a file-size limit that stops the write (`ulimit -f` in a child, with SIGXFSZ ignored) leave both files byte-identical with no stray files. On macOS it re-runs itself with `HOME` set to a fresh folder and then without `HOME` to check `Store::open` and that bad app names turn the store off. `tests/web.rs` runs the browser module's Node suite and needs Node. `crates/aion-check/tests/plants.rs` plants each C12 source finding and its controls and scans artifacts made of known bytes.
