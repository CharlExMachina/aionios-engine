# Interactive sessions

`aion-session` is the one host between a player's devices and the sealed commands a tick consumes. It works for any `aion_core::Game`. The game supplies its facts. The engine supplies the tick clock, the input path and its overflow rule, paused-edit previews, the replay digest chain, the recording, pauses, focus loss and device-loss recovery.

The crate reads no clock, thread or platform state. Every time is a host-supplied microsecond value, and host time only decides which tick a command joins. The simulation sees sealed commands only. It builds for `wasm32-unknown-unknown`. No call panics on input, timing or recovery order: every refusal is a `Refused` or `RecordError` value.

## What the game supplies

Implement `Controls` for the game type.

| Item | Meaning |
| --- | --- |
| `const PENDING` | Live commands one tick accepts. Past it the overflow rule applies. At least 1, checked at compile time. |
| `fn rest(state, live, commands)` | Append the commands that end every control held after `live`: a held button, steering, a charge. `state` is what the player sees: the committed state with every pending command previewed when the game previews, the committed state otherwise. `live` are the live commands pending since the last rest; a game without a preview reads them to know what `state` does not show yet. Append nothing when nothing is held. |
| `fn preview(state, command, events)` | Optional. Applies one pending command to a disposable copy without advancing time, so a paused edit shows at once. The default shows nothing. |

`rest` is the only game fact the overflow rule, pauses, focus loss and device loss need. State, command and event are `Clone + Serialize` with canonical serialization, as [replay](Replay.md) requires.

## Input

A session takes one kind of live input, chosen by its type. Mixing timed device samples and untimed commands in one session cannot be expressed, so a device rest never cancels an untimed edit.

| Type | Calls | Use |
| --- | --- | --- |
| `Untimed` | `submit(command)` | Commands for the next tick, previewed at once and accepted while paused. |
| `Timed<M, QUEUE, SOURCES>` | `push(source, at_us, now_us, change)`, `interrupt`, `mapper`, `mapper_mut`, `input_epoch_us` | Device samples in a bounded queue of `QUEUE`, mapped to commands by `M: Mapper` when their tick commits. Each of `SOURCES` sources keeps its own clock clamp. |

A `Mapper` has `map(change, &mut Commands)` and `clear()`. `Commands` only lets it append (`push`) or amend the last live command (`last_mut`, to coalesce movement). The rest batch and every command before it are sealed: `last_mut` returns `None` over them, so a rest is never amended. A sample whose commands do not fit is undone whole: its appends are dropped and its amendment is restored. `Commands::new` wraps a scratch vector for a host that feeds the mapper outside the session (paused shortcut routing, a demo that drops gameplay) and discards what it maps. After `clear`, no change may produce a release or cancel for a press observed before it.

A push stamped after `now_us` is clamped to it; a stamp behind its source's previous one is clamped forward. Both are counted. A sample stamped before the current input epoch is refused as `OldEpoch`; one with a source index of `SOURCES` or more as `InvalidSource`. Refusals change nothing, counters included; hosts count them from the returned value.

## Hooks

`Hooks` belong to the session (`Session::new(.., hooks)`, read through `hooks()` and `hooks_mut()`). Every call that commits ticks runs them, once per tick, in order.

- `script(tick, &mut commands)` appends sealed commands after the tick's live commands and its rest: a demo track, a comparison loop, a recorded tape, a bot. They are recorded and digested like any command. They are not capped, never make a rest owed and are never rested.
- `committed(tick, &state, &events, last)` observes each committed tick. `last` is true for the final tick of the call, so presentation can deform only the final pose while still stepping every tick.

## Lifecycle

The session is in exactly one of four states. The recovery gate (`gate()`) carries the epoch, path and phase of a loss.

| State | Clock | Accepts | Leaves by |
| --- | --- | --- | --- |
| Running | Anchored at its last re-anchor | `push`, `submit`, `advance`, `step`, `interrupt`, `pause`, `lost`, `set_rate` | `pause`, `interrupt`, a stall, `lost`, a fault |
| Paused(reason) | None, so no time is owed | `submit` (previewed edits), `step` (frame advance), `pause` (changes the reason), `set_rate` (applies at unpause), `lost` | `unpause`, `lost`, a fault |
| Lost(pause) | None | `pause` and `unpause` (change what resume returns to), `frame_ready`, `resume`, `exhausted`, `lost` for the current epoch, `set_rate` (applies at resume) | `resume` after `frame_ready`, to Running or to the kept pause |
| Faulted | None | Nothing. Readers keep the last good tick | Never |

