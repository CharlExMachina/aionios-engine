# Make a game

A game is one Blood library. It has no `main`, no package for a system and no foreign function. `aionios` writes the program for macOS, Linux and the browser, builds it and packages it.

| Command | What you get |
| --- | --- |
| `aionios run` | The shipped game, built for this computer and started |
| `aionios run --dev` | The same with the debug label, takes and the commands of a developer |
| `aionios build` | An app on macOS, a folder and an archive on Linux |
| `aionios build --web` | A folder with a website, from any system |
| `aionios build --fresh` | The same package, compiled anew for a release to others |

`--dev` works with all of them, and `--project DIR` names another project. Words after `--` go to the game, as in `aionios run --dev -- play --scene docks`. `--fresh` works with `--web` too.

`aionios build` gives the same game from the same source, but its bytes may depend on what was built before. `aionios build --fresh` gives the same bytes from the same source on the same system, whatever was built before, so make a release to others with it.

The app needs macOS 27 or later on an Apple chip. An older Mac does not open it and says which version it needs.

A Mac builds for macOS and the browser, and a Linux computer for Linux and the browser. No system builds the desktop program of the other one, because that needs the other system's libraries. The browser build needs Clang 19 or later. Ubuntu 24.04 has 18 as `clang`, so install `clang-19` and `lld-19` there and set `BLOOD_CC=/usr/lib/llvm-19/bin/clang`.

For a desktop package, `aionios build` passes `--lto thin` to `blood build`. Neither `aionios run` nor `aionios build --web` passes that option. Blood keeps the parts of a program that did not change, so only the changed ones are built again, on all processor cores. The Blood option `--lto full` builds the whole program as one piece on one core. `aionios build` has no option to change this choice. For a full game on an M4 Max, the program took 2.4 s after one changed line with `thin` and 17.0 s with `full`. The processor time per picture was the same.

## What a game writes

