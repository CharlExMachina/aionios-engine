# Device input

[aion.input](../pkg/input/pad.blood) turns device events into ordered, stamped input for a host. It reads no window, device or clock, so the compiler keeps all three out of it. The macOS controller adapter is a package of its own, [aion.gamepad](../pkg/gamepad/game_controller.blood). [aion.mac](Metal.md#window) supplies keyboard and mouse input as timed [window events](Present.md#window-and-input-events) with physical `Key` codes, which tell left from right modifier keys. Bind keys to `Key`, not to a platform code. Its names are the browser's `KeyboardEvent.code` strings, so one binding table serves native and web players.

A game that uses [aion.session](Session.md) gets this contract from its host. Read on if you write a host.

## Adapter contract

1. Anchor a `Timeline` at a local microsecond clock and the last completed tick. Translate each event to the same time base. In a browser, prefer the event's time in the page's clock domain. For a polled snapshot, use the observation time. One device timestamp for a whole controller cannot identify each button edge.
2. Insert each observation into a `Queue` with a stable source slot. `push` returns true when it had to clamp a sample whose time is older than the previous one from the same slot. Equal times keep insertion order. `push` fails with `OldEpoch` for a time before the current epoch, `InvalidSource` for a slot outside the queue, and `Full` when the queue is full. Count these corrections outside the gameplay digest.
3. For every tick through `timeline.through(now)`, drain `pop_through(timeline.cutoff(tick))`. The cutoff is inclusive and computed from the epoch, never by adding rounded tick durations. Late samples affect the first unsealed tick. When timestamps are unavailable, keep edge order and stamp observations locally. `timeline.fraction(now)` is the presentation fraction of the current tick in millionths. On resume, start a new `Timeline` and call `queue.reset(origin)` at the resume instant. Paused time is then never owed. The game chooses bindings, direction precedence and assist windows.
4. `Axis.new(inner, wake, outer)` conditions a symmetric stick axis with a nominal range of ±32767 into -127 to 127. From rest or from the opposite direction, the input must exceed `wake`. While the axis points the same way, it stays active until the input falls to `inner`. `outer` is full travel. Stick noise therefore stays at rest, and the origin and full travel are exact. Use `Axis.RAW` to start a stick calibration and `Axis.FILTERED` for a device that already applies a dead zone.
5. Give each action a `Hold`. Its owner mask lets a second binding press while the first stays down. A key repeat changes nothing, and losing one owner never releases another owner's hold. Only the last lift returns `Edge.Release`. A final device cancellation returns `Edge.Cancel`. Merge consecutive movement samples without crossing an action edge.
6. Record ordered semantic commands after mapping. Store one sequence for a merged player, so sorting by physical device cannot reorder a jump and a turn. Replay skips all device work.

## Gamepads

`Pad` holds the primary stick, with right and down positive, and a button mask in the standard layout. A standard web mapping passes its first sixteen pressed bits directly. The mask has a bit for the four face buttons, the shoulders `L1` and `R1`, the triggers `L2` and `R2`, `SELECT`, `START`, the stick clicks `L3` and `R3`, and the direction pad. A trigger is a button here, pressed or not. There is no field for the right stick or for how far a trigger is pulled. `Pad.new` rounds each axis to ±32767 and reads a broken value as rest.

`PadEvent` reports one change on a stable slot:

- `Connected` carries the first state and `queued`. `queued` is true when the adapter drains a hardware queue for this controller. It is false when the adapter samples snapshots, which can miss a tap between polls.
- `Changed` carries the new state and `age_us`, how long before the poll the change happened. `age_us` is 0 when the platform does not say.
- `Resync` means that history was lost for the slot, by queue overflow or a reported gap. Cancel the slot's active actions, adopt `state`, and require a return to neutral before new presses count.
- `Disconnected` ends the slot.

`Controllers.poll` reports changes in order within each slot, not across slots. Use a non-zero `age_us` to interleave slots. A poll drains a bounded number of queued states per slot, so a backlog carries over to the next poll. Poll on the main thread before the simulation steps, and while it is paused, to drain stale edges.

`Controllers.new(slots)` is the Game Controller adapter. On macOS 14 and later, it drains up to 64 queued states per poll from each controller whose profile names a left stick, a direction pad and button A. A queued state without a change list reports `Resync`. An empty queue is idle. Each queued controller registers an empty input-state handler. Game Controller runs that handler on the main queue, so a host that sleeps in the main run loop wakes when a state arrives. `SELECT`, `L3` and `R3` stay released on a controller that lacks them. Older systems and other extended gamepads, Apple's simulated ones included, are sampled once per poll.

A controller keeps its slot while it stays connected, in any list order. A removed controller frees its slot, and a new one takes the lowest free slot. `Controllers` is a linear value, so a program that forgets `release` does not compile.

## Browser hosts

The [web player](WebPlayer.md#input) reads keys, touches and controllers itself and hands a game `aion.scene.Sample` values, so a game registers nothing. Its rules are the ones of the adapter contract: one owner per press, no repeats, a cancelled hold is not a release, and a controller must be seen again after an interruption before it counts.

## Interruptions

An unplugged controller cancels only its own controls. Require a neutral observation when a controller connects and when the window regains focus. Edge-based keyboard and touch controls can accept fresh presses immediately. Ignore repeated keys, orphan lifts and callbacks from retired views. Treat focus loss as a boundary in the same queue: process earlier edges, cancel active actions, then freeze. Reset the timeline and the queue to the resume instant. Never translate an unobserved lift into a gameplay release.

When the queue is full, stop accepting gameplay input, cancel the affected controls and start a new epoch. A game that has lost input should report the gap. It must never overwrite a pending edge.

The [Apple queue](https://developer.apple.com/documentation/gamecontroller/gcdevicephysicalinput/inputstatequeuedepth), [web Gamepad API](https://www.w3.org/TR/gamepad/) and [Pointer Events](https://www.w3.org/TR/pointerevents/) have different delivery guarantees.

## Keyboard layouts on macOS

The AppKit window maps virtual key codes with the ANSI table in [aion.mac](../pkg/mac/keycode.blood). On ISO keyboards AppKit reports the key left of `1` as 0x0A and the extra key next to left Shift as 0x32, the reverse of ANSI. ISO users therefore see `Backquote` and `IntlBackslash` swapped. Only the Carbon call `KBGetLayoutType(LMGetKbdType())` tells the layouts apart, and the engine does not make it. `WindowEvent.Key` always carries the native code too.

## Tests

```sh
blood test pkg/input pkg/gamepad
```

[The schedule test](../pkg/input/parity_tests.blood) delivers 2,000 edges under 48 synthetic schedules over one minute, with jitter and with 40 ms and 149 ms stalls. Every schedule must give the same ticks and edges. The control repeats the run without timestamps and applies every delivered event to the first pending tick. The test checks tick assignment. Input latency from a press to the picture needs its own measurement at the display.

The Apple tests need a Mac. A simulated extended controller checks snapshot sampling. Synthetic elements check which named elements are required, how queued states become `Changed` and `Resync`, and that a backlog carries over.

Game Controller reports a real controller only to a process whose main run loop runs. [The system test](../pkg/gamepad/system_tests.blood) polls once and waits for nothing. To test a real controller, set `AION_INPUT_CONTROLLER_REQUIRE=1`:

```sh
AION_INPUT_CONTROLLER_REQUIRE=1 blood test pkg/gamepad -k 'controllers connect once'
```

The test then waits until a controller with an input queue connects and someone moves it. A `Resync` does not count as a move. Blood stops a test after 30 seconds, so have the controller ready. Any value other than `0` or `1` fails the test.
