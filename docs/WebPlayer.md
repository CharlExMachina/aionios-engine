# Browser player

The engine plays a game in a browser with the same scenes, controls, sounds and art as in a window. It owns the page, the [Wasm boundary](Wasm.md), the renderer and the packaging. [A game](Game.md) holds no browser package, no page and no case for a browser.

## Build

Run `aionios build --web` in the project. It prints the folder of a static site. The default is under `$XDG_CACHE_HOME/aionios/games` or `~/.cache/aionios/games`. `--out DIR` writes elsewhere, outside the project. `--dev` builds the development library with the [debug label](Build.md#browser).

Serve the folder over HTTP or HTTPS, with `player.mjs` served as JavaScript. Every address in the page is relative, and the page contacts nothing but its own folder. Its icon is part of the page, so no browser looks for one at the root of the server. The page needs none of the headers that isolate it from other origins, such as `Cross-Origin-Opener-Policy`. Chromium starts a new process for a page with that header, which costs 10 ms before the first picture.

Web hosts pack `game.wasm` as they send it. One that takes a file packed ahead, with `precompressed br gzip` in Caddy or `brotli_static on;` in nginx, sends the output of `brotli -q 11 game.wasm`, which is smaller still:

| Kilobytes to fetch | Plain | gzip | Brotli, level 5 | Brotli, level 11 |
| --- | --- | --- | --- | --- |
| [Marble](../pkg/world-sample/sample.blood) | 1,287 | 481 | 431 | 374 |
| A game on `aion.world` with only a floor | 930 | 337 | 300 | 261 |
| [Sample](../pkg/game-sample/sample.blood), a plain scene | 846 | 323 | 290 | 253 |

[aion.game.build](Game.md#what-the-engine-writes) adds one package to the game for the browser. It holds the two exports and the production or development build kind. It is built with `--release` for `wasm32-unknown-unknown`. The translated [shaders](Shaders.md) come to the finished module as [a section of their own](Wasm.md#texts-of-a-module).

The site is made beside its destination: `index.html`, `style.css`, `player.mjs`, `game.wasm` and the project's files, each under its last name. The page's head asks for the module and the game's `files` at once, so they load side by side. [The checker](Check.md) reads the module's imports and exports, looks for development strings and looks for comments. It also refuses a site whose page or script lacks [the fatal path](Fatal.md#guard). Only a site that passes is put in place, and it is exchanged with the old one in one step, so a visitor never sees half a site. A folder that holds anything the packager did not write, or another game's site, is refused and left alone.

The package's `open` makes the stage and the player, and `aion.web.open` takes them with the game's [wishes](Game.md#wishes-and-answers).

### What a page leaves out

A shipped page holds the code and the shaders that its game can use, and no others. A game says nothing for it. The build finds out from three things:

- **What the game's code writes.** The build reads every source of the game before the compiler starts and looks for the words of [uses.blood](../pkg/world/uses.blood), such as `glass`, `lamp` or `blur`. When a word stands nowhere, its line in that file becomes `false`. The compiler then leaves out the code behind it, and no paint asks for its shaders.
- **What the scenes show.** [The program that compares the scenes with the shaders](Look.md#when-a-look-does-not-fit) makes the stage of the game and sees every scene as the page will: its look, the look for [joined pictures](Look.md#a-picture-with-a-past), its meshes and its movers. It lists the shaders that these need. No picture is drawn for this, so the list is the same on every computer.
- **What the game names.** The shaders of letters and shapes are in the page when the game [names `aion.ui`](Ui.md).

A shipped program for macOS or Linux leaves out the same code and the same shaders. Its shaders lie in [a file of their own](Shaders.md#how-a-build-gets-them).

What the player, the screen or the browser can choose stays in every page: each way to [smooth edges](#antialiasing), each step of the picture quality, a plain display and a bright one. A page made with `--dev` and a game started with `aionios run` hold everything, because such a game changes all the time, and a word that comes or goes would make it wait for the compiler.

A game that lists no `aion.world` and names no `look.shaders` in its `aionios.json` has no look, and its page holds no code for looks either. The build knows this before the compiler starts, so it provides `aion.web.Looks.Bare` to the page in the place of `aion.web.Looks.Worn`. If a scene of such a game shows a look all the same, the page says what to list.

#### The words

A word counts wherever it stands on its own: `world.lamp(…)`, `r#lamp`, `Form { glass: true }`, in a text or in a comment. A word that means something else costs a few KB and never a picture. The last column is the code alone, packed with gzip. The shaders behind a word come on top.

| Word | Without it the page leaves out | Code |
| --- | --- | --- |
| `influences` | [Figures](World.md#figures) and their clips | 16 KB |
| `lamp`, and `lamp_shadows` with it | [The shadows of lamps](World.md#shadows-of-lamps) | 10 KB |
| `lamp` and `shader` | The sorting of lamps. A [shader of a game's own](World.md#a-shader-of-your-own) reads the lamps even where none shines | 4 KB |
| `mover` | [Models that the chip moves](World.md#models-that-the-chip-moves) | 5 KB |
| `glass` | Glass | 3 KB |
| `glass` and `tinted_light` | [Light through glass](World.md#light-through-glass) | 13 KB, and 17 KB with `lamp` |
| `holes` | Holes | 1 KB |
| `blur` and `tune` | The blur of what is out of focus | 1 KB |

`style`, `anchor` and `light` work the same way. A page without these three words leaves out the paints of a [style](World.md#style). `lent` is no word of a game. Only the program that [records takes and makes movies](Capture.md) borrows the values of a world, so no shipped game holds the code for it.

[The marble](Game.md#play-a-sample) uses all of these but figures, lamp shadows and light through glass.

The sources are those of the game's own packages, those of every library that is not the engine's, and those of an engine package that itself uses `aion.world`. So the word is in reach whether a game lights a lamp in a struct, a closure, a trait, a service or a library from elsewhere. Blood reaches a field or a function only by its name and has no macros.

One thing could name a field without its word: a deriver that goes through the fields of a type. Each one gives back a `DerivePlan`, so that word in a source keeps everything. No type of `aion.world` with one of these fields can be unpacked from bytes. `aion.world.Style` can be [tuned by its name](Tune.md), so `tune` counts for each effect that a word of it turns on. Whoever adds another such way adds its word to the table.

#### A line for another effect

A line is a constant whose name in small letters is the word:

```blood
const HOLES: bool = true
const LAMP: bool = true
const SHADER: bool = true

const LAMPS: bool = LAMP || SHADER
```

The code of the effect asks for the constant, as in `if aion.world.uses.HOLES`. An effect that hangs on several words has a constant of its own below them. A paint that is never drawn without its word says so with `idle`. An engine package has a table of its own when it holds a `uses.blood` with its own namespace, and an engine function that turns an effect on by another name needs that name in the table.

The compiler sees the constants only when the package with the table lies in the workspace as a folder. So the build [copies such a package](Game.md#what-the-engine-writes) out of the project's `package.lock`, together with every library that depends on it or shares the start of its name, as `far.deep` does with `far`. [uses.blood](../pkg/game-build/uses.blood) of the build finds the words, [copies.blood](../pkg/game-build/copies.blood) makes the folders and [shaders.blood](../pkg/web-page/shaders.blood) lists what a scene needs. The shaders are written into the finished module, so the compiler and the list work at the same time.

## A page

[page.blood](../pkg/web/page.blood) turns browser events into the calls of `aion.scene.Player`. It works out of one animation callback and one box of state.

- **Ask.** The page asks WebGPU for the fast adapter and then for a device, while the files are on their way. It asks the device for the adapter's largest pictures and buffers, so a scene that fits on the chip fits in the page. It also asks for `dual-source-blending` where the adapter has it, because coloured [glass](Look.md#glass) needs it. A browser that gives no adapter, or one that draws on the processor, ends the start with [one sentence](#what-a-browser-needs).
- **Load.** The files arrive, the game makes its stage and the player opens, the images are decoded by the browser and go to the GPU. A picture [in strips](Player.md#how-a-scene-loads) is put together there. No decoded copy stays in memory.
- **Pipelines.** The page asks for all pipelines of the scene at once, except for those of [late paints](Look.md#what-a-look-holds), while the images are still being decoded. The browser compiles them side by side, away from the page's own thread, and the first picture waits for the last one. Paints with the same shaders and the same inputs share one pipeline, so the seven passes that cast the shadows of [the standard look](World.md) compile one. Pipelines may also share their shaders and differ only in the side they hide or the format they write. The page asks for one of each kind first and for its twins last, so the browser compiles no text twice at the same moment. Safari 27.2 compiles the pipelines one after the other. For the second pipeline of a shader module it writes a slightly different Metal text, which Metal compiles anew. So a module serves each pipeline layout once, a twin gets modules of its own, and Metal knows its text again. The modules are gone when all pipelines are asked for. On an M4 Max a small game plays 7 s after a first visit begins there, and after 13 s with one module for each shader.
- **Pictures.** A file that ends in `.png`, `.jpg`, `.jpeg` or `.webp` is decoded the moment it arrives, in [a helper](Wasm.md#a-helper-beside-the-page), so the browser works on it while the game makes its stage. The page knows such a file by its length and a 64-bit hash of its bytes. A texture with the same bytes takes the finished image, and any other texture is decoded when the player shows it. The strips of a WebP picture are such files one by one, so the browser decodes several at the same time. So a picture starts sooner as a file of its own than inside another file. [early.blood](../pkg/web/early.blood) holds this. An image that no texture asked for is closed. [Plain pixels](Player.md#how-a-scene-loads) go straight to the GPU and wait for nothing.
- **Start.** The loading cover goes with the first frame, so the picture is there as soon as the GPU has it. The first frame draws what later ones keep, and the browser then makes ready what an ordinary frame needs. So the page draws a second, ordinary frame at the same tick, and the clock starts after the GPU has finished that one. Until then keys and touches do nothing. A chip that takes seconds for these two frames therefore does not start with a pause.
- **Play.** `update` gets each key, touch and controller change with its time, then the moment of the beat that the browser names in the callback. The callback itself runs a little later, and each time by another amount. A game of 60 steps a second that read the clock there would get no step in one beat and two in the next. `frame` prepares one tick for the size of the view. A frame that changes nothing is not drawn, and a steady frame allocates nothing. At most two pictures are on their way to the graphics chip, so one that takes a little longer than a beat of the display does not cost a whole second beat.
- **Thinner forms.** A game with [the standard look](World.md#large-scenes) gets the [thinner versions](Player.md#how-a-scene-loads) of its forms, as it does in a window. [thinning.blood](../pkg/web/thinning.blood) sends the forms to [a twin of the module](Wasm.md#a-helper-beside-the-page) in a worker. For a [full](World.md#large-scenes) form it only cuts the parts and finds the solid box, and it does not start when all forms are full, `open` and small. It starts after the first picture and works while the game plays. When the versions are ready, the page takes one load of about 1 MB with each picture, and after the last one it draws a full picture with them. The worker then ends and its memory goes with it. When there is no worker, or no room for the versions, the page draws every triangle of every form as before and says why among its notes. `data-forms` on the game's element turns to `thin` or `whole` when this is decided. On an M4 Max the forms of [the town](World.md#what-it-costs) are ready after 0.6 s. On [an Apple chip](Player.md#how-a-scene-loads), which the page knows by the vendor of its WebGPU adapter, the smallest forms come back first, while the images are decoded, and the first picture waits for them and draws them thin. Only a game that uses `aion.world` has the thinning in its module, which adds about 33 KB to the packed download.
- **Leave.** A hidden page, a stage scrolled out of view, a lost focus and an open settings window stop the callback and release what is held. Coming back starts the clock again at that moment.
- **Lost graphics.** The page seals a recovery tick, asks for a new device, uploads everything again, waits for one full frame of that epoch and offers Resume. A frame from before cannot resume play, and a pause the player chose stays. Graphics can also go before the scene has started. Callbacks then go on until two frames are drawn and finished, so the page counts as loaded and offers Resume. When recovery is used up, the page says so and stops. That is no crash: the session stays open for inspection, and there is no log. An error that the device reports for a call is a fault of the page and stops it with the browser's words.

`?scene=docks` in the address opens a scene, and the settings window has a menu of them. A scene that shares the art of the one before keeps it on the GPU. When the scene changes, the player lays the art of both side by side and compares it byte by byte, down to the first difference. Art with a stream that the game [pours](Look.md#pouring-a-large-stream) counts as different and is loaded again.

Models carry an instance number. Two copies of one mesh in a frame need different numbers, and each keeps its own deformation from frame to frame. Send every deformed range when a copy appears, comes back or is asked for in full.

A [crowd](Player.md#drawing-models) is one draw call. The page hands the places to the graphics chip once for each picture, 32 bytes a model, straight from the memory of the module.

[renderer.blood](../pkg/web/renderer.blood) draws a plain scene and [a look](Look.md) with [the number of samples that the game asks for](Game.md#smooth-edges), which is four without a word from the game. WebGPU has one or four samples a pixel and no other number. With one sample a pixel nothing is joined, and the picture is drawn at its place. With [FXAA](Game.md#smooth-edges) two small passes follow: one writes the codes of the screen and their brightness, the other smooths them onto the canvas. The samples of a pixel are joined as light, as on macOS and Linux. A mean of the bytes themselves would draw every edge between a bright and a dark surface too dark. The last pass draws straight onto the canvas, and writes sRGB bytes for a plain display and light for [a bright one](WebOutput.md).

A picture is one command buffer, and few calls lead to it:

- [ferry.blood](../pkg/web/ferry.blood) carries everything that changes in one mapped buffer: places, figures, bones, sprites and the numbers of all paints. The browser hands each picture a new one, already mapped. The first pass of the picture draws one triangle for each list, and [its shader](../pkg/shaders/ferry.blood) writes four numbers a pixel to where [the shaders read them](../pkg/web/lists.blood). The pass keeps no colour. The buffer goes when the graphics chip has finished the picture, which also tells the page that it may draw the next one. When the graphics are lost, a small buffer that stays mapped is closed a moment before the browser reports it. The page looks at it before each picture and then draws nothing until the report comes. Firefox would otherwise give the page no animation frame any more. Safari does not close that buffer in time. There the new buffer of the picture has no room in it, and the page draws nothing then either. A copy command would need no shader, but Apple's driver sets memory aside for copies and keeps it: with one copy in a picture Safari's graphics process holds about 170 MB more on an M4 Max. `writeBuffer` becomes such a copy in Safari while a picture is on its way, and Chromium 160 spends four instructions on each byte there. For the 256 KB that the town changes in a picture that is a million instructions, more than all other calls of the picture together.
- The numbers of all paints lie side by side in one list. [stroke.blood](../pkg/web/stroke.blood) puts them there, and a draw says where its own begin.
- [props.blood](../pkg/web/props.blood) lays the indices of all meshes that arrive together into one buffer, by [the same rule as on Linux](Vulkan.md#ownership): 2 bytes each for up to 65,535 corners, and no mesh touches more lines of 128 bytes than its size needs.
- [kit.blood](../pkg/web/kit.blood) keeps the bind groups. A picture that repeats makes none. New ones are made when a list has outgrown its buffer or the window has another size.
- [desk.blood](../pkg/web/desk.blood) compares the draws of a pass with those of the picture before. When they are the same, it records them as a render bundle, and from then on the pass is one call. The numbers may change all the same, because the bundle only knows where they lie. A pass that draws [many small pictures in one](Look.md#many-small-pictures-in-one) is never a bundle, because a bundle holds no viewport.
- Safari 27.2 asks three things more than the standard. A pipeline lists no empty group behind the last one it uses. A pass that only writes depth has a fragment stage with nothing in it, because Safari puts no other pipeline into a bundle. A bundle names the place of the numbers for each draw, because Safari forgets it after one.
- With [TAA](World.md#joined-pictures) two pictures take turns. Each has bind groups and bundles of its own, so nothing is made anew from one picture to the next. Any other way keeps one set.

A picture that is drawn smaller than it is takes its color from smaller copies of itself. [levels.blood](../pkg/web/levels.blood) draws them with the shader that the Mac uses, once before the first frame that needs them, so a far surface has the same color on both. They hold [the mean light](Player.md#how-a-scene-loads) of the texels they cover: the page draws them through a second view of the texture, in which the chip turns the bytes into light and back. [A look that reads light](Look.md#colours-light-and-numbers) sees the pictures through the same view. For the picture of a form with [holes](Look.md#holes) a second pass goes from the smallest copy to the largest and gives each see-through texel the color of the copy below. Its shaders are compiled only for a scene that has such a form.

[easel.blood](../pkg/web/easel.blood) holds the pictures of a look. Each is made when a pass first draws into it. Until then a pass that keeps its picture leaves it at one cleared texel, so the shadow maps for moving things take memory only once something moves. Where a browser wants a bright canvas in sRGB codes, [the marks](Marks.md#where-they-are-drawn) need the light first, so the first such frame adds one picture of the screen in half floats, which then stays. A shadow map has 16 bits a depth, as on macOS and Linux. A picture of a fixed size stays when the window changes. The smaller copies of a look's picture are drawn by a pass for each, right after the pass that made it. Where the browser offers `TRANSIENT_ATTACHMENT`, the samples and depths that no later pass reads say so, and a chip that draws in tiles gives them no memory.

A shader reads vertices, places, joints and clips as [lists at any place](Shaders.md#targets). A plain scene binds them the same way, so no pipeline has a vertex layout of its own.

### Depth

A `reversed` pass counts depth from 0 far away to 1 near, because a float has its finest steps near 0. WebGPU has depths from 0 to 1 like Metal and Vulkan, so two surfaces far away keep their order in every browser.

A pass that [`clamps`](Look.md#a-shadow-map-that-clamps) sets `unclippedDepth`, which needs the browser's `depth-clip-control`. The page asks for it when it asks for the graphics. Without it the page limits the depth of each corner in the vertex shader, and the game hears that as `WideCasters`.

[Extended output](WebOutput.md) starts when the display and the browser offer it. The browser decides when a frame is shown. F8 and the VSync button keep the player's [request](Present.md#vsync) per site and `appId`, and it is off by default.

In a development build, a player that records offers a button that saves a [take](Capture.md#record-once) across scene changes. [record.blood](../pkg/web/record.blood) holds all of it. A development page also [times its pictures](Profiling.md#in-the-browser) on the graphics chip. Both hang on `turn_in_development` in [develop.blood](../pkg/web/develop.blood), which needs [`aion.build.Dev`](Build.md#the-dev-token). The generated package calls that function in a development build and `turn` in a production build, so a game does not choose. A service could not carry the recorder, because a service function cannot take the page's own player type. The page keeps no state for the recorder: the button is found by its `id`, and the callback that frees a downloaded take carries its handle.

## What a browser needs

A page draws with WebGPU on a graphics chip. There is no second way. A page that gets no adapter shows one sentence in place of the game, and nothing else, because a reload or a log would not help:

| The browser | The page says |
| --- | --- |
| Chrome, Chromium, Edge | This game draws with WebGPU: open chrome://flags/#ignore-gpu-blocklist, choose Enabled and restart the browser. |
| Firefox | This game draws with WebGPU: open about:config, set dom.webgpu.enabled to true and restart the browser. |
| Any other | This game draws with WebGPU, which this browser does not offer on this computer. |
| Any, over plain `http` from another computer | This game draws with WebGPU, which browsers give only to pages opened over https. |

`navigator.gpu` alone says little. Chrome 159 has it on Linux and gives no adapter until that setting is on. So the page asks for the adapter. A browser without a usable chip can offer a fallback adapter that draws on the processor. `GPUAdapterInfo.isFallbackAdapter` tells, and the page takes none of these. [door.blood](../pkg/web/door.blood) holds all of it.

## Fewer effects on a slow chip

The page says how many effects it asks for. The game gets the answer from `Frame.tier` when it draws, and with its reason as [`FullEffects`](Game.md#wishes-and-answers).

| `Frame.tier` | The player reads | Chosen by itself | Pixels drawn at most |
| --- | --- | --- | --- |
| `Full` | High | On a computer | 8,400,000 |
| `Light` | Medium | On a phone or a tablet, known by its main pointer: the page asks for `(pointer: coarse)` | 2,100,000 |
| `Bare` | Low | Never | 900,000 |

Only facts decide. The page measures no speed, so the same device always gets the same picture.

The settings window has the choice as `Picture quality`, first under `Display`: Automatic, High, Medium and Low. Automatic is the table above, and a line below says what it means here. A game writes nothing for it. The choice is there from the first picture for which the game asks for the tier, as [the standard look](World.md) does, or whose shaders have [a simple way](Shaders.md#a-simple-way-for-a-slow-chip). With any other game it would change nothing, so it is hidden.

A choice works at once: the page loads the scene again, and the game plays on from where it was once two pictures have been drawn. So a slow first picture is no pause, and the same holds for a scene that brings other art. The browser keeps it for each site and `appId`, like the VSync choice.

## Antialiasing

The settings window has `Antialiasing` below the picture quality: Automatic, Off, FXAA, [TAA](Game.md#taa) in a scene that can join its last pictures, and MSAA 4x. WebGPU offers one and four samples and nothing between or above, so a game that asks for two or for eight gets four. Automatic is [what the game asks for](Game.md#smooth-edges), and Off at the picture quality Low. The line below names what is drawn and says why. A choice of the player counts at every picture quality.

It works as the picture quality does, except that a choice that draws the same picture loads nothing. The browser keeps it once a picture with it was drawn. F7 stays with the browser, because Firefox moves through text with it. When the graphics have no memory for the picture, the page takes [the next lighter way](Present.md#antialiasing), and the line below the choice says so. The choice is hidden in a game with `wish(.SmoothEdges, .Off)`.

## The picture quality Low

At `Bare` a page does these things:

- It draws a small picture, and the browser scales it up to the stage.
- It smooths no edges unless [the player asks for it](#antialiasing). The report for `SmoothEdges` says so.
- It reads a picture from one of its sizes, does not blend two sizes and leaves out the anisotropic filter, so ground seen at a low angle is softer. The game hears that as `AnisotropicFiltering`.
- Its shaders take [the simple way](Shaders.md#a-simple-way-for-a-slow-chip), and [the standard look](World.md#on-a-slow-chip) leaves out most of its effects.

Rules, controls and sound stay the same.

## When the game stops

A trap, a failure that the player returns, an error of the script and memory that the browser refuses stop the page for good. The page then covers the stage in the style it has for lost graphics, and says three things:

- **What happened.** `The game stopped because of an error. Reload the page to start a new run.`, or `The game could not start. Reload the page to try again.` before the first frame.
- **Why.** The reason that the player or the script gave, `An internal error stopped the game.` for a trap, or `The browser has no memory left for the game.`
- **Save log.** A link that downloads [the log](Fatal.md#what-each-platform-gives) as `<appId>-<start>.log`.

The log is made in the page at that moment and lies in its memory until the player saves it. The page sends nothing and asks for nothing. The log names the page's address without its query, because a query can carry something about the player. A page that has stopped takes no more input, closes its settings window and turns its buttons off.

The packager writes the build kind and the pinned engine revision into the page, as `data-build` and `data-engine` next to `data-app`, and the script reads them from there. A module that never loaded has a log too.

A browser that ends the whole tab, because the computer has no memory or the tab hangs, shows its own page and leaves nothing of the game's.

## Input

A key is a `KeyboardEvent.code`. The page hands each one to the player and consumes it only when the player took it. It then owns that key until it is released, even when a modifier or the focus changes. Repeats go to [the interface](Player.md#the-interface) while one of its windows is open and are ignored otherwise. A mouse, a finger or a pen on the picture is an `Input.Pointer`, which works the buttons of the interface and else reaches the game. The wheel is an `Input.Wheel`, and the page around the picture scrolls only when the game did not take it. Each button below the stage captures one pointer, so two fingers work, and a lift is told from a cancelled touch.

Event times are the browser's, in microseconds of the page's clock. A missing time, or one more than a millisecond ahead, becomes the time the event was seen. While the page builds its pictures anew, as after a change of the smooth edges, it keeps what is pressed and hands it over with the first new picture.

The sound starts off, because a browser lets a page sound only after a press. The page's switch, and the key of the `Sound` role, turn it on and off and tell the player through `aion.scene.Player.tell` how it went. When the sound could not start, the next press tries again. Without an [AudioWorklet](Audio.md#the-device) the page's button is off for good, and a game without sound has no such button.

Space and Enter on a page button that has the keyboard's focus press that button. The game does not get them, even when it uses them itself.

Typed text comes from `KeyboardEvent.key`, so it follows the layout of the person's keyboard, with Shift, AltGr and Option. It reaches a game as [`Input.Text`](Player.md#typed-text), and the page consumes a letter only when the game took it.

- A held key types again each time the browser repeats it.
- A dead key types nothing: the browser calls it `Dead`. The next key types what the browser then says it means. That is the letter with its accent where the browser composes outside a text field, and the plain letter where it does not.
- An input method, as for Chinese or Japanese, writes only into a text field. The page has none, so its keys type nothing, and a phone shows no keyboard.
- While a field of the interface is typed in, the keys that move, mark, copy and cut reach it with Control, Option or Command too. All other combinations stay with the browser. What is copied goes to the browser's clipboard, and the browser hands over what is pasted, so both work with other programs. A page inside a frame of another site needs `allow="clipboard-write"` there to copy.
- A key with Control or Command types nothing, unless `AltGraph` is held too. Windows reports AltGr as Control and Alt together.

Nothing of the page lies over the picture while a game plays. [The interface](Player.md#the-interface) of a game that has it draws all words there, those of the game and the pause window. Around it the page keeps what a browser needs:

- Sound, full screen and pause are in the page's head, because a browser gives sound and full screen only after a press on the page, and a phone has no key for a pause.
- The controls stand below the stage as buttons with their keys, and as large ones on a phone.
- The window behind the button at the top right has the scene, the keys and the display settings. [The settings](Ui.md#settings) of the interface change the same ones, and both show what is chosen.
- A cover lies over the stage while the game loads and when the graphics are lost.

Letters and buttons keep a size that can be read and touched. On a small stage, such as a phone's, a unit of the interface is 0.8 CSS pixels: text is 13.6 pixels high, a button 36, and the next button is 47 away. On a stage lower than 352 pixels it is a 440th of the height, so a pause window of six buttons still fits. `Viewport.least` carries that size.

Controllers are read once per callback, before time advances. Each of four slots reports a connection, changes and a loss. A new controller in a slot ends the old one's holds first. After the page was away, a slot must be read again before it counts. A controller without the standard layout is counted and not used, and the settings window says so, as it does when the browser gives no access.

## Look at a packaged game

`aionios build --web` writes the site. Serve its folder from any web server and open it, on a plain and on a bright display. A bright display has two right answers: the page gets extended output, or the browser [refuses it](WebOutput.md#browsers-that-refuse) and the page names the reason.

A page whose browser lost its graphics process twice may never get them back and is told nothing.
