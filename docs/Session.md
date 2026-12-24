# Interactive sessions

`aion.session` is the one host between a player's devices and the sealed commands a tick consumes. It works for any `aion.core.Game`. The game supplies its facts. The engine supplies the tick clock, the input path and its overflow rule, scripted playback, paused-edit previews, the replay digest chain, the recording, pauses, focus loss and device-loss recovery.

The package holds no capability, so it can read no clock, thread or platform state. Every time is a host-supplied microsecond value, and host time only decides which tick a command joins. The simulation sees sealed commands only. No call traps on input, timing or recovery order: every refusal is a `Refused` or `aion.core.Error` value.

## What the game supplies

Implement `Controls<S, C, E>` for the game type, with the state, command and event types of its `aion.core.Game<S, C, E>`.

| Item | Meaning |
| --- | --- |
| `limit(game)` | Live commands one tick accepts. Past it the overflow rule applies. Its type `Limit` holds no zero. |
| `rest(game, state, live, mut commands)` | Append the commands that end every control held after `live`: a held button, steering, a charge. `state` is what the player sees: the committed state with every pending command previewed when the game previews, the committed state otherwise. `live` are the live commands pending since the last rest; a game without a preview reads them to know what `state` does not show yet. Append nothing when nothing is held. |
| `preview(game, mut state, command, mut events)` | Optional. Applies one pending command to a disposable copy without advancing time, so a paused edit shows at once. The default shows nothing. |

`rest` is the only game fact the overflow rule, pauses, focus loss and device loss need. State, command and event own their data and derive `bind.Pack`, as [replay](Replay.md) requires. A session also needs a `Hooks<S, E>` type, which may do nothing.

## Input

A session takes one source of gameplay commands, chosen by its input type: live commands or a script, never both. Mixing them cannot be expressed, so a rest never cancels a scripted hold and a device rest never cancels an untimed edit.

| Type | Gameplay from | Calls | Use |
| --- | --- | --- | --- |
| `Untimed<C>` | Live commands | `submit(command)` | Commands for the next tick, previewed at once and accepted while paused. |
| `Timed.new(mapper, queue, sources)` | Live device samples and `submit` | `push(source, at_us, now_us, change)`, `track(change)`, `interrupt`, `mapper`, `with_mapper`, `input_epoch_us` | Samples in a bounded queue of `queue`, mapped to commands by `M: Mapper<X, C>` when their tick commits. Each of `sources` sources keeps its own clock clamp. |
| `Played.new(script)` | The script | None | Playback of a recorded tape, a comparison peer, a headless bot. |
| `Timed.played(mapper, queue, sources, script)` | The script | As for `Timed.new`, without `submit` | A demo or comparison driven by a script while the player's devices still reach the mapper for menus and shortcuts. Samples are queued, stamped, mapped in tick order and their commands dropped. |
| `Timed.planned(mapper, queue, sources, plan)` | `plan`, any `Input<C>` | As for `Timed.played`; `plan` reads the plan back | A host that starts live play, demos and comparisons in one session type. The plan's `live` says whether samples reach the simulation, its `script` appends the sealed commands of a tick. |

A script implements `Script<C>`: `commands(script, tick, mut out)` appends the sealed commands of a tick. `aion.core.Tape<C>` implements it when `C` derives `Copy`. Lookup is read-only, so a fault cannot advance a script past the last committed tick. Script commands are recorded and digested like any command; they are not capped, never make a rest owed and are never rested. A scripted session never calls `rest`.

A `Mapper<X, C>` has `map(change, mut commands) -> Flow` and `clear()`. `Commands<C>` only lets it append (`push`) or read and replace the last live command (`last` and `amend`, to coalesce movement). The rest batch and every command before it are sealed: `last` returns `.None` over them and `amend` requires a live command, so a rest is never amended. Reading `last` owes nothing. A sample whose commands do not fit is undone whole: its appends are dropped and its amendment is restored. `track(change)` maps a change and drops its commands: a host calls it for a device that moves while the session is paused or lost, so a mapper that keeps a fact through `clear`, such as which buttons are down, keeps it current. After `clear`, no change may produce a release or cancel for a press observed before it.

`map` returns `Flow.Stop` when the change asks the host to act before play continues: a menu, pause or restart shortcut. `advance` then finishes the tick that sample joins, every sample of that tick included, commits it and returns with `Progress.stopped` set to the sample's stamp, committing no later tick in that call. The host acts on the shortcut (for example `pause(reason, stamp)`) and calls `advance` again to continue. A stop changes nothing on its own: a host that ignores it and advances again commits the same ticks. Only `advance` stops; `step`, `set_rate`, `pause`, `interrupt` and `lost` commit to their own stamp. A sample undone by the overflow rule never stops.

