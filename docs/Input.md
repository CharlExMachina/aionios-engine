# Device input

[aion.input](../pkg/input/pad.blood) turns device events into ordered, stamped input for a host. It reads no window, device or clock, so the compiler keeps all three out of it. Controllers have a package of their own, [aion.gamepad](../pkg/gamepad/controllers.blood), which reads them on macOS and on Linux through the same calls. [aion.mac](Metal.md#window) supplies keyboard and mouse input as timed [window events](Present.md#window-and-input-events) with physical `Key` codes, which tell left from right modifier keys. Bind keys to `Key`, not to a platform code. Its names are the browser's `KeyboardEvent.code` strings, so one binding table serves native and web players.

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

- `Connected` carries the first state and `queued`. `queued` is true when the adapter drains a queue of the system for this controller, as it always does on Linux. It is false when the adapter samples snapshots, which can miss a tap between polls.
- `Changed` carries the new state and `age_us`, how long before the poll the change happened. `age_us` is 0 when the platform does not say.
- `Resync` means that history was lost for the slot, by queue overflow or a reported gap. Cancel the slot's active actions, adopt `state`, and require a return to neutral before new presses count.
- `Disconnected` ends the slot.

```blood
let pads = aion.gamepad.Controllers.new(4)
defer pads.release()
let events: Vec<aion.input.PadEvent> = []
pads.poll(mut events)
```

The program provides `aion.gamepad.Live` on macOS, or `aion.gamepad.Apple` inside a block that already provides `aion.mac.Live`, and `aion.gamepad.Linux` on Linux. Nothing else differs.

`Controllers.poll` reports changes in order within each slot, not across slots. Use a non-zero `age_us` to interleave slots. A poll drains a bounded number of queued states per slot. Poll on the main thread before the simulation steps, and while it is paused, to drain stale edges.

A controller keeps its slot while it stays connected, in any list order. A removed controller frees its slot, and a new one takes the lowest free slot. `Controllers` is a linear value, so a program that forgets `release` does not compile.

`Controllers.wakes()` gives a file descriptor that has news when a controller has, for a host that sleeps in a wait of its own. It is `.None` on macOS, where the main run loop wakes by itself. `Controllers.trouble()` says why a controller that is there cannot be used, or why none can. It is `.None` when all is well, and also when no controller is connected.

A program that uses [the player](Player.md#controllers) calls none of this.

### Game Controller on macOS

On macOS 14 and later, `poll` drains up to 64 queued states from each controller whose profile names a left stick, a direction pad and button A, and a longer backlog carries over to the next poll. A queued state without a change list reports `Resync`. An empty queue is idle. Each queued controller registers an empty input-state handler. Game Controller runs that handler on the main queue, so a host that sleeps in the main run loop wakes when a state arrives. Older systems and other extended gamepads, Apple's simulated ones included, are sampled once per poll. `SELECT`, `L3` and `R3` stay released on a controller that lacks them.

### Event devices on Linux

The adapter reads the kernel's [event devices](https://docs.kernel.org/input/input.html#event-interface), `/dev/input/event*`, without a library.

**Which devices.** It decides from the description of a device in `/sys/class/input`, before it opens anything. A gamepad has the south button, a left stick or a direction pad, no letter key and no mouse button. So it never opens a keyboard or a mouse, nor the motion sensors, the touchpad and the headphone jack that a DualSense shows as devices of their own. A flight stick or an old joystick without a south button is no gamepad, as on macOS.

**Buttons.** The names come from the kernel's [gamepad convention](https://docs.kernel.org/input/gamepad.html), which names the four action buttons by their place. Two of them need more care: the drivers `xpad` and `hid-steam` and pads without a driver of their own send the code of the north button for the left one and that of the west button for the top one. The drivers `playstation`, `sony`, `nintendo` and `wiimote` follow the convention. The adapter reads the driver's name from the description and tells the two groups apart by it, so `Pad.WEST` is the left button on each. The kernel's own dead zone for a stick (`flat`) is not applied, because [`Axis`](#adapter-contract) conditions it.

**Triggers.** A driver reports a trigger as a button, as an axis or as both. `L2` and `R2` are pressed when the button is, or when the axis is past 30/255 of its way, which is where Chromium counts one. The left and the right trigger lie on the brake and gas axes, or on Z and RZ when the pad has a right stick on RX and RY, or else on the second hat, which is the convention's place. A pad whose Z and RZ are its right stick therefore has no trigger there. `SELECT`, `START`, `L3` and `R3` stay released on a pad that lacks them. The ASUS Gamepad, for one, has a back and a home key in their place.

**Direction pad.** It is a hat or four buttons. When a pad has the buttons, they alone steer: `hid-steam` reports the left trackpad of a Steam controller as a hat beside them.

**Plugging in and out.** The adapter watches `/dev/input` with inotify and lists the folder again only after a change in it. The first poll lists it once.

**Ages.** The adapter asks the kernel to stamp the events of each device with its monotonic clock, `CLOCK_MONOTONIC`, and reads that clock itself when it polls. `age_us` is the difference.

**Lost events.** The kernel keeps at least 64 events for each reader. When a program does not read for long enough, it drops them and says so. The adapter then ignores the rest of the queue, asks for the state of every button and axis, and reports one `Resync`.

**First state.** `Connected` holds what the kernel knows. A pad without a driver of its own that has sent no report yet stands at zero on each axis, which for many is full left and up. The rule to [require a neutral observation](#interruptions) covers it.

**No controllers.** Every failure leaves the program running and has a reason in `trouble()`:

| State | What happens | Reason |
| --- | --- | --- |
| A gamepad may not be read | The others work. It is tried again when its permissions change | `<name> (/dev/input/event7) cannot be read: Permission denied` |
| There is no `/dev/input` | No controllers | `/dev/input cannot be watched: No such file or directory` |
| The system has no inotify or epoll instance left | No controllers | `/dev/input cannot be watched: Too many open files` |

**Permissions.** An event device belongs to `root` and the group `input` with mode 0660, so a program may read neither a keyboard nor a gamepad by default. systemd's rule [`70-uaccess.rules`](https://github.com/systemd/systemd/blob/v257/rules.d/70-uaccess.rules.in#L69) marks every device that udev takes for a joystick, and logind then lets the person who is logged in at the screen read and write it. Gamepads therefore work without special rights and without the group `input`, and keyboards stay closed. This is so on Arch Linux with systemd's current rules and on Debian 13, whose [`systemd` package](https://packages.debian.org/trixie/amd64/systemd/filelist) ships the same rule. It does not hold for a program started over SSH, for a second person logged in elsewhere, or in a container without the devices. The descriptions in `/sys/class/input` are readable by everyone.

**Steam.** Steam can show its own virtual pad beside the real one. Both are gamepads to the kernel, so both take a slot.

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

The Linux tests need no controller. [aion.gamepad.sample](../pkg/gamepad-sample/ports.blood) stands in for the kernel: it holds devices, their queues and their permissions, and overflows as the kernel does. Its [descriptions](../pkg/gamepad-sample/recordings.blood) and [event streams](../pkg/gamepad-sample/streams.blood) come from these sources:

| Device | Source |
| --- | --- |
| DualSense, Xbox 360 pad, Switch Pro Controller | Recorded from the drivers `hid-playstation`, `xpad` and `hid-nintendo` of Linux 7.3.7 in a virtual machine. The machine fed the drivers with the reports that such a controller sends. The DualSense's report descriptor is the one in [hid-tools](https://gitlab.freedesktop.org/libevdev/hid-tools) (`PS5ControllerUSB`) |
| Generic HID pad | The same, with `hid-generic` and the ASUS Gamepad of the [kernel's own tests](https://github.com/torvalds/linux/blob/v7.3/tools/testing/selftests/hid/tests/test_gamepad.py) |
| Joystick, and the Stadia pad in [the description tests](../pkg/gamepad/sysfs_tests.blood) | [SDL's device descriptions](https://github.com/libsdl-org/SDL/blob/release-3.2.0/test/testevdev.c) |
| Keyboard and power button | The descriptions in `/sys/class/input` of a PC |
| Mouse and typing pad | Made up |

[One test of the web page](../pkg/web/pads_tests.blood) plays the DualSense's stream through this adapter and through the browser's Gamepad API at once, and both report the same sticks and buttons at every step.

[Other tests](../pkg/gamepad/kernel_tests.blood) call the kernel on what needs no rights: a pipe instead of a device, and inotify on a scratch folder.

[The system test](../pkg/gamepad/system_tests.blood) polls once and waits for nothing. Game Controller reports a real controller only to a process whose main run loop runs. To test a real controller on either system, set `AION_INPUT_CONTROLLER_REQUIRE=1`:

```sh
AION_INPUT_CONTROLLER_REQUIRE=1 blood test pkg/gamepad -k 'controllers connect once'
```

The test then waits until a controller with an input queue connects and someone moves it. A `Resync` does not count as a move. Blood stops a test after 30 seconds, so have the controller ready. Any value other than `0` or `1` fails the test.
