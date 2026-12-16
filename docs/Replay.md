# Replaying one decision

A game implements `aion_core::Game`. Tick zero is the initial state. The host turns hardware events into semantic commands before stepping. It can call `seal` to order simultaneous events by tick, source and source sequence. The simulation receives one unambiguous slice per tick. Reject duplicate input identities, including identical copies of the same press.

## State contract

An identical build, ruleset, initial state and ordered commands must yield identical serialized state and events at every tick. The runtime gives the game one writer and a deterministic ordering. A game can still violate the contract if it samples a clock, reads mutable globals, uses unstable map iteration, performs data-dependent parallel reductions or relies on platform-dependent arithmetic.

Store every value that a later step reads. This includes evolved random streams, held inputs, fractional time, cached contact frames and solver history. Use canonical fixed-width fields and sorted containers. Check arithmetic or define wrapping explicitly. The optional observer should have no mutable access to a simulation. An interpolated drawing is never fed back as a collision transform.

## Evidence

`aion_replay::record` accepts the original state, sparse commands and a checkpoint interval. A zero interval disables checkpoints. The initial BLAKE3 digest commits to the format domain, tick rate and initial state. Each subsequent digest commits to the previous digest, session tick, ordered commands, resulting state and ordered events, serialized with Postcard. A save is also sealed against its tick and chain entry. A separate checksum covers the versioned file. Treat local recordings as trusted data. A checksum cannot authenticate the sender.

`Recording::verify` checks the rule identifier and rate, then starts from tick zero. `replay(from, through)` resumes from the closest compatible save at or before `from` and checks the suffix. It does not re-emit events at the restore boundary. Use `from = k - 1` to inspect events at tick k. A suffix check trusts the preceding checkpoint. Use full verification to check the entire prefix.

After changing rules, use `compare` on a compatible input and initial-state schema. A mismatched tick stops the comparison, even if the worlds later converge. Verify the intended fix with a separate assertion. Archive the old revision when field-level comparisons are needed. Never reinterpret a changed enum layout. Add an explicit converter for incompatible schemas. The game is responsible for the rules identifier, including simulation assets.

## Cost and failure

`Chain` retains only the current digest and reusable scratch storage. Full recordings keep 32 bytes per tick plus the sparse commands and periodic saves. The in-memory file format caps a segment at 256 MiB. Capture hosts must segment long recordings and provide their own durability policy. This early version is intended for test artifacts.

`run_batch` gives each job an immutable index. The worker limit is independent of world count. Completion order cannot reorder results. Catchable panics are reported in their own slots on unwind builds. Abort, process failure and Wasm traps need host supervision. Discard a partially stepped world and restore a verified checkpoint. Threadless Wasm runs the same jobs inline.

For a live client, keep the latest completed frame, gate ambiguous input during display loss and require an explicit resume. Preserve a known-good shader on compilation errors. Independent CPU replays continue whether a GPU exists or not.

## Recovery at a completed tick

The optional `aion-recovery` crate provides one `Gate` per interactive session. A host calls `lost` with its current epoch, the last completed tick and a monotonic millisecond counter. Retire the old callbacks and graphics resources. If the ticket requests input reconciliation, queue a recorded cancel for each affected hold and neutralize affected axes. Do this once per interruption. Do not convert a lost pointer into a release. Retain accepted commands in order and reserve space for their terminators before accepting a hold.

Recreate the view from the frozen state. Only report `frame_ready` after the replacement has rendered the same tick, including essential cues, and passed an error check. A stale epoch or wrong tick cannot enable `resume`. On explicit resume reset the presentation clock so downtime never becomes extra steps. The retry policy selects reduced graphics after a second fault and inspection-only mode after a third. Thirty seconds of stable play resets the fault count. Use `exhausted` when no usable replacement exists. Device health, retry timers and graphics tiers stay out of the state hash.