A push stamped after `now_us` is clamped to it; a stamp behind its source's previous one is clamped forward. Both are counted. A sample stamped before the current input epoch is refused as `OldEpoch`; one with a source index of `sources` or more as `InvalidSource`. Refusals change nothing, counters included; hosts count them from the returned value.

## Hooks

`Hooks<S, E>` belong to the session (`Session.new(scene, initial, now_us, config, input, hooks)`, read through `hooks()`, changed inside `with_hooks() { mut hooks => ... }`). `committed(mut hooks, tick, state, events, last)` observes each committed tick, once, in order, on every call that commits. `last` is true for the final tick of the call, so presentation can deform only the final pose while still stepping every tick.

## Lifecycle

The session is in exactly one of four states. The recovery gate (`gate()`) carries the epoch, path and phase of a loss.

| State | Clock | Accepts | Leaves by |
| --- | --- | --- | --- |
| Running | Anchored at its last start | `push`, `submit`, `advance`, `step`, `interrupt`, `pause`, `lost`, `set_rate` | `pause`, `interrupt`, a stall, `lost`, a fault |
| Paused(reason) | None, so no time is owed | `submit` (previewed edits), `step` (frame advance), `pause` (changes the reason), `set_rate` (applies at unpause), `lost` | `unpause`, `lost`, a fault |
| Lost(pause) | None | `pause` and `unpause` (change what resume returns to), `frame_ready`, `resume`, `exhausted`, `lost` for the current epoch, `set_rate` (applies at resume) | `resume` after `frame_ready`, to Running or to the kept pause |
| Faulted | None | Nothing. Readers keep the last good tick | Never |

`Pause.Player` is a host or player pause, `Pause.Focus` comes from `interrupt`, and `Pause.Stall` from `advance` after a gap longer than `max_gap_us`, in which nobody can have played: a computer that slept, for example. A pause kept through a loss survives `resume`; the host calls `unpause` when the player continues.

### The clock

The clock counts elapsed time exactly, in millionths of a tick: from its anchor, `rate × elapsed_us` millionths, plus the phase it was anchored with. A tick completes when its millionths are reached; `alpha()` is the millionths of the current tick, 0 while not running. Tick `k`'s inclusive cutoff is the latest microsecond at which tick `k` has not yet been exceeded, so a stamp exactly on a whole boundary belongs to the tick that ends there.

`set_rate(rate, now_us)` first commits the ticks completed at the old rate and then carries the exact phase into the new rate, so slow motion changes speed without rescaling past time, and setting the current rate changes no tick, cutoff or alpha. Rate is host policy and never enters the digest.

The session keeps a lifecycle floor: the latest host time it has acted at (construction, every advance, pause, interrupt, loss and restart stamp). Every restart (`unpause`, `resume`, `start_clock`) anchors at the later of its own stamp, the floor and the input epoch, with phase 0 on the committed tick. Paused or lost time is therefore never owed, a restart never rewinds behind a stamp the session already used, and the clock never starts before the epoch whose samples it accepts.

#### Slow pictures

A game whose pictures take longer than `max_step_us` plays slowly and does not stop. Each `advance` gives it `max_step_us`, and the clock leaves out the rest of the gap with the part of a tick it had begun. At one picture a second the default moves the game 150 ms with each picture. Without this limit a game whose ticks cost time would owe more of them after every picture. Samples stamped in the time left out are kept: they join the next tick, in their order, and do not count as late. `pause`, `interrupt`, `lost` and `set_rate` give a slow picture the same time as `advance`. A host that has to catch up with a longer hitch whole sets `max_step_us` to that length.

`start_clock(now_us)` anchors a fresh session at its first frame: only the clock built by `Session.new`, at tick 0, before any pause, loss or earlier `start_clock`. Samples already queued still join tick 1.

## Calls