`Pause::Player` is a host or player pause, `Pause::Focus` comes from `interrupt`, and `Pause::Stall` from `advance` after a gap longer than `max_gap_us`. A pause kept through a loss survives `resume`; the host calls `unpause` when the player continues.

`start_clock(now_us)` re-anchors a fresh session at its first frame; samples already queued still join tick 1. Every unpause and resume re-anchors the clock at `max(now_us, input epoch)` on the committed tick, so paused or lost time is never owed and the clock never starts before the epoch whose samples it accepts. `set_rate(rate, now_us)` first commits the ticks completed at the old rate and then keeps the fraction of the current tick already elapsed, so slow motion changes speed without rescaling past time. Rate is host policy and never enters the digest.

## Calls

| Call | Effect |
| --- | --- |
| `advance(now_us)` | Commit every tick the clock has completed. A gap over `max_gap_us` since the previous advance commits nothing and pauses with `Pause::Stall` like `pause` at `now_us`: queued samples are discarded and owed timed holds rested. The missed time is dropped. Returns `Progress { ticks, dropped }`. |
| `step()` | Commit the next tick now: a frame advance while paused, or a headless host. Ignores the clock and the stall limit. |
| `pause(reason, at_us)` | Commit the ticks completed by `at_us` when it lies within `max_gap_us` of the previous advance, end the timed epoch at `at_us`, rest owed timed holds, pause. While paused or lost it only changes the reason. |
| `interrupt(at_us, now_us)` | Focus or visibility lost at `at_us`. See below. |
| `lost(epoch, at_us)` | Device or context loss. See below. |
| `shown()` | What to draw: the frozen committed tick with no events from a loss until the next accepted command or commit, the committed tick and its events when nothing is pending, otherwise the preview and the events of the latest previewed command. |
| `events()` | Events of every tick the latest committing call produced, tagged with their tick. |
| `digest()`, `batches()`, `truncated()`, `recording()` | The live digest chain, the committed commands, whether `record_limit` was passed, and a verified `aion_replay::Recording` rebuilt from the batches. |
| `counters()` | Samples, clamps, late samples, overflows, discarded samples, rest batches, stalls, queue and pending peaks. Never digested. |

## The overflow rule

**An input that does not fit is refused. When any live command entered the simulation since the last rest, or the session started holding a control, the game's rest commands are appended. Timed samples of the refused input's span are discarded and the mapper is cleared.**

- **Untimed:** `submit` at `PENDING` pending commands returns `Refused::Full { discarded: 0 }` and rests.
- **Queue full:** `push` with `QUEUE` samples waiting returns `Refused::Full { discarded }`, discards them, clears the mapper, starts the input epoch at `now_us` and rests.
- **Mapping:** a sample mapped at commit that would grow the tick past `PENDING` is undone whole. The rest of that tick's samples (stamped at or before its cutoff) are discarded with it, the mapper is cleared, the input epoch starts one microsecond after the cutoff, and the rest lands in that same tick. Samples stamped after the cutoff stay queued in order and map into later ticks with the cleared mapper. The committing call reports the discarded samples in `Progress::dropped`.

Guarantees:

- **No control stays held.** Every control held at the overflow ends in that tick or the next, once. A release refused afterwards has nothing left to release, and the cleared mapper ignores the late release of a press it no longer knows.
- **No press is overwritten.** A refused input is refused whole; nothing accepted is evicted, reordered or amended.
- **Bounded.** A tick holds at most `PENDING` live commands plus one rest batch, plus its script. A second rest needs a live command accepted after the first, and a live command is accepted only while the tick has room. The rest suffix is sealed, so a coalescing mapper cannot amend it and make a later rest owed.
- **No spurious rest.** A rest is owed only after a live command was appended or amended, or when `rest(initial, [])` is not empty at construction. A sample the mapper ignores owes nothing, and a rest batch that appends nothing is not counted.

## Pauses and focus

A pause commits the ticks completed by its stamp, ends the timed epoch at the stamp (queued samples discarded, mapper cleared) and, for timed input, appends the rest when one is owed. Untimed edits keep flowing during a pause as previewed edits and are not rested, so a paused edit keeps its hold.

