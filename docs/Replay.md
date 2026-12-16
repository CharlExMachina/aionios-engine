# Replaying one decision

A game implements `aion_core::Game`. It chooses `TICK_HZ` once, and it must be nonzero. All persistent information belongs to `State`. Tick zero is the initial state. The `Runtime` tick is session time, separate from any scene-local time the game may reset. `Runtime::step` returns the ordered events of that tick, borrowed until the next step; there are no implicit observers.

The host turns hardware events into semantic commands before stepping. It can call `seal` to order simultaneous events by `Stamp`: tick, then source, then source sequence. A source increments its sequence within a tick. The simulation receives one unambiguous slice per tick. `seal` rejects a stamp outside `1..=last` and duplicate input identities, including identical copies of the same press.

## State contract

An identical build, ruleset, initial state and ordered commands must yield identical serialized state and events at every tick. The runtime gives the game one writer and a deterministic ordering. A game can still violate the contract if it samples a clock, reads mutable globals, uses unstable map iteration, performs data-dependent parallel reductions or relies on platform-dependent arithmetic.

Store every value that a later step reads. This includes evolved random streams, held inputs, fractional time, cached contact frames and solver history. Use canonical serialization: fixed-width fields in a fixed order and sorted containers, with no hash maps, no pointer-sized handles and no skipped authoritative fields. Check arithmetic or define wrapping explicitly. The optional observer should have no mutable access to a simulation. An interpolated drawing is never fed back as a collision transform.

`random_word` is SplitMix64 over a `u64` state the game stores and checkpoints. Give unrelated systems separate state words so a cosmetic draw cannot change gameplay randomness.

## Evidence

A `Tape` is a compact, sparse input script: a tick count and strictly increasing, non-empty batches. The batch order within a tick is final. `Tape::after` iterates the borrowed commands of each later tick without cloning or per-tick searches.

`aion_replay::record` accepts the original state, a tape and a checkpoint interval. A zero interval disables checkpoints. The initial BLAKE3 digest commits to the format domain, tick rate and initial state. Each subsequent digest commits to the previous digest, session tick, ordered commands, resulting state and ordered events, serialized with Postcard. `Chain` computes the same digests in constant memory. The rules identifier sits in the recording header and stays out of the chain, so two rule versions that behave identically produce identical digests. A save is also sealed against its tick and chain entry. A separate checksum covers the versioned file. Treat local recordings as trusted data. A checksum cannot authenticate the sender.

`Recording::verify` checks the rule identifier and rate, then starts from tick zero. `replay(from, through)` resumes from the closest compatible save at or before `from` and checks the suffix. It does not re-emit events at the restore boundary. Use `from = k - 1` to inspect events at tick k. A suffix check trusts the preceding checkpoint. Use full verification to check the entire prefix.

A recording has one schema: the state, command and event types of the build that reads it. After a rules change that keeps that schema, use `compare`. It runs the current build from tick zero and never loads the recording's saves. A mismatched tick stops the comparison, even if the worlds later converge. A divergence may be the intended fix, so verify it with a separate gameplay assertion. After a change to the state, command or event layout, record again. The game changes its rules identifier whenever rules, constants or authoritative assets change.

## Cost and failure

`Chain` retains only the current digest and reusable scratch storage. Full recordings keep 32 bytes per tick plus the sparse commands and periodic saves. The in-memory file format caps a segment at 256 MiB. Capture hosts must segment long recordings and provide their own durability policy. The format is meant for test artifacts.

`run_batch` gives each job an immutable index, its only input. The worker limit is independent of world count. Workers claim one world at a time with a single atomic increment, never one per tick. Jobs run on scoped threads, so they can borrow one immutable recording or asset store without reference counts. Results come back in index order; completion order cannot reorder them. Catchable panics are reported in their own slots on unwind builds. Abort, process failure and Wasm traps need host supervision. Discard a partially stepped world and restore a verified checkpoint. With one worker or one world, and on every Wasm target, the jobs run inline on the calling thread.

For a live client, keep the latest completed frame, gate ambiguous input during display loss and require an explicit resume. Preserve a known-good shader on compilation errors. Independent CPU replays continue whether a GPU exists or not.

## Recovery at a completed tick

The optional `aion-recovery` crate provides one `Gate` per interactive session. It is a small `no_std` state machine on the host side. It has no access to game state, replay hashes, a clock or a rendering API. Sealed CPU jobs never need a gate. A host calls `lost` from a device or context fault with its current epoch, the last completed tick and a monotonic millisecond counter. The milliseconds control the retry budget only; they never advance or enter a world. A completion may publish only while its `Epoch` is current, so a stale completion cannot consume a new epoch's retry allowance. Retire the old callbacks and graphics resources. If the ticket requests input reconciliation, queue a recorded cancel for each affected hold and neutralize affected axes. Do this once per interruption, and submit those commands on the first unsealed tick through normal recording. Do not convert a lost pointer into a release. Retain accepted commands in order and reserve space for their terminators before accepting a hold.

Recreate the view from the frozen state. Only report `frame_ready` after the replacement has rendered the same tick, including essential cues, and passed an error check. A stale epoch or wrong tick cannot enable `resume`, and the gate never resumes by itself. On explicit resume reset the presentation clock so downtime never becomes extra steps. The retry policy selects `Path::Reduced` after a second fault and `Path::InspectOnly` after a third. The host maps `Reduced` to a cheaper verified path. Thirty seconds of stable play resets the fault count. When no such path exists, the host calls `exhausted` and keeps input replay export available. Device health, retry timers and graphics tiers stay out of the state hash.
