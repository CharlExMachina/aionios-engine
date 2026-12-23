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

`Stage.assets` must show the same art for a scene each time. `Browser` hashes it once when a scene opens, and a restart or a take uses that digest again.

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
| Diary | `Silent<E>` keeps nothing | `Notes<E>` keeps events, markers and draws for a take |
| Session record | none | up to the session's `record_limit` |
| Take | `recording unavailable` | `Reel` |

The diary is a type parameter of `Scenes`, so a production entry holds no recording code and its memory does not grow with play time. `Studio.new` needs `aion.build.Dev`. After the lists have grown, a frame with no event touches the heap neither in `update` nor in `frame`.