`interrupt(at_us, now_us)` commits every tick through the first unsealed tick whose inclusive cutoff covers `at_us`, with the next open tick as the floor. That last tick takes only samples stamped at or before `at_us`; later samples leave with the epoch, and the rest lands in that tick. A focus loss exactly on a boundary therefore commits no extra tick. A stamp before the input epoch is a retired callback and is refused as `OldEpoch`, changing nothing; a stamp equal to the epoch belongs to the current epoch, exactly as for samples. A host that receives `OldEpoch` while focus is still lost calls `pause(Pause::Focus, now_us)`; a session already paused returns `Refused::Paused` and stays paused. When `at_us` falls inside a tick already sealed by `advance`, nothing sealed is rolled back: the floor tick commits with only the samples stamped at or before `at_us`. A gap longer than `max_gap_us` between the previous advance and `at_us` only pauses, as a stall does.

## Device loss

`lost(epoch, at_us)` refuses a stale epoch as `OldEpoch` and an exhausted gate as `Suspended`, changing nothing. Otherwise a running session first commits the ticks completed by `at_us`. Then the gate seals the tick, and when the loss interrupts live play the timed epoch ends and the rest is appended when owed. `Loss` reports the ticket, the rest commands appended (the last `rested` entries of `pending()`) and the sealing `Progress`. The host redraws `shown()`, calls `frame_ready(epoch, tick)` and then `resume(epoch, now_us)`. Repeated losses within 30 s move to the reduced path, then to inspect only, where the digest and recording stay readable.

## Faults

A commit steps a copy of the committed state and observes it in the digest chain before publishing anything. When the chain cannot serialize the tick (non-canonical state, command or event), nothing of that tick is published: tick, state, digest, events, batches and recording stay at the last good tick, the tick's script commands are dropped, its live commands stay in `pending()`, the hooks do not observe it, and the session is Faulted. Every mutating call then returns `Refused::Fault`, and `start_clock`, `unpause`, `resume`, `frame_ready` and `exhausted` return false. Ticks committed earlier in the same call stay committed and were observed. The copy costs one state clone per tick.

## Recording

A recording stores the commands each tick committed, rest and script commands included, and no host decision. Replaying it never consults the overflow rule, the clock or the mapper. Each committed batch is stored right-sized; the pending buffer is reused, so one large tick does not make later recordings expensive. Past `record_limit` commands the session keeps playing and `recording()` returns `Truncated`; `batches()` keeps the prefix that fit and is never presented with a later live digest.

The digest is `aion_replay`'s behavioural chain: tick rate, initial state, ordered commands, state and events. It does not include the rules fingerprint, and the session does not add it. `aion_replay` keeps the fingerprint in the recording header and checks it separately so that two rule builds with identical behaviour produce identical digests; folding it into the session's chain would make the live digest disagree with every replay of the same commands.

## Determinism

For timed input, the committed ticks, the recording and the digest depend only on the stamped stream when every sample and every pause, unpause, focus, loss and resume stamp reaches the session before a frame advances past it. The frame schedule then changes nothing, overflows and rests included. `every_frame_schedule_commits_the_same_ticks_through_overflows_pauses_focus_and_loss` drives one stream with mapping overflows, focus losses, player pauses and two device losses through sixteen frame schedules and gets one tape and one digest; frame-stamped input, the negative control, does not. Removing the deterministic cutoff from mapping overflows, or the seal from `pause` or `lost`, makes it fail.

The limits are explicit:

- **Late delivery.** A sample stamped inside an already committed tick joins the next unsealed tick and is counted as late; a delayed focus or loss callback cannot reopen sealed ticks.
- **Queue exhaustion.** How many samples wait at once depends on how often the host advances. A full queue ends the epoch at the push's `now_us`.
- **Untimed input** joins whatever tick is next when it is submitted.
- **Stalls.** A gap longer than `max_gap_us` is a property of the frame schedule.
- **Host stamps.** `unpause` and `resume` anchor the clock at the stamp the host passes. A host that passes frame times instead of event stamps gets frame-time behaviour.

## Port plan