Start with [a copy of Marble](#play-a-sample). You can change the game in two files without touching the engine.

1. In `pkg/marble/sample.blood`, find `frame` and set `p.world.hour` to `10.0`. Run `aionios run` to see the lawn in morning light. [World](World.md#forms) shows how to put another model beside the marble.
2. In `pkg/marble/rules.blood`, change `FASTEST` from `90` to `45`. Run again and hold the right arrow. The marble can now go only half as fast. The `map` method on `Keys` turns the key into a command. The `step` method on `Rules` moves the marble each tick.
3. Give the game a title in [`aionios.json`](#the-game-in-aioniosjson). Run `aionios build` in the game folder. Both `run` and `build` compile the program that calls your library. A `blood check` of the library alone can pass even if you left out `Bindings` or `bind.Pack`.

The program that `aionios` writes calls three public functions in `sample.blood`. These are Marble's, with its own `stock`, `control` and `demo` helpers.

```blood
pub fn options() -> aion.game.Options { aion.game.Options.new().wish(.HdrOutput, .Preferred) }

pub fn stage(mut _files: aion.scene.Files) -> Art fails { aion.scene.Error } {
    Art {
        stock: stock()
        controls: [
            control("Left", ["ArrowLeft", "KeyA"], .Left)
            control("Right", ["ArrowRight", "KeyD"], .Right)
            control("Pause", ["Space", "KeyP"], .Pause)
            control("Resume", ["Enter"], .Resume)
            control("Restart", ["KeyR"], .Restart)
        ]
    }
}

pub fn catalog() -> aion.player.Scenes<Art, Rules, Marble, i8, bool, Keys, View, aion.player.Silent<bool>> fails { aion.scene.Error } {
    try {
        let catalog: aion.core.Catalog<aion.player.Entry<Rules, Marble, i8>> = aion.core.Catalog.new("marble", "lawn")?
        let scene = aion.core.Scene.new<Rules, Marble, i8, bool>("marble", "lawn", Rules {})?
        catalog.add(aion.player.Entry.new(move scene, "Lawn", Marble { place: 0, speed: 0, push: 0 }, .Some(demo()?)))?
        aion.player.Scenes.new(move catalog)
    } catch {
        aion.core.Invalid { message } => fail aion.scene.Error { reason: message }
        problem => fail aion.scene.Error { reason: "$problem" }
    }
}
```

- `options` holds what the game asks of the player. See [Wishes and answers](#wishes-and-answers).
- `stage` takes the game's files and makes the art that outlives a scene. It may need `std.tasks.Tasks` to use every core. In the browser the same calls run one after another. Ask [`aion.build.has_threads()`](../pkg/build/threads.blood) before the calls that split work, and do it in one piece when the answer is no. The answer is fixed when the program is built, so a page does not carry the code of a thread pool, which is 35 KB of the download of a full game. Take shared state with `try_with_mutex`, because `with_mutex` can wait and brings the pool back. The art may be linear. Then `aion.player.Stage.close` gives it back, and the engine calls that when play ends.
- `catalog` lists the scenes. It names `aion.player.Silent`, so a shipped game keeps no notes. A development program calls `noted()` on the same catalog, which gives it the diary that a take needs.

Read the eight types of `Scenes` from left to right. Keep them in this order when you replace Marble's rules and art.

| Type in Marble | What you supply |
| --- | --- |
| `Art` | The [stage](Player.md#what-a-game-provides), `aion.player.Stage<Rules, Marble, View>` |
| `Rules` | [`aion.core.Game<Marble, i8, bool>`](Replay.md), [`aion.session.Controls<Marble, i8, bool>`](Session.md#what-the-game-supplies) and `aion.core.Fresh`. Its `fresh` method gives a new run its own copy of the rules. |
| `Marble` | State that carries over from tick to tick |
| `i8` | One command, here a push to the left, a push to the right or a stop |
| `bool` | One event, here a bump |
| `Keys` | [`aion.session.Mapper<aion.scene.Input, i8>`](Session.md#input) and [`aion.player.Bindings`](Player.md#keys-and-shortcuts) |
| `View` | The [presenter](Player.md#what-a-game-provides), `aion.player.Presenter<Art, Marble, bool, Keys>`, and here also [`aion.ui.Screen<Art, i8>`](Ui.md) |
| `aion.player.Silent<bool>` | The player's [diary](Player.md#production-and-development) for the event type |

The state and events need `Clone` and commands need `Copy`. All three need `std.Storable` and [`bind.Pack`](Replay.md#state-contract). For `--dev` they also need `std.Json`. For [buttons](Ui.md#what-can-stand-on-a-screen) the command also needs `Eq`.

If a build reports “no impl” in `aionios-game-dev/player.blood`, look up the type in the table above. The generated program is where the compiler first needs the trait. Fix the type in your library. For example, add `impl aion.player.Bindings for Keys {}` for the default bindings or add `bind.Pack` to the command’s `@derive`.

[Scenes and runs](Player.md#scenes-and-runs) explains the arguments to `Catalog.new`, `Scene.new` and `Entry.new`.

When you use another engine package, [add it to the manifest](Packages.md#the-two-files-of-a-game-library). The library needs no grants.

## The game in aionios.json

```json
{
  "schema": 1,
  "project": "Canopy",
  "toolchain": { "revision": "..." },
  "modules": {
    "game": {
      "appId": "canopy",
      "title": "Canopy",
      "summary": "Climb a tree before the rain",
      "identifier": "com.example.canopy",
      "menu": "ActionGame",
      "version": "0.1.0",
      "package": "canopy",
      "devPackage": "canopy.lab",
      "icon": "art/icon.png",
      "files": ["art/leaf.png", "art/sky.png"]
    }
  }
}
```

| Field | Meaning |
| --- | --- |
| `appId` | The short name. It names the program, the site and the player's saved settings. |
| `title` | The name that people see. |
| `summary` | One line about the game, shown in a Linux menu. |
| `identifier` | The name of the app for macOS. |
| `menu` | Optional. A second category for a Linux menu, such as `ActionGame`. |
| `version` | Numbers and points. |
| `package` | The library with the three functions. |
| `devPackage` | Optional. A library with the same three functions for development, for example with more scenes. |
| `icon` | A square PNG, best at 1024 × 1024. The engine makes every size that a system wants, each a picture of at most 256 colours, and writes the macOS icon file itself. That file holds 32 to 1024 pixels: macOS shows noise for a PNG in its own entries for 16 and 32 points, and shrinks the next picture well where they are absent. |
| `files` | The files that `stage` takes, each a path in the project. `stage` asks for one by its last name. Files that end in `.wav` or `.flac` are the game's [sounds](Audio.md#play-a-sound), and the player opens them. |
| `look` | Optional. What only a system that draws [looks](Look.md) needs. `shaders` lists folders of the project with the game's own shaders, and `files` lists files that `stage` takes there. |

A game that registers `modules.game` and no `modules.player` needs nothing else for `aionios scenes`, `aionios play` and [`aionios capture`](Capture.md). They use the development program that `aionios run --dev` builds.

## The standard look

A game that lists [aion.world](World.md) gets sun, shadows, sky light and glow for its models. Its shaders come with it: a build translates them when the library reaches that package, and the project names nothing. `aionios.json` needs a `look` only for the folder of [shaders of your own](World.md#a-shader-of-your-own).

## A look of the game's own

A game can bring its own shadow, glow, fur or metal as a [look](Look.md). The project names what it needs:

```json
"look": { "shaders": ["pkg/shaders"], "files": ["art/brush.webp"] }
```

A game without a look names the folders here that hold its [movers](Player.md#models-that-the-chip-moves).

`stage` takes the files of the look like any other:

```blood
let brush = files.take("brush.webp")?
let type = files.font({ font => try Type.read(font) }) ?? Type.own()
```

- The Mac app, the Linux program and the site hold the shaders and the files of the look. A page fetches them side by side with the module. Every namespace in the folders that has an entry point is translated, so a new shader file needs no list. `aionios build` refuses a look [that does not fit its shaders](Look.md#when-a-look-does-not-fit).
- `font` hands over the fonts of the system, the best first, until one can be read. It answers `.None` where the engine knows no font, as on Linux and in the browser today, and a game then uses [the engine's letters](Look.md#words-of-the-games-own). A font that could not be read is reported and does not end the start.

## Wishes and answers

A game can ask for an optional [feature](Present.md#capability-reports) with `options().wish(feature, want)`:

| Want | What happens |
| --- | --- |
| `.Off` | The player leaves the feature out, even when the system has it. |
| `.Preferred` | The player uses the feature when it can. This is what a feature without a wish gets. |
| `.Required` | The game does not start without the feature, and the player reads why. |

The player answers with a `CapabilityReport`, which `aion.player.Presenter.answered` gets as soon as the player knows it. In a native window that is before the first frame. It holds one `Capability` for each feature that the player knows or the game names:

- `selected` is the path that was chosen, such as `extended-linear-srgb` or `sdr-srgb`.
- `satisfied` says whether that path gives the feature.
- `reasons` says why, for example `The browser reports a standard dynamic range display.`

```blood
fn answered(mut p: Self, report: aion.present.CapabilityReport) {
    p.bright = report.get(.HdrOutput) is .Some(hdr) && hdr.satisfied
}
```

An answer can change while the game runs, because a window moves to another display or the player turns a setting off. The presenter then gets a new report. A required feature is only checked at the start, so a game that plays is never ended by a display. A movie has no answers.

The player decides about VSync, with F8 or the page's button. A wish for it changes nothing. F10 turns HDR off and on again in a game that wishes for it, and the game gets a new report. [`brightness`](Present.md#capability-reports) in the report holds the light of white and the brightest light while HDR is on.

These features are answered today:

| Feature | macOS | Linux | Browser |
| --- | --- | --- | --- |
| `HdrOutput` | Yes | Yes, with a [desktop and a driver](Vulkan.md#high-dynamic-range) that offer it | Yes |
| `Vsync` | Reported | Reported | Reported |
| `PresentTiming`, `PresentFences` | Not offered | Reported | Not offered |
| `FractionalScale`, `TitleBar` | Not offered | Reported | Not offered |
| `AnisotropicFiltering` | Reported | Reported | Reported |
| [`WideCasters`](World.md#shadows) | Reported | Reported | Reported |
| `FullEffects` | Reported. Not when [the player chose less](Present.md#picture-quality) | As on macOS | As on macOS, and [not on a phone](WebPlayer.md#fewer-effects-on-a-slow-chip) |
| [`SmoothEdges`](#smooth-edges) | Yes, and [the player can choose](Present.md#antialiasing) | As on macOS | As on macOS, with [one or four samples](WebPlayer.md#antialiasing) |
| `ExactPictures` | Not offered | Reported with [Mesa's driver for Radeon](Vulkan.md#looks), otherwise not offered | Not offered |
| `PackedPictures` | Reported | Reported | Not offered |
| `KeyboardLayout`, `ComposedText`, `KeyRepeat` | Not offered | Reported | Not offered |
| `ColorDescription` | Not offered | Reported while HDR is on | Not offered |

"Yes" means that `.Off` turns the feature off. "Reported" means that the player uses the feature whenever the system has it. The answer says what it found, and `.Off` changes nothing. "Not offered" means that the answer says that the player does not offer the feature, as it does for every feature outside this table. A game that requires such a feature does not start. A development program on Linux also reports `Readback` and `GpuTimestamps`, which [aionios profile](Profiling.md#games-on-the-engines-player) needs. A development page reports [`GpuTimestamps`](Profiling.md#in-the-browser) too.

The three for the keyboard are known when the window first has the keyboard, which is after the start. So a game can prefer them and read the answer, but not require them.

### Smooth edges

Without a word from the game, every pixel is drawn with four samples, and the edges of models look smooth. This is multisampling, or MSAA. A game takes another way with one line:

```blood
fn options() -> aion.game.Options { aion.game.Options.new().edges(.Msaa8) }
```

| `edges` | Samples a pixel | What it gives |
| --- | --- | --- |
| `.Off` | 1 | Steps on every edge, and the least work |
| `.Fxaa` | 1 | One pass over the finished picture finds the steps and blends along them. It also smooths what samples cannot, such as the pattern of a texture, and makes fine patterns a little softer. A line thinner than a pixel stays broken |
| `.Msaa2` | 2 | One step between the two sides of an edge |
| `.Taa` | 1 | Every picture is drawn from a place a fraction of a pixel away and joined with the ones before it. A picture that stands still comes closer to the true one than with 8 samples. What moves is a little softer than with four |
| `.Msaa4` | 4 | Three steps between them. This is what a game without a word gets |
| `.Msaa8` | 8 | Seven steps, on graphics chips that have them |

Not every graphics chip draws every number. An M4 Max has 2 and 4, and a browser has 4 alone. The player then takes the next smaller number, or the smallest one there is. The report for `SmoothEdges` names what it took, such as `msaa4`, and says why. It also takes a lighter way [when the graphics memory has no room](Present.md#antialiasing). With `.Required` the game starts only where it gets what it asked for.

What the game asks for is what `Automatic` means in [the player's own choice](Present.md#antialiasing). The player can take any other row of the table that the computer has, also in a game that asks for `.Off`. The choice counts as the answer to a `.Required` wish, so it never stops a game. A game that must not be smoothed, such as one with pixel art, says `wish(.SmoothEdges, .Off)`. Then nothing is smoothed and the player has no choice.

This changes [plain scenes](Player.md#drawing-models) and the `smooth` passes of [a look](Look.md), so also [the standard look](World.md). Stills and movies are always drawn with four samples, so they look the same on every computer.

FXAA reads the picture as the screen shows it, after the tone curve. The words of a look's overlay and [the interface](Ui.md) are drawn afterwards and stay sharp. Sprites in front of a plain scene are smoothed with it. [aion.shaders.edges](../pkg/shaders/edges.blood) follows FXAA 3.11 by Timothy Lottes of NVIDIA with the settings of its quality preset 12. That program is the reference, and the engine's shader gives the same bytes to within 1 of 255. Where two sides of a pixel are exactly alike, the reference leaves the choice to the rounding of the graphics chip. The engine's shader always chooses the same side.

The shader reads whole pixels and blends them itself, so it does the same with every driver. A driver's own filter may round what it blends. Mesa's software driver rounds down to whole steps of 255, and that is enough to miss the end of an edge.

One choice stays with the driver. The picture that FXAA reads holds whole steps of 255, and [Vulkan](https://docs.vulkan.org/spec/latest/chapters/fundamentals.html#fundamentals-fpfixedconv) lets a driver write a value between two steps as either of them. A brightness right on the border can go up on one computer and down on another, and a pixel beside it then looks a little different. An M4 Max and Mesa's software driver differ in 19 of the 3.7 million pixels of a town for this reason. Mesa's driver for AMD cards cuts a value to a half float first, because the card packs a colour into half floats before it writes 8 bits, and it lowers a value between 0.5 and 1 by up to 0.12 of a step.

On an M4 Max at 2560 × 1440, FXAA takes about 0.10 ms of a frame, and 0.11 on a bright display. Four samples cost the same there and look better: at the edges their picture is two to three times as close to the true one, which is drawn with 256 samples. So four samples are what a game gets there without a word. FXAA needs no room for samples, only one more picture of 4 bytes a pixel, or 8 on a bright display.

### TAA

[The standard look](World.md) can join its last pictures, and so can [a look of the game's own](Look.md#a-picture-with-a-past) that says how. Plain scenes cannot. Where a player or a game asks for `.Taa` and the scene has no such way, four samples are drawn, and the report says "This scene cannot join its last pictures."

Automatic stays at four samples, because they are closer to the true picture while the camera moves. [How the pictures are joined](World.md#joined-pictures) has the measurements. [What it costs](World.md#what-it-costs) has the price of every way. Stills and movies never join pictures, so they look the same wherever they start.

## What the engine writes

[aion.game.build](../pkg/game-build/commands.blood) makes a workspace in the cache. It holds the game's library, the packages of the project that the library depends on, and a small package for each program. Tests of the game, and packages that the library does not reach, stay out. So a program of your own for one system does not get in the way of the others. The project itself stays as it is.

| Part | Where it is decided |
| --- | --- |
| The Mac program | [mac.blood](../pkg/game-build/mac.blood) |
| The Linux program and its [starter](Player.md#the-starter-on-linux) | [linux.blood](../pkg/game-build/linux.blood) |
| The browser module | [web.blood](../pkg/game-build/web.blood) |
| The program that [compares the scenes with the shaders](Look.md#when-a-look-does-not-fit) | [look.blood](../pkg/game-build/look.blood) |
| The manifest with every grant | [engine.blood](../pkg/game-build/engine.blood) |

A native program starts with [the guard](Fatal.md), so a game that stops with an error tells the player why and leaves a log. Then it gives the layers of its system and calls [aion.game.native](../pkg/game-native/run.blood) for a shipped game or [aion.game.studio](../pkg/game-studio/run.blood) for a development one. It names the engine packages at the revision in the project's `package.lock`, which must be the revision that `aionios.json` pins. The [shaders](Shaders.md) are translated for the one system, so no program holds a translator.

The program that compares the scenes with the shaders is compiled and run beside the compiler of the game. The game is packed after both. No package holds this program.

The workspace is in `$XDG_CACHE_HOME/aionios/games` or `~/.cache/aionios/games`, with one folder for each project and system. It stays, so a second build compiles only what changed. Each program has its own compiler records there, so a development run and a shipped build do not undo each other's work. A file lock keeps two builds of one project apart. A build with `--fresh` compiles in a folder of its own, which starts empty and goes when the build ends. The records of the other builds stay as they are, so the next one is as fast as before.

The cache folder of a project also names the project's folder. The first build of a project removes [the cache of every project](../pkg/game-build/cache.blood) whose folder is gone, so deleted checkouts do not fill the disk. It leaves a cache that another build is using and one that names no project. A project on a disk that is not attached counts as gone, and its next build compiles everything again.

A [ledger](../pkg/game-build/ledger.blood) remembers the path, size, identity and change times of every file and folder that the last build read, and of the folder in Blood's package cache that holds the engine's shaders. So a build after that cache was cleared fetches the packages again. When all of them stand, the next command skips the copy, the locks, the shaders and the compiler, and starts the program at once. A file that changed in the same clock tick as the build is never trusted, so the command after it reads everything again. A finished build stands in the same way, as long as its art and every file of the package are as the build left them. A step whose own input is the same is skipped too. A change in one source runs the compiler but neither `blood pkg lock` nor the shader translator writes anything new.

The packages are read from the folders and not from Git. A new source file counts as soon as it is saved, as it does for `blood check`. Folders that start with a dot stay out, and so does `artifacts`.

A desktop game reads its files beside itself, and an app from its resources. `aionios run` puts links to the project's files there, so a changed picture shows at the next start.

## What a package holds

Every package is made beside its place, checked and then put there in one step. A build that fails leaves the last good one. A folder or an app that belongs to something else is refused and left alone.

- **macOS.** `artifacts/<title>.app`, signed for this computer. The checks want one executable, only libraries of the system and [no development strings](Build.md#check-c12).
- **Linux.** `artifacts/<appId>-linux-<machine>` and the same as `.tar.xz`, with the menu entry, the icon, the starter and the game. The checks want exactly two programs, the crash log in the game, only the libraries that the engine uses, no newer glibc than 2.38 and no development strings. The same files give an archive with the same bytes on every machine. The two programs stand first in it, because they share code, and `xz` presses it in blocks of 7 MiB on all cores.
- **Browser.** A site in the cache, whose path is printed. [Browser player](WebPlayer.md) says what it holds and how to serve it.

`--out DIR` writes elsewhere. A shipped game that depends on `aion.experiments` is refused.

A game with a program of its own can still package it for macOS. `aion.project.Project.at` opens the project and `Game.read` in [aion.game.pack](../pkg/game-pack/app.blood) reads its `modules.game`. `bundled` takes the finished executable, more files, texts and the notes of a review build as `Cargo`, and makes the same app with the same checks. `separate` refuses one that depends on `aion.experiments`, and `reach` lists every package that one depends on. This package brings nothing of a player or a browser into the game's lock.

## Play a sample

[Install the launcher](Tool.md#install-the-launcher), then run these commands from the engine checkout. Choose a new folder for the game.

```sh
blood run aion.game.plant.main -- marble ~/marble
cd ~/marble
export BLOOD_PKG_ALLOW_LOCAL=1
aionios run
```

[aion.game.plant](../pkg/game-plant/main.blood) copies a sample out of this repository into a game project of its own. The project takes the engine by Git from the last commit of this clone, so Blood asks for `BLOOD_PKG_ALLOW_LOCAL=1`. Set that variable again in each new shell you use for this project. In the game folder `aionios run` opens a window and `aionios build` packages the game, with `--web` for a browser. [Change the light and the rules](#what-a-game-writes) to make it your own.

| Sample | What it shows |
| --- | --- |
| `sample` | [aion.game.sample](../pkg/game-sample/sample.blood), a small game with pictures, a plain scene and a bell from a file |
| `swarm` | [aion.swarm](../pkg/swarm/sample.blood), a flock of up to 2,000,000 birds [that the graphics chip moves](Player.md#models-that-the-chip-moves) |
| `marble` | [aion.world.sample](../pkg/world-sample/sample.blood), a marble in the grass with [the standard look](World.md), which rolls louder and higher the faster it goes |
