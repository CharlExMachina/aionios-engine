# Player

[aion.player](../pkg/player/player.blood) runs any game as a live session, a scripted demo or a sealed replay, and shows it through [aion.scene](../pkg/scene/scene.blood). It holds no platform code. The browser page and the native windows drive the same calls.

## What a game provides

| Piece | Trait | Job |
| --- | --- | --- |
| Game rules | `aion.core.Game`, `aion.session.Controls`, `aion.core.Fresh` | The simulation, what to rest, and an owned copy of the rules for a new run. |
| Stage | `aion.player.Stage<G, S, P>` | Art that outlives a run: title, controls, appearance bytes, assets. `stage(scene, state)` makes a presenter. |
| Presenter | `aion.player.Presenter<X, S, E, B>` | Watches committed ticks and writes each frame. |
| Bindings | `aion.player.Bindings` with `aion.session.Mapper` | Turns input into commands and shortcuts. |

A stage may be linear, so it can own files and GPU objects. The player only borrows it, and the caller gets it back when play ends. A restart keeps the stage. A presenter type names one stage type.

`Stage.assets` must show the same art for a scene each time. The player hashes it once when a scene opens, and a restart or a take uses that digest again. A restart also keeps the art that the window or the page has already loaded.

`Presenter.settle(stage)` runs once at the end of every command, step or replay step, after all its ticks are committed and before the player asks for `cut`, `outcome` or a frame. Put work there that depends on the stage and is only worth doing for the last tick. `describe` runs earlier, once for each event.

## Scenes and runs

