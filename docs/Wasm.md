# Wasm boundary

[aion.wasm](../pkg/wasm/bridge.blood) is the only package a browser build reaches JavaScript through. It knows nothing about pages, pictures or games. The [web player](WebPlayer.md) is ordinary Blood that calls the browser through it, and a game never names it.

A browser cannot start a Wasm module, and Wasm cannot reach the page, without a little JavaScript. The bridge is that little: [one generic script](../pkg/wasm/script.blood), held as text and written into the built site as `player.mjs`. It loads the module, turns integer handles into JavaScript values and passes events in. It has no name for a canvas, a texture or a key.

## Imports

| Import from `env` | Meaning |
| --- | --- |
| `aion_names(at, count)` | Hands over the list of property and method names, once, so a call sends a number instead of text. |
| `aion_text(at, count)` | A string made from UTF-8 bytes. |
| `aion_bytes(at, count, stride)` | A view of module memory. It copies nothing. |
| `aion_call(on, name, at, count)` | Calls `on[name](...args)`. Every argument is one 16-byte record: a number, a value or a name. |
| `aion_number(id)` | A value as a number. |
| `aion_read(id, at, room)` | Copies a string or a buffer into the module and returns its whole length. |
| `aion_keep(id)`, `aion_free(id)` | Holds a value past the current event, and lets it go. |
| `aion_listen(topic, detail)` | A function that reports an event with those two numbers. |

One verb is enough because `Reflect.get`, `Reflect.set`, `Reflect.construct` and `Reflect.apply` are calls too.

A handle is a 32-bit integer. A negative one is lent: it is valid until the current event ends, and the table it points into is then emptied, so a frame keeps nothing alive and grows no list. A positive one was kept with `aion_keep`. Zero is `null` or `undefined`. A call that throws returns a positive number, and Blood gets it as the failure `aion.wasm.Thrown`, so an exception is handled like any other failure.

The table of names is the enum [`aion.wasm.Name`](../pkg/wasm/names.blood). A name that is missing there does not compile, and a test compares the enum with the text that is sent. Every page sends the whole table, so a name that only development code calls stays out of it. That code sends the name as text through `Reflect.get`, `Reflect.set` and `Reflect.apply`.

## Exports

| Export | Meaning |
| --- | --- |
| `aion_open() -> u64` | Makes the page and returns its address. |
| `aion_event(page, topic, detail, value) -> i32` | Gives the page one event. It returns 0, or the handle of the reason the page stopped. |
| `memory`, `blood_alloc`, `blood_free`, `__blood_last_trap_ptr`, `__wasm_call_ctors` | Added by the Blood runtime. |

The page lives in one box between events, so the module has no global state.

`aion.check.scan_wasm` reads a built module's import and export sections and fails (C3) on any other import or export, on a missing export and on a wrong kind. The nine imports and the exports are constants in [policy.blood](../pkg/check/policy.blood).

## Tests

`blood test pkg/wasm` calls every foreign function through a fake written in Blood, and checks that the script defines the nine imports and no more. [The trial](WebPlayer.md#play-a-packaged-game-in-chromium) runs the real script in a real browser.
