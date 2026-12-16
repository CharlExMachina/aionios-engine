# Interactive sessions

`aion-session` is the one host between a player's devices and the sealed commands a tick consumes. It works for any `aion_core::Game`. A game supplies its facts. The engine supplies the tick clock, the input queue and its overflow rule, paused-edit previews, the replay digest chain, the recording, pauses, focus loss and device-loss recovery.

The crate reads no clock, thread or platform state. Every time is a host-supplied microsecond value, and host time only decides which tick a command joins. The simulation sees sealed commands only. It builds for `wasm32-unknown-unknown`.

## What the game supplies

Implement `Controls` for the game type.

| Item | Meaning |
| --- | --- |
| `const PENDING` | Commands one tick accepts from devices and `submit`. Past it the overflow rule applies. |
| `type Mapper` | Device interpretation for timed input: `map(change, &mut commands)` and `clear()`. `commands` already holds the tick's pending commands, so a mapper may coalesce movement by amending the last one; a sample that does not fit is undone whole. `Direct` passes a change through when it already is a command. After `clear`, no change may produce a release or cancel for a press observed before it. |
| `fn rest(state, &mut commands)` | The commands that end every control `state` holds: a held button, steering, a charge. After them the state holds nothing. Empty when nothing is held. |
| `fn preview(state, command, &mut events)` | Optional. Applies one pending command to a disposable copy without advancing time, so a paused edit shows at once. The default shows no preview. |

`rest` replaces any list of "terminal" or "stop-type" commands. It is the only game fact the overflow rule, pauses, focus loss and device loss need.

State, command and event must be `Clone + Serialize` with canonical serialization, as [replay](Replay.md) requires.

## Calls

| Call | Use |
| --- | --- |
| `Session::new(initial, now_us, Config::of::<G>())` | A live session at tick 0. `Config` holds the clock rate (slow motion uses a lower one), the stall limit (`max_gap_us`, default 150 ms), the recording limit and the checkpoint interval. |
| `start_clock(now_us)` | Re-anchor the clock at the first frame. Samples already queued still join tick 1. |
| `push(source, at_us, now_us, change)` | Timed device input. It is mapped when its tick commits. Future stamps clamp to `now_us`; a backward stamp clamps to its source's previous one. |
| `submit(command)` | Untimed command for the next tick, previewed at once. Accepted while paused. |
| `advance(now_us)` | Commit every tick the clock has completed. A gap over `max_gap_us` pauses with `Pause::Stall` instead of catching up. |
| `step()` | Commit the next tick now: a frame advance while paused, or a headless host. |
| `*_with(hooks)` | The committing calls with `Hooks`: `script(tick, &mut commands)` appends sealed commands (a demo, a tour, a bot, a peer, a `Tape`), `committed(tick, &state, &events)` observes each committed tick for presentation that advances per tick. |
| `pause(reason, now_us)`, `unpause(now_us)` | Stop the clock without debt. See below. |
| `interrupt(at_us, now_us)` | Focus or visibility lost at `at_us`. Commits through the tick containing it, then pauses with `Pause::Focus`. |
| `lost(epoch, now_us)`, `frame_ready(epoch, tick)`, `resume(epoch, now_us)`, `exhausted(epoch)` | Device or context loss through the `aion-recovery` gate. Stale epochs change nothing. |
| `preview()`, `shown()` | The committed state with pending commands previewed. `shown()` is what to draw: the frozen committed tick while a loss is pending. |
| `events()` | Events of every tick the latest committing call produced, tagged with their tick. |
| `digest()`, `tape()`, `recording()` | The live digest chain, the committed commands, and a verified `aion_replay::Recording` rebuilt from them. |
| `counters()` | Host diagnostics: samples, clamps, late and stale samples, overflows, discards, rests, stalls, queue and pending peaks. Never digested. |
| `mapper_mut()` | Host UI may feed the mapper directly while paused and drop what it maps. The mapper is cleared at every epoch start. |

