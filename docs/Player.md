# Player

[aion.player](../pkg/player/player.blood) runs any game as a live session, a scripted demo or a sealed replay, and shows it through [aion.scene](../pkg/scene/scene.blood). It holds no platform code. The browser page and the native windows drive the same calls.

## What a game provides

[Make a game](Game.md#what-a-game-writes) lists the types in a scene. Here `Art` is the stage, `View` the presenter, `Keys` the mapper and `Move` a command.

| Trait | Required methods |
| --- | --- |
| `aion.player.Stage<Rules, State, View>` | `title` names the scene. `controls` lists its [keys](#keys-and-shortcuts). `assets` hands its art to `show`. `appearance` supplies the extra bytes described below. `stage(scene, state)` makes a presenter for a run. `close` gives up the stage when play ends. |
| `aion.player.Presenter<Art, State, Event, Keys>` | `bindings` makes the input mapper. `committed` gets the tick, state and events after each step. `describe` gives each event a tick, name and optional target. `frame` draws the picture. |
| [`aion.session.Mapper<aion.scene.Input, Move>`](Session.md#input) | `map` turns input into commands. `clear` forgets held controls. |
| [`aion.player.Bindings`](#keys-and-shortcuts) | All three methods have defaults. Implement this trait on the mapper. |

With [the interface](#the-interface), the presenter can also implement `aion.ui.Screen<Art, Move>` to draw over the picture.

The assets of a stage are a plain scene, carry [the standard look](World.md) with light and shadows, or the game's own [look](Look.md).

A stage may be linear, so it can own files and GPU objects. The player only borrows it, and the caller gets it back when play ends. A restart keeps the stage. A presenter type names one stage type.

`Stage.assets` must show the same art for a scene each time. A finished game never hashes it. [The development player](#production-and-development) does so once when a scene opens, and a restart or a take uses that digest again. A take of a demo or of a command file needs no window, so its art is hashed on another core while the run plays. A restart also keeps the art that the window or the page has already loaded.

`Stage.appearance` adds bytes to the digest of the art. Include anything else that changes how the scene looks, such as the contents of a [poured stream](Look.md#pouring-a-large-stream). The same art must give the same bytes. If the art changes you can still verify a [take](Capture.md). Use `--restyle` to render it with the new art.

`Stage.free_memory()` runs once, after the first picture is on the screen. A stage lets go there of what it needs only for `assets`, such as shapes and picture files. Its default keeps everything. When a window needs the art again, for another scene, for other [edges](Game.md#smooth-edges) or after a lost graphics card, it asks the stage as before. A stage that has let go does not call `show`, so the player makes a second stage the way it made the first, shows its art and closes it. The first stage stays the one that the game draws with. The [development player](#production-and-development) and the browser never call `free_memory`.

Three optional presenter methods tell the player about a run. `opened` can give an event to put before the events of the first advance. Return `true` from `cut` when a movie should hold the last picture until this tick, as for a change of camera. `outcome` gives `.Some(true)` for a win and `.Some(false)` for a loss. By default there is no opening event, no cut and no verdict.

`Presenter.answered(report)` says which [optional features](Game.md#wishes-and-answers) the game got. It has a default that does nothing.

`Presenter.settle(stage)` runs once at the end of every command, step or replay step, after all its ticks are committed and before the player asks for `cut`, `outcome` or a frame. Put work there that depends on the stage and is only worth doing for the last tick. `describe` runs earlier, once for each event.

## Drawing models

A presenter writes each picture into an [`aion.scene.Frame`](../pkg/scene/frame.blood). Models come in three forms, and a picture can use all of them.

Many models of one mesh are a crowd. Ask the frame for room and write one `Place` for each model:

```blood
let birds = frame.draw_many(BIRD, 100_000)
for i in 0..birds.len() {
    birds[i] = aion.scene.Place.new(at[i], turn[i], size[i], tint[i])
}
```

`BIRD` is the position of the mesh in `Assets.meshes`. `at` is the place in the scene, `turn` a unit quaternion as `[x, y, z, w]`, `size` the scale and `tint` a color that multiplies the color of each vertex. Every model has its own four values in every picture. Write all of the places: the room still holds what an earlier picture left there. Models off the screen need no place, so a game may ask for less than it has.

Give the mesh of a large crowd a `texture` only when it shows one. The tint of each vertex colors a mesh without one. The pixels of such a crowd read no picture, and its corners hand them only a color and a direction.

A crowd of 20,000 and more fills faster when several cores share it. Name it in `frame`, and give the presenter the method `place`, which fills any part of it:

```blood
fn frame(mut p: Self, stage: Art, view: aion.scene.Viewport, mut out: aion.scene.Frame) {
    out.share_many(BIRD, p.at.len())
}
fn place(p: Self, crowd: u64, first: u64, mut places: [aion.scene.Place]) {
    for i in 0..places.len() {
        let bird = first + i
        places[i] = aion.scene.Place.new(p.at[bird], p.turn[bird], p.size[bird], p.tint[bird])
    }
}
```

`crowd` counts the crowds of the picture from 0, in the order in which `frame` named them, and `first` is the model that `places[0]` belongs to. After `frame`, a native player splits each shared crowd into parts of `aion.player.native.SHARE` places and calls `place` for all of them on the cores of the machine. A browser and a movie call it once for the whole crowd. `place` only reads the presenter, and each part has places of its own, so the picture is the same however many cores there are.

A model that needs any matrix, joints or vertices that change is named by itself. Push its joints and patches, then name the model:

```blood
for joint in pose { frame.joints.push(joint) }
frame.draw_model(instance, FOX, transform)
```

`transform` is any matrix. `instance` tells apart two models of the same mesh, and stays the same from picture to picture. Where two models have a surface at the same depth, the one named first is seen.

Name the models that follow a rule of time by [a function that the graphics chip runs](#models-that-the-chip-moves).

| | `draw_many` | `draw_model` | `move_many` |
| --- | --- | --- | --- |
| Draw calls | One for the crowd | On Linux and macOS one for each run of models that name the same mesh one after another. In a browser one for each model | One for all |
| Memory a model | 32 bytes | 104 bytes, and its joints | None |
| Work of the processor a model | Its place | Its matrix | None |
| Scale | The same on every axis | Any matrix | The same on every axis |
| Joints and changing vertices | No, and a mesh with joints is refused | Yes | No, and a mesh with joints is refused |

Models in all three forms hide one another by depth, and share the light and the texture of the scene. A movie moves each model of a crowd between two ticks, as it does a single one, when both ticks have the same crowds of the same size.

[aion.swarm](../pkg/swarm/sample.blood) is a whole game with one crowd, and [one function](../pkg/swarm/shaders/flock.blood) moves its birds. It flies from 2,500 to 2,000,000 birds, and the arrow keys change how many. [Game](Game.md#play-a-sample) says how to build it.

### Models that the chip moves

Rain, snow, grass, sparks and flocks move by a rule: the place of each one follows from its number, the time and a few numbers more. Write that rule as one function in Blood, and the graphics chip works out every place while it draws. The processor only names the mesh, the count and the numbers.

```blood
namespace yard.shaders

const LEVEL: [f32; 4] = [0.0, 0.0, 0.0, 1.0]

pub fn fall_place(flake: u32, time: f32, wind: f32) -> aion.shaders.scene.Place {
    let drop = (aion.shaders.place.chance(flake * 3) + time * 0.12).fract()
    let x = aion.shaders.place.chance(flake * 3 + 1) * 34.0 - 17.0 + wind * drop
    let z = aion.shaders.place.chance(flake * 3 + 2) * 6.0 - 3.0
    aion.shaders.place.stand(shade.vec3(x, 9.6 - 19.2 * drop, z), shade.unpack4(LEVEL), 0.05, shade.vec3(1.0, 1.0, 1.0))
}
```

1. The name ends in `_place`. The function takes the number of the model as a `u32`, then up to 28 numbers as `f32`, and gives an `aion.shaders.scene.Place`. It stands in a folder of [shaders](Shaders.md) that [`aionios.json` names](Game.md#a-look-of-the-games-own) under `look`. The scene itself needs no look.
2. `assets` names the function: `movers: ["yard.shaders.fall_place"]`.
3. `frame` draws with it. `FLAKE` is the mesh and `FALL` the mover, each by its position in the assets:

```blood
out.move_many(FLAKE, 200_000, FALL, [p.tick.to_f32() / 120.0, p.wind])
```

[aion.shaders.place](../pkg/shaders/place.blood) helps with the usual parts. `chance(k)` is a number from 0 up to 1 that belongs to `k`. `facing(ahead, up)` turns the x axis of the mesh along `ahead` and its y axis toward `up`. The two may not lie on one line. `stand(at, turn, size, tint)` puts a place together, with a tint from 0 to 1.

A function that takes other parameters is refused with its file and line when the game is built. A scene that names a function which no shader file has is refused with that name by [`aionios build`](Look.md#when-a-look-does-not-fit) and when it opens. A frame that gives another count of numbers than the function takes is refused with the name and both counts when it is drawn.

**The same function runs on the processor.** Call `yard.shaders.fall_place(7, time, wind).at` to see what the pointer hits or to place a sound. The chip rounds in its own way, above all in `sin`, `cos` and `pow`, so the two agree to the eye but not to the last bit. Rules that decide a game use only the processor's answer.

**Time comes from the tick**, as above, so a movie shows the same on every run. A movie blends the numbers between two ticks. A number that jumps from one tick to the next, such as a time that starts again, therefore needs a jump where the motion repeats. An `f32` counts seconds in steps of 1/1000 after two hours and of 1/128 after 18 hours. A game that runs longer starts its time again.

**Every model costs the chip its corners, seen or not.** The engine cannot know where the function puts a model, so it cannot leave out the ones outside the picture. With 90 % of a million birds beside the picture, the chip of an M4 Max still needs 61 % of the cycles that it needs with all of them in view. Draw fewer, or let the function follow the camera: take the camera's position as numbers and wrap each place around it.

The function runs once for each corner of each model, and nothing keeps the places. A million birds of 24 corners on an M4 Max, at 1920 by 1080 with 4 samples and without a display to wait for:

| | `move_many` | `draw_many`, filled by the cores |
| --- | --- | --- |
| Pictures a second | 244 | 230 |
| Processor time a picture, all threads together | 0.12 ms | 8.8 ms |
| Memory of the program | 1,023 MB | 1,172 MB |

In Chromium on the same Mac the page draws these birds at 265 pictures a second with `move_many`, and at 114 when the presenter works out the places.

[Profiling](Profiling.md#a-crowd-of-models) says how to measure this.

A scene with a [look](Look.md) takes no `movers`, because its models have paints of their own. In [the standard look](World.md#models-that-the-chip-moves) a form names the same function.

### Hidden back faces

Most shapes are closed: nobody can see their inside, and drawing it costs time. So a scene without a look skips each triangle that shows its back, for single models, for crowds and for models that the chip moves.

A front lists its corners counter-clockwise as the picture shows them. A mesh says nothing for it, unless its backs can be seen:

- A mesh that is not closed, such as a flag, a wing or a cup without a bottom, says `open: true` and keeps both sides.
- A mesh that a matrix or a joint mirrors says `open: true` too, because its triangles then run the other way round. A `Place` of a crowd cannot mirror.

A mesh is closed when each edge of a triangle meets the same edge of another one that runs the other way. Corners at the same place count as one, whatever their normals and colours. [`aionios build`](Look.md#when-a-look-does-not-fit) looks at every mesh that does not say `open`, and stops with the scene, the number of the mesh and the place of the first gap. No game looks for gaps while it runs.

[A look](Look.md) says for each paint whether it skips backs, with `Paint.cull_back`, and `open` on a mesh means the same there.

## Scenes and runs

In the game's [`catalog`](Game.md#what-a-game-writes), call `Catalog.new(target, default)` with the game ID and the ID of the scene to start in. For each scene, call `Scene.new(target, scene, game)` with the same game ID, the scene ID and its rules. Add `Entry.new(move scene, title, initial, demo)` with the title people see, the state at tick zero and `.None` for live play alone. To offer a demo too, pass `.Some(move tape)`. `Tape.new(ticks)` takes the length of the demo in ticks.

For example, take a scene with ID `carousel` and target `carousel`, its initial state and the stage. Here the types are those of the [plain sample](Game.md#play-a-sample). A browser host takes the last two steps for you.

```blood
let catalog: aion.core.Catalog<aion.player.Entry<Rules, World, i8>> = aion.core.Catalog.new("carousel", "carousel")?
catalog.add(aion.player.Entry.new(move scene, "Carousel", initial, .None))?
let scenes: aion.player.Scenes<Art, Rules, World, i8, bool, Keys, View, aion.player.Silent<bool>> = aion.player.Scenes.new(move catalog)
let play = aion.player.Interactive.open(scenes, stage, .None)?
let page = aion.player.Browser.new(move scenes, move stage, move play)
```

`Browser` and `Studio` are linear because a stage may be. `page.close()` returns the stage, so the entry that opened it closes it. `Interactive.open` only borrows the stage, so a first scene that fails to open leaves the caller holding it. `Studio.new(move page, build)` wraps a `Browser`.

`Roster.open(scenes, at, stage, mode)` returns a run. `.Live` takes input. `.Demo` steps the entry's tape and refuses live input. A replay is another type: `Archive.film(scenes, at, stage, bytes)` returns a `Film` that can only step and draw, so nothing can record over it. `Archive.seek` replays to one tick and returns its state, events and digest as JSON.

`Interactive` holds what a window or page needs around a run: focus, epochs across scene changes, the full redraw after a loss, and the opening event. When play asks for another scene, `Interactive.update` returns `Turn.Switch { at, now }` and the host opens that scene and calls `Interactive.switch`. Only the host knows what a scene change costs, so the GPU work is its decision.

## Production and development

| | Production | Development |
| --- | --- | --- |
| Page | `Browser` | `Studio` |
| Native program | `aion.player.native.run` | `aion.player.studio.develop` |
| Diary | `Silent<E>` keeps nothing | `Notes<E>` keeps events, markers and draws for a take |
| Recorder | none, so no tick is packed or hashed | [the digest of every tick](Session.md#recording) and a recording of up to 262,144 commands |
| Take | `recording unavailable` | `Reel` |

The diary is a type parameter of `Scenes`, and `Diary.records` says whether a run gets a recorder. `Silent` answers no, so a production entry holds no recording code and its memory does not grow with play time. `Studio.new` needs `aion.build.Dev`. After the lists have grown, a frame with no event touches the heap neither in `update` nor in `frame`.

## Native programs

[aionios writes the program](Game.md) for a game that is a plain library. To write your own program, choose one of two packages.

[aion.player.native](../pkg/player-native/play.blood) opens a window and plays a scene with its sounds. Call `run(scenes, mut stage, again, wishes, words)` with your `Scenes`, the stage, a function to [make the stage again](#what-a-game-provides), the game's wishes and the command line words. It accepts `play` and `--scene`. Give `again` the type `() -> Result<Art, aion.scene.Error>`.

When the player closes the window or play fails, close the stage. Pass any `aion.scene.Error` to [`aion.fatal.stopped`](Fatal.md) so its reason reaches the player and the log.

[aion.player.studio](../pkg/player-studio/develop.blood) adds what a developer uses: it also answers `scenes`, `record`, `render`, `verify`, `review`, `sessions`, `start` and `stop`, which are the actions that [`aionios capture`](Capture.md) sends, and `profile`, which [`aionios profile`](Profiling.md#games-on-the-engines-player) starts. It reads the environment for `profile`, so its manifest entry has `.Env` among the `caps`. Its functions return the exit code and answer a failure too with one line of JSON on standard output, because a tool reads it.

A stage reads the game's art, so a development program opens it only for an action that plays or replays a scene. `ask(scenes, words)` answers `scenes`, `sessions`, `start` and `stop` and refuses wrong words. For any other action it returns a `Job`, and `develop(scenes, stage, build, wishes, job)` is the only function that takes one:

```blood
match aion.player.studio.ask(scenes, std.os.args()) {
    .Answered(code) => code,
    .Stage(job) => aion.player.studio.develop(scenes, my.game.Stage.open()?, "my game", wishes, move job),
}
```

`verify` needs the stage because a take records the digest of the art. It opens neither a window nor the GPU.

Both answer the window's `Fullscreen` event with `aion.player.screen.Windows.toggle_fullscreen`. When the window system refuses, they print the reason and play goes on. Both end play at `Quit`, so a take in progress is still sealed.

Neither package names a platform. They ask for these services, and the program provides the layers of the system it is built for:

| Service | macOS | Linux |
| --- | --- | --- |
| `aion.player.screen.Renderer` | `aion.player.metal.Metal` | `aion.vulkan.layers.Shown` |
| `aion.player.screen.Windows` | `aion.player.metal.Shown` | `aion.vulkan.layers.Shown` |
| `aion.player.screen.Watch`, development | `aion.player.metal.Watched` | `aion.vulkan.layers.Watched` |
| `aion.player.screen.Easels`, development | `aion.player.metal.Drawn` | `aion.vulkan.layers.Drawn` |
| `aion.player.audio.Speakers` | `aion.player.speakers.Loud` | `aion.player.speakers.Piped` |
| `aion.player.audio.Track`, development | `aion.player.speakers.Taped` | `aion.player.speakers.Taped` |
| `aion.player.screen.Pads` | `aion.player.pads.Held` | `aion.player.pads.Held` |

One bundle for each system holds all but the sound. `aion.player.metal.Stage` and `aion.vulkan.player.Stage` are the window, the pictures and the controllers. The layers for sound stand beside them, because they take the paths of the game's sound files. A game without sound provides `aion.player.audio.Quiet` for both of them. A bundle or a layer opens nothing until the player asks, and it closes what is open when its block ends, on every way out of it.

For the [plain sample](Game.md#play-a-sample), let `aion.game.native.run` load the two pictures and supply `again`. It also closes the stage. Put `sky.png`, `tiles.png` and `bell.flac` beside the executable or in `Contents/Resources` in a macOS app. Both programs below use the engine package `aion.game.sample`. Supply your engine identifier as a string `ENGINE` and your [translated shaders](Shaders.md#how-a-build-gets-them) as the layer `Baked`.

```blood
fn play() -> u8 needs { aion.game.native.Machine, std.sys.Env } {
    let ended: Result<(), aion.scene.Error> = try aion.game.native.run(
        aion.game.sample.options(),
        try aion.game.sample.catalog(),
        ["sky.png", "tiles.png"],
        { mut files => try aion.game.sample.stage(mut files) },
        std.os.args(),
    )
    if ended is .Err(problem) { aion.fatal.stopped(problem) } else { 0 }
}
```

On macOS use this entry.

```blood
pub fn main() -> u8 fails { aion.objc.OffMainThread } {
    provide { std.sys.Host, std.tasks.PoolTasks, aion.build.Kind.Production, aion.fatal.Live } {
        aion.fatal.guard(ENGINE)
        provide { aion.mac.Live, aion.player.speakers.Live, Baked } {
            provide { aion.gamepad.Apple, aion.player.speakers.Loud(aion.game.native.sounds(["bell.flac"])) } {
                provide { aion.player.metal.Stage } {
                    play()
                }
            }
        }
    }
}
```

On Linux use this entry.

```blood
pub fn main() -> u8 fails { aion.objc.OffMainThread } {
    provide { std.sys.Host, std.tasks.PoolTasks, aion.build.Kind.Production, aion.fatal.Live } {
        aion.fatal.guard(ENGINE)
        provide { aion.vulkan.Production, aion.gamepad.Linux, aion.player.speakers.Wired, Baked } {
            provide { aion.vulkan.player.Stage, aion.player.speakers.Piped(aion.game.native.sounds(["bell.flac"]), aion.player.speakers.AHEAD) } {
                play()
            }
        }
    }
}
```

The outer blocks name the parts of the system that the bundle calls. On macOS these are AppKit and Metal in `aion.mac.Live`, Core Audio in `aion.player.speakers.Live` and Game Controller in `aion.gamepad.Apple`. On Linux they are Vulkan and Wayland in `aion.vulkan.Production`, the device files of the controllers in `aion.gamepad.Linux` and ALSA in `aion.player.speakers.Wired`. A layer that opens and closes something can only use the system's functions from a block around it, so the bundle stands inside them. `aion.gamepad.Apple` stands inside the block of `aion.mac.Live`, whose Objective-C runtime it takes.

A development program uses `aion.fatal.Debug` in place of `aion.fatal.Live`. It provides `aion.build.debug.Debug`, `aion.player.speakers.Taped` with the same paths, which mixes the sound of a movie, and the bundle `Studio` of its system, which is `Stage` with the layers for `Watch` and `Easels`. Around `aion.player.metal.Studio` stand `aion.mac.Debug`, `aion.player.speakers.Live` and `aion.gamepad.Apple`, and around `aion.vulkan.player.Studio` stand `aion.vulkan.Development`, `aion.gamepad.Linux` and `aion.player.speakers.Wired`. `aion.player.metal.Studio` also brings `aion.player.metal.Gauge.Development`, which times the passes of a frame, and `Stage` the layer `Gauge.Production`, which times nothing. A program that provides `aion.player.metal.Shown` on its own provides one of the two beside it.

A production program declares `.Scheduler` because `std.tasks.PoolTasks` runs the pool's threads. The two systems have separate programs. Blood links only the libraries of the system it builds for, so one `main` with the layers of both would do for a release. But `blood build --dev`, which `blood run` uses as well, keeps functions that nothing calls, and Apple's linker stops at the Linux names in them. A program links the libraries of every package it reaches, so a game without sound does not list `aion.player.speakers`, and then never asks for ALSA.

[Taking the engine by Git](Packages.md) lists what the manifest of a game grants to these packages.

### The starter on Linux

A Linux game ships two programs. The player sees the first and never the second.

| File | Program |
| --- | --- |
| `bin/<game>` | The starter |
| `libexec/<game>/player` | The game |

A game with a window is linked to `libvulkan`, `libwayland-client` and `libxkbcommon`, and one with sound to `libasound`. The system refuses to start a program when a library it is linked to is missing, before the program can say anything. [aion.starter](../pkg/starter/run.blood) links nothing but the C library. It finds the game from the real path of its own file, so a symbolic link to it works, and does this:

1. It decides whether to stay behind the game and [tell how it ended](Fatal.md#linux). A start from a menu or a store launcher does that, and a start from a terminal does not. A starter that stays goes on with the next steps in a child.
2. It reads from the game's file which libraries the game needs and which names it takes from them, and leaves out the ones that belong to the C library. There is no list to keep in step: a game without sound never asks for ALSA, and a tool without a window never asks for Wayland.
3. It opens each library and looks up each name, as the system will. It calls nothing that it finds.
4. It sets `MALLOC_MMAP_THRESHOLD_` to 1048576, unless the environment already holds it. See [Freed memory on Linux](#freed-memory-on-linux).
5. It sets `BLOOD_THREADS` to the number of cores that the game may use, unless the environment already holds it. See [Workers on Linux](#workers-on-linux).
6. It becomes the game, with the same arguments byte for byte and the rest of the environment as it was. A starter that did not stay has the same process ID as the game. A starter that stays passes requests to end on to the game, and ends as the game does: with its exit code or by the same signal.

When a library is missing or too old it names it on standard error, with the system's reason and the package to install on Arch Linux, on Debian and Ubuntu and on Fedora, and exits with 1. When the game's file is missing, damaged or not executable it says that the installation is incomplete and names the file.

It writes the same message to `Aionios/<game>/start.log` in `XDG_STATE_HOME`, or in `~/.local/state` without that variable. The file holds the last failed start. A start that works leaves it alone.

A game that is started from an icon has no terminal, so nobody would read standard error. When standard error is no terminal and `WAYLAND_DISPLAY` or `DISPLAY` is set, the starter shows the message with the path of the file, and exits when the person closes it. It asks `kdialog`, then `zenity`, then `notify-send`, and stops at the first that runs. The first two can fail for the reason that the game does: `kdialog` is linked to `libwayland-client` and `libxkbcommon`, and `zenity` to `libvulkan` as well. The starter links neither, so it can always write the file.

A game has a small package for its starter:

```blood
pub fn main() -> u8 needs { std.sys.Env, std.sys.Fs, std.sys.Process, std.sys.Stdio } {
    provide { aion.fatal.Starting, aion.start.Live } { aion.starter.run() }
}
```

`aionios build` writes this program and its manifest. It has to be the entry of a package of the game's own, because Blood lets only the program itself provide foreign functions.

A packaging tool asks for the two paths and does not spell them:

```blood
let layout = aion.start.Layout.of("$stage/usr", "whisker-crackers")
```

`layout.starter` is `$stage/usr/bin/whisker-crackers` and `layout.player` is `$stage/usr/libexec/whisker-crackers/player`. Everything above the prefix can move, because the starter works out the game's place from its own. The files that a game reads at run time belong next to `player`, where its own path leads.

The game also works when it is started directly. Then the system's own message is all there is for a missing library, and nobody tells how it ended. A game cannot carry a library in a folder of its own: the starter looks only where the system looks.

#### Workers on Linux

Work that is split over the cores, such as reading the pictures of a scene, runs on the workers of `PoolTasks`. Blood starts one for each processor that the system lists, and a core that runs two threads is listed twice. The second worker of a core adds little speed, because both share the core's arithmetic and caches, and it costs as much memory as the first.

[The starter counts cores](../pkg/start/cores.blood). It takes the processors that the program may use from `/proc/self/status` and counts those that share a core once, by their `thread_siblings_list` in `/sys/devices/system/cpu`. When the system does not tell, the variable stays unset. Blood reads it when the first worker starts.

| Whisker Crackers on a Ryzen 9 7950X, 1280 by 720, medians | 32 workers | 16 workers |
| --- | --- | --- |
| Start to first picture, empty driver cache, 14 runs | 57.7 ms | 55.3 ms |
| Start to first picture, full driver cache, 14 runs | 41.2 ms | 41.9 ms |
| Peak of resident memory, 8 runs | 113.6 MiB | 102.5 MiB |
| Resident memory four seconds after the start, 8 runs | 76.8 MiB | 70.0 MiB |

Moving [a crowd](#drawing-models) of a million birds takes 1.49 ms with 32 workers and 1.45 ms with 16. Checking a recording of the game takes 4.4 ms with 32 workers and 4.9 ms with 16.

#### Freed memory on Linux

The C library gives a freed block back to the system at once when the block came from `mmap`, and keeps it in the heap otherwise. A block of 128 KiB or more comes from `mmap` at first, but each time such a block is freed the limit rises to its size, up to 32 MiB. After the pictures of a scene are decoded, large blocks come from the heap, and the heap keeps their pages for as long as anything above them is in use.

`MALLOC_MMAP_THRESHOLD_` fixes the limit. With 1048576, every block of 1 MiB or more goes back when it is freed, and smaller ones stay in the heap, where a frame can take them again without a system call. The C library reads the variable before `main`, so the game cannot set it for itself. [macOS has its own variable](Metal.md#freed-memory).

| Six seconds after the start, 1920 by 1080, median of 8 runs | Without | With |
| --- | --- | --- |
| Whisker Crackers, resident memory | 87.7 MiB | 66.4 MiB |
| Whisker Crackers, of which anonymous | 33.1 MiB | 11.8 MiB |
| A small scene, resident memory | 55.0 MiB | 47.0 MiB |
| A small scene, of which anonymous | 13.9 MiB | 5.9 MiB |

In the 8 seconds after that no run had more than two page faults, with or without the variable, so no frame pays for it.

A smaller block goes back to the heap, and one small block that lives on keeps every page below it with the process. Memory that only loading needs therefore comes from [`aion.scene.room`](../pkg/scene/room.blood), which on Linux gives a list of 64 KiB or more the room of at least 1 MiB, the limit that the starter sets. The system hands out a page when it is first written, so the rest of that room costs nothing, and all of it goes back at once. Decoded pictures, their smaller levels, packed strips and the lists of [`aion.thin`](../pkg/thin/thin.blood) use it. On other systems it is a list with the room that was asked for, because a page in the browser never gives memory back.

### How a scene loads

Loading the graphics driver takes longer than anything else at the start and needs no window. `aion.game.native.run` therefore calls `Renderer.start` on a pool thread while the main thread runs the game's `stage`. On Linux [the layer](../pkg/vulkan/layers.blood) then creates the Vulkan instance and asks for the graphics cards, and `Windows.open` goes on from there. On macOS [the layer](../pkg/player-metal/screen.blood) compiles [the shaders of the marks](Marks.md#at-the-start), in a program that has one. A failure in this first part is reported when the window opens, which tries it again. A layer that has nothing to start leaves the function out.

A picture is a PNG, a JPEG or a WebP file, or plain pixels that the game painted, as `aion.scene.Texture.Plain`: rows from the top left, four bytes a pixel for red, green, blue and opacity. Do not pack such pixels into a file. The player would only unpack it again, and [the page](WebPlayer.md#a-page) would carry the packer.

The time to open a scene goes into decoding its pictures. `aion.player.screen.open`, `prepare` and `easel` therefore decode the pictures on the pool's threads while the calling thread opens the window or the stage. [`aion.scene.texture.deliver`](../pkg/scene-texture/picture.blood) sends them through a channel in the order of `Assets.textures`, with the text mask last. The renderer uploads each one as it arrives, so an error names the same picture as decoding one after another would.

A photo with restart marks is [cut](../pkg/scene-texture/cut.blood) into strips of 32 rows, and every core decodes one. The strips hold the same bytes as the whole. This needs a baseline JPEG with sides that are powers of two, no smaller colour rows than brightness rows, and a restart interval that divides a row of blocks. `jpegtran -restart 1` adds the marks to a photo without touching its colours. Other pictures are decoded whole, several at the same time.

A WebP picture has no such marks, so it comes in strips of its own. A `.Webp` texture may hold several WebP files, one directly after another, and is the picture that they make with the first file on top. The files have the same size, and the sides of the whole are powers of two. Every core decodes one of them, and a page hands each to the browser. Files that do not fit together are refused with a reason. A program outside the engine shows the first strip only. The two photos of a full game in strips of 128 rows take 1.2% more bytes than whole ones. On a Ryzen 9 7950X the game's first picture comes 15 ms sooner with them, and the most memory that the start takes is 6 MiB lower. After loading the process holds 2 MiB more, because every core takes part and its thread keeps a little of its heap. Give every large photo marks or strips.

`Picture` tells the renderer the size of the next picture and whether it is packed, and `strips` hands over its rows until there are no more, all levels of some rows in one block. The queue for whole pictures has a budget of 80 MiB and the queue for strips has 16 MiB. A picture that is larger is decoded alone. On Linux the rows go to the card through two buffers of 4 MiB that [take turns](../pkg/vulkan/loader.blood), so a photo of 4096 by 4096 texels never lies in memory as a whole.

The smaller levels of a texture hold the mean light of the texels they cover, rounded to a whole sRGB byte. White lines on a black wall therefore stay as bright from afar as they are from near. The mean of the bytes would be too dark: half black and half white give the byte 188 and not 128. Alpha stays the mean of its numbers, and so does every lane of a picture that [the look reads as numbers](Look.md#colours-light-and-numbers). When every side halves evenly down to one texel, the graphics card computes the levels, on macOS in [`Gpu.upload_halved`](Metal.md#textures) and on Linux in [`Halver.halve`](../pkg/vulkan/shrink.blood). It turns the bytes into light when it reads them and back when it writes, so `aion.shaders.upload.halve_light_fragment` only adds. For other sizes the pool computes them next to the decoding, from [tables](../pkg/scene-texture/light.blood) that round exactly. A card may round the last step of a byte the other way. Give a texture sides that are powers of two when you can. It loads faster and takes a quarter less memory while it loads.

In the texture of a mesh with [`holes`](Look.md#holes) the pool first gives each see-through texel [the colour of its nearest neighbours that show](../pkg/scene-texture/bleed.blood), so that no colour from a hole reaches the smaller levels. Neighbours mix as light too. Such a file is decoded whole and not in strips.

#### Packed pictures

From 512 by 512 texels on, two kinds of picture stay packed in BC7 blocks: every picture that a [mesh](../pkg/scene/scene.blood) names as its texture, and every JPEG and lossy WebP file, which already lost detail when it was made. A packed picture takes one byte a texel in place of four, also while the graphics card samples it. The levels are the means described above, computed before they are packed. Each core packs the strip it decoded down to four rows. That adds three levels to a strip of 32 rows and five to a strip of 128. A picture that is decoded whole is packed level by level.

Plain pixels, a PNG or a lossless WebP file that no mesh names keep every bit, and so do the sheets of a look and small pictures. Draw lettering, signs, pixel art and data from such a picture, with sprites or with the art of a look.

[block.blood](../pkg/scene-texture/block.blood) writes two kinds of BC7 block:

- Mode 6 for most blocks, eight at a time: two end colours with 7 bits a channel and one shared low bit, and for every texel one of 16 steps between them. A block whose texels are all opaque stays exactly opaque. A block of one colour is at most one step of 255 off in each channel.
- Mode 1 for an opaque block whose colours lie far from one line. It divides the texels in two, in the best of 64 ways, and gives each part a line of its own with 8 steps. The small levels need it, because a block there spans a large part of the picture. It keeps marks that are one texel wide, such as the glint in an eye that HDR shows at full brightness.

The coat of Whisker Crackers, 4,096 by 4,096 texels, needs mode 1 for 1.6% of the blocks of its largest level and for 70% of those of its level of 64 by 64.

| Renderer | Packed pictures |
| --- | --- |
| Metal | Yes, every Mac reads them |
| Vulkan | Yes, on a graphics card with `textureCompressionBC`. Without one `unpacked` opens each strip before it is uploaded, and the report for `PackedPictures` says so |
| WebGPU | No. The browser decodes the pictures itself, and a page has one thread to pack them on |

In five moments of Whisker Crackers at 2560 by 1440 on a Radeon RX 7900 XTX, the packed coat changes 1% of the pixels or fewer. At most 168 of 3,686,400 pixels move by more than two steps of 255. The largest difference is 9 steps, in one pixel.

A mesh that says `thins`, as every form of [aion.world](World.md) does, gets up to four thinner versions. [`aion.thin`](../pkg/thin/thin.blood) joins neighbouring corners, always the pair that changes the shape least, and keeps outlines, the seams of a picture, hard edges and the borders between kinds of stuff. A mesh of more than 16,384 triangles is first cut into parts that share their borders in every version. A mesh that also says `full` gets the parts, and the solid box that hides what is behind it, but no thinner versions. The work uses nothing but exact arithmetic, so each system gets the same versions. Triangles are neighbours when their corners have the same position to the last bit. A round form must therefore end with the numbers it began with: `sin` of a full turn is not exactly 0, and the thinner versions would tear open there.

The first picture waits for none of this. Opening the scene copies the corners and triangles of such meshes into two lists. It leaves out those that are full, `open` and not large, because nothing can be found for them, and when no other is left, no work follows. Once the picture is on the screen, one core cuts the large meshes, makes the versions in memory that it uses again for each and hands them over in [loads](../pkg/thin/load.blood) of about 1 MB. It works in small portions and looks after each one whether the game still wants them, so a game that ends or changes its scene waits a few milliseconds at most. The [window](../pkg/player-screen/thinner.blood) takes at most one load in a turn, as further meshes behind the game's own. After the last load `Frame.pieces` says which meshes stand for a form, how far each strays from it and how large a change the eye would see, and that frame is a full one. A new scene and a new GPU start the work again. When the renderer has no room for a load, the game goes on with every triangle and prints `Thinner shapes unavailable` with the reason. Offscreen stages and movies skip the step and draw every triangle. A browser makes the versions [beside the page](WebPlayer.md#a-page), for games that use `aion.world`.

On an Apple chip the smallest forms are thin in the first picture already. Such a chip keeps the memory that its heaviest pass asked for until the game ends, and the first pictures would be the heaviest of the whole game. So the player makes the versions of the smallest forms beside the start of the window and of the graphics chip, in the order of their triangles, up to 32,768 triangles together, and the first picture waits for them. The order matters because small forms are the ones a scene repeats: 23 of the 24 forms of [the town](World.md#what-it-costs) have 22,464 triangles together, and their 10,020 copies are nearly all that it draws. In a window of 2560 by 1440 on an M4 Pro the town then holds 670 MB instead of 752, and the wait is not seen, because opening the window takes longer than the work. A Radeon holds the same memory with and without it, and its first picture would come 68 ms later. `Windows.keeps_peak` in [screen.blood](../pkg/player-screen/screen.blood) says which kind of chip a system has, and `Windows.near_first` beside it whether that chip saves work when [near things are drawn first](World.md#what-it-costs).

### What a window does each turn

A turn waits for input, a controller, the display or a control connection, applies the input, advances the scene to the present and draws one frame if the window can take it. The scene starts to move after its first complete frame is on screen. When the GPU is lost, the player seals the tick, uploads the scene again, waits for a complete frame and goes on from the same tick. After the lists have grown, a turn without events allocates nothing.

### Play on a slow computer

A game whose pictures take longer than 150 ms plays slowly, on every platform. Each picture moves it by at most 150 ms, and [the time left over is dropped](Session.md#slow-pictures). It does not stop, and no key is lost. Only a gap of more than 30 seconds, as when the computer slept, stops it with `Play interrupted` until the player presses a key.

A game notices little of this:

- Every step is as long as ever and none is skipped. Whatever a game counts in steps, such as a race clock, runs as slowly as the picture.
- A press and a release within one slow picture reach the same step, in their order. A game that looks only at the keys that are down after a step misses such a tap, so it should act on the press.
- Sound does not wait for the picture. A sound starts with its step and then plays at its own speed.
- A recording holds the steps and their commands and nothing of the pace, so it plays back at full speed with the same result.

## Keys and shortcuts

Give `Stage.controls` one `aion.scene.Control` per action. Here Space and the up arrow both jump.

```blood
fn jump() -> aion.scene.Control {
    aion.scene.Control { label: "Jump", code: "Space", keys: ["Space", "ArrowUp"], touch: true, role: .None }
}
```

`label` names the action in the help window. List the physical [key codes](Input.md) in `keys`. Pick one of them for `code`, the key the button on the page sends. Set `touch` to show the button on a phone. With `role: .None` the game handles the action. In `map`, match both codes in `.Key { code, down, cancel }` and jump on `down && !cancel`. Listing the keys alone sends no command.

A role applies to keys. Give the control `role: .Some(.Pause)`, for example, and the player handles the pause key.

| Role | Effect |
| --- | --- |
| `Left`, `Right` | The game handles the keys. The page puts their touch buttons with the directions. |
| `Pause`, `Resume` | `Pause` stops play and the same key goes on. `Resume` goes on when paused and reaches the game during play. |
| `Restart`, `Next` | Starts again or opens the next scene |
| `Help` | Halts play and opens [the window of the keys](#the-interface). `Help`, `Pause` or a `Resume` key that does nothing in play closes it, and play goes on if it ran before. No other key reaches the game meanwhile |
| `Sound` | Turns the sound off and on, and tries the speakers again if there were none. A line at the bottom, or [`Viewport.notice`](Look.md#words-of-the-games-own), says for 2.1 seconds of play how it went |
| `Bright` | Turns the bright display off and on. A display that shows no more than standard white is a printed reason, and play goes on |

The page works its own switches for sound and bright display when a key of these two roles or a button of the interface asks for it.

For keys alone, `impl aion.player.Bindings for Keys {}` gives the defaults. `accepts` lets keys and controllers through and leaves out [typed text](#typed-text), repeats and pointers. `hint` and `shortcut` both return `.None`. Return `.Some(words)` from `hint` for a line at the bottom of [the interface](#the-interface) when there is no notice.

For a [controller](#controllers) or other input without a key role, remember the shortcut in `map` and return `.Stop`. The [session](Session.md#input) finishes that tick. The player calls `shortcut` until it gets `.None`, so return each press just once. The choices are `.Pause`, `.Resume`, `.Restart` and `.Next`. While paused, the player still maps controller input that reaches it. It drops the commands and resumes on either `.Pause` or `.Resume`. The built-in pause window takes Start itself to resume.

### Typed text

`aion.scene.Input.Text` holds the characters that a key typed, by the layout of the person's keyboard. `Key` stays what it is: the place on the keyboard, for controls. A scene gets text only when its bindings accept it, so a game without a text field changes nothing:

```blood
fn accepts(_b: Self, input: aion.scene.Input) -> bool {
    match input {
        .Text(_) => true,
        other => is_mine(other),
    }
}
```

The text comes right after the press that typed it. A held key types again without a new press, at the rate of the system. Keys that write nothing, such as Return, Escape or a letter with Control or Command, give no text, and neither does a key that the player uses itself, such as the one for the sound. While play is paused the text is dropped.

| | Where the text comes from | A dead key |
| --- | --- | --- |
| macOS | `NSEvent.characters`, so Option gives the letter that the keyboard has there | Types nothing, and the next letter has no accent |
| Linux | [`libxkbcommon`](Vulkan.md#typed-text) with the desktop's keymap | Types nothing, and the next letter has the accent |
| Browser | [`KeyboardEvent.key`](WebPlayer.md#input) | Types nothing, and the browser decides about the next letter |

### Controllers

The player sends up to four controllers to `map`, the same in a window and on a [page](WebPlayer.md#input). Both `.Connected(pad)` and `.Changed(pad)` carry a whole `aion.scene.Controller`. `.Disconnected { slot }` ends that slot.

| Field | Meaning |
| --- | --- |
| `slot: u32` | Controller number from 0 to 3 |
| `x: f32`, `y: f32` | Stick from −1 to 1, positive to the right and down |
| `buttons: u32` | One bit per held button. Add [`aion.input`](Packages.md#the-two-files-of-a-game-library) for the [`Pad` masks](Input.md#gamepads). |

Start afresh on `Connected`. Wait for the stick and buttons to come to rest. On `Changed` compare the buttons with the last state. Otherwise moving the stick with a button held counts as another press.

Here the first controller rolls a ball. The bottom button jumps, as do the [two keys above](#keys-and-shortcuts). Start pauses. The stick gives `Roll` a value from −100 to 100. The presenter returns `Keys {}` from `bindings`.

```blood
@derive(Copy, bind.Pack, std.Json)
pub enum Move { Roll(i32), Jump }

pub struct Keys {
    priv ready: bool = false
    priv held: u32 = 0
    priv pause: bool = false
}

fn neutral(pad: aion.scene.Controller) -> bool {
    pad.buttons == 0 && pad.x.abs() < 0.2 && pad.y.abs() < 0.2
}

impl aion.session.Mapper<aion.scene.Input, Move> for Keys {
    fn map(mut m: Self, move change: aion.scene.Input, mut commands: aion.session.Commands<Move>) -> aion.session.Flow {
        match move change {
            .Key { code, down, cancel } => {
                if down && !cancel && (code == "Space" || code == "ArrowUp") { commands.push(.Jump) }
            }
            .Connected(pad) if pad.slot == 0 => {
                if m.ready { commands.push(.Roll(0)) }
                m.ready = neutral(pad)
                m.held = pad.buttons
            }
            .Changed(pad) if pad.slot == 0 => {
                let pressed = pad.buttons & ~m.held
                m.held = pad.buttons
                if !m.ready {
                    m.ready = neutral(pad)
                    return .Continue
                }
                commands.push(.Roll(if pad.x.abs() < 0.2 { 0 } else { (pad.x * 100.0).to_i32() }))
                if pressed & aion.input.Pad.SOUTH != 0 { commands.push(.Jump) }
                if pressed & aion.input.Pad.START != 0 {
                    m.pause = true
                    return .Stop
                }
            }
            .Disconnected { slot } if slot == 0 => commands.push(.Roll(0))
            _ => {}
        }
        .Continue
    }

    fn clear(mut m: Self) {
        m.ready = false
        m.pause = false
    }
}

impl aion.player.Bindings for Keys {
    fn shortcut(mut m: Self) -> Option<aion.player.Shortcut> {
        if std.mem.take(mut m.pause) { .Some(.Pause) } else { .None }
    }
}
```

For more players keep `ready` and `held` separately for each slot.

- The player reads controllers only while its window has the focus and its scene is live. Linux sends the events of a controller to every program that has it open, whichever window is in front, so the player neither reads them nor wakes for them while another window has the focus.
- When the focus returns, and after each pause, resume, scene change or lost device, the player gives each controller once as `Connected` with its present state. Presses from before are never played.
- A turn that sleeps wakes for a controller that has the focus. On Linux the window waits for its file descriptor beside the display's, and on macOS the main run loop wakes.

A window has the focus when the system says that keys go to it: `wl_keyboard.enter` on Wayland, the key window on macOS.

The player goes on without a controller it cannot read. It prints the reason on standard error after its first look at the controllers, and once more when it ends if the reason is another one by then. A controller plugged in later is unreadable for a moment, until the system has set its permissions, so the player does not report that at once.

## The interface

A game chooses [`aion.ui`](Ui.md) with one line in its package, `Dep { name: "aion.ui" }`. `aionios build` then puts [aion.player.ui](../pkg/player-ui/spoken.blood) around the player, with the letters and the [marks](Marks.md) it needs. Without the line [the program holds none of it](#a-game-without-the-interface).

The player then holds one interface for each window or page. It hands over every press, draws what stands on the screen over the picture at the end of the last pass, and gives the game what the interface did not take. A game passes no input by hand. Its presenter says its screen:

```blood
impl aion.ui.Screen<Art, Order> for View {
    fn screen(mut p: Self, _stage: Art, _view: aion.scene.Viewport, mut ui: aion.ui.Ui<Order>) {
        ui.at(.TopLeft) { mut ui => ui.panel() { mut ui => ui.text("${p.stars} / 14") } }
        ui.at(.BottomRight) { mut ui => ui.button("Swap", .Swap) }
        ui.window("Map", mut p.map) { mut ui => ui.picture(MAP) }
    }
}
```

Each function of `Screen` has a default. A game that writes no `Screen` shows the words of the player below and none of its own. Nothing has to say so: `aionios build` looks for `aion.ui.Screen<` in the sources of the game.

`Order` is the command type the bindings push. A [button](Ui.md#what-can-stand-on-a-screen) needs `Copy` and `Eq`. For a map at the start of `Assets.textures`, use `const MAP: aion.ui.Picture = aion.ui.Picture { at: 0 }`.

- **A button is a command.** What it orders joins the tick of its time, in order with the keys and controllers. A take holds it and plays it again. An order given while play is paused ends the pause and joins the next tick.
- **What only the screen shows stays out.** An open window, a switch such as `mut p.shake`, the focus and a pause leave no byte in a take. Two runs with the same commands give the same take, whatever menus the player opened.
- **The rest reaches the game as before**, in order of time: keys, repeated keys, pointers, text and controllers. While a window is open, the game hears a release for all that it held and nothing more. The keys of [the roles](#keys-and-shortcuts) work there too.

The player says some things itself, below the words of the game in the code and over them in the picture:

| Shows | When | In its place |
| --- | --- | --- |
| Resume, Restart, the next scene, the keys, sound, bright display and Quit | Play is paused | `ui.paused(title)` in `screen` |
| Each control with its keys | The key of the role `Help`, or the button in the window above | `ui.help(title)` in `screen` |
| A line at the bottom, such as `Sound off` | A setting changed, or a controller has to come to rest | |
| The [label of a development build](Build.md#native-player) and `REC` | In a development window | |

A button that a game cannot use is left out: the next scene and bright display need a control with that role, sound needs a game that lists `aion.audio`, and Quit stands only in a window. The labels are those of the controls. `ui.style` in `screen` changes the look of the player's words with that of the game's.

`Screen.font` hands over other letters, [packed](Glyphs.md#pack-the-letters-of-a-game) from a TrueType file. They have to hold ← ↑ → ↓, which name keys in the list of controls. Its default is [`aion.font.LETTERS`](../pkg/font/letters.blood), which are Ubuntu Light and four arrows. Their [license](../pkg/player-fonts/fonts/UFL.txt) lies beside the font. To change them, run `blood run pkg/player-fonts` from the root of the repository. `aion.font.Pen` writes a line of them at an exact size into a picture, as for the [title bar](Vulkan.md#title-bar) of a Linux window.

A game that lists `aion.ui` only for its [marks](Marks.md) answers `Screen.is_own` with true. The player then says nothing and hands all input to the bindings.

A still or movie shows the words of the game and none of the player's. Its interface starts anew, so a window that was open in play is closed there.

### A game without the interface

A game that does not list `aion.ui` plays as before, and the player writes no word into the picture. [`Viewport`](Look.md#words-of-the-games-own) says what there is to say, and the game may draw it.

- The keys of [the roles](#keys-and-shortcuts) work. `Pause` stops play and the same key goes on, `Help` stops it so that the game can show its keys, and a window or tab that loses the focus stops it too.
- The page keeps the buttons above the picture, see [the page](WebPlayer.md#input).
- A development build names itself on the page and in the title of its window, not in the picture.

## Sound

[Sound](Audio.md) says how a game plays files and tones, what the device does on each system and how long a press takes to be heard. The player opens the device while the window opens and the art loads, because Core Audio takes about 90 ms for it. So the first picture does not wait for the sound.
