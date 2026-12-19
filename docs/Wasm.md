# Wasm boundary

`aion-wasm` is the only crate a browser build exports through. The [web player](WebPlayer.md) implements the safe `Module` trait around a game’s portable scene. Its generated wrapper invokes the engine’s export macro outside the game repository and keeps `#![forbid(unsafe_code)]`. The game itself depends only on the safe scene interface.

## Export set

Every module built this way exports exactly:

| Export | Kind | Meaning |
| --- | --- | --- |
| `memory` | memory | The module's linear memory. |
| `aion_input(len) -> ptr` | function | Sizes the input buffer to `len` zero bytes and returns where JavaScript writes them. |
| `aion_call(op) -> len` | function | Runs `Module::call(op, args, reply)` on the input written since the last call, clears the input and returns the reply length. |
| `aion_output() -> ptr` | function | Where the last reply starts. |

A call with no `aion_input` before it sees empty input. A reply stays valid until the next `aion_call`. Memory can grow during any call, so JavaScript makes a new view of `memory.buffer` after each call instead of keeping one.

`aion_check::scan_wasm` reads a built module's export section and fails (C3) on any other export, a missing one or a wrong kind. `crates/aion-wasm/tests/boundary.rs` builds `aion-session` and the `echo` example for `wasm32-unknown-unknown`, checks the example's export table and runs `tests/echo.test.mjs` under Node against it. It needs the `wasm32-unknown-unknown` Rust target and Node.

## Arguments and replies

`Args` reads the input in order: `u8`, `u32`, `i32`, `u64`, `f32`, `f64` (little-endian), `bytes(n)` and `rest()`. A read past the end returns `None` and consumes nothing. The reply is a plain byte vector the module appends to; JavaScript reads it with a `DataView` or a typed array at `aion_output()`.

The module value lives in a thread-local cell created with `Default` when the first export runs. Wasm in the browser runs one thread, so each instance has exactly one module.
