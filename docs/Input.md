# Device input

Use `aion-input` in a host that receives keyboard, pointer or controller events. Its default build uses `core` only. No window, device library or wall clock enters the simulation. Enable `apple` in a macOS host to read Game Controller devices. Rust gamepad adapters report the platform-neutral `pad::Event` (also available as `apple::Event`) and implement `pad::Source`, so slot bookkeeping is written once. A poll reports changes in order within each slot, not across slots, and drains a bounded number of queued states per slot. A slot sampled by snapshot (`queued: false`) can miss a tap between polls, and a slot that lost history reports `Resync`. `aion-metal` supplies timed keyboard and mouse events through `Window::poll_timed` (macOS virtual key codes) or `Window::poll_portable`, which delivers [portable window events](Present.md#window-and-input-events) with physical `Key` codes, including separate left and right modifier keys. Bind keys to `Key`, not to a platform code. Its names are the browser's `KeyboardEvent.code` strings, so one binding table serves native and web players.

## Adapter contract

1. Anchor a `Timeline` at a local microsecond clock and the last completed tick. Translate each event to the same time base. On browsers prefer the event's time in the page's clock domain. For a polled snapshot use the observation time. A device timestamp for the whole controller cannot identify each button edge.
2. Insert each observation into a `Queue` with a stable physical source slot. Older timestamps from the same slot are clamped and reported. Equal times retain insertion order. Treat time from a previous epoch as stale. Track corrections outside the gameplay digest.
3. For every tick through `timeline.through(now)`, drain `pop_through(timeline.cutoff(tick))`. The cutoff is inclusive. Late samples affect the first unsealed tick. When timestamps are unavailable, keep edge order and stamp observations locally. The game chooses bindings, direction precedence and assist windows.
4. Use `Axis::RAW` for a starting stick calibration and `Axis::FILTERED` for a device that already applies a dead zone. Per-action `Hold` masks allow a second binding to press while another remains down. Only the last lift produces a release. A final device cancellation produces a distinct cancel. Coalesce consecutive movement samples without crossing action edges.
5. Record ordered semantic commands after mapping. Store one sequence for a merged player so sorting by physical device cannot reorder a jump and a turn. Replay skips all device work.

## Browser hosts

`aion-input` ships an ES module alongside its Rust library. Resolve the installed module at build time using the same Cargo lockfile that selects the crate. For example, in an esbuild script run from the host's Cargo workspace,

```js
import {execFileSync} from 'node:child_process'
import {dirname, resolve} from 'node:path'

const metadata = JSON.parse(execFileSync('cargo',
  ['metadata', '--locked', '--format-version=1'], {maxBuffer:64 << 20}))
const input = metadata.packages.find(p => p.name === 'aion-input')
const alias = {'aionios/input': resolve(dirname(input.manifest_path),
  input.metadata.aionios['web-input'])}
// Pass alias to esbuild's build options.
```

Bundle the chosen exports into the page for offline play. There is no runtime download. Importing the module registers no listeners. The Rust library gains no JavaScript dependencies.

```js
import {BrowserGamepads, bindKeyboard, bindPointer, onFocusLoss} from 'aionios/input'

const pads = new BrowserGamepads({slots:4})
// At the start of each host update, before advancing the tick clock
pads.poll(Math.round(performance.now() * 1000), sample => enqueuePad(sample))
```

- `poll(timeUs, emit)` emits `connected` on first observation, `changed` only for changes and `disconnected` on removal or lost access. Each sample has a browser index `slot` and `timeUs`. Connected and changed samples include `x`, `y` and a `buttons` bitmask for the first 16 standard buttons. Pass them to `Pad::new` and use `Axis::RAW`. Browsers report snapshots and can miss a tap between polls. A disconnect event breaks ownership even if the replacement in the same slot has the same model ID.
- Read `pads.access` (`available`, `blocked` or `unavailable`), `pads.connected` and `pads.unsupported` after polling. Nonstandard mappings are counted and skipped. Keep keyboard and touch active if the host denies controller access.
- `bindKeyboard({down, up})` supplies the original event and time in microseconds. Return `true` from `down` to consume the press and receive the matching `up` even if focus or modifiers change. Held keys suppress repeats. The game chooses the meaning of each `event.code`.
- `bindPointer(element, {accept, down, move, up})` captures one pointer per element. Bind each control separately for simultaneous touches and set `touch-action: none` on the game controls. Optional `accept(event)` can reject a press. The optional `move` receives coalesced samples followed by the current event. `up(event, timeUs, cancelled)` distinguishes a lift from a cancellation or lost capture.
- `onFocusLoss((event, timeUs) => ...)` observes blur and hidden documents. Make suspension idempotent and call `reset()` on each binding when clearing the host's controls. Reset clears key and pointer ownership silently and requests fresh pad snapshots on the next poll. The host owns cancellation and the neutral gate. On teardown call the function returned by `onFocusLoss` and each binding's `dispose()`.

## Interruptions

An unplugged controller cancels only its own controls. Require a neutral observation when connecting or regaining focus. Edge-based keyboard and touch controls can accept fresh presses immediately. Ignore repeated keys, orphan lifts and callbacks from retired views. Treat focus loss as a boundary in the same queue. Process earlier edges, cancel active actions, then freeze. Reset the timeline and queue to the resume instant. Never translate an unobserved lift into a gameplay release.

On queue exhaustion, stop accepting gameplay input, cancel affected controls and establish a new epoch. A game that can no longer vouch for input completeness should report the gap. It must never overwrite a pending edge.

The Apple adapter drains up to 64 snapshots per controller in one poll on systems with a usable physical profile. An empty queue is idle. A missing change list emits `Resync`. A host must cancel and wait for neutral. Extended-only controllers are polled as snapshots and can miss taps between polls. The [Apple queue](https://developer.apple.com/documentation/gamecontroller/gcdevicephysicalinput/inputstatequeuedepth), [web Gamepad API](https://www.w3.org/TR/gamepad/) and [Pointer Events](https://www.w3.org/TR/pointerevents/) have different delivery guarantees.

## Verification

```sh
node --test crates/aion-input/tests/web.test.mjs
cargo test --locked -p aion-input --all-features -- --nocapture
cargo build --locked --release -p aion-input --target wasm32-unknown-unknown
```

The pacing test delivers 2,000 edges under 48 synthetic schedules over one minute, including jitter and 40 and 149 ms stalls. It compares the full tick and edge sequences and repeats with timestamps discarded. This checks tick assignment. End-to-end input latency needs independent measurements through display presentation. The Apple test uses a simulated extended controller. It cannot qualify physical hardware.