```blood
let catalog = aion.core.Catalog.new("carousel", "carousel")?
catalog.add(aion.player.Entry.new(move scene, "Carousel", initial, .None))?
let scenes = aion.player.Scenes.new(move catalog)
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
| Session record | none | up to the session's `record_limit` |
| Take | `recording unavailable` | `Reel` |

The diary is a type parameter of `Scenes`, so a production entry holds no recording code and its memory does not grow with play time. `Studio.new` needs `aion.build.Dev`. After the lists have grown, a frame with no event touches the heap neither in `update` nor in `frame`.

## Native programs

[aion.player.native](../pkg/player-native/play.blood) opens a window, plays a scene and sounds its events. Its `run(scenes, stage, words)` takes `play` and `--scene`, and is all a shipped game needs. [aion.player.studio](../pkg/player-studio/develop.blood) adds what a developer uses: `develop(scenes, stage, build, words)` also answers `scenes`, `record`, `render`, `verify`, `review`, `sessions`, `start` and `stop`, which are the actions that [`aionios capture`](Capture.md) sends. A program calls one of the two and returns its exit code.

Neither package names a platform. They ask for these services, and the program provides the layers of the system it is built for:

| Service | macOS | Linux |
| --- | --- | --- |
| `aion.player.screen.Renderer` | `aion.player.metal.Metal` | `aion.vulkan.player.Vulkan` |
| `aion.player.screen.Windows` | `aion.player.metal.Shown(theater.windows())` | `aion.vulkan.player.Shown(theater.windows())` |
| `aion.player.screen.Watch`, development | `aion.player.metal.Watched(theater.windows())` | `aion.vulkan.player.Watched(theater.windows())` |
| `aion.player.screen.Easels`, development | `aion.player.metal.Drawn(theater.easels())` | `aion.vulkan.player.Drawn(theater.easels())` |
| `aion.player.audio.Speakers` | `aion.player.speakers.Loud(stand.speakers())` | `aion.player.speakers.Piped(rack.lines())` |

A layer that holds a GPU object borrows it from a linear holder, so the program opens the holder first and closes it last. The compiler refuses a program that forgets to. A production program for macOS:

```blood
pub fn main() -> u8 needs { std.sys.Clock, std.sys.Env, std.sys.Fs, std.sys.Stdio } fails { aion.objc.OffMainThread } {
    provide { aion.mac.Live, aion.build.Kind.Production, aion.build.Driver.Off, my.game.release.Baked, aion.player.speakers.Live } {
        let theater = aion.player.metal.Theater.new()
        defer theater.close()
        let stand = aion.player.speakers.Stand.new()
        defer stand.close()
        provide { aion.player.metal.Shown(theater.windows()), aion.player.speakers.Loud(stand.speakers()) } {
            aion.player.native.run(scenes, stage, std.os.args())
        }
    }
}
```

On Linux the outer block provides `aion.vulkan.Production` and `aion.player.speakers.Wired`. `aion.vulkan.player.Theater` and `aion.player.speakers.Rack` are the holders. A development program provides `aion.build.debug.Debug`, `aion.mac.Debug` or `aion.vulkan.Development`, `std.tasks.PoolTasks`, and the layers for `Renderer`, `Watch` and `Easels` as well. The two systems have separate programs, because a program links the libraries of every layer it provides.

[Taking the engine by Git](Packages.md) lists what the manifest of a game grants to these packages.

### The starter on Linux

A Linux game ships two programs. The player sees the first and never the second.

| File | Program |
| --- | --- |
| `bin/<game>` | The starter |
| `libexec/<game>/player` | The game |

The system refuses to start a program when a library it is linked to is missing, before the program can say anything. [aion.start](../pkg/start/run.blood) links nothing but the C library. It finds the game from the real path of its own file, so a symbolic link to it works, and does this:

1. It reads from the game's file which libraries the game needs and which names it takes from them, and leaves out the ones that belong to the C library. There is no list to keep in step: a game without sound never asks for ALSA, and a tool without a window never asks for Wayland.
2. It opens each library and looks up each name, as the system will. It calls nothing that it finds.
3. It becomes the game, with the same arguments byte for byte, the same environment and the same process ID. The game's exit code is the exit code.

When a library is missing or too old it names it on standard error, with the system's reason and the package to install on Arch Linux, on Debian and Ubuntu and on Fedora, and exits with 1. When the game's file is missing, damaged or not executable it says that the installation is incomplete and names the file.

A game has a small package for its starter:

```blood
pub fn main() -> u8 needs { std.sys.Env, std.sys.Fs, std.sys.Process, std.sys.Stdio } {
    provide { aion.start.Live } { aion.start.run() }
}
```

[The starter that the tests use](../pkg/start_sample/main.blood) is this program, with [its manifest](../pkg/start_sample/package.blood). It has to be the entry of a package of the game's own, because Blood lets only the program itself provide foreign functions.

A packaging tool asks for the two paths and does not spell them:

```blood
let layout = aion.start.Layout.of("$stage/usr", "whisker-crackers")
```

`layout.starter` is `$stage/usr/bin/whisker-crackers` and `layout.player` is `$stage/usr/libexec/whisker-crackers/player`. Everything above the prefix can move, because the starter works out the game's place from its own. The files that a game reads at run time belong next to `player`, where its own path leads.

The game also works when it is started directly. Then the system's own message is all there is for a missing library. A game cannot carry a library in a folder of its own: the starter looks only where the system looks.

`blood test pkg/start` runs copies of [built programs](Fatal.md#helper-programs) in a scratch folder. An empty file in front of a library hides it, and the C library under another name stands in for one that is too old. A test also requires the install advice for every library that an engine package links on Linux.

### What a window does each turn

A turn waits for input, the display or a control connection, applies the input, advances the scene to the present and draws one frame if the window can take it. The scene starts to move after its first complete frame is on screen. When the GPU is lost, the player seals the tick, uploads the scene again, waits for a complete frame and goes on from the same tick. After the lists have grown, a turn without events allocates nothing.

### Heads-up display

[aion.player.hud](../pkg/player-hud/page.blood) draws the labels, the touch controls and the recording badge. Every glyph lies in one 2048 × 2048 coverage image, which is drawn once when a scene opens and uploaded as one byte for each pixel. The glyph outlines are committed in [outlines.blood](../pkg/player-hud/outlines.blood), so a game carries no font file. They come from Ubuntu Light and Noto Emoji, whose files and licenses are in [pkg/player-fonts/fonts](../pkg/player-fonts/fonts/OFL.txt). To change a font or the set of characters, run `blood run pkg/player-fonts` from the root of the repository. A test compares the committed file with what that program writes.

### Sound

[aion.player.audio](../pkg/player-audio/mixer.blood) turns the tones of a scene's events into 48 kHz samples. The same ticks give the same samples on every system, and a movie's sound track comes from the same mixer.

- On macOS, Core Audio asks for samples from its own thread. The callback copies blocks from a queue that was allocated when the output opened. It allocates nothing and takes no lock.
- On Linux, the thread that advances the scene also writes to ALSA's `default` device, which never makes it wait. Samples that do not fit stay in a queue of 24 blocks until the next tick. The device starts to play once it holds 1,024 frames (21 ms), because a tick that comes late would otherwise leave a gap in the sound. After an underrun it collects them again. Building a Linux player needs ALSA's development files (`libasound2-dev` on Debian).
- Without a working device the player prints the reason once and goes on without sound.
