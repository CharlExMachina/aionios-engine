# Fatal path

When a game that a player launched dies, the player sees why and the developer gets a log. [aion-metal](../crates/aion-metal/src/fatal.rs) does this on macOS for every game that uses it, the way a crash reporter in a commercial engine does. A game writes no code for it, adds no manifest line and changes no packaging step. It gets the fatal path with its next engine revision.

## What arms it

`fatal.rs` places a function in the Mach-O `__mod_init_func` section, so it runs before `main` in every process that links aion-metal. Rust keeps that section in every binary that uses any item of the crate, so a game that opens a window always has it, in debug and in release, with thin LTO, one codegen unit and stripped debug info. It runs before any game code, so asset loading is covered too.

It arms only when all three of these hold:

- the executable sits in `<App>.app/Contents/MacOS/`;
- standard error is the null device, which it compares by device number with `/dev/null`;
- the run is not driven by a Cargo test. In a dev build that is the [offscreen selector](Metal.md#offscreen): no `CARGO_BIN_EXE_` variable names the executable. A production build has no selector, so this always holds there.

A launch from Finder, the Dock or `open` gives all three, and so does a store launcher that discards standard error. A terminal run, `cargo run`, a test, a proof, an adapter and anything that reads standard error keeps it readable or runs outside a bundle, so nothing arms: the function returns at once, and the run's output, files and processes are what they would be without it. Its standard error stays the record of that run.

## What an armed launch does

Before `main`:

1. It renames `~/Library/Logs/<App>/last-run.log` to `previous-run.log` and starts a new `last-run.log`, where `<App>` is the bundle folder's name without `.app`. The log starts with a header and a blank line:

   ```
   aionios-fatal 1
   app: Die
   executable: ~/Applications/Die.app/Contents/MacOS/die
   build: production
   engine: <the engine revision>
   machine: Mac16,5
   macos: 27.2.1
   started: 2026-12-18T18:01:16Z
   ```

   The executable's path writes the home folder as `~`. `build` is `dev` or `production`. The engine revision comes from aion-metal's build script, which asks Git for `HEAD` when the engine is a Git checkout, as Cargo's Git dependencies are, and writes `unknown` otherwise. `machine` and `macos` are `sysctl hw.model` and `kern.osproductversion`. The start time is UTC. Without an absolute `HOME`, or when the folder cannot be written, nothing arms.
2. It starts the watcher: the same executable, with `AIONIOS_FATAL_WATCHER` set to the game's pid, standard input on a pipe back to the game, standard output shared with the game and standard error on the null device. It blocks until the watcher writes one byte on that pipe. End of file there means the watcher failed, so the game writes `aionios-fatal 1: no watcher, so no ending follows:` and the reason in the log, and carries on with the log alone.
3. It points standard error at the log with `dup2` and installs a panic hook that runs the default hook and then writes `Backtrace::force_capture`, in a production build too. A stripped release build keeps its symbol names, so the backtrace names the game's own functions.

Then `main` runs as it always did. The game keeps its pid, its `main`, its exit codes, its quit path, its signal sources and its driver watch, and nothing sits above it.

## The watcher

The watcher runs the same constructor and never reaches `main`. It checks that `AIONIOS_FATAL_WATCHER` names its parent and reads its own launch facts again, so the variable alone cannot make it act. Then it opens the log, adds a kqueue `EVFILT_PROC` event with `NOTE_EXIT | NOTE_EXITSTATUS` for the game, writes the ready byte and blocks in `kevent` with no deadline. The event carries the game's wait status.

When the game ends, the watcher appends `ended: exit N` or `ended: signal N` on a line of its own. A log longer than 256 KiB then keeps its header and its last lines up to that size, with one line between them that says how many bytes were cut. The watcher exits with `_exit` once it is done, after the alert when there is one.

The exit status decides what happened, and the log's text never does. Text cannot tell a printed `Error:` line followed by a clean return from a returned error, or a caught panic from one that escaped: both pairs give the same bytes, and only the status differs.

## What the player sees

Only an exit with a non-zero code shows anything. That is a returned error (`main` gives `Err`, exit 1), a panic that reaches `main` or is resumed there (exit 101) or an explicit `process::exit`. A clean quit exits 0. A panic caught with `catch_unwind` or on a joined worker leaves its message and backtrace in the log and shows nothing when the game then exits 0. A crash signal already gets macOS's own crash report and dialog, and SIGTERM and SIGKILL are requested endings, so a signal only gets its `ended:` line.

For a failed exit the watcher starts its own regular `NSApplication`, activates it and runs one critical `NSAlert`:

- the title is `<App> stopped because of an error`;
- the text is the wording of the last line in the log that starts with `Error: `, cut at 240 characters, or `An internal error stopped the game.` for exit 101 and for an exit with no such line, then `The log is at ~/Library/Logs/<App>/last-run.log.`;
- the buttons are Close and Show Log, which reveals the log in Finder.

The alert runs in the watcher, never in the game that died: the game's terminator would hold a logout, and its AppKit or GPU state may be broken. The watcher shows it only when its standard output, which the game shares with it, is the null device too, as it is for every launch from Finder, the Dock and `open`. A program that reads the game's standard output, such as a test, reads the exit itself, so the watcher only writes the ending for it. Every test of the fatal path reads standard output for that reason.

## For the developer

The two logs are `~/Library/Logs/<App>/last-run.log` and `previous-run.log`, so a run and the one before it are kept. Console.app lists them under Log Reports. They stay on the player's disk.

Fatal means a non-zero exit, whatever caused it. Recoverable faults are values and never exit: device loss stays on `Session::lost` and [aion-recovery](../crates/aion-recovery/src/lib.rs). `panic = "abort"` is not refused, because an abort is a signal death that macOS reports, and the hook still writes the message and backtrace first, but it skips `Window::drop` and any save, so it is not recommended.

## Guard

`aion-check build <artifact> <dev|production>` requires `aionios-fatal 1` in a Mach-O executable inside `<App>.app/Contents/MacOS/` ([Check C12](Build.md#check-c12)). A game's packaging already runs that scan on the executable it is about to ship, so a player without the fatal path cannot ship.

## Tests

- The unit tests in `fatal.rs` check every combination of bundle, standard output, standard error and driver against who the run reports to, that only the null device counts as discarded, the bundle names, each wait status and its ending, the alert's texts and that a status that is not a failed exit gives none, the UTC start time, that three starts keep the two newest logs and an unwritable home refuses, and that the ending closes an unfinished last line and a long log keeps its header and tail.
- `tests/fatal.rs` builds `examples/die.rs` as an outside client, once as a dev build and once as a production build, copies it into a `Die.app` in a scratch home and runs it with standard error discarded and standard output read to its end, which comes only when the game and its watcher have both exited. It covers a clean return, a returned error, a panic, a caught panic, a joined worker panic, a resumed worker panic, a printed `Error:` line before a clean return, `process::exit(3)`, SIGTERM and SIGKILL, and checks the exit, the header, the log's text and the `ended:` line. A second test checks that a readable standard error gives the same bytes and exit as the bare binary and writes no log, that a bare binary with standard error discarded writes none, and that a dev build driven by `CARGO_BIN_EXE_die` writes none while a production build, which has no selector, arms.
- `tests/alert.rs` runs on the main thread without the test harness. It builds the alert through the dev-only `aion_metal::fatal_alert` for a clean exit, signals, a returned error and a panic, checks its title, text, style and buttons in order, never calls `runModal`, and checks with `CGWindowListCopyWindowInfo` that the process owns no window before or after.
- `tests/client.rs` checks that every outside client holds the fatal path's marks and that its executable passes the player scan inside a bundle.

The alert's `runModal`, Show Log and whether the alert opens in front need one hand check on a packaged build with a missing asset.