Refusals are values: `Refused::{Suspended, Paused, Full, OldEpoch, InvalidSource, Fault}` and `RecordError::{Truncated, Mismatch, Replay}`. No call panics on input, timing or recovery order. A digest serialization failure becomes `Refused::Fault` and stops the session with its committed state readable.

## Input epochs

An input epoch is the span in which timed samples are accepted. Every pause, unpause, loss, resume and overflow ends it: queued samples are discarded and counted, the mapper is cleared, and samples stamped before the new epoch are refused as `OldEpoch`. Unpausing and resuming also re-anchor the clock at the committed tick, so paused or lost time is never owed.

## The overflow rule

**An input that does not fit is refused. The timed input epoch ends. If any command entered the simulation since the last rest, the game's rest commands are appended to the next tick.**

"Does not fit" means the next tick already holds `PENDING` commands (an untimed submit, or the commands one timed sample maps to at commit), or `QUEUE` timed samples are waiting. Commands accepted earlier stay. Scripted commands are sealed and never capped.

What it guarantees:

- **No control stays held.** Every control held when the overflow happened ends in the next tick, exactly once. A release refused afterwards has nothing left to release: the hold is already over, and the cleared mapper ignores the late release of a press it no longer knows.
- **No press is overwritten.** A refused input is refused whole. Nothing accepted is evicted or reordered.
- **Bounded.** A tick never holds more than `PENDING` plus one rest batch. A second rest needs a command accepted after the first, and a command is accepted only below `PENDING`.
- **Visible.** The refusal is `Refused::Full { discarded }`, and `counters()` records the overflow, the discards and the rest.

`no_interleaving_leaves_a_control_held` checks the first three over 300 random interleavings of timed keys, untimed commands, floods, pauses, losses and steps at an 8-command cap. Its negative control, a game whose rest ends nothing, leaves controls held in the same runs.

Why this rule and not the two the hosts had:

- *"Stop-type inputs are always accepted"* (the street host). Pending memory had no bound: any flood of releases grows the tick. It needed a second game fact (which commands are terminal) that could disagree with what recovery cancels. It also cannot apply to the timed queue, where samples are device changes whose meaning depends on mapper state.
- *"Pause on overflow"* (the rooftop host). It turned an input flood into a UI interruption the player has to dismiss. Ending the epoch and resting already makes the state safe, so the pause added nothing to correctness. A host may still pause in response to `Refused::Full`.

The rule keeps `aion-input`'s documented queue contract (cancel held controls, start a fresh epoch, never silently drop a release or overwrite a press) and applies it to untimed commands too.

### How each game mode behaves under it

**Street (Launch and Pull).** Untimed commands, `PENDING = 4096`, `rest` = `CANCEL 0` when the preview holds and `AXIS 0` when it steers. Below 4,096 nothing changes. At 4,096 the next input is refused, and `CANCEL 0` and `AXIS 0` are appended when the preview holds or steers. Every later input to that tick is refused until it commits, releases included. A hold that was active when the tick filled therefore ends as a cancel, not as a later release. The tick holds at most 4,098 commands instead of growing without bound.

**Rooftop Run.** Timed device changes, `QUEUE = 256`, `rest` = `Action::Clear`. At 256 waiting samples the next sample is refused, the waiting samples are discarded, the controls mapper is cleared and `Action::Clear` joins the next tick when any action entered the motor since the last clear. Play continues; it no longer pauses with an overflow state.

## Pauses and focus

A pause stops the clock and ends the timed epoch. Rest commands are appended only when a device sample was mapped since the last rest, because device releases during a pause are never observed. Untimed commands keep flowing during a pause as previewed edits, so they are not rested: a street paused edit keeps its hold. `advance` and `push` wait for `unpause`. `step` still commits, for frame advance.

`interrupt(at_us, now_us)` commits every tick through the one containing `at_us`, using only samples stamped at or before it. The rest commands land in that same tick. Then the session pauses with `Pause::Focus`. After a gap longer than `max_gap_us` it only pauses.

## Device loss

