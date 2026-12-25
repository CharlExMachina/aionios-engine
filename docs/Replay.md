# Replaying one decision

A game implements `aion.core.Game<S, C, E>` for its state, command and event types. `Runtime.new(scene, initial)` takes a `Scene<G>` and the state it will own. Each call to `step(game, mut state, commands, mut events)` reads the compiled map and tuning through `game`. `hz` gives the tick rate, whose type `Hertz` holds no zero. `rules` names the ruleset. `gameplay` writes the bytes of every compiled value that changes play; a game with none writes nothing. All persistent information belongs to the state. Tick zero is the initial state. The `Runtime` tick is session time, separate from any scene-local time the game may reset. `Runtime.step` returns the ordered events of that tick, borrowed until the next step; there are no implicit observers.

A step that cannot go on fails with `Halt { reason }`. A `Runtime` steps its state in place, so a halted one refuses every later step. `Playback` and an [interactive session](Session.md) step a copy, so a halted step leaves their last good tick untouched. [The sample](../pkg/game-sample/sample.blood) is a whole game that keeps this contract.

The host turns hardware events into semantic commands before stepping. It can call `seal` to order simultaneous events by `Stamp`: tick, then source, then source sequence. A source increments its sequence within a tick. The simulation receives one unambiguous list per tick. `seal` rejects a stamp outside `1..=last` and duplicate input identities, including identical copies of the same press.

## State contract

An identical build, ruleset, initial state and ordered commands must yield identical serialized state and events at every tick. The runtime gives the game one writer and a deterministic ordering. A game can still violate the contract if it samples a clock, reads mutable globals, uses unstable map iteration, performs data-dependent parallel reductions or relies on platform-dependent arithmetic.

State, command and event types own their data and derive `bind.Pack`, whose bytes are the ones Postcard writes. A signed byte is stored as `aion.core.I8`, which packs as one raw byte. Store every value that a later step reads. This includes evolved random streams, held inputs, fractional time, cached contact frames and solver history. Use canonical serialization: fixed-width fields in a fixed order and sorted containers, with no hash maps, no pointer-sized handles and no skipped authoritative fields. Check arithmetic or define wrapping explicitly. The optional observer should have no mutable access to a simulation. An interpolated drawing is never fed back as a collision transform.

`random_word(mut state)` is SplitMix64 over a `u64` state the game stores and checkpoints. Give unrelated systems separate state words so a cosmetic draw cannot change gameplay randomness.

## Authoring a scene

Define reusable actors in `aion.core.Prefabs`. A placement accepts a prefab ID, a unique sibling key and an integer position. A playable scene has its own ID and rules. It cannot be placed inside another scene.

Implement `Actor` to name the actor kinds and allowed field edits. `resolve` validates all definitions, including unused variants. The resolver applies base defaults, named variants in parent order and local edits. Removing a local edit restores inheritance on the next compilation. An explicit value stays fixed even when it originally matched the default. Use `Edit.child` for a nested property. A local connection between two children stays inside its copy.

Compile the resolved actors into game rules in stable path order. Use explicit slots for order-sensitive gameplay. Serialize all effective gameplay data, including transforms and connections. Keep appearance and source locations outside those fields. `Scene.configured` binds the bytes of `gameplay`, target, scene, rules version, rate, seed and start options. The bytes are hashed when a recording or a report asks, so a finished game that records nothing never hashes them. `Catalog.place` and `Catalog.resolve` accept an exact ID. A suffix only produces suggestions.

Use `Actors.update` for dynamic instances. It visits the current actors in key order, then applies queued spawns and removals in request order. The state carries the next spawn number across checkpoints.

## Recording and verification

A `Tape` contains a tick count and strictly increasing nonempty batches. Empty ticks still commit. The batch order within a tick is final. `Tape.of(ticks, commands)` makes one from rows of a tick and a command, and rows with the same tick become one batch in their order. `Tape.at` lends the commands of one tick, and `for_each_tick` and `for_each_batch` lend each in turn.

