# Device input

Use `aion-input` in a host that receives keyboard, pointer or controller events. Its default build uses `core` only. No window, device library or wall clock enters the simulation. Enable `apple` in a macOS host to read Game Controller devices. Rust gamepad adapters report the platform-neutral `pad::Event` and implement `pad::Source`, so slot bookkeeping is written once. On macOS, [aion-metal](Metal.md#window) supplies keyboard and mouse input through `Window::poll`, which delivers timed [portable window events](Present.md#window-and-input-events) with physical `Key` codes, including separate left and right modifier keys. Bind keys to `Key`, not to a platform code. Its names are the browser's `KeyboardEvent.code` strings, so one binding table serves native and web players.

## Adapter contract

1. Anchor a `Timeline` at a local microsecond clock and the last completed tick. Translate each event to the same time base. On browsers prefer the event's time in the page's clock domain. For a polled snapshot use the observation time. A device timestamp for the whole controller cannot identify each button edge.
2. Insert each observation into a `Queue` with a stable physical source slot. Older timestamps from the same slot are clamped: `push` returns `Ok(true)` for a clamped sample. Equal times retain insertion order. `push` rejects a time from before the current epoch (`OldEpoch`), a source index outside the queue (`InvalidSource`) and a full queue (`Full`). Treat time from a previous epoch as stale. Track corrections outside the gameplay digest.
3. For every tick through `timeline.through(now)`, drain `pop_through(timeline.cutoff(tick))`. The cutoff is inclusive and computed from the epoch, never by adding rounded tick durations. Late samples affect the first unsealed tick. When timestamps are unavailable, keep edge order and stamp observations locally. `timeline.fraction(now)` is the presentation fraction of the current tick in millionths. On resume, start a new `Timeline` and `queue.reset(origin)` at the resume instant instead of carrying paused time as debt. The game chooses bindings, direction precedence and assist windows.
4. `Axis::new(inner, wake, outer)` conditions a symmetric stick axis with a nominal range of ±32767 into -127..=127. From rest or the opposite direction the input must exceed `wake`, while the axis points the same way it stays active until the input falls to `inner`, and `outer` is full travel, so stick noise stays at rest and the origin and full travel are exact. Use `Axis::RAW` for a starting stick calibration and `Axis::FILTERED` for a device that already applies a dead zone. Per-action `Hold` masks allow a second binding to press while another remains down. A key repeat changes nothing, and losing one owner never releases another owner's hold. Only the last lift produces `Edge::Release`. A final device cancellation produces `Edge::Cancel`. Coalesce consecutive movement samples without crossing action edges.
5. Record ordered semantic commands after mapping. Store one sequence for a merged player so sorting by physical device cannot reorder a jump and a turn. Replay skips all device work.

## Gamepads

`pad::Pad` holds the primary stick with right and down positive and a button mask in the standard layout (`pad::button`), so a standard web mapping passes its first sixteen pressed bits directly. `Pad::new` quantises each axis to ±32767.

`pad::Event` reports one change on a stable slot:

- `Connected` carries the first state and `queued`: true when the adapter drains a hardware queue for this controller, false when it samples snapshots and can miss a tap between polls.
- `Changed` carries the new state and `age_us`, how long before the poll the change happened when the platform reports it, and 0 otherwise.
- `Resync` means history was lost for the slot, by queue overflow or a reported gap, so the changes between the last reported state and `state` are unknown. Cancel the slot's active actions, adopt `state` and require a return to neutral before new presses count.
- `Disconnected` ends the slot.

A `pad::Source` poll reports changes in order within each slot, not across slots: use a non-zero `age_us` to interleave slots. It drains a bounded number of queued states per slot, so a backlog carries over to the next poll. Poll on the host thread before stepping the simulation, including while paused, to drain stale edges.

`apple::Controllers<N>` is the Game Controller adapter, polled on the AppKit thread. On macOS 14 and later each controller whose input profile names a left stick, a direction pad and button A drains up to 64 queued input states per poll, and a queued state without a change list reports `Resync`. An empty queue is idle. Each queued controller registers an empty input-state handler, which Game Controller runs on the main queue, so a host that sleeps in the main run loop wakes when a state arrives. Older systems and other extended gamepads, including Apple's simulated extended controllers, are sampled once per poll. Every Game Controller call that Rust marks unsafe sits in a function named for what makes it sound: the mandatory elements every extended gamepad supplies, the input element names, one lookup each for a direction pad's axes, a button's pressed state and the event age, the macOS 14 queue, and the retained controller list compared by object identity. Which named elements are required (left stick, direction pad, button A) and how buttons form the mask is safe code. Slot assignment is safe code over controller identities: a controller keeps its slot while it stays connected, in any list order, a removed controller frees its slot, and a new one takes the lowest free slot. `tests/reach.rs` maps each one to the test that reaches it.

## Browser hosts

The [web player](WebPlayer.md#input) reads keys, touches and controllers itself and hands a game `aion.scene.Sample` values, so a game registers nothing. Its rules are the ones of the adapter contract: one owner per press, no repeats, a cancelled hold is not a release, and a controller must be seen again after an interruption before it counts.

## Interruptions

An unplugged controller cancels only its own controls. Require a neutral observation when connecting or regaining focus. Edge-based keyboard and touch controls can accept fresh presses immediately. Ignore repeated keys, orphan lifts and callbacks from retired views. Treat focus loss as a boundary in the same queue. Process earlier edges, cancel active actions, then freeze. Reset the timeline and queue to the resume instant. Never translate an unobserved lift into a gameplay release.

On queue exhaustion, stop accepting gameplay input, cancel affected controls and establish a new epoch. A game that cannot vouch for input completeness any more should report the gap. It must never overwrite a pending edge.

The [Apple queue](https://developer.apple.com/documentation/gamecontroller/gcdevicephysicalinput/inputstatequeuedepth), [web Gamepad API](https://www.w3.org/TR/gamepad/) and [Pointer Events](https://www.w3.org/TR/pointerevents/) have different delivery guarantees.

## Keyboard layouts on macOS

The AppKit window maps virtual key codes with the ANSI table in `aion_metal::keycode`. On ISO keyboards AppKit reports the key left of `1` as 0x0A and the extra key next to left Shift as 0x32, the reverse of ANSI, so ISO users see `Backquote` and `IntlBackslash` swapped. Telling the layouts apart needs the Carbon call `KBGetLayoutType(LMGetKbdType())`, which objc2 does not bind. The native code is always kept in `WindowEvent::Key`.

## Verification

```sh
cargo test --locked -p aion-input --all-features -- --nocapture
cargo build --locked --release -p aion-input --target wasm32-unknown-unknown
```

The pacing test delivers 2,000 edges under 48 synthetic schedules over one minute, including jitter and 40 and 149 ms stalls. It compares the full tick and edge sequences and repeats with timestamps discarded, applying every delivered event to the first pending tick as the control. This checks tick assignment. End-to-end input latency needs independent measurements through display presentation.

The Apple tests run on a Mac. A simulated extended controller checks snapshot sampling and the unavailable queue. The conversion from queued states to `Changed` and `Resync` events is checked on an exact synthetic sequence, named-element selection on synthetic elements (absent names, absent required elements, absent optional buttons and a full controller), and slot assignment on fixed controller lists (identity, a changed order, a disconnect and slot reuse). GameController reports connected controllers only to a process whose main run loop runs, so the `controller` test target runs without the test harness on the main thread. One `Controllers` serves the whole run, and every event is checked against the controller set it has reported so far: no slot connects twice, disconnects while free or changes while free, and a final poll changes nothing. Without `AION_INPUT_CONTROLLER_REQUIRE=1` it polls once and awaits nothing. With it, it runs the main run loop one event at a time, with no time limit, until a controller with an input queue connects and then until someone moves it (the input-state handler is the event a move delivers), and fails unless a `Changed` event (a `Resync` does not count) arrives while that controller stays connected. Stop a run with no controller with Ctrl-C. It needs a physical controller on macOS 14 or later. Unset or `0`, it prints why it skipped, and any value other than unset, `0` or `1` fails the test:

```sh
AION_INPUT_CONTROLLER_REQUIRE=1 cargo test --locked -p aion-input --features apple -- --nocapture
```