The session owns one `aion_recovery::Gate`. `lost` freezes input and stepping, ends the timed epoch and, when the loss interrupts live play, appends the rest commands. `Loss` reports the gate's ticket, how many rest commands were appended (the last entries of `pending()`) and how many samples were discarded. The host redraws `shown()` (the frozen tick), calls `frame_ready(epoch, tick)` and then `resume(epoch, now_us)` when the player continues. Repeated losses within 30 s move to the reduced path, then to inspect only, where the digest and recording stay readable.

## Determinism

A recording stores the commands each tick committed, rest commands included, and no host decision. Replaying it never consults the overflow rule, the clock or the mapper. The tests in `crates/aion-session/tests` drive one timestamped stream through sixteen frame schedules and get one tape and one digest; frame-stamped input, the negative control, does not. Per-tick live digests equal the rebuilt recording's marks, the recording survives an encode and decode round trip and checkpoint replay, and a fresh session fed the tape through `step_with` reproduces every tick's digest.

## Port plan

The city mode of Whisker Crackers is pinned to engine revision `d966bae`, which has no `aion-input` crate, and Rooftop Run to `4a7832b`. Both move to the engine revision that contains `aion-session`. Moving the city pin changes its rules fingerprint (its build script hashes the lockfile), so references recorded under the old fingerprint are regenerated from the new build, not kept.

### Street host: `crates/whisker-runtime/src/session.rs`

| Today | With `aion-session` |
| --- | --- |
| `Host` (`Runtime`, `Chain`, `Gate`, pending vector, preview copy) | `Session<Rules, 1, 1>`. The timed queue is unused. |
| `QUEUE = 4096` | `const PENDING: usize = 4096` on `Rules`. |
| `terminal`, `accepts` | Deleted. The overflow rule replaces them. |
| The hold and steering checks in `lost` | `fn rest`: `Input(CANCEL, 0)` if `state.hold.is_some()`, `Input(AXIS, 0)` if `state.axis != 0`. |
| `rules::preview` called by `push` | `fn preview` on `Rules`, same body. `Game::step` keeps calling it. |
| `Mapper` | `Direct` (no timed input today). |
| `submit` | `Input::checked` in the ABI, then `submit`. `Rejected::Invalid` stays a game refusal at the ABI. `QueueFull` and `Suspended` become `Refused::Full` and `Refused::Suspended`. |
| `step` | `step()` for frame advance and the headless rehearsal. The browser's `StreetClient` time bank (`web/rig/viewer/stretch/client.js`) and `Track::frame`/`clamp_bank` in `whisker-player/src/perform.rs` become `advance(now_us)`. Per-tick pose updates move into `Hooks::committed`. |
| `current: Frame` | Game code: `rules::view` over `shown()` after each call. |
| `cues` | `events()` filtered through `rules::cue`. |
| `logged()`, `inputs` | Always on, bounded by `Config::record_limit`. `LiveLog` is built from `batches()` or `tape()`. Pending edits are not part of the log until they commit. |
| `digest()`, `digest_bytes()`, `rules()` | `aion_replay::hex(digest())`, `digest()`, `Rules::RULES`. |
| `Loss` bit layout | Stays in `wasm.rs`: path bits from `Loss::ticket.path`, 4 and 8 from the last `Loss::rested` entries of `pending()`. |
| `lost(epoch, ms)` | `lost(epoch, ms * 1000)`. `resume` also takes `now_us`. `frame_ready` and `exhausted` are unchanged. |

Deleted game code: all of `session.rs` except the ABI glue above, and its four tests. The engine tests cover the rule. The "Input acceptance at a full queue" section of `docs/Recording.md` is rewritten to point at the engine rule.

Behaviour changes:

