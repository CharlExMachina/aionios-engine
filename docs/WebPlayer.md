# Browser player

A game gives the engine one type that implements [aion.scene.Player](../pkg/scene/scene.blood). The engine owns the page, the [Wasm boundary](Wasm.md), the renderer and the packaging. The game keeps its simulation, input mapping, camera, assets, poses and the text of its display. It holds no browser package, no page and no case for a browser.

## Build

Add a `web` module to the project's `aionios.json`:

```json
{
  "appId": "canopy",
  "title": "Canopy",
  "package": "canopy.scene",
  "entry": "canopy.scene.browser",
  "devEntry": "canopy.scene.browser.debug",
  "files": ["art/leaf.png", "art/sky.png"]
}
```

| Field | Meaning |
| --- | --- |
| `appId` | Names the site. It keys the player's saved settings and stops one game from replacing another's site. |
| `title` | The page's title. |
| `package` | The package that holds the entry. |
| `entry` | A namespace with the two functions below. |
| `devEntry` | Optional. The namespace a development build uses. |
| `files` | Files the entry reads, each a path in the project. The page fetches them by their last name. |

The entry opens the player and takes it back:

```blood
namespace canopy.scene.browser

pub fn open(mut files: aion.scene.Files) -> Page fails { aion.scene.Error } {
    let stage = canopy.stage.open(files.take("leaf.png")?, files.take("sky.png")?)?
    canopy.play.begin(move stage)?
}

pub fn close(move page: Page) { page.close().release() }
```

The player may be linear, so it can own files. The engine calls `close` whenever the page ends: a frame that failed, a scene that refused to open, a browser that lost what the page needs. The compiler refuses an entry that could drop a linear player.

