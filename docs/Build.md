# Build kinds

A dev build is the one a developer plays: it is labelled and keeps diagnostics such as the last run. A production build is what anyone else gets, and dev-only code is not in it at all, not merely switched off. The entry package decides which one a binary is, at compile time.

| Package | Holds | Who depends on it |
| --- | --- | --- |
| [aion.build](../pkg/build/kind.blood) | the services `Dev` and `Kind`, and the layer `Kind.Production` | engine and game libraries, production entries |
| [aion.build.debug](../pkg/build-debug/debug.blood) | the only layer for `Dev`, the layer `Kind.Debug` and the [last-run store](#last-run) | dev entries and tests, nothing else |
| [aion.build.scan](../pkg/build-scan/scan.blood) | the [artifact scan](#check-c12) | `aion-check` and the packaging tools |

## The Dev token

`aion.build.Dev` is a service, and a function that exists only for developers names it: `needs { aion.build.Dev }`. The compiler follows that need through every caller up to an entry, and the entry has to provide a layer for it. `aion.build` has none. The one layer lives in `aion.build.debug`, so an entry that does not depend on that package cannot reach dev-only code: `blood check` refuses it with `service_wiring` and names the call. A production entry that compiles therefore reaches no dev-only function, and Blood emits only what an entry reaches, so neither the code nor its strings are in the file, in release and in `--dev` builds alike.

Each dev-only function calls `aion.build.Dev.only()` first. The call keeps the string `aionios-build=dev` in the binary, so a file that holds any dev-only code can be recognised even when it shows no title or label.

Code that both kinds share asks `aion.build.Kind`:

```blood
let title = aion.build.Kind.title(base)
if aion.build.Kind.label(details) is .Some(text) { overlay.show(text) }
```

- `Kind.title(base)` is `base` in production and `base` followed by ` (debug)` in a dev build, for the window or document title.
- `Kind.label(details)` is `.None` in production and `Debug build · ` followed by `details` in a dev build, for the corner label. The engine supplies the details, for example the device line.
- `Kind.dev()` says which kind runs, for a report that names it. It gates no dev-only code: that code needs `Dev`.

A package with dev-only behaviour of its own that shared code has to reach declares a service for it, gives it a layer that does nothing, and writes the live layer with `needs { aion.build.Dev }`. The production entry provides the first and cannot provide the second. State that only a dev build keeps lives in the live layer.

There is no runtime build kind, environment variable or URL setting. `blood build --dev` is not the switch either: it selects the unoptimized compiler output, and packaged dev builds are optimized.

## Browser

`web/dev.mjs` (package metadata `web-dev`) is the browser half, for dev pages only. `probe({navigator, gl})` returns the device record the page can know, with a reason for each part a browser withholds: the model and the CPU are never exposed, the memory is `navigator.deviceMemory` as a lower bound when the browser has it, and the GPU is the `WEBGL_debug_renderer_info` renderer of the WebGL context the page passes. `line(device)` gives the same text as `Device::line`. `mount({document, device})` appends ` (debug)` to `document.title` and adds one fixed element at the bottom right, 8 pixels from both edges, with `Debug build · ` and the line. Like the native label it is never wider than the viewport less 8 pixels on each side and wraps between words, so the start of the text stays on screen in a narrow page. It takes no pointer input and carries `aionios-build=dev`. A production page never imports the module, so its strings stay out; the page builder's production scan proves it. `tests/web.test.mjs` runs under Node through `tests/web.rs`.

## Last run

`aion.build.debug.run.Store` keeps the run a developer just played, so an agent can read it later from a fixed path. Every function of it needs `Dev`, so a production build cannot reach it.

- `Store.open(app)` on macOS uses `$HOME/Library/Application Support/<app>/Dev` and creates it. `app` must be one plain folder name, for example `Whisker Crackers`. Other platforms have no fixed folder, so there it fails with `Off.Platform`. `Store.at(dir)` uses any folder on every platform.
- `keep(replay)` makes `replay` the new `last-run.aion` in that folder and the old one, if any, `previous-run.aion`. Nothing older is kept. The replay is self-describing, so no metadata file sits next to it.
- Failures are values, never traps: `Off` says why there is no store (`Platform`, `NoHome`, `App`, `Create`) and `KeepError` why a run was not kept. Each displays a reason the host prints.

`keep` writes in this order and never removes `last-run.aion` first:

1. Refuse an empty replay (`KeepError.Empty`) and write nothing.
2. Create a fresh hidden `.last-run.<pid>.<n>.part` in the same folder, write the replay and sync it to stable storage (`Write`).
3. Open the folder and take an exclusive advisory lock on it (`Lock`). Keeps from other threads and from other processes, such as two instances of the game quitting together, wait here, so each rotates and publishes in turn and the two newest runs survive. The lock goes when `keep` returns.
4. If `last-run.aion` exists, hard-link it to a hidden `.previous-run.<pid>.<n>.part`, rename that over `previous-run.aion` and remove the hidden name if it is still there (`Rotate`). It is still there when `previous-run.aion` already was the same file as `last-run.aion`, after a failure at step 5, because a rename between two names for one file does nothing.
5. Rename the new file over `last-run.aion` (`Publish`).
6. Sync the folder, so the renames survive a power loss (`Unsynced`).

Every rename is in one folder, so `last-run.aion` is at every instant either the complete old run or the complete new one. A failure at steps 1 to 5 removes the new file and leaves `last-run.aion` byte for byte as it was. Only `Unsynced` comes after the new run is in place, and its reason says so. On a failure at step 5, `previous-run.aion` already holds the same bytes as `last-run.aion`. The lock is advisory: it orders keeps, not other programs that write into the folder.

The game decides what the run is and when to keep it. It calls `keep` once, when the interactive loop ends for any reason, including an error or a panic, and never in proof, profile, capture or tape modes. At tick zero, or when the recording was truncated past its limit, it does not call `keep`, so the last run stays, and prints the reason. Quit delivery in [Native Metal](Metal.md) gives the loop that chance for Dock Quit, logout, SIGINT and SIGTERM. SIGKILL, a forced quit and power loss before the write still lose the run.

A page cannot write to a fixed path that an agent can read, so the browser keeps no last run. `web/dev.mjs` exports `lastRun`, a capability record for `last_run` whose selected path is `manual_export`, the game's own replay download, and which is not satisfied, with that reason.

## Wiring a game

A game has one library package with everything both kinds share and one small entry package per kind. The production entry depends on the library and on `aion.build`:

```blood
pub fn main() needs { std.sys.Stdio } fails { std.sys.IoError } {
    provide { aion.build.Kind.Production } { game.run()? }
}
```

The dev entry depends on `aion.build.debug` as well, which is the whole difference:

```blood
pub fn main() needs { std.sys.Stdio } fails { std.sys.IoError } {
    provide { aion.build.debug.Debug } { game.run()? }
}
```

`Debug` is a bundle of the layers for `Dev` and `Kind`. [aion.build.title](../pkg/build-title/title.blood) and [aion.build.title.debug](../pkg/build-title-debug/title.blood) are the smallest working pair. The two entries give two binaries with two names, so building or testing one never rewrites the other, and a production packaging path builds the production entry by name. A library never depends on `aion.build.debug`. Its tests that need `Dev` list the package under `test_deps`.

## Check C12

`cargo test --locked` runs the source rule in both repositories:

- `feature = "dev"` may appear in a `cfg`, `cfg_attr` or `cfg!` predicate, whichever of `()`, `[]` or `{}` delimits the macro, only inside `crates/aion-build` of the engine. Everywhere else dev code is reached through the token, which is what makes the strings below present exactly when dev code is reachable.
- A manifest feature named `dev` must enable `aion-build/dev`.
- In a game, every workspace root resolves features with resolver 2 or later: its `[workspace]` or `[package]` sets `resolver` to 2 or more, or, without that line, it is a root package of edition 2021 or later. A virtual workspace without the line and a root package of edition 2015 or 2018 fall back to resolver 1. The finding is on the `resolver` line, or on the workspace table when there is none.

The artifact rule reads built bytes. `aion.build.scan.artifact(path, .Production)` reports a C12 finding for each dev string the file holds: `aionios-build=dev`, ` (debug)` and `Debug build`, then the offscreen strings `aion-metal: offscreen run ends` and `the last offscreen frame is still live`. `artifact(path, .Dev)` reports each of the three dev strings the file lacks; the offscreen strings are only in dev builds that open a window, so the dev scan does not require them. Either scan of a Mach-O executable inside an `.app` bundle, in `<App>.app/Contents/MacOS/`, also reports the [fatal path](Fatal.md)'s marker `aionios-fatal 1` when the file lacks it, or when any architecture slice of a universal file lacks it, because a player that ships without it would die without a word. The scan looks for the bundle in the artifact's path resolved against the working folder, so a path typed from inside `Contents/MacOS/` counts too, in the same file name in the folder that path resolves to and in the path the file system resolves the file to, so neither a symbolic link to the executable or to one of its folders, another casing of the bundle's folders nor a link inside a bundle to a file elsewhere, reached through a linked folder, hides a player. A finding names the artifact as it was given. A Mach-O file outside a bundle and a script inside one need no marker. The production scan of a bundled executable also reports a bundle that holds `Contents/Resources/project-notes.json`, the playtest notes of an [experiments review package](Experiments.md#open-from-a-checkout), because project feedback must never reach players. `artifact(path, .Review)` is the scan of that private review package: it reports what the production scan reports, except that a bundle without the notes is the finding, so the review scan is the positive control that the notes still sit where the production scan looks. The dev scan ignores the notes. The finding's line is 1 to 3 for the dev strings, 5 and 6 for the offscreen strings, 7 for the fatal path's marker and 8 for the notes. The command line form is `aion-check build <artifact> <dev|production|review>`, which exits non-zero on any finding. A production packaging path runs the production scan on the executable or Wasm module and page it is about to ship and refuses to produce the artifact on a finding; a dev scan of the matching dev build is the positive control that the strings are still the ones the engine writes.

## Verification

```sh
blood test pkg/build pkg/build-debug pkg/build-scan
```

The tests cover both kinds of title and label, the store and the scan. The store's tests keep real files: two keeps give `last-run.aion` and `previous-run.aion` and a third rotates them, an empty replay writes nothing, a read-only folder is reported, and two tasks that keep at once leave the two newest runs, in either order, for 50 rounds. A layer over the file system then fails each step of a keep in turn, including a write that stops halfway, and the test checks that `last-run.aion` is byte for byte what it was and that no hidden file is left.

What a binary holds is a claim about a built file, so the packaging path checks it. The smallest pair shows both answers, with `--dev`, without it and with `--target wasm32`:

```sh
blood build aion.build.title.main -o target/title
blood build aion.build.title.debug.main -o target/title-debug
aion-check build target/title production
aion-check build target/title-debug dev
```
