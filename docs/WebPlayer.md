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
- **Thinner forms.** A game with [the standard look](World.md#large-scenes) gets the [thinner versions](Player.md#how-a-scene-loads) of its forms, as it does in a window. [thinning.blood](../pkg/web/thinning.blood) sends the forms to [a twin of the module](Wasm.md#a-helper-beside-the-page) in a worker. For a [full](World.md#large-scenes) form it only cuts the parts and finds the solid box, and it does not start when all forms are full, `open` and small. It starts after the first picture and works while the game plays. When the versions are ready, the page takes one load of about 1 MB with each picture, and after the last one it draws a full picture with them. The worker then ends and its memory goes with it. When there is no worker, or no room for the versions, the page draws every triangle of every form as before and says why among its notes. `data-forms` on the game's element turns to `thin` or `whole` when this is decided. On an M4 Max the forms of [the town](World.md#what-it-costs) are ready after 0.6 s. At 2560 by 1440 in Chromium a picture of it then takes 48 % fewer cycles of the graphics chip, and the page works 0.1 ms longer for its 70 further draws. On [an Apple chip](Player.md#how-a-scene-loads), which the page knows by its name, the smallest forms come back first, while the images are decoded, and the first picture waits for them and draws them thin. On an M4 Pro the town's page then starts to play after 288 ms instead of 236, and the browser's graphics process holds 733 MB instead of 883. Only a game that uses `aion.world` has the thinning in its module, which adds about 33 KB to the packed download.
- **Leave.** A hidden page, a stage scrolled out of view, a lost focus and an open settings window stop the callback and release what is held. Coming back starts the clock again at that moment.
- **Lost graphics.** The page seals a recovery tick, uploads everything again, waits for one full frame of that epoch and offers Resume. A frame from before cannot resume play, and a pause the player chose stays. Graphics can also go before the scene has started. Callbacks then go on until two frames are drawn and finished, so the page counts as loaded and offers Resume. Chromium gives the graphics back once. When its graphics process ends a second time on the same page, the page hears nothing more. So the message about the loss also says that a reload helps when the picture stays away. When recovery is used up, the page says so and stops. That is no crash: the session stays open for inspection, and there is no log. A browser whose graphics process has just ended can refuse a shader without a word before it announces the loss. The page counts that as the loss, so it says what happened and recovers the same way. A refusal with words is a broken shader and stops the page with them.

`?scene=docks` in the address opens a scene, and the settings window has a menu of them. A scene that shares the art of the one before keeps it on the GPU. The player hashes the art of both scenes to tell. It does so when the scene changes and not before, so a start hashes nothing.

Models carry an instance number. Two copies of one mesh in a frame need different numbers, and each keeps its own deformation from frame to frame. Send every deformed range when a copy appears, comes back or is asked for in full.

A [crowd](Player.md#drawing-models) is one `drawElementsInstanced`. The page hands the places to the graphics chip once for each picture, 32 bytes a model, straight from the memory of the module.

The page shows the engine's text as HTML, so it refuses assets that carry a text mask.

[renderer.blood](../pkg/web/renderer.blood) draws a plain scene and [a look](Look.md) into a target of its own with [the number of samples that the game asks for](Game.md#smooth-edges), which is four without a word from the game. With one sample a pixel nothing is joined, and the picture is drawn at its place. With [FXAA](Game.md#smooth-edges) two small passes follow: one writes the codes of the screen and their brightness, the other smooths them onto the canvas. The canvas itself has no depth and no antialiasing, so nothing is held twice. Every pixel on it is opaque, so it keeps the browser's premultiplied alpha. Without that, Chromium 160 on macOS holds one more copy of the canvas, which is 14 MB at 2560 by 1440 pixels. The samples of a pixel are joined as light, as on macOS and Linux. A bright display gets the joined light as it is. For a plain display, one more pass writes it onto the canvas as sRGB bytes. A mean of the bytes themselves would draw every edge between a bright and a dark surface too dark. A plain scene keeps its light in half floats. In a browser that cannot draw four samples of them it keeps four samples of sRGB bytes, which most browsers turn into light before they join them. Firefox 157 on macOS does not. [state.blood](../pkg/web/state.blood) remembers the program, buffers, pictures and rules that the context holds and leaves out every call that would change nothing. The places of all crowds lie in one buffer, and a vertex array points at the first place of its crowd. It remembers that place too. So a crowd that starts where it started before takes two calls, one to bind its vertex array and one to draw it.

A picture that is drawn smaller than it is takes its color from smaller copies of itself. [levels.blood](../pkg/web/levels.blood) draws them with the shader that the Mac uses, once before the first frame that needs them. The browser's own `generateMipmap` rounds in another way, which made a scene a little darker than on the Mac. While a copy is drawn, the texture shows the shader only the copy above it. ANGLE on Vulkan, which Chromium also draws with in software, gives black copies otherwise. For the picture of a form with [holes](Look.md#holes) a second pass goes from the smallest copy to the largest and gives each see-through texel the color of the copy below. Its shaders are translated only for a scene that has such a form.

[easel.blood](../pkg/web/easel.blood) holds the pictures of a look. Each is made when a pass first draws into it. Until then a pass that keeps its picture leaves it at one cleared texel, so the shadow maps for moving things take memory only once something moves. The last pass draws straight onto the canvas. A frame with [sprites in front](Look.md) needs the light first, so the first such frame adds one picture of the screen in half floats, which then stays. Where the page shows the words, the programs for it are linked while the scene loads. A shadow map has 16 bits a depth, as on macOS and Linux. A picture of a fixed size stays when the window changes. The smaller copies of a look's picture come from `generateMipmap`, because they hold light in half floats, where its rounding does not show. Paints with the same shaders and the same inputs share one program, so the seven passes that cast the shadows of [the standard look](World.md) compile one.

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

The settings window has `Antialiasing` below the picture quality: Automatic, Off, FXAA, [TAA](Game.md#taa) in a scene that can join its last pictures, and the numbers of samples that the browser draws. Automatic is [what the game asks for](Game.md#smooth-edges), and Off at the picture quality Low. The line below says what it means here and why. A choice of the player counts at every picture quality.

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

With SwiftShader on an Apple M4 Max, in a page of 1308x898, a scene of 73,000 triangles costs 1,270 million instructions a picture. The pixels take about half of that, so a game gains as much from parts that hide each other, drawn from near to far, as from fewer triangles.

## When the game stops

A trap, a failure that the player returns, an error of the script and memory that the browser refuses stop the page for good. The page then covers the stage in the style it has for lost graphics, and says three things:

- **What happened.** `The game stopped because of an error. Reload the page to start a new run.`, or `The game could not start. Reload the page to try again.` before the first frame.
- **Why.** The reason that the player or the script gave, `An internal error stopped the game.` for a trap, or `The browser has no memory left for the game.`
- **Save log.** A link that downloads [the log](Fatal.md#what-each-platform-gives) as `<appId>-<start>.log`.

The log is made in the page at that moment and lies in its memory until the player saves it. The page sends nothing and asks for nothing. The log names the page's address without its query, because a query can carry something about the player. A page that has stopped takes no more input, closes its settings window and turns its buttons off.

The packager writes the build kind and the pinned engine revision into the page, as `data-build` and `data-engine` next to `data-app`, and the script reads them from there. A module that never loaded has a log too.

A browser that ends the whole tab, because the computer has no memory or the tab hangs, shows its own page and leaves nothing of the game's.

## Input

A key is a `KeyboardEvent.code`. The page hands each one to the player and consumes it only when the player took it. It then owns that key until it is released, even when a modifier or the focus changes. Repeats go to [the interface](Player.md#the-interface) while one of its windows is open and are ignored otherwise. A mouse, a finger or a pen on the picture is an `Input.Pointer`, which works the buttons of the interface and else reaches the game. Each button below the stage captures one pointer, so two fingers work, and a lift is told from a cancelled touch.

Event times are the browser's, in microseconds of the page's clock. A missing time, or one more than a millisecond ahead, becomes the time the event was seen.

The sound starts off, because a browser lets a page sound only after a press. The page's switch, and the key of the `Sound` role, turn it on and off and tell the player through `aion.scene.Player.tell` how it went. When the sound could not start, the next press tries again. Without `AudioContext` the page's button is off for good.

Space and Enter on a page button that has the keyboard's focus press that button. The game does not get them, even when it uses them itself.

Typed text comes from `KeyboardEvent.key`, so it follows the layout of the person's keyboard, with Shift, AltGr and Option. It reaches a game as [`Input.Text`](Player.md#typed-text), and the page consumes a letter only when the game took it.

- A held key types again each time the browser repeats it.
- A dead key types nothing: the browser calls it `Dead`. The next key types what the browser then says it means. That is the letter with its accent where the browser composes outside a text field, and the plain letter where it does not.
- An input method, as for Chinese or Japanese, writes only into a text field. The page has none, so its keys type nothing, and a phone shows no keyboard.
- A key with Control or Command types nothing, unless `AltGraph` is held too. Windows reports AltGr as Control and Alt together.

Nothing of the page lies over the picture while a game plays. [The interface](Player.md#the-interface) of a game that has it draws all words there, those of the game and the pause window. Around it the page keeps what a browser needs:

- Sound, full screen and pause are in the page's head, because a browser gives sound and full screen only after a press on the page, and a phone has no key for a pause.
- The controls stand below the stage as buttons with their keys, and as large ones on a phone.
- The window behind the button at the top right has the scene, the keys and the display settings.
- A cover lies over the stage while the game loads and when the graphics are lost.

Letters and buttons keep a size that can be read and touched. On a small stage, such as a phone's, a unit of the interface is 0.8 CSS pixels: text is 13.6 pixels high, a button 36, and the next button is 47 away. On a stage lower than 352 pixels it is a 440th of the height, so a pause window of six buttons still fits. `Viewport.least` carries that size.

Controllers are read once per callback, before time advances. Each of four slots reports a connection, changes and a loss. A new controller in a slot ends the old one's holds first. After the page was away, a slot must be read again before it counts. A controller without the standard layout is counted and not used, and the settings window says so, as it does when the browser gives no access.

## Look at a packaged game

`aionios build --web` writes the site. Serve its folder from any web server and open it, on a plain and on a bright display. A bright display has two right answers: the page gets extended output, or the browser [refuses it](WebOutput.md#browsers-that-refuse) and the page names the reason.

A page whose browser lost its graphics process twice may never get them back and is told nothing.
