# Build kinds

Use `aionios run --dev` to play with the debug label and record takes. Use [`aionios build --fresh`](Game.md) to ship the game. The entry package decides at compile time which code goes into the program.

| Package | Holds | Who depends on it |
| --- | --- | --- |
| [aion.build](../pkg/build/kind.blood) | the services `Dev`, `Kind` and `Driver`, the layers `Kind.Production` and `Driver.Off`, and [whether the program has threads](Game.md) | engine and game libraries, production entries |
| [aion.build.debug](../pkg/build-debug/debug.blood) | the only layer for `Dev`, the layer `Kind.Debug` and the [last-run store](#last-run) | dev entries, nothing else |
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
- `Kind.dev()` tells shared code whether this is a dev build. The browser uses it to decide whether to show the label and ask for GPU timings. A function that only a developer may call needs `Dev`.

A package with dev-only behaviour of its own that shared code has to reach declares a service for it, gives it a layer that does nothing, and writes the live layer with `needs { aion.build.Dev }`. The production entry provides the first and cannot provide the second. State that only a dev build keeps lives in the live layer.

There is no runtime build kind, environment variable or URL setting. `blood build --dev` is not the switch either: it selects the unoptimized compiler output, and packaged dev builds are optimized.

## Browser

A dev page of the [web player](WebPlayer.md) appends ` (debug)` to its title and shows the label at the bottom right, 8 pixels from both edges. The label is never wider than the page less 8 pixels on each side. It wraps between words, and inside a word only when the word alone is too wide, so its start stays on screen in a narrow page, and it fits itself again when the window changes. It takes no pointer input and carries `data-build="aionios-build=dev"`.

Its device line is what a browser tells: the memory from `navigator.deviceMemory` as a lower bound, and the maker and family of the graphics chip from `GPUAdapterInfo`. The model and the CPU are `unknown`, because a browser never gives them. [label.blood](../pkg/web/label.blood) asks `Kind`, and the packager provides the kind, so a production module holds none of it. The button that records a take is in [record.blood](../pkg/web/record.blood). It needs `Dev`, and only the wrapper of a dev build calls it.

## Native player

A development program with [`aion.player.studio`](Player.md#native-programs) shows the label at the bottom right of the picture: the name of the build, then the machine. `aionios` takes the name from `version` in [`aionios.json`](Game.md#the-game-in-aioniosjson). On Linux it reads for example `Debug build · 0.1.0 · X670E Taichi · ≥ 93.37 GB RAM · CPU AMD Ryzen 9 7950X 16-Core Processor · GPU AMD Radeon RX 7900 XTX (RADV NAVI31)`. The model comes from the firmware, the memory from `/proc/meminfo` as a lower bound, because the kernel leaves out what it keeps for itself, the CPU from `/proc/cpuinfo` and the GPU from the driver. On macOS it reads for example `Debug build · 0.1.0 · Mac16,5 · 36 GB RAM · CPU Apple M4 Max · GPU Apple M4 Max`. A value that the system does not tell is `unknown`.

The label is a line of [the interface](Player.md#the-interface), so it looks the same on every system. A game [without the interface](Player.md#a-game-without-the-interface) shows no label in the picture. Takes, stills and movies do not have it. The machine comes from `aion.player.screen.Watch.gear`, which only the layers of a development build answer. The label names the build alone where `gear` answers `.None`.

A window of [`aion.vulkan.Host`](Vulkan.md) draws a game's own meshes and has no such scene. It prints the label on standard error. A program with its own window on macOS can show the label with `aion.mac.Label.show(window, details)`.

## Last run

The program that `aionios` writes keeps no last run. In a program of your own, use `aion.build.debug.run.Store` to save the last run at a fixed path. Every function of it needs `Dev`, so a production build cannot reach it.

- `Store.open(app)` on macOS uses `$HOME/Library/Application Support/<app>/Dev` and creates it. `app` must be one plain folder name, for example `Marble`. Other platforms have no fixed folder, so there it fails with `Off.Platform`. `Store.at(dir)` uses any folder on every platform.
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

Call `keep` once when the interactive loop ends, even on an error. Leave the last run in place for proof, profile, capture and tape modes. At tick zero or when the recording was cut short by its limit, print the reason and leave the last run in place too. Quit delivery in [Native Metal](Metal.md) gives the loop that chance for Dock Quit, logout, SIGINT and SIGTERM. SIGKILL, a forced quit and power loss before the write still lose the run.

A page cannot write to a fixed path that an agent can read, so the browser keeps no last run. A [take](Capture.md#record-once) saved from a development page is the way to hand over a browser session.

## Wiring a game

For [a game in one library](Game.md), `aionios` writes both entry packages. If you write your own program, put the shared code in a library and make one small entry package per kind. The production entry depends on the library and on `aion.build`:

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

`Debug` is a bundle of the layers for `Dev` and `Kind`. [aion.build.title](../pkg/build-title/title.blood) and [aion.build.title.debug](../pkg/build-title-debug/title.blood) are the smallest working pair. A game for Linux adds one more entry package, [the starter](Player.md#the-starter-on-linux), which is the same for both kinds. `aion.start.Layout.of(prefix, game)` says where a packaging tool puts it and where it puts the game. The production scan reads the game's file, `layout.player`, and refuses one that lacks [the fatal path](Fatal.md#guard).

The two entries give two binaries with two names, so building or running one never rewrites the other, and a production packaging path builds the production entry by name. A library never depends on `aion.build.debug`.

On Linux, building a game needs the development files of the libraries it links: [Vulkan and Wayland](Vulkan.md) for a window and [ALSA](Audio.md#the-device) for sound. The starter needs none of them.

A game that takes the engine from its repository grants each package what it needs, as [Taking the engine by Git](Packages.md) describes.

## Check C12

The scan of the whole tree holds the source rule. It covers what the compiler cannot see, because the compiler already refuses a production entry that reaches a function which needs `aion.build.Dev`:

- A package whose name ends in `.debug` holds dev code. Only another such package may depend on one. A game that has tests may name it under `test_deps`. The finding is on the dependency's line.
- A layer for `Dev` may be written only in such a package or in a test file of a game. Everywhere else dev code is reached through the service, which is what makes the strings below present exactly when dev code is reachable.
- A game has no browser target of its own. C12 checks Blood for `.Wasm` and workflow `run` values for `wasm32` and `cdylib`.

The artifact rule reads built bytes. `aion.build.scan.artifact(path, .Production)` reports a C12 finding for each dev string the file holds: `aionios-build=dev`, ` (debug)` and `Debug build`, then the offscreen strings `aion-metal: offscreen run ends` and `the last offscreen frame is still live`. `artifact(path, .Dev)` reports each of the three dev strings the file lacks; the offscreen strings are only in dev builds that open a window, so the dev scan does not require them. Either scan of a Mach-O executable inside an `.app` bundle, in `<App>.app/Contents/MacOS/`, also reports the [fatal path](Fatal.md)'s marker `aionios-fatal 1` when the file lacks it, or when any architecture slice of a universal file lacks it, because a player that ships without it would die without a word. The scan looks for the bundle in the artifact's path resolved against the working folder, so a path typed from inside `Contents/MacOS/` counts too, in the same file name in the folder that path resolves to and in the path the file system resolves the file to, so neither a symbolic link to the executable or to one of its folders, another casing of the bundle's folders nor a link inside a bundle to a file elsewhere, reached through a linked folder, hides a player. A finding names the artifact as it was given. A Mach-O file outside a bundle and a script inside one need no marker. The production scan of a bundled executable also reports a bundle that holds `Contents/Resources/project-notes.json`, the playtest notes of an [experiments review package](Experiments.md#open-from-a-checkout), because project feedback must never reach players. `artifact(path, .Review)` is the scan of that private review package: it reports what the production scan reports, except that a bundle without the notes is the finding, so the review scan is the positive control that the notes still sit where the production scan looks. The dev scan ignores the notes. The finding's line is 1 to 3 for the dev strings, 5 and 6 for the offscreen strings, 7 for the fatal path's marker and 8 for the notes. The command line form is `aion-check build <artifact> <dev|production|review>`, which exits non-zero on any finding. A production packaging path runs the production scan on the executable or Wasm module and page it is about to ship and refuses to produce the artifact on a finding; a dev scan of the matching dev build is the positive control that the strings are still the ones the engine writes.

The marker of the fatal path is asked of all three platforms, and a lack of it is line 7 everywhere. On Linux either scan wants it in an ELF file at `libexec/<game>/player`, found in the same three ways as a bundle. The starter in `bin` needs none, because `aion.starter.run()` has no form that does not watch. In a browser the part that stays is the script, so `aion.build.scan.page(folder)` looks beside a `game.wasm` for the marker in `player.mjs` and for the Save log link in `index.html`. `aion.check.scan_built` and the web packager report what it finds.

## Verification

What a binary holds is a claim about a built file, so the packaging path checks it. The smallest pair shows both answers, one per kind:

```sh
blood build aion.build.title.main -o target/title
blood build aion.build.title.debug.main -o target/title-debug
aion-check build target/title production
aion-check build target/title-debug dev
```

On a Mac, a program built by hand like this names Blood's own oldest macOS, unless `MACOSX_DEPLOYMENT_TARGET=27.0` is set.
