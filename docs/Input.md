# Device input

Use `aion-input` in a host that receives keyboard, pointer or controller events. Its default build uses `core` only. No window, device library or wall clock enters the simulation. Enable `apple` in a macOS host to read Game Controller devices. `aion-metal` supplies timed keyboard and mouse events through `Window::poll_timed`.

## Adapter contract

1. Anchor a `Timeline` at a local microsecond clock and the last completed tick. Translate each event to the same time base. On browsers prefer the event's time in the page's clock domain. For a polled snapshot use the observation time. A device timestamp for the whole controller cannot identify each button edge.
2. Insert each observation into a `Queue` with a stable physical source slot. Older timestamps from the same slot are clamped and reported. Equal times retain insertion order. Treat time from a previous epoch as stale. Track corrections outside the gameplay digest.
3. For every tick through `timeline.through(now)`, drain `pop_through(timeline.cutoff(tick))`. The cutoff is inclusive. Late samples affect the first unsealed tick. When timestamps are unavailable, keep edge order and stamp observations locally. The game chooses bindings, direction precedence and assist windows.
4. Use `Axis::RAW` for a starting stick calibration and `Axis::FILTERED` for a device that already applies a dead zone. Per-action `Hold` masks allow a second binding to press while another remains down. Only the last lift produces a release. A final device cancellation produces a distinct cancel. Coalesce consecutive movement samples without crossing action edges.
5. Record ordered semantic commands after mapping. Store one sequence for a merged player so sorting by physical device cannot reorder a jump and a turn. Replay skips all device work.

## Interruptions

An unplugged controller cancels only its own controls. Require a neutral observation when connecting or regaining focus. Edge-based keyboard and touch controls can accept fresh presses immediately. Ignore repeated keys, orphan lifts and callbacks from retired views. Treat focus loss as a boundary in the same queue. Process earlier edges, cancel active actions, then freeze. Reset the timeline and queue to the resume instant. Never translate an unobserved lift into a gameplay release.

On queue exhaustion, stop accepting gameplay input, cancel affected controls and establish a new epoch. A game that can no longer vouch for input completeness should report the gap. It must never overwrite a pending edge.

The Apple adapter drains up to 64 snapshots per controller in one poll on systems with a usable physical profile. An empty queue is idle. A missing change list emits `Resync`. A host must cancel and wait for neutral. Extended-only controllers are polled as snapshots and can miss taps between polls. The [Apple queue](https://developer.apple.com/documentation/gamecontroller/gcdevicephysicalinput/inputstatequeuedepth), [web Gamepad API](https://www.w3.org/TR/gamepad/) and [Pointer Events](https://www.w3.org/TR/pointerevents/) have different delivery guarantees.

## Verification

```sh
cargo test --locked -p aion-input --all-features -- --nocapture
cargo build --locked --release -p aion-input --target wasm32-unknown-unknown
```

The pacing test delivers 2,000 edges under 48 synthetic schedules over one minute, including jitter and 40 and 149 ms stalls. It compares the full tick and edge sequences and repeats with timestamps discarded. This checks tick assignment. End-to-end input latency needs independent measurements through display presentation. The Apple test uses a simulated extended controller. It cannot qualify physical hardware.