Whisker Crackers at `d14cf58` has two hand-written hosts. The city is pinned to engine `d966bae`, which has no `aion-input`; Rooftop Run to `4a7832b`. Both move to the engine revision that contains this crate. Moving the city pin changes its rules string (its build script hashes the lockfile), so files bound to the rules string are regenerated. The rehearsal's behavioural digest must not change: `crates/whisker-runtime/src/lib.rs` runs it on the bare `Runtime` and `Chain`, and the session changes neither. A different rehearsal digest is investigated as a command or simulation change before any golden value is updated. The acceptance checks below are the port task's, not yet run.

### City: `crates/whisker-runtime/src/session.rs`

| Today | With `aion-session` |
| --- | --- |
| `Host` (`Runtime`, `Chain`, `Gate`, pending, preview) | `Session<Rules, Untimed, Stage>`, one for the native player and one per Wasm instance. `Stage` is the city's `Hooks`. |
| `QUEUE = 4096`, `terminal`, `accepts` | `const PENDING: usize = 4096`. `terminal` and `accepts` are deleted. |
| The hold and steering checks in `lost` | `fn rest`: `Input(CANCEL, 0)` when `state.hold.is_some()`, `Input(AXIS, 0)` when `state.axis != 0`. |
| `rules::preview` in `push` | `fn preview`, same body. |
| `submit` | `Input::checked` at every entry point, then `submit`. `Rejected::Invalid` stays a game refusal. `QueueFull` and `Suspended` become `Refused::Full` and `Refused::Suspended`. |
| `step` | `step()` for frame advance (`pause` then `step`, as `app.rs` `step` does today) and headless runs. |
| `Track::frame` bank (`whisker-player/src/perform.rs`), `StreetClient.update` bank (`stretch/client.js`), `Clock::advance` debt (`whisker-player/src/app.rs`), `FrameClock` (`stretch/pacing.js`) | `advance(now_us)` with `Config { max_gap_us: 1_000_000, .. }`. The speed key (1×, ½×, ¼×; `stretch/app.js` and `whisker-metal/src/city.rs`) calls `set_rate(HZ * speed, now_us)`. |
| `Track::clamp_bank` | Deleted; it has no caller today. |
| `FrameClock.beforePlay` (a first draw longer than a second) | `start_clock(now_us)` at the first drawn frame. |
| Every `clock.reset()` | Gone: each reset point is a pause, unpause, stall or `start_clock`, and the session keeps no debt. |
| Per-tick pose update in `Track::frame` and `StreetClient.update` | `Stage::committed` builds `Street` from `rules::view(state, tick, events)` and calls `pose.apply(&street, 1/120, last)`. When a call commits no tick the host calls `pose.apply(&street, 0, true)`, as `Track::frame` does today. |
| `current: Frame` | `rules::view` over `shown()` after each call. |
| `cues` | `Stage::committed` keeps the cue bytes of each tick. |
| `logged()`, `inputs` | Always on: `batches()` for committed commands, `pending()` for uncommitted edits. |
| `digest()`, `digest_bytes()`, `rules()` | `aion_replay::hex(digest())`, `digest()`, `Rules::RULES`. |
| `lost(epoch, ms)` | `lost(epoch, ms * 1000)`. The ABI keeps its bit layout: path bits from `ticket.path`, 4 and 8 from the last `rested` entries of `pending()`. |
| `resume(epoch)` | `resume(epoch, now_us)`. `frame_ready` and `exhausted` are unchanged. |

Wasm ABI (`crates/whisker-runtime/src/wasm.rs`, `web/rig/viewer/stretch`):

- **Ordered packets.** The Wasm `Stage` appends one `(Frame, cue bytes, last)` record per committed tick; a `ticks()` export returns them after each `advance`, `step`, `pause` or `lost` call. `client.js` replaces its bank loop with one `advance(now)` and replays the records in order, calling `onTick(record.last)`, so `pose-track.js` still sees every tick. `packet()` reads `rules::view` over `shown()`.
- **`machine.js`.** The JS `inputs` and `pending` mirrors are deleted. `submit` refreshes the packet before it reports a refusal, because a `Full` refusal appends the rest. `recording()` reads committed `(tick, kind, value)` rows and the truncated flag from a Wasm export of `batches()`; a truncated session exports a refusal, never a prefix with the live digest.
- **`inspect.js`.** `restoreTake` validates every recorded row with `Input::checked` and the tape with `Tape::new`, then plays it through the `Stage` script with `step()`, never through live `submit`, so a recorded full tick with its rest replays. The browser save, restore and native verification of such a tick is an acceptance check.