| Call | Effect |
| --- | --- |
| `advance(now_us)` | Commit every tick the clock has completed, or stop after the tick of a sample whose mapping returned `Flow.Stop`. It gives the game at most `max_step_us`, 150 ms unless the host says otherwise, and [drops the rest of a longer gap](#slow-pictures). A gap over `max_gap_us`, 30 s, commits nothing and pauses with `Pause.Stall` like `pause` at `now_us`: queued samples are discarded and owed timed holds rested. The missed time is dropped. Returns `Progress { ticks, dropped, stopped }`. |
| `step()` | Commit the next tick now: a frame advance while paused, or a headless host. Ignores the clock and the stall limit. |
| `pause(reason, at_us)` | Commit the ticks that an `advance` to `at_us` would commit, end the timed epoch at `at_us`, rest owed timed holds, pause. While paused or lost it only changes the reason. |
| `interrupt(at_us, now_us)` | Focus or visibility lost at `at_us`. See below. |
| `lost(epoch, at_us)` | Device or context loss. See below. |
| `shown()`, `shown_events()` | What to draw, and its events: the frozen committed tick with no events from a loss until the next accepted command or commit, the committed tick and its events when nothing is pending, otherwise the preview and the events of the latest previewed command. |
| `events()` | Events of every tick the latest successful `advance`, `step`, `set_rate`, `pause`, `interrupt` or `lost` committed, tagged with their tick; empty when that call committed nothing. Refused calls, and `pause`, `lost` and `set_rate` outside Running, leave them. A call that faults keeps the events of the ticks it committed before the fault, or, when it committed none, the previous call's events. |
| `digest()`, `tape()`, `truncated()`, `recording()` | The live digest chain, the committed commands as an `aion.core.Tape`, whether `record_limit` was passed, and a view of the sealed `aion.core.Recording` with checkpoints. |
| `counters()` | Samples, clamps, late samples, overflows, discarded samples, rest batches, stalls, queue and pending peaks. Never digested. |

## The overflow rule

**An input that does not fit is refused. When any live command entered the simulation since the last rest, or the session started holding a control, the game's rest commands are appended. Timed samples of the refused input's span are discarded and the mapper is cleared.**

- **Untimed:** `submit` at `limit` pending commands returns `Refused.Full { discarded: 0 }` and rests.
- **Queue full:** `push` with `queue` samples waiting returns `Refused.Full { discarded }`, discards them, clears the mapper, starts the input epoch at `now_us` and rests.
- **Mapping:** a sample mapped at commit that would grow the tick past `limit` is undone whole. The rest of that tick's samples (stamped at or before its cutoff) are discarded with it, the mapper is cleared, the input epoch starts one microsecond after the cutoff, and the rest lands in that same tick. Samples stamped after the cutoff stay queued in order and map into later ticks with the cleared mapper. The committing call reports the discarded samples in `Progress.dropped`.

Guarantees:

- **No control stays held.** Every control held at the overflow ends in that tick or the next, once. A release refused afterwards has nothing left to release, and the cleared mapper ignores the late release of a press it has forgotten.
- **No press is overwritten.** A refused input is refused whole; nothing accepted is evicted, reordered or amended.
- **Bounded.** A tick holds at most `limit` live commands plus one rest batch, plus its script. A second rest needs a live command accepted after the first, and a live command is accepted only while the tick has room. The rest suffix is sealed, so a coalescing mapper cannot amend it and make a later rest owed.
- **No spurious rest.** A rest is owed only after a live command was appended or amended, or when a live session's `rest(initial, [])` is not empty at construction. A sample the mapper ignores owes nothing, and a rest batch that appends nothing is not counted.

## Pauses and focus

A pause commits the ticks completed by its stamp, ends the timed epoch at the stamp (queued samples discarded, mapper cleared) and, for timed input, appends the rest when one is owed. Untimed edits keep flowing during a pause as previewed edits and are not rested, so a paused edit keeps its hold.

`interrupt(at_us, now_us)` commits every tick through the first unsealed tick whose inclusive cutoff covers `at_us`, with the next open tick as the floor. That last tick takes only samples stamped at or before `at_us`; later samples leave with the epoch, and the rest lands in that tick. A focus loss exactly on a boundary therefore commits no extra tick. A stamp before the input epoch is a retired callback and is refused as `OldEpoch`, changing nothing; a stamp equal to the epoch belongs to the current epoch, exactly as for samples. A host that receives `OldEpoch` while focus is still lost calls `pause(.Focus, now_us)`; a session already paused returns `Refused.Paused` and stays paused. When `at_us` falls inside a tick already sealed by `advance`, nothing sealed is rolled back: the floor tick commits with only the samples stamped at or before `at_us`. A gap longer than `max_gap_us` between the previous advance and `at_us` only pauses, as a stall does.

## Device loss

`lost(epoch, at_us)` refuses a stale epoch as `OldEpoch` and an exhausted gate as `Suspended`, changing nothing. Otherwise a running session first commits the ticks completed by `at_us`. Then the gate seals the tick, and when the loss interrupts live play the timed epoch ends and the rest is appended when owed. `Loss` reports the ticket, the rest commands appended (the last `rested` entries of `pending()`) and the sealing `Progress`. The host redraws `shown()`, calls `frame_ready(epoch, tick)` and then `resume(epoch, now_us)`. Repeated losses within 30 s move to the reduced path, then to inspect only, where the digest and recording stay readable.

## Faults

A commit steps a copy of the committed state and observes it in the digest chain before publishing anything. When the game's step fails with `aion.core.Halt`, nothing of that tick is published: tick, state, digest, tape and recording stay at the last good tick, `events()` keeps what the table above says, the tick's script commands are dropped, its live commands stay in `pending()`, the hooks do not observe it, and the session is Faulted. Every mutating call then returns `Refused.Fault` with the reason, including `with_hooks` and `with_mapper`, and `start_clock`, `unpause`, `resume`, `frame_ready` and `exhausted` return false. Ticks committed earlier in the same call stay committed and were observed. The copy costs one state clone per tick.

## Recording

A recording stores the commands each tick committed, rest and script commands included, and no host decision. Replaying it never consults the overflow rule, the clock or the mapper; a `Played` session over its tape steps the same digests. Committed commands sit in one flat list and the pending buffer is reused, so one large tick does not make later ticks expensive, and a session whose lists have grown touches the heap only when its recording grows. Past `record_limit` commands the session keeps playing and `recording()` returns `Truncated`; `tape()` keeps the prefix that fit and is never presented with a later live digest. A `record_limit` of 0 keeps no recording at all, not even the digest of a tick without commands.

`begin_recording()` starts a new history at the committed state, absolute tick and digest. Use it after a full buffer. A new history preserves the chain and leaves sealed recordings independent. Saving runs no gameplay steps. Call `recording.verify(scene)` with a scene of the same identity to check the sealed recording, including every event.

## Determinism

For timed input, the committed ticks, the recording and the digest depend only on the stamped stream when every sample and every pause, unpause, focus, loss, resume and rate stamp reaches the session before any call at or after that stamp commits a tick. A tie counts: a sample stamped exactly on a boundary must arrive before the advance to that boundary, because that advance seals its tick. The frame schedule then changes nothing, overflows and rests included. A host action decided by a mapped shortcut is stamp-defined when the host acts at `Progress.stopped`, since `advance` commits nothing after that sample's tick before the host has acted.

Two [tests](../pkg/session/schedule_tests.blood) check this. "every frame schedule commits the same ticks through overflows pauses focus and loss" drives one stream with mapping overflows, rate changes, focus losses, player pauses and two device losses through sixteen frame schedules and gets one tape and one digest with no late sample; frame-stamped input, the negative control, does not. Removing the deterministic cutoff from mapping overflows, or the seal from `pause` or `lost`, makes it fail. "every frame schedule commits the same script while live samples only reach the mapper" drives the same stream into a `Timed.played` session whose script holds and releases controls: every schedule commits exactly the script, rests nothing and dispatches the same samples to the mapper in the same order. Letting the played mapper's commands into the tick makes it fail.

## Model check

The [model](../pkg/session/model_tests.blood) runs the real session through every order of calls that can matter, for one timed control and for two untimed controls. The calls are press and release, a neutral command, a command that halts the game, one microsecond passing, a frame, a step, a pause, an unpause, a focus loss, a device loss, a ready frame and a resume. Two states count as one when no later call can tell them apart. Every reachable state satisfies these rules:

- A paused timed session, and any lost session, holds nothing once its pending commands apply, and queues nothing.
- A control is held only while it is pressed or its release waits in the queue.
- A tick holds at most `limit` live commands plus one rest batch.
- What is shown is the committed state with the pending commands applied.
- A refused call changes nothing it does not report. A digest moves only with its tick. A halted step leaves tick, digest and state alone.
- A lost session takes no input and seals no tick, and only a resume after a ready frame ends the loss.
- A faulted session never moves.

The same model catches a game whose `rest` appends nothing and a game whose `preview` hides a command. [Random walks](../pkg/session/parity_tests.blood) over every call hash each observable value and compare the result with fixed reference digests.

## Limits

The limits are explicit:

- **Late delivery.** A sample stamped at or before the cutoff of a tick already committed joins the next unsealed tick and is counted as late, including a sample stamped exactly on a cutoff its tick already sealed. A stamp equal to a fresh epoch's origin is on time. A delayed focus or loss callback cannot reopen sealed ticks.
- **Queue exhaustion.** How many samples wait at once depends on how often the host advances. A full queue ends the epoch at the push's `now_us`.
- **Untimed input** joins whatever tick is next when it is submitted.
- **Slow pictures and stalls.** A gap longer than `max_step_us` or `max_gap_us` is a property of the frame schedule.
- **Host stamps.** Restarts anchor at the stamp the host passes, raised to the lifecycle floor. A host that passes frame times instead of event stamps gets frame-time behaviour.