1. At a full tick, releases, cancels and `AXIS 0` are refused instead of accepted. The hold or steering active at the overflow ends with the appended `CANCEL 0`/`AXIS 0`. Tests that pin the old digests (`a_paused_full_queue_still_accepts_every_space_release` in `native/crates/whisker-player/tests/controls.rs`, and the session tests) get new expectations from the new build.
2. A loss after an overflow already rested in the same tick reports no hold or steering bits, because nothing is left to end.
3. Preview events accumulate across all pending commands. Today they hold only the latest command's events.
4. The pause key calls `pause(Pause::Player)` and the resume key `unpause`. Untimed edits keep flowing during the pause, as today.
5. A host hitch over 150 ms pauses with `Pause::Stall`. The street player has no stall screen, so it calls `unpause` at once. The missed time is dropped, as `clamp_bank` dropped it.

### Rooftop host: `platform/src/session.rs`

| Today | With `aion-session` |
| --- | --- |
| `Session` (`Runtime`, `Chain`, `Timeline`, `Queue<Change, 256, SOURCES>`, pending, batches) | `Session<Game, 256, SOURCES>`. |
| `Controls::dispatch` and `Shortcut` output | `type Mapper = Devices`, a wrapper holding `Controls` and a shortcut list. `map` calls `dispatch` with the tick's pending commands, so its `Move` coalescing works as today; `clear` calls `Controls::clear`. The host drains shortcuts through `mapper_mut()` after each call. |
| `Change::Suspend` and its `Action::Clear` | Deleted. `interrupt` commits through the lost instant and rests. |
| `freeze(now, reason)`, `resume(now)` | `pause(Pause::Player | Focus | Stall, now)`, `unpause(now)`. |
| `submit(stamp, now, change)` | `push(change.source(), stamp, now, change)`. While paused, controller changes stamped at or after `input_epoch_us()` go to `mapper_mut()` for shortcuts and their actions are dropped, as today. |
| `interrupt(at, now)`, `advance(now)`, `start_clock(now)` | Same names in the engine. |
| `one()`, `commit()` | Engine. Scene and gait stepping move into `Hooks::committed`. |
| Demo and comparison tracks, `follow` | `advance_with` or `step_with` with a `Hooks::script` that plays the track. Live samples are not pushed during a demo. Comparison uses `Config { rate: HZ / 2, .. }`. |
| `playback_step` | `step_with(&mut tape)`. |
| `recording()`, `batches`, `inputs`, `truncated`, `MAX_EVENTS` | `recording()`, `batches()`, `truncated()`, `Config::record_limit` (262,144 by default). |
| `stats: Counters` | `counters()`. JSON field names change to the engine's. |
| `cues`, `alpha` | `events()`, `alpha()` in millionths. |
| `paused` states `ACTIVE`, `PAUSE`, `LOST`, `STALL` | `paused()`. |
| `paused` state `OVERFLOW` | Deleted with the pause on overflow. |
| `paused` state `RENDER` and the web `suspend(ACTIVE)` toggle | The recovery gate: render loss calls `lost`, the first good frame `frame_ready`, the player's resume `resume`. |

The game's facts are `const PENDING: usize = 512` (above anything 256 samples map to, so the queue limit binds first), `rest` = `Action::Clear`, no preview.

Deleted game code: all of `session.rs` except the `Devices` mapper wrapper and the stage hooks, the `Change::Suspend` variant, the pause state constants, the overflow and render pause handling in `wasm.rs` and in `native/crates/whisker-metal/src/rooftops/app.rs`.

Behaviour changes:

1. A queue overflow no longer pauses. Play continues with controls cleared.
2. A pause appends `Action::Clear` only when a device sample was mapped since the last clear. A pause right after another pause, or before any input, adds nothing. Recordings of such sessions lose a redundant `Clear`.
3. Render loss gains the gate's retry budget: a second loss within 30 s selects the reduced path, a third inspect only.
4. Diagnostic counter names change in exported JSON.

### Verification for the port task

Both modes pass their existing replay suites after the expectations listed above are regenerated from the new build. The native player and the Wasm module share one session host. The city's `whisker` rehearsal digest is unchanged by the session move itself (the rehearsal never fills a tick) and changes only with the engine pin's rules fingerprint.