Native tests: `whisker-player/tests/controls.rs` reads `host.inputs` before a commit; it reads `pending()` for uncommitted edits and `batches()` after.

Deleted game code: all of `session.rs` except the ABI glue, its four tests, the JS input mirror, the three tick banks, `Clock` and `FrameClock`. The "Input acceptance at a full queue" section of `docs/Recording.md` is rewritten to point at the engine rule.

City behaviour changes:

1. At a full tick, releases, cancels and `AXIS 0` are refused instead of accepted. The hold or steering active at the overflow ends with the appended `CANCEL 0`/`AXIS 0`. A tick holds at most 4,098 live commands instead of growing without bound. `a_paused_full_queue_still_accepts_every_space_release` and the session tests get new expectations.
2. A loss after an overflow already rested in the same tick reports no hold or steering bits.
3. A hitch up to one second is caught up in one frame. Today each frame consumes at most 150 ms and carries the rest as debt: a 200 ms hitch at 1× delivers 18 ticks and then 6, and now 24 at once. Input submitted between those two frames joins tick 25 instead of tick 19.
4. A gap over one second pauses with `Pause::Stall`. The browser already clears and pauses after a gap over one second or a stalled GPU fence (`stretch/app.js`); it keeps its `clear()` and treats `Pause::Stall` as that pause, and calls `pause(Pause::Player, now)` itself for a stalled fence. The native player gains the same pause; today it spreads any gap over 150 ms frames.
5. A speed change keeps the current tick's elapsed fraction. Today the debt is scaled by the rate frame by frame.
6. `pause(Pause::Player, now)` commits the ticks completed by `now` before pausing, which the frame's advance would have committed anyway. Untimed edits keep flowing, as today.
7. Focus loss and visibility keep the city's explicit cancellation (`resetDevices`, `letGo(cancel)`, steering off) through `submit` before `pause(Pause::Focus, now)`, since a pause does not rest untimed edits.
8. After a loss the frozen packet stays until the next edit or commit, as today. The browser's `pause(true)` during a loss becomes `pause(Pause::Player)`, which survives `resume`; its `pause(false)` after resume becomes `unpause`.
9. Long sessions: the recording is bounded by `record_limit` and exports refuse once it is passed. Today the JS log grows without bound.

Preview events stay the latest edit's events, as today.

### Rooftop Run: `platform/src/session.rs`

| Today | With `aion-session` |
| --- | --- |
| `Session` (`Runtime`, `Chain`, `Timeline`, `Queue<Change, 256, SOURCES>`, pending, batches) | `Session<Game, Timed<Devices, 256, SOURCES>, Stage>`. |
| `Controls::dispatch(change, &mut Vec<Action>, &mut Vec<Shortcut>)` | `dispatch` takes `&mut Commands<'_, Action>`; `refresh` coalesces `Move` through `last_mut()`. `Devices { controls, shortcuts, demo }` implements `Mapper`: `map` dispatches into the session's commands, or into `Commands::new(&mut scratch)` while `demo` is set, so a demo keeps its shortcuts in tick order and drops gameplay; `clear` calls `Controls::clear` and clears queued shortcuts. |
| `Change::Suspend` and its `Action::Clear` | Deleted. `interrupt` commits through the lost instant and rests in that tick. |
| `freeze(now, PAUSE)`, `resume(now)` | `pause(Pause::Player, now)`, `unpause(now)`. |
| `freeze(now, STALL)` in `advance` | `advance` pauses with `Pause::Stall`. |
| `submit(stamp, now, change)` | `push(change.source(), stamp, now, change)`. While paused, controller changes stamped at or after `input_epoch_us()` go to `mapper_mut().map(change, &mut Commands::new(&mut scratch))` for shortcuts, and their actions are dropped, as today. |
| `start_clock`, `advance`, `interrupt` | Same names. |
| `one()`, `commit()` | Engine. `scene.step`, the comparison `scene.trace` and `gait.step` move into `Stage::committed`, which runs on every committed tick, drawn or not. |
| `demo`, `track`, `cursor`, the comparison loop | `Stage::script` plays the track (comparison ticks loop over `trial::LOOP`), and `Devices.demo` is set. Comparison sessions use `Config { rate: HZ / 2, .. }`. |
| `follow(tick)` on the peer | `while peer.tick() < tick { peer.step() }`; the peer has its own `Stage` and no live input. |
| `playback_step(actions)` (`whisker-metal/src/rooftops/capture.rs`, `proof.rs`) | A `Stage` whose script is the recorded `Tape`, stepped with `step()` once per tick; scene, trace and gait advance on unsampled ticks too. |
| `recording()`, `batches`, `inputs`, `truncated`, `MAX_EVENTS`, save interval 1200 | `recording()`, `batches()`, the sum of batch lengths, `truncated()`, `Config::of` (262,144 commands, a checkpoint every 1,200 ticks at 120 Hz). |
| `stats: Counters` | `counters()`. `clock_clamps` becomes `clamps`; `stale` is counted by the host from `Err(OldEpoch)`. |
| `cues`, `alpha` | `events()`, `alpha()` in millionths (0 while paused, as `freeze` reset it). |
| `paused` states `ACTIVE`, `PAUSE`, `LOST`, `STALL` | `paused()`: `None`, `Player`, `Focus`, `Stall`. |
| `paused` state `OVERFLOW` | Deleted with the pause on overflow. The HUD's overflow notice reads `Refused::Full` from `push` and `Progress::dropped` and `Loss::progress` from committing calls. |
| `paused` state `RENDER` and the web `suspend(ACTIVE)` toggle | The recovery gate: render loss calls `lost`, the first good frame `frame_ready`, the player's resume `resume`. |

