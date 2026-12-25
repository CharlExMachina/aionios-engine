# Wasm boundary

[aion.wasm](../pkg/wasm/bridge.blood) is the only package a browser build reaches JavaScript through. It knows nothing about pages, pictures or games. The [web player](WebPlayer.md) is ordinary Blood that calls the browser through it, and a game never names it.

A browser cannot start a Wasm module, and Wasm cannot reach the page, without a little JavaScript. The bridge is that little: [one generic script](../pkg/wasm/script.blood), held as text and written into the built site as `player.mjs`. It loads the module, turns integer handles into JavaScript values and passes events in. It has no name for a canvas, a texture or a key.

## Imports

| Import from `env` | Meaning |
| --- | --- |
| `aion_names(at, count)` | Hands over the list of property and method names, once, so a call sends a number instead of text. |
| `aion_text(at, count)` | A string made from UTF-8 bytes. |
| `aion_bytes(at, count, stride)` | A view of module memory. It copies nothing. It is good until the memory grows, so a list of views gets its room before the first one is made. It also ends with the memory it shows. Blood gives a local's memory back after its last use, so a function takes the bytes that it lends as a parameter. |
| `aion_call(on, name, at, count)` | Calls `on[name](...args)`. Every argument is one 16-byte record: a number, a value or a name. |
| `aion_number(id)` | A value as a number. |
| `aion_read(id, at, room)` | Copies a string or a buffer into the module and returns its whole length. |
| `aion_keep(id)`, `aion_free(id)` | Holds a value past the current event, and lets it go. |
| `aion_listen(topic, detail)` | A function that reports an event with those two numbers. |

One verb is enough because `Reflect.get`, `Reflect.set`, `Reflect.construct` and `Reflect.apply` are calls too.

A picture makes a hundred calls and more, so `aion_call` is written for them. It reads the records through two views of the whole memory, which it makes again only after the memory has grown, and it passes up to six arguments without building a list. A draw takes five.

A handle is a 32-bit integer. A negative one is lent: it is valid until the current event ends, and the table it points into is then emptied, so a frame keeps nothing alive and grows no list. A positive one was kept with `aion_keep`. Zero is `null` or `undefined`. A call that throws returns a positive number, and Blood gets it as the failure `aion.wasm.Thrown`, so an exception is handled like any other failure.

A handle from 1 to 5 is always there: `Reflect`, the page's global object, `Object`, `Array` and the helper.

The table of names is the enum [`aion.wasm.Name`](../pkg/wasm/names.blood). A name that is missing there does not compile. Every page sends the whole table, so a name that only development code calls stays out of it. That code sends the name as text through `Reflect.get`, `Reflect.set` and `Reflect.apply`.

## A helper beside the page

`aion.wasm.ASIDE` runs one call of the browser in a worker, away from the page's own thread. `run(name, ...args)` calls the global function `name` there and answers with a promise of its result, which has to be something that a worker can hand over, such as an `ImageBitmap`. `close()` ends the worker as soon as nothing is waiting, and the next `run` starts another.

The script starts the worker while it still loads the module, because a worker needs about 40 ms before it can begin. Its few lines come from the script itself through a `blob:` address, so a site has no file for it. A site whose content policy forbids that gets the same results from the page's own thread, and `trouble` then says why. The page shows that reason among its notes.

`run('twin', module, topic, given)` starts the game's own module a second time in the worker. `ASIDE.module` is the compiled module, so the browser compiles nothing again. This twin has a memory of its own and gets one event with that topic. Its value is a record: `given` holds the bytes of the blob that the page sent, and `made` is an empty list. The module puts a blob into `made` for each result, and the page gets them as a list of buffers, which move from one side to the other without a copy. The two share no memory, so a site needs no special headers. The page's own thread never runs a twin: where the browser refuses a worker, the promise fails with the reason. It also fails when the twin has no memory left or stops with [a trap](#traps).

## Texts of a module

A module can bring texts that its code never holds. They are in a custom section with the name `texts`, which every browser and every tool skips. It is one record of JSON: `parts` is a list of texts, and `plan` gives each name the numbers of its parts. `ASIDE.text(name)` joins the parts, or gives nothing when the plan has no such name. The section is read when the first text is asked for. A tool can write it after the compiler has finished. The [web packager](../pkg/game-build/site.blood) does so with the shaders of a page, so other shaders need no other compile, and the module's memory holds only the text that it works on.

## A second copy for the sound

A game with [sound](Audio.md) gets [a few more lines](../pkg/wasm/hearing.blood) at the end of the script, and the helper gets `hear(names, topic, remarked, broken)` from them, which starts the sound. It opens an `AudioContext`, fetches the files and starts a second instance of the same module in an AudioWorklet. That instance has a memory of its own and the same imports and exports, so nothing is added to the lists on this page. It gets `aion_open` once and then only `aion_event` with `topic`: first detail 0 with the files, and then detail 1 for each block of 128 frames, with the messages since the last block, a view of each side of the block and a list for remarks.

The answer is the node of the worklet. The page sends its messages to its `port` and reads from its `context` how far the sound has played. `remarked` gets the remarks, and `broken` the reason when the worklet stops. A worklet has no `TextEncoder` and no `TextDecoder`, so the script brings two short ones along.

## Exports

| Export | Meaning |
| --- | --- |
| `aion_open() -> u64` | Makes the page and returns its address. |
| `aion_event(page, topic, detail, value) -> i32` | Gives the page one event. It returns 0, or the handle of the reason the page stopped. |
| `memory`, `blood_alloc`, `blood_free`, `__blood_last_trap_ptr`, `__wasm_call_ctors` | Added by the Blood runtime. |

The page lives in one box between events, so the module has no global state.

`aion.check.scan_wasm` reads a built module's import and export sections and fails (C3) on any other import or export, on a missing export and on a wrong kind. The nine imports and the exports are constants in [policy.blood](../pkg/check/policy.blood).

## Traps

A trap ends a call into the module with an exception in the script. The browser's text for it says little, and it differs between browsers. Blood's runtime also writes the trap down before it traps: `__blood_last_trap_ptr()` is the address of two 32-bit numbers, the kind of trap and a number that Blood gives the expression.

| Kind | Name in the log |
| --- | --- |
| 1 | `integer_overflow` |
| 2 | `division_by_zero` |
| 3 | `shift_out_of_bounds` |
| 4 | `bounds_check` |
| 7 | `arena_out_of_memory`, with no expression |
| 9 | `assertion_failed` |

Blood does not describe these numbers. They are what its native runtime calls by these names, and the script writes `code N` for any other. So look at 4 and 7 in a browser when the engine moves to another Blood release. A stack overflow leaves 0, and the browser reports it as an error of its own.

The script saves the stack that the browser gives, with at most 32 calls. A shipped module holds no names, so a line reads `wasm-function[48]:0x1874`. The numbers are positions in the module, and the same sources give the same module. So build the revision in the log again, run `blood build` in the packager's workspace with `--symbols` and look up the numbers there.
