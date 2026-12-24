# Browser player

The engine plays a game in a browser with the same scenes, controls, sounds and art as in a window. It owns the page, the [Wasm boundary](Wasm.md), the renderer and the packaging. [A game](Game.md) holds no browser package, no page and no case for a browser.

## Build

Run `aionios build --web` in the project. It prints the folder of a static site. The default is under `$XDG_CACHE_HOME/aionios/games` or `~/.cache/aionios/games`. `--out DIR` writes elsewhere, outside the project. `--dev` builds the development library with the [debug label](Build.md#browser).

Serve the folder over HTTP or HTTPS, with `player.mjs` served as JavaScript. Every address in the page is relative, and the page contacts nothing but its own folder. Its icon is part of the page, so no browser looks for one at the root of the server. The page needs none of the headers that isolate it from other origins, such as `Cross-Origin-Opener-Policy`. Chromium starts a new process for a page with that header, which costs 10 ms before the first picture.

[aion.game.build](Game.md#what-the-engine-writes) adds one package to the game for the browser. It holds the two exports, the production or development build kind and the translated [shaders](Shaders.md). It is built with `--release` for `wasm32-unknown-unknown`.

The site is made beside its destination: `index.html`, `style.css`, `player.mjs`, `game.wasm` and the project's files, each under its last name. The page's head asks for the module and the game's `files` at once, so they load side by side. The files of [a look](Game.md#a-look-of-the-games-own) are only named there. The module fetches them when the browser can draw the look. [The checker](Check.md) reads the module's imports and exports, looks for development strings and looks for comments. It also refuses a site whose page or script lacks [the fatal path](Fatal.md#guard). Only a site that passes is put in place, and it is exchanged with the old one in one step, so a visitor never sees half a site. A folder that holds anything the packager did not write, or another game's site, is refused and left alone.

The package's `open` makes the stage and the player, and `aion.web.open` takes them with the game's [wishes](Game.md#wishes-and-answers). The player may be linear, so it can own files. The engine gives it back whenever the page ends: a frame that failed, a scene that refused to open, a browser that lost what the page needs.

## A page

[page.blood](../pkg/web/page.blood) turns browser events into the calls of `aion.scene.Player`. It works out of one animation callback and one box of state.

- **Ask.** The page opens WebGL and asks what it can do before it fetches a file. [A few lines of script](../pkg/web-page/facts.blood) do that while the module still loads. They leave the renderer's name and the sample counts it draws on the canvas as `facts`, and they ask again when lost graphics come back. An answer comes from the browser's graphics process, which works through its tasks in order. Asked after the page was painted for the first time, the questions would wait 25 to 30 ms for that painting. The answer decides whether the files of a look are fetched and what `files.draws_look()` and [`files.is_weak()`](#a-computer-without-a-graphics-chip) say.
- **Load.** The files arrive, the game makes its stage and the player opens, the images are decoded by the browser and go to the GPU. A picture [in strips](Player.md#how-a-scene-loads) is put together there. No decoded copy stays in memory. Pictures, points and indices go in shares of at most 2 MB, and after each share the page asks WebGL for errors. Chromium uses its transfer buffer again only after such a question. Without one it grows the buffer to 16 MB and keeps it.
- **Pictures.** A file that ends in `.png`, `.jpg`, `.jpeg` or `.webp` is decoded the moment it arrives, in [a helper](Wasm.md#a-helper-beside-the-page), so the browser works on it while the game makes its stage. The page knows such a file by its length and a 64-bit hash of its bytes. A texture with the same bytes takes the finished image, and any other texture is decoded when the player shows it. The strips of a WebP picture are such files one by one, so the browser decodes several at the same time. So a picture starts sooner as a file of its own than inside another file. [early.blood](../pkg/web/early.blood) holds this. An image that no texture asked for is closed.
- **Start.** The loading cover goes with the first frame, so the picture is there as soon as the GPU has it. The first frame draws what later ones keep, and the browser then makes ready what an ordinary frame needs. So the page draws a second, ordinary frame at the same tick, and the clock starts after the GPU has finished that one. Until then keys and touches do nothing. A chip that takes seconds for these two frames therefore does not start with a pause.
- **Play.** `update` gets each key, touch and controller change with its time, then the moment of the beat that the browser names in the callback. The callback itself runs a little later, and each time by another amount. A game of 60 steps a second that read the clock there would get no step in one beat and two in the next. `frame` prepares one tick for the size of the view. A frame that changes nothing is not drawn, and a steady frame allocates nothing. At most two pictures are on their way to the graphics chip, so one that takes a little longer than a beat of the display does not cost a whole second beat.
- **Thinner forms.** After the first picture a game with [the standard look](World.md#large-scenes) gets the [thinner versions](Player.md#how-a-scene-loads) of its forms, as it does in a window. [thinning.blood](../pkg/web/thinning.blood) sends the forms to [a twin of the module](Wasm.md#a-helper-beside-the-page) in a worker, so the game plays on meanwhile. When all versions are ready, the page takes one load of about 1 MB with each picture, and after the last one it draws a full picture with them. The worker then ends and its memory goes with it. When there is no worker, or no room for the versions, the page draws every triangle of every form as before and says why among its notes. `data-forms` on the game's element turns to `thin` or `whole` when this is decided. On an M4 Max the forms of [the town](World.md#what-it-costs) are ready after 0.6 s. At 2560 by 1440 in Chromium a picture of it then takes 48 % fewer cycles of the graphics chip, and the page works 0.1 ms longer for its 70 further draws. Only a game that uses `aion.world` has the thinning in its module, which adds about 33 KB to the packed download.
- **Leave.** A hidden page, a stage scrolled out of view, a lost focus and an open settings window stop the callback and release what is held. Coming back starts the clock again at that moment.
- **Lost graphics.** The page seals a recovery tick, uploads everything again, waits for one full frame of that epoch and offers Resume. A frame from before cannot resume play, and a pause the player chose stays. Graphics can also go before the scene has started. Callbacks then go on until two frames are drawn and finished, so the page counts as loaded and offers Resume. Chromium gives the graphics back once. When its graphics process ends a second time on the same page, the page hears nothing more. So the message about the loss also says that a reload helps when the picture stays away. When recovery is used up, the page says so and stops. That is no crash: the session stays open for inspection, and there is no log. A browser whose graphics process has just ended can refuse a shader without a word before it announces the loss. The page counts that as the loss, so it says what happened and recovers the same way. A refusal with words is a broken shader and stops the page with them.

`?scene=docks` in the address opens a scene, and the settings window has a menu of them. A scene that shares the art of the one before keeps it on the GPU. The player hashes the art of both scenes to tell. It does so when the scene changes and not before, so a start hashes nothing.

Models carry an instance number. Two copies of one mesh in a frame need different numbers, and each keeps its own deformation from frame to frame. Send every deformed range when a copy appears, comes back or is asked for in full.

A [crowd](Player.md#drawing-models) is one `drawElementsInstanced`. The page hands the places to the graphics chip once for each picture, 32 bytes a model, straight from the memory of the module.

The page shows the engine's text as HTML, so it refuses assets that carry a text mask.

[renderer.blood](../pkg/web/renderer.blood) draws a plain scene and [a look](Look.md) into a target of its own with [the number of samples that the game asks for](Game.md#smooth-edges), which is four without a word from the game. With one sample a pixel nothing is joined, and the picture is drawn at its place. With [FXAA](Game.md#smooth-edges) two small passes follow: one writes the codes of the screen and their brightness, the other smooths them onto the canvas. The canvas itself has no depth and no antialiasing, so nothing is held twice. The samples of a pixel are joined as light, as on macOS and Linux. A bright display gets the joined light as it is. For a plain display, one more pass writes it onto the canvas as sRGB bytes. A mean of the bytes themselves would draw every edge between a bright and a dark surface too dark. A plain scene keeps its light in half floats. In a browser that cannot draw four samples of them it keeps four samples of sRGB bytes, which most browsers turn into light before they join them. Firefox 157 on macOS does not. [state.blood](../pkg/web/state.blood) remembers the program, buffers, pictures and rules that the context holds and leaves out every call that would change nothing. The places of all crowds lie in one buffer, and a vertex array points at the first place of its crowd. It remembers that place too. So a crowd that starts where it started before takes two calls, one to bind its vertex array and one to draw it.

A picture that is drawn smaller than it is takes its color from smaller copies of itself. [levels.blood](../pkg/web/levels.blood) draws them with the shader that the Mac uses, once before the first frame that needs them. The browser's own `generateMipmap` rounds in another way, which made a scene a little darker than on the Mac. While a copy is drawn, the texture shows the shader only the copy above it. ANGLE on Vulkan, which Chromium also draws with in software, gives black copies otherwise.

[easel.blood](../pkg/web/easel.blood) holds the pictures of a look. Each is made when a pass first draws into it. Until then a pass that keeps its picture leaves it at one cleared texel, so the shadow maps for moving things take memory only once something moves. A shadow map has 16 bits a depth, as on macOS and Linux. A picture of a fixed size stays when the window changes. The smaller copies of a look's picture come from `generateMipmap`, because they hold light in half floats, where its rounding does not show. Paints with the same shaders and the same inputs share one program, so the seven passes that cast the shadows of [the standard look](World.md) compile one.

[figure.blood](../pkg/web/figure.blood) holds [the lists that a shader reads at any place](Shaders.md#targets): the joints of the posed figures, the actors and the clips. Each lies in a picture of four numbers a texel, which is 2,048 texels wide and doubles its height when a frame needs more. The clips are written once, while the scene loads. The others are written once a picture, through a buffer of the graphics, so the page does not wait while the last picture is still drawn from them.

### Depth

A `reversed` pass counts depth from 0 far away to 1 near, because a float has its finest steps near 0. WebGL maps the depths of a shader from -1 to 1, which moves the far ones away from 0. `EXT_clip_control` turns that off. Chromium 160, Firefox 160 and WebKit 27.2 have it on macOS. The page then takes the line that makes the range from -1 to 1 out of each vertex shader. In a browser without the extension the line stays.

Two surfaces that face the camera 1 cm apart keep their order at these distances, with the nearest visible point at 10 cm:

| Drawn by | With the extension | Without it |
| --- | --- | --- |
| Chromium 160 on an M4 Max | 1,600 m, the farthest tried | 800 m |
| SwiftShader | 1,600 m, the farthest tried | 200 m |

[Extended output](WebOutput.md) goes to a second canvas when the display and the browser pass the test. The browser decides when a frame is shown. F8 and the VSync button keep the player's [request](Present.md#vsync) per site and `appId`, and it is off by default.

In a development build, a player that records offers a button that saves a [take](Capture.md#record-once) across scene changes. [record.blood](../pkg/web/record.blood) holds all of it. A development page also [times its pictures](Profiling.md#in-the-browser) on the graphics chip. Both hang on `turn_in_development` in [develop.blood](../pkg/web/develop.blood), which needs [`aion.build.Dev`](Build.md#the-dev-token). The generated package calls that function in a development build and `turn` in a production build, so a game does not choose. A service could not carry the recorder, because a service function cannot take the page's own player type. The page keeps no state for the recorder: the button is found by its `id`, and the callback that frees a downloaded take carries its handle.

## Fewer effects on a slow chip

The page says how many effects it asks for. The game gets the answer in `Viewport.tier` with every frame, and with its reason as [`FullEffects`](Game.md#wishes-and-answers).

| `Viewport.tier` | The player reads | Chosen by itself | Pixels drawn at most |
| --- | --- | --- | --- |
| `Full` | High | On a computer with a graphics chip | 8,400,000 |
| `Light` | Medium | On a phone or a tablet, known by its main pointer: the page asks for `(pointer: coarse)` | 2,100,000 |
| `Bare` | Low | On a computer without a graphics chip, known by the name of the renderer | 900,000, and 300,000 without a chip |

Only facts decide. The page measures no speed, so the same device always gets the same picture.

The settings window has the choice as `Picture quality`, first under `Display`: Automatic, High, Medium and Low. Automatic is the table above, and a line below says what it means here. A game writes nothing for it. The choice is there when the look says that it reads the tier, with `Look.tiers`, as [the standard look](World.md) does. With any other game it would change nothing, so it is hidden.

A choice works at once: the page loads the scene again, and the game plays on from where it was once two pictures have been drawn. So a slow first picture is no pause, and the same holds for a scene that brings other art. The browser keeps it for each site and `appId`, like the VSync choice.

## Antialiasing

The settings window has `Antialiasing` below the picture quality: Automatic, Off, FXAA and the numbers of samples that the browser draws. Automatic is [what the game asks for](Game.md#smooth-edges), and Off at the picture quality Low. The line below says what it means here and why. A choice of the player counts at every picture quality.

It works as the picture quality does, except that a choice that draws the same picture loads nothing. The browser keeps it once a picture with it was drawn. F7 stays with the browser, because Firefox moves through text with it. When the browser reports `OUT_OF_MEMORY` for the picture, the page takes [the next lighter way](Present.md#antialiasing), and the line below the choice says so. The choice is hidden in a game with `wish(.SmoothEdges, .Off)`.

## A computer without a graphics chip

A browser without a usable graphics chip draws WebGL on the processor. `failIfMajorPerformanceCaveat` does not reveal that: Chromium gives a context with it all the same. So the page takes the name of the renderer from `WEBGL_debug_renderer_info` and looks for `SwiftShader`, `llvmpipe`, `softpipe`, `Basic Render` and `Software`. A browser that does not tell the name counts as one with a chip.

Such a page tells the game two things. `files.is_weak()` is true, so the game can make [a scene with few triangles](Game.md#a-look-of-the-games-own). `files.draws_look()` is false, and the page fetches none of a look's files. A game that hands over a look all the same, as every game with [the standard look](World.md) does, gets it drawn.

`Viewport.tier` is `Bare` there unless the player chooses more. With `Bare` a page does these things, with a graphics chip too:

- It draws a small picture, and the browser scales it up to the stage.
- It smooths no edges unless [the player asks for it](#antialiasing), because four samples a pixel cost more than the pixels themselves. The report for `SmoothEdges` says so.
- It computes the light of a plain model at each corner, not at each pixel, with the two corner shaders in [web.blood](../pkg/shaders/web.blood). A crowd keeps its light at each pixel, because its cost lies in the corners: with 100,000 birds the same change saved less than 1 percent.
- It reads a picture from one of its sizes, does not blend two sizes and leaves out the anisotropic filter, so ground seen at a low angle is softer. The game hears that as `AnisotropicFiltering`.
- Its shaders take [the simple way](Shaders.md#a-simple-way-for-a-slow-chip), and [the standard look](World.md#on-a-slow-chip) leaves out most of its effects.

The settings window says `Simple picture. This browser draws without a graphics chip` where that is so. Rules, controls and sound stay the same.

One thread of SwiftShader hands out every triangle, draw and clear, and the others work out the pixels. In a game with many triangles that one thread is busy all the time and the others less than half of it. So fewer corners, fewer copies of a form and fewer shadow maps make such a game faster. A part that another one hides costs as much as one that is seen. On an Apple M4 Max, with a picture of 730x411:

| What a picture draws | Milliseconds |
| --- | --- |
| A form with 128,000 corners | 2.4 |
| 256 boxes, as copies of one form | 3.2 |
| The same boxes as 256 draws | 2.8 |
| The same boxes as one list of triangles | 0.3 |
| A shadow map of 2048x2048 that holds next to nothing | 1.2 |
| One of 1024x1024 | 0.35 |

### Light once for each pixel

The light of [the standard look](World.md) is long, and SwiftShader would work it out for every surface over a pixel. So the page first draws what each surface is made of, 16 bytes a pixel, and then lights every pixel once in one draw. [once.blood](../pkg/web/once.blood) does it with the two shader halves that [a paint names in `once`](Look.md#light-once-for-each-pixel).

- **What takes part.** The solid models before the first blended draw of a pass that is as large as the screen, when at least 16 draws share the halves. With fewer, two more passes cost more than they save.
- **What does not.** Glass, a paint with a shader of its own and everything after the first blended draw are drawn as with a chip, afterwards and against the same depths.
- **When it is off.** With a graphics chip, where nothing changes, with a choice of four samples a pixel or more, and in a browser without `EXT_color_buffer_float`. Every surface is then lit where it is drawn.
- **Memory.** 20 bytes a pixel, 5.7 MiB for a picture of 730x411. It is ordinary memory on such a computer.

The normal, the colour and the roundness are kept in a few bits each, so a pixel can differ by 2 of 255 from the one that is lit where it is drawn. The last two sheets of the picture also take [a short formula](Shaders.md#a-simple-way-for-a-slow-chip) for the colours of the display, which is less than a quarter of one step away from the exact one.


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

The sound starts off, because a browser lets a page sound only after a press. The page's switch, and the key of the `Sound` role, turn it on and off and tell the player through `aion.scene.Player.tell` how it went. When the sound could not start, the next press tries again. Without `AudioContext` the page's button is off for good.

Space and Enter on a page button that has the keyboard's focus press that button. The game does not get them, even when it uses them itself.

Typed text comes from `KeyboardEvent.key`, so it follows the layout of the person's keyboard, with Shift, AltGr and Option. It reaches a game as [`Input.Text`](Player.md#typed-text), and the page consumes a letter only when the game took it.

- A held key types again each time the browser repeats it.
- A dead key types nothing: the browser calls it `Dead`. The next key types what the browser then says it means. That is the letter with its accent where the browser composes outside a text field, and the plain letter where it does not.
- An input method, as for Chinese or Japanese, writes only into a text field. The page has none, so its keys type nothing, and a phone shows no keyboard.
- A key with Control or Command types nothing, unless `AltGraph` is held too. Windows reports AltGr as Control and Alt together.

A game with [words of its own](Look.md#words-of-the-games-own) draws its letters and buttons in the picture, and the page makes room for them:

- The page's score, banner and hint leave the picture. They stay in the page for a screen reader, with the text of `Frame.hud`.
- The tools move from the picture to the page's head. Restart and Pause show there only while the keyboard has them in focus, because the game draws its own.
- A drawn button is pressed with a mouse, a finger or a pen: down and up on the same button counts as its key.
- The keys of the `Sound` and `Bright` roles, and the buttons drawn for them, work the page's own switches. The game sees them in `Viewport.audible` and `Viewport.hdr`. `hdr` is true when this frame goes to [extended output](WebOutput.md).

A game draws its letters in proportion to the picture. On a stage narrower than 640 or lower than 340 CSS pixels, such as a phone's, they would be too small to read or to touch. The page then keeps its own words and tools and passes `Viewport.words` as false. Turning the phone or changing the window's size changes this at once.

Controllers are read once per callback, before time advances. Each of four slots reports a connection, changes and a loss. A new controller in a slot ends the old one's holds first. After the page was away, a slot must be read again before it counts. A controller without the standard layout is counted and not used, and the settings window says so, as it does when the browser gives no access.

## Play a packaged game in Chromium

```sh
BLOOD_PKG_ALLOW_LOCAL=1 blood run aion.game.trial.main -- web FOLDER CHROMIUM
```

[aion.game.trial](Game.md#try-all-six-programs) makes the site of [the sample](../pkg/game-sample/sample.blood) in `FOLDER`, in production and in development. It then plays both scenes in the headless Chromium at `CHROMIUM`, on a plain and on a bright display. It waits for the first frame, reads the page's words, refuses a production page with a recorder and a development page without one, presses a key, waits until the game counted it and saves a picture. It opens no port: the browser is driven over a pipe, which also hands it the site's files. An error in the page's console fails the run. So does a page that answers a display with anything but the picture it should get, and the run ends with the page's own reason. A bright display has two right answers. The page gets extended output, or the browser [refuses it](WebOutput.md#browsers-that-refuse). After a refusal the page has to name the reason, keep it until the end and show the picture of the plain display, whose light in the middle of the page may differ by 3 of 255. When the browser took the page's graphics with it, the trial clicks Resume and plays on. A page whose browser lost its graphics process twice may never get them back and is told nothing. The driver reads the browser's error output for this, ends the browser after the second death, and the trial fails with the browser's words about both. The browser also ends as soon as the program that drives it is gone, however that ended. The trial then does the same with [the player that dies](../pkg/fatal_die_web/die.blood). Each of its scenes dies on a key: by a failure, a trap, memory that runs out and a stack overflow. A frame that comes a second late interrupts play, so the trial resumes and presses the key again until the page has stopped. The trial reads the message and the reason, clicks Save log, compares the file's lines and fails when the page asked the network for anything while it saved. A copy of the site without `game.wasm` has to say that the game could not start.

[aion.web.driver](../pkg/web-driver/driver.blood) is the part that drives the browser, and a game can play its own site with it. `Chromium.open(site, display)` starts the browser on the folder that `aionios build --web` wrote. `expect` waits for the page's answer about a display and refuses a wrong one. For a bright display that the browser refused it returns the reason. `until` waits for words on the page, `until_tick` for a tick of the game and `until_restart` for a tick below the one it is given. `until_stopped` waits for a page that stopped and returns its reason, `stops_before` does the same and gives up when the page shows the given words, and `requests` counts what the page has asked for. `watch` waits for anything else that the page's HTML can tell. Every other wait fails with the page's reason when the page stops. A picture can take longer than the game lets a frame take, so a run that goes on after one may have to be resumed first. `hold`, `release` and `press` send keys, `click` clicks an element by its `id`, `picture` returns a PNG, `see` counts its colours and measures its light, and `save` clicks a button and returns the file that it downloads. `recorder` tells whether the page of a game that records offers its recorder, and fails when that does not fit the kind of build. `Drawing.Software` gives the same picture on every machine. `Drawing.Hardware` uses the machine's own graphics.

The sample of [a look](Look.md#the-sample) has a page of its own, [aion.web_lantern](../pkg/web_lantern/page.blood). It draws the sample with the page's renderer, reads the light back and names every pixel that is wrong. It then draws the toys of [the standard look](World.md) and holds them against [the picture](../pkg/world-toys/toys.png) that macOS and Linux are held to. At most 32 of its 4,096 texels may be more than 2 of 255 away, because a renderer without a chip places edges on a coarser grid. An M4 Max misses none. SwiftShader misses 22, on the outlines of the round shapes and beside them, where the shade in the corners follows the outline. The same toys then show shade in corners, a blurred distance, a lamp and a shader of the game's own, each where it should and nowhere else. That has to hold with every sample count of the browser and with one sample a pixel. Then it draws ten thousand small triangles. The processor works out which samples of every pixel they cover, and the page names each pixel whose joined light is another, for every sample count of the browser, on a bright display and on a plain one. It also draws [the solids](../pkg/scene-sample/solids.blood) with and without [hidden back faces](Player.md#hidden-back-faces) and compares the two pictures pixel by pixel. A chip changes no pixel. SwiftShader lets a sliver of a back face show through at the outline of a shape, so a pixel there may change by 0.05 of full light. It smooths the triangles and the sample with FXAA, works out on the processor what the shader must give, and names each pixel that is more than 1 of 255 away. Figures bent by their joints have to look like the same forms bent beforehand, by day and under a lamp. Last it finds how far two surfaces 1 cm apart keep their order, with `EXT_clip_control` and without it, and fails below 100 metres:

```sh
BLOOD_PKG_ALLOW_LOCAL=1 blood run aion.game.trial.main -- lantern FOLDER CHROMIUM
```

The trials are not part of `blood test`, because they build and need a browser. Run them after a change to the script, the page or the packager.

## Tests

`blood test pkg/web pkg/game-build pkg/web-driver pkg/web-page pkg/wasm pkg/scene` needs no browser. [A small browser written in Blood](../pkg/web/fake_tests.blood) stands behind the bridge: it has elements, promises, a WebGL context and a WebGPU device that a test can break. The packager runs against a file system in memory and a fake `blood` command.