The game's facts: `const PENDING: usize = 512` (256 samples map to at most two actions each, so the queue limit binds first), `rest` appends `Action::Clear` when `live` is not empty or `state.held` or `state.axis != 0`, no preview.

Deleted game code: all of `session.rs` except `Devices` and `Stage`, `Change::Suspend`, the pause state constants, and the overflow and render pause handling in `platform/src/{play.rs,lab.rs,wasm.rs}`, `native/crates/whisker-player/src/rooftops/{ui.rs,review.rs}` and `web/rig/viewer/rooftops/{app,hud,journal,panel,play-panel}.js`.

Rooftop behaviour changes:

1. A full queue no longer pauses. The waiting samples are discarded, controls and queued shortcuts are cleared, and `Clear` joins the next tick when an action was mapped since the last rest. `overflow_cancels_all_on_first_resumed_tick` (`platform/tests/inputs.rs`) changes: no `OVERFLOW` pause and no `resume`; the 257th sample returns `Full`, the samples stamped before the overflow are refused as `OldEpoch`, and the next tick commits `[Clear]`.
2. A pause or loss appends `Clear` only when an action was mapped since the last rest or the state holds the jump or steering. Today every `freeze` outside a demo appends it. A pause right after another pause, or with nothing held and nothing mapped, now commits no `Clear`. This changes the recording and digest of any session with such a pause. The stored Rooftop fixture (`platform/tests/fixtures/v1-preset23-air.json`) is motor-only and the tour and demo captures never pause, so no stored replay changes; `interrupts_and_resume_never_make_phantom_taps` keeps its `[(1, [Jump]), (2, [Clear])]`.
3. A pause commits the ticks completed by its stamp. Today `freeze` drops the samples of ticks completed since the last frame. Hosts pass the event stamp (`act(button, at_us)`) rather than the frame time to make a pause frame-independent.
4. Focus loss commits through the first tick whose cutoff covers the instant, as `Suspend` does today, and no longer needs a free queue slot: a full queue at focus loss commits instead of pausing with `OVERFLOW`. A focus loss stamped before the input epoch is refused; the host then calls `pause(Pause::Focus, now)`.
5. Render loss gains the gate's retry budget (a second loss within 30 s selects the reduced path, a third inspect only) and seals the ticks completed by the loss stamp. In demos and comparisons nothing is mapped, so no `Clear` reaches a track, and one side's render loss leaves the other side's track alone.
6. `Devices::clear` also clears queued shortcuts at unpause and resume. The host drains shortcuts after every call, so none are pending there in practice.
7. Diagnostic JSON field names change; after truncation `inputs` excludes the batch that crossed the limit.

## Verification for the port task

Both modes pass their replay suites after the expectations above are regenerated. The city's rehearsal digest is unchanged. Rate switches, 200 ms and over-one-second gaps, and a browser full-tick save, restore and native verification are exercised on both city players. Rooftop playback is checked against a one-tick-per-step presentation sequence, pre-roll and skipped draws included. The native player and the Wasm module of each game share one session host.