`aion.core.record` takes a scene, initial state, tape and checkpoint interval. Zero disables periodic saves. It works in sheets of 2,048 ticks: `Writer.play` steps the world and packs each frame, `Sheet.digests` hashes the frames one behind the other, and `Binder.bind` adds the digests, commands and saves to the recording. `aion.recording.record` takes the same arguments, plays the next sheet while a second core hashes the last one, and returns the same recording. Each digest needs the one before it, so the hashing of one world cannot use more cores. A `Recorder` in the [hooks of an interactive session](Session.md#recording) takes the command batch, state and events of each committed tick and adds its digest. Saving copies the accepted history without executing gameplay.

The initial BLAKE3 digest binds the format, scene identity and state. Later digests bind the previous digest, absolute tick, commands, state and events in Postcard order. A separate checksum covers the complete file. It cannot authenticate the sender.

Open the bounded `Envelope` and resolve its target and scene before choosing a state decoder. `Envelope.decode` checks the entire identity before reading the anchor or commands. A recording's anchor carries the absolute session tick. Commands and checkpoints use offsets from the anchor. The public seek and digest APIs take absolute ticks.

`Recording.verify` checks every tick from the anchor on one core. It plays a strip of up to 64 ticks in place, packs each frame behind the recorded digest of the tick before, hashes the frames side by side with `aion.hash.blake3_each` and compares them in tick order. Every link then holds from the first digest to the last, which is what hashing one tick after the other shows.

A stretch between two sealed checkpoints can be checked on its own: it starts from its recorded state and has to end in the next one. `Recording.parts` counts the stretches and `Recording.verify_part` checks one. `aion.recording.verify` checks all of them at the same time on the task pool. The first failure in tick order is the answer, so it gives the same reason at the same tick as `Recording.verify`. A recording without checkpoints is one stretch.

`seek` returns a `Playback` from the closest sealed checkpoint at or before the requested tick. Restoring directly on a checkpoint emits no cue. To inspect an event at tick k, seek to k minus one and call `recording.advance(mut playback)`. Each advance checks the next digest before exposing the result. A failed verification leaves the recording available for diagnosis.

## Cost and failure

`Chain` retains only the current digest and reusable scratch storage. `Chains` does the same for several worlds that advance side by side on one core: `for_each_tick_of` gives the commands of each tape tick by tick, `Chains.observe` packs the frame of one world, and the frames of a row are hashed together with `aion.hash.blake3_each`. Each world keeps its own tape, length and digest, the same digest that a recording of it ends in. `row_length` says how many worlds one job should take: eight when every worker gets a full row, one otherwise, because a core that is free early can then still take a whole world. Full recordings keep 32 bytes per tick plus the sparse commands and periodic saves. The in-memory file format caps a segment at 256 MiB. Capture hosts must segment long recordings and provide their own durability policy. The format is meant for test artifacts.

To run many worlds at once, give each job its index and call `std.tasks.for_n_bounded(worlds, workers)`. The core package holds no capability, so the caller grants `.Scheduler` and picks the worker limit. The package `aion.recording` holds the two calls that need the scheduler themselves. The limit is independent of the world count. Jobs can borrow one immutable recording or asset store. A world that halts returns its own `Halt` in its own slot. Discard a partially stepped world and restore a verified checkpoint. A stepping world whose event list has grown never touches the heap, and a recorder allocates only when its recording grows.

For a live client, keep the latest completed frame, gate ambiguous input during display loss and require an explicit resume. Preserve a known-good shader on compilation errors. Independent CPU replays continue whether a GPU exists or not.

## Recovery at a completed tick

The optional `aion.recovery` package provides one `Gate` per interactive session. It is a small state machine on the host side. It has no access to game state, replay hashes, a clock or a rendering API. Sealed CPU jobs never need a gate. A host calls `lost` from a device or context fault with its current epoch, the last completed tick and a monotonic millisecond counter. The milliseconds control the retry budget only; they never advance or enter a world. A completion may publish only while its `Epoch` is current, so a stale completion cannot consume a new epoch's retry allowance. Retire the old callbacks and graphics resources. If the ticket requests input reconciliation, queue a recorded cancel for each affected hold and neutralize affected axes. Do this once per interruption, and submit those commands on the first unsealed tick through normal recording. Do not convert a lost pointer into a release. Retain accepted commands in order and reserve space for their terminators before accepting a hold.

Recreate the view from the frozen state. Only report `frame_ready` after the replacement has rendered the same tick, including essential cues, and passed an error check. A stale epoch or wrong tick cannot enable `resume`, and the gate never resumes by itself. On explicit resume reset the presentation clock so downtime never becomes extra steps. The retry policy selects `Path.Reduced` after a second fault and `Path.InspectOnly` after a third. The host maps `Reduced` to a cheaper verified path. Thirty seconds of stable play resets the fault count. When no such path exists, the host calls `exhausted` and keeps input replay export available. Device health, retry timers and graphics tiers stay out of the state hash.