Run `aionios web build` in the project, or pass `--project DIR`. It prints the folder of a static site. The default is under `$XDG_CACHE_HOME/aionios/web` or `~/.cache/aionios/web`. `--out DIR` writes elsewhere, outside the project. `--dev` builds the development entry with the [debug label](Build.md#browser).

Serve the folder over HTTP or HTTPS, with `player.mjs` served as JavaScript. Every address in the page is relative, and the page contacts nothing but its own folder. Its icon is part of the page, so no browser looks for one at the root of the server.

## What the packager does

[aion.web.build](../pkg/web-build/commands.blood) copies the project's `.blood` files into a workspace in the cache and adds one generated package. It names the engine packages at the revision in the project's `package.lock`, which must be the revision `aionios.json` pins. It holds the two exports, the production or development build kind and the translated [shaders](Shaders.md), so the shipped module holds no translator. Then it builds with `--release` for `wasm32-unknown-unknown`.

The workspace stays, so a second build compiles only what changed. A file lock keeps two builds of one project apart.

The site is made beside its destination: `index.html`, `style.css`, `player.mjs`, `game.wasm` and the project's files. The page's head asks for the module and the files at once, so they load side by side. [The checker](Check.md) reads the module's imports and exports, looks for development strings and looks for comments. It also refuses a site whose page or script lacks [the fatal path](Fatal.md#guard). Only a site that passes is put in place, and it is exchanged with the old one in one step, so a visitor never sees half a site. A folder that holds anything the packager did not write, or another game's site, is refused and left alone.

## A page

[page.blood](../pkg/web/page.blood) turns browser events into the calls of `aion.scene.Player`. It works out of one animation callback and one box of state.

- **Load.** The files arrive, the entry opens the player, the images are decoded by the browser and go to the GPU. No decoded copy stays in memory.
- **Start.** The clock starts after the GPU has finished the first frame.
- **Play.** `update` gets each key, touch and controller change with its time, then the time of the callback. `frame` prepares one tick for the size of the view. A frame that changes nothing is not drawn, and a steady frame allocates nothing.
- **Leave.** A hidden page, a stage scrolled out of view, a lost focus and an open settings window stop the callback and release what is held. Coming back starts the clock again at that moment.
- **Lost graphics.** The page seals a recovery tick, uploads everything again, waits for one full frame of that epoch and offers Resume. A frame from before cannot resume play, and a pause the player chose stays. When recovery is used up, the page says so and stops. That is no crash: the session stays open for inspection, and there is no log. A browser whose graphics process has just ended can refuse a shader without a word before it announces the loss. The page counts that as the loss, so it says what happened and recovers the same way. A refusal with words is a broken shader and stops the page with them.

`?scene=docks` in the address opens a scene, and the settings window has a menu of them. A scene that shares the art of the one before keeps it on the GPU.

Models carry an instance number. Two copies of one mesh in a frame need different numbers, and each keeps its own deformation from frame to frame. Send every deformed range when a copy appears, comes back or is asked for in full.

The page shows text as HTML, so it refuses assets that carry a text mask.

[Extended output](WebOutput.md) goes to a second canvas when the display and the browser pass the test. The browser decides when a frame is shown. F8 and the VSync button keep the player's [request](Present.md#vsync) per site and `appId`, and it is off by default.

In a development build, a player that records offers a button that saves a [take](Capture.md#record-once) across scene changes. [record.blood](../pkg/web/record.blood) holds all of it behind `turn_with_recorder`, which needs [`aion.build.Dev`](Build.md#the-dev-token). The packager's wrapper calls that function in a development build and `turn` in a production build, so a game's entries do not choose. A service could not carry the recorder, because a service function cannot take the page's own player type. The page keeps no state for it: the button is found by its `id`, and the callback that frees a downloaded take carries its handle.

## When the game stops

A trap, a failure that the player returns, an error of the script and memory that the browser refuses stop the page for good. The page then covers the stage in the style it has for lost graphics, and says three things:

- **What happened.** `The game stopped because of an error. Reload the page to start a new run.`, or `The game could not start. Reload the page to try again.` before the first frame.
- **Why.** The reason that the player or the script gave, `An internal error stopped the game.` for a trap, or `The browser has no memory left for the game.`
- **Save log.** A link that downloads [the log](Fatal.md#what-each-platform-gives) as `<appId>-<start>.log`.

The log is made in the page at that moment and lies in its memory until the player saves it. The page sends nothing and asks for nothing. The log names the page's address without its query, because a query can carry something about the player. A page that has stopped takes no more input, closes its settings window and turns its buttons off.

The packager writes the build kind and the pinned engine revision into the page, as `data-build` and `data-engine` next to `data-app`, and the script reads them from there. A module that never loaded has a log too.

A browser that ends the whole tab, because the computer has no memory or the tab hangs, shows its own page and leaves nothing of the game's.

## Input

A key is a `KeyboardEvent.code`. The page consumes a key only when the player took it. It then owns that key until it is released, even when a modifier or the focus changes, and ignores its repeats. Each on-screen control captures one pointer, so two fingers work, and a lift is told from a cancelled touch.

Event times are the browser's, in microseconds of the page's clock. A missing time, or one more than a millisecond ahead, becomes the time the event was seen.

Controllers are read once per callback, before time advances. Each of four slots reports a connection, changes and a loss. A new controller in a slot ends the old one's holds first. After the page was away, a slot must be read again before it counts. A controller without the standard layout is counted and not used, and the settings window says so, as it does when the browser gives no access.

## Play a packaged game in Chromium

```sh
BLOOD_PKG_ALLOW_LOCAL=1 blood run aion.web.trial.main -- CHROMIUM FOLDER
```

[aion.web.trial](../pkg/web-trial/main.blood) copies [the sample](../pkg/web-sample/sample.blood) into a new project in `FOLDER`, points it at this repository's last commit and packages it, in production and in development. It does the same with [the player that dies](../pkg/fatal_die_web/die.blood). Each of its scenes dies on a key: by a failure, a trap, memory that runs out and a stack overflow. The trial reads the message and the reason, clicks Save log, compares the file's lines and fails when the page asked the network for anything while it saved. A copy of the site without `game.wasm` has to say that the game could not start. The trial then plays both scenes of the sample in the headless Chromium at `CHROMIUM`, on a plain and on a bright display. It waits for the first frame, reads the page's words, refuses a production page with a recorder and a development page without one, presses a key, waits until the game counted it and saves a picture. It opens no port: the browser is driven over a pipe, which also hands it the site's files. An error in the page's console fails the run. So does a page that answers a display with anything but the picture it should get, and the run ends with the page's own reason. Chromium 160 on Linux cannot copy a floating-point WebGL canvas into WebGPU, so the bright display is refused there, after the plain one has passed.

[aion.web.driver](../pkg/web-driver/driver.blood) is the part that drives the browser, and a game can play its own site with it. `Chromium.open(site, display)` starts the browser on the folder that `aionios web build` wrote. `expect` waits for the page's answer about a display and refuses a wrong one. `until` waits for words on the page, `until_tick` for a tick of the game and `until_restart` for a tick below the one it is given. `until_stopped` waits for a page that stopped and returns its reason, and `requests` counts what the page has asked for. `watch` waits for anything else that the page's HTML can tell. Every other wait fails with the page's reason when the page stops. A picture can take longer than the game lets a frame take, so a run that goes on after one may have to be resumed first. `hold`, `release` and `press` send keys, `click` clicks an element by its `id`, `picture` returns a PNG, and `save` clicks a button and returns the file that it downloads. `recorder` tells whether the page of a game that records offers its recorder, and fails when that does not fit the kind of build. `Drawing.Software` gives the same picture on every machine. `Drawing.Hardware` uses the machine's own graphics.

It is not part of `blood test`, because it builds and needs a browser. Run it after a change to the script, the page or the packager.

## Tests

`blood test pkg/web pkg/web-build pkg/web-driver pkg/web-page pkg/wasm pkg/scene` needs no browser. [A small browser written in Blood](../pkg/web/fake_tests.blood) stands behind the bridge: it has elements, promises, a WebGL context and a WebGPU device that a test can break. The packager runs against a file system in memory and a fake `blood` command.
