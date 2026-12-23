# Fatal path

When a game that a player launched dies, the player sees why and the developer gets a log. [aion.fatal](../pkg/fatal/package.blood) does this on macOS, the way a crash reporter in a commercial engine does. A game calls it in two places in its `main`:

```blood
pub fn main() -> u8 needs { Machine } fails { aion.objc.OffMainThread } {
    provide { aion.build.Kind.Production, aion.fatal.Live } {
        aion.fatal.guard("<the engine revision>")
        let ended = try run()
        match ended { .Ok(_) => 0, .Err(error) => aion.fatal.stopped(error) }
    }
}
```

`guard` comes before any other line of the game, because nothing of the engine runs before a Blood `main`. So asset loading is covered too, and [the packaging scan](#guard) refuses a player that never calls it. `stopped` writes a failure as `Error: <its text>` on standard error and gives exit code 1. A failure that leaves `main` by itself also exits 1, but Blood prints the value's structure and not its text, so the player gets no cause. A development build provides `aion.fatal.Debug` instead of `aion.fatal.Live`. [Taking the engine by Git](Packages.md#what-a-game-writes) lists what the game's manifest grants. `Debug` also provides the watch that recognises a driven offscreen run, through the service `aion.build.Driver`; `Live` provides `Driver.Off`.

## What arms it

The fatal path arms only when the executable sits in `<App>.app/Contents/MacOS/` and no test drives the run. The bundle is looked for in three paths, in order: the path the run was launched by, the same file name in the folder that path resolves to, and the path the executable resolves to. So a launch through another casing of the bundle's folders, a symbolic link to `MacOS` or a symbolic link to the executable arms too, and an executable in the bundle that is a link to a file elsewhere keeps its bundle. The first path that names a bundle gives the app's name, `Info.plist`, the log's `executable` line and the path the watcher is started from. A test drives the run when `AIONIOS_OFFSCREEN` names the executable, as for an [offscreen window](Metal.md#offscreen). A production build does not read that variable. Standard error and the bundle's `Contents/Info.plist` then decide who the run reports to:

| Standard error | `Info.plist` | Log | Watcher | Alert | Standard error of the game |
| --- | --- | --- | --- | --- | --- |
| the null device | yes | yes | yes | yes | the log |
| the null device | no | yes | yes | no | the log |
| a pipe or a socket | yes | yes | yes | yes | the log, which a relay passes on |
| a pipe or a socket | no | no | no | no | unchanged |
| a terminal, a file or any other device | either | no | no | no | unchanged |

The null device is compared by device number with `/dev/null`. A launch from Finder, the Dock or `open` discards standard error, and so does a store launcher that does not read it, whatever it does with standard output. A store launcher that keeps the game's output for its own log reads standard error through a pipe, as itch.io's app does by default. A pipe or a socket means a program reads the stream as the game writes it, so the program still gets every byte, and the engine keeps its own log beside it and shows the alert. A terminal run keeps standard error on its terminal, and a file is a record that whoever launched the run asked for, such as `open --stderr <file>`, so neither arms. A bundle without `Info.plist` never alerts, so a pipe there arms nothing. When nothing arms, `guard` returns at once, and the run's output, files and processes are what they would be without it.

## What an armed launch does

A run that keeps a log:

1. It starts the run's own log in `~/Library/Logs/<App>/`, where `<App>` is the bundle folder's name without `.app`. The file is `run-<start>-<pid>.log`, such as `run-2026-12-18T180116Z-4821.log`, so two instances of one game never share a file. It is created and locked in one `open` with `O_EXLOCK` under a hidden draft name, `.run-<start>-<pid>.log`, given its header and only then renamed to its final name, so no other run ever sees it unlocked while this run lives. The log starts with a header and a blank line:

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

   The executable's path writes the home folder as `~`. `build` is `dev` or `production`. The engine revision is what the game passes to `guard`. `machine` and `macos` are `sysctl hw.model` and `kern.osproductversion`. The start time is UTC.

   Once its log is published, the run prunes the folder. An engine log is a regular file whose name has exactly the form above and whose first line is `aionios-fatal 1`. Only engine logs count toward the five newest that the run keeps by name, which sorts them by start time. It deletes an older one only when it can take that file's lock and, holding it, reads that first line again, so a log whose game or watcher is still running is never deleted. It also deletes each hidden draft of that form whose lock it can take and whose bytes, read under that lock, start with the line `aionios-fatal 1` or are all a shorter start of it, as an empty file is. A run killed between its draft and its rename leaves such a draft behind. Every other file in the folder is left alone.

   Without an absolute `HOME`, or when the folder or the file cannot be written, the run has no log. A bundle that can alert still starts its watcher, so the player still gets the alert. One that cannot alert arms nothing.

   Before its log, the run also sweeps `TMPDIR`, resolved to an absolute path, of the records that earlier alerts left there (see [What the player sees](#what-the-player-sees)). A record is a regular file named `aionios-alert-` or `aionios-notice-`, 32 lowercase hexadecimal digits and, for a notice, `.owner`, whose first line is `aionios-fatal-alert 1` or `aionios-fatal-notice 1` and whose second line is ten digits, the pid that LaunchServices started for it or all zeros. The run deletes one only when it can take the record's lock and the pid is zeros or names no running process, and deletes a notice's folder, the same name without `.owner`, before its record. Every other file and folder is left alone.
2. It starts the watcher: the same executable, with `AIONIOS_FATAL_WATCHER` set to `<game pid>:<pipe inode>:<audience>:<first way>`, `AIONIOS_FATAL_LOG` set to the log's path, standard input on the write end of a pipe back to the game and standard error on the log itself, the same open file and so the same lock. The pipe inode is that write end's `st_ino`, the audience is `log`, `player` or `launcher`, and the first way is `instance`, or `applet` in a run that LaunchServices started for an alert and that refused its claim (see [What the player sees](#what-the-player-sees)). A bundle without `Info.plist` shares its standard output with the watcher. A bundle that can alert gives the watcher none of its streams, so a launcher that reads the game's standard output sees its end when the game ends, even while the alert is up. Without a log the watcher gets no `AIONIOS_FATAL_LOG` and standard error on the null device.

   The game never has the watcher as its child. It forks a starter, which forks the watcher and exits at once, and reaps the starter. The watcher's parent is then `launchd`, which reaps it when it exits, so no `wait` of the game's ever sees a process of the engine's and no defunct entry is ever left under the game. macOS gives the game's wait status to a process that may signal the game, and the watcher runs as the same user. The game blocks until the watcher writes one byte on that pipe. End of file there means the watcher ended before it was ready. Then, or when the starter cannot be forked, as under a process limit that `ulimit -u` sets, the game writes `aionios-fatal 1: no watcher, so no ending follows:` and the reason in the log and goes on.
3. It points standard error at the log with `dup2`. Blood writes its traps, its uncaught failures and its crash lines there with their backtraces, in a production build too. A run whose standard error goes to a launcher and that has no watcher keeps the launcher's stream instead, and its log holds the header and the reason alone.

Then `guard` returns and `main` goes on. The game keeps its pid, its exit codes, its quit path, its signal sources and its driver watch, and nothing sits above it.

## Standard error under a launcher

A launcher that reads standard error through a pipe may keep the text or throw it away, and the game cannot tell which. So the launcher gets every byte and the run's log keeps a copy.

The game writes to its log, and a relay passes the log on. The watcher forks the relay before the game goes on. The relay holds the launcher's stream, adds a kqueue `EVFILT_VNODE` event with `NOTE_WRITE` for the log and an `EVFILT_PROC` event for the game, and only then writes the ready byte. On each event it writes the log's new bytes to the launcher, in order. It ends once the game has ended and every byte is written. So the launcher gets exactly the bytes it would get without the engine, those of frameworks, of C code and of descendants included, and a slow launcher never blocks the game. The relay is a process of its own, so a launcher still gets every byte when the watcher is killed. A launcher that has closed its end only ends the relay. The log keeps everything.

What a descendant writes after the game has ended does not reach the launcher.

## The watcher

`guard` proves the role by the watcher's standard input: the variable must name, by inode, the pipe that is its standard input.

- When it names that pipe, the process is the watcher and never returns from `guard`. A watcher whose game died before it was ready cannot add the event for it or finds no reader for its ready byte, so it ends at once, publishes nothing and starts no second game.
- Anything else is an ordinary launch whose environment carries the variable, such as one a shell, a script or a launcher copied from a watcher's environment. That run removes the variable from its environment, arms as any launch does and runs on.

The watcher acts only when its executable is a bundle's. It opens that executable, the file the game runs from, and keeps it open until it exits. It takes the log from its standard error, which is the game's own log file and not a name that another run could replace, and points its own standard error at the null device, so nothing that the hand-off writes lands in the log. Then it adds a kqueue `EVFILT_PROC` event with `NOTE_EXIT | NOTE_EXITSTATUS` for the game, writes the ready byte and blocks in `kevent` with no deadline. The event carries the game's wait status.

When the game ends, the watcher takes the log's length once and builds a snapshot of at most 256 KiB from it, reading no more of the file than the snapshot holds. A log that fits is copied whole. A longer one keeps its header, one line that says how many bytes were cut and its last bytes up to that size, starting at a character and not at a line, so one huge line keeps a bounded fragment of itself. The snapshot ends with `ended: exit N` or `ended: signal N` on a line of its own. The watcher writes it to a hidden draft, locks it and renames it over the run's log, so the published `run-*.log` is always a new file and never the one the game wrote. Then it turns its exclusive lock on the published file into a shared one. A process that the game started inherits that first file on its standard error and may write after the game ends. Its writes land in the file that the rename left without a name and never in the published log. The watcher exits with `_exit` once it is done, after it has handed the alert on when there is one. Its exit releases its lock. An alert's instance takes its own shared lock on the file it can reveal, so a later run prunes the published log only once neither lock remains.

The exit status decides what happened, and the log's text never does. Text cannot tell a printed `Error:` line followed by a clean return from a failure that ended the game: both give the same bytes, and only the status differs.

## How a game can end

| Ending | Status | What the log holds before its ending |
| --- | --- | --- |
| a clean return | exit 0 | what the game wrote |
| a failure passed to `stopped` | exit 1 | `Error: ` and the failure's text |
| a failure that leaves `main` | exit 1 | `blood failure: ` and the value's structure |
| another code from `main` | that code | what the game wrote |
| a trap on the main thread, in a task or in a C callback | exit 101 | `blood trap: ` with the reason and a backtrace |
| a stack overflow or a bad memory access | signal 11 | `blood crash: SIGSEGV` and a backtrace |
| an Objective-C exception that nobody catches, or `abort` | signal 6 | the exception's text and `blood crash: SIGABRT` |
| SIGTERM or SIGKILL | that signal | what the game wrote |

The engine adds no signal handler for this. Blood's own handler writes the crash lines to standard error, which is the log, with calls that are safe in a signal handler, and then lets the signal end the process. The watcher does the rest from another process, so a broken heap, a held lock or a stuck main thread in the game cannot stop it.

## What the player sees

Only an exit with a non-zero code shows anything, and only from a bundle that has `Contents/Info.plist` and whose standard error was discarded or went to a launcher. Every app that ships has that file: packaging writes it and `codesign` needs it. The exit status alone decides, so a failed log write never hides the alert. A crash signal already gets macOS's own crash report and dialog, and SIGTERM and SIGKILL are requested endings, so a signal only gets its `ended:` line.

For a failed exit the watcher hands the alert on in the first of three ways that works. A watcher whose marker's first way is `applet` skips the first:

1. **The game's own bundle.** The watcher asks its open executable for its current path with `fcntl` `F_GETPATH`, which follows a bundle moved while the game ran, and also tries the path it started from. A bundle is a target only when the `CFBundleExecutable` of its `Info.plist`, read with `plutil` once the game has ended, names a file in `Contents/MacOS` with the device and inode of the open executable. A bundle replaced while the game ran, or one whose declared executable is a separate launcher that started the game, is no target, so LaunchServices never starts another program at the saved path. For a target the watcher writes a claim in the resolved `TMPDIR`, `aionios-alert-` and 32 hexadecimal digits, readable only by the user, created and locked in one `open` with `O_EXLOCK`. It holds `aionios-fatal-alert 1`, ten zeros, the device and inode of the open executable as `<device>:<inode>`, the alert's title, the log's path and the alert's text. Then the watcher asks LaunchServices for a new instance of the bundle, through `NSWorkspace` `openApplicationAtURL:configuration:completionHandler:` with `createsNewApplicationInstance` set, `activates` on, `promptsUserIfNeeded` off and `AIONIOS_FATAL_ALERT` set to the claim's path. When LaunchServices answers with the instance, the watcher writes its pid over the zeros and only then unlocks the claim with `flock`. When LaunchServices refuses, the watcher deletes the claim and goes on. When `TMPDIR` cannot be resolved or written, there is no claim and the watcher goes on.
2. **An applet.** The watcher first writes the applet's record, `aionios-notice-`, 32 hexadecimal digits and `.owner`, in the resolved `TMPDIR`, created and locked the same way, holding `aionios-fatal-notice 1` and ten zeros. It compiles a fixed AppleScript with `osacompile` into `<App>.app` in a new folder of the record's name without `.owner`. LaunchServices starts it the same way, with the title, the text and the log's path in `AIONIOS_FATAL_NOTICE_TITLE`, `AIONIOS_FATAL_NOTICE_TEXT` and `AIONIOS_FATAL_NOTICE_LOG`. The applet reads them with `printf` in `do shell script`, which gives UTF-8 text, where AppleScript's `system attribute` reads the environment as Mac Roman. It runs `display alert` as critical with that title and text, Close as its default button and Show Log when there is a log, which runs `open -R` on the log. Then it deletes its own bundle, its folder and, once the folder is gone, its record. When LaunchServices answers with the applet, the watcher writes the applet's pid in its record. When the script does not compile or LaunchServices refuses the applet, the watcher deletes the folder and the record and goes on.
3. **A notice.** `CFUserNotificationDisplayNotice` shows the same title and text with a Close button. A system agent, `UserNotificationCenter`, draws it, so it stays up after the watcher exits.

The watcher exits once LaunchServices answers, or once the notice is posted.

The instance runs the same `guard`, which looks for `AIONIOS_FATAL_ALERT` before anything else and removes it from its environment. A value that names a file of the claim's form whose first line is `aionios-fatal-alert 1` and whose third line is the device and inode of the process's own executable is its claim. `guard` reads it and deletes it, so the instance never gets past `guard`, keeps no log and starts no watcher, whatever else its environment holds. Any other value is stale: a claim already taken, a claim for another executable, a path to another program's file or a value copied from an instance's environment. A stale value is dropped, a claim for another executable is left for the sweep, and the launch goes on as an ordinary one, except that its watcher's first way is `applet`. So a run that LaunchServices started for an alert never starts another instance, whatever made it refuse its claim. A game that fails at start hands its second death to the applet and cannot relaunch itself forever. When the instance's bundle is one whose runs alert, as every bundle that LaunchServices starts with an `Info.plist` is, it takes a shared lock on the log it can reveal, starts a regular `NSApplication` and runs one critical `NSAlert`, then exits 0:

- the title is `<App> stopped because of an error`;
- the text is the wording of the last line in the snapshot that starts with `Error: `, cut at 240 characters, or `An internal error stopped the game.` for exit 101 and for an exit with no such line, then `The log is at ~/Library/Logs/<App>/run-<start>-<pid>.log.`, naming this run's own file;
- the buttons are Close and Show Log, which reveals that file in Finder.

When the run has no log, or the watcher could not publish its snapshot, the text ends with `The log could not be saved.` instead, and the alert has Close alone. The cause is still taken from the snapshot when the watcher could read one.

The alert never runs in the game that died: the game's terminator would hold a logout, and its AppKit or GPU state may be broken. It runs in an app that LaunchServices starts and not in the watcher for two reasons.

- **Focus.** macOS activation is cooperative. Only the active app can yield activation, and WindowServer refuses `activate` from a process that LaunchServices did not start when no active app yielded to it. A game that dies before `Window.open` was never active, and one that dies later is gone before its alert exists, so neither can yield. LaunchServices brings an app that it starts with `activates` on to the front when the app checks in, whichever app is active. So the instance's or the applet's alert is the key window of the active app, and Return closes it.
- **No background notice.** The watcher is a fork of the game, so it stays in the game's process coalition even with `launchd` as its parent. When an app's first process exits with a failed status while another process of its coalition runs, macOS 27 keeps the app in its running list and later shows "App Running in Background". An app that LaunchServices starts has a coalition of its own, and the watcher exits as soon as it has handed the alert on, so the game's coalition ends within milliseconds of the game.

The three ways differ:

- **Instance.** It shows the game's icon in the Dock and in the alert. It holds its shared lock on the log while the alert is up, so newer runs cannot prune the file that Show Log reveals.
- **Applet.** Its alert has the same title, text and buttons, takes focus and closes on Return, but it shows the applet's icon. It holds no lock on the log, so once five newer runs have pruned the file, Show Log reveals nothing. One that is killed before it deletes itself leaves its folder and its record, which the next start of an armed game sweeps.
- **Notice.** It takes no focus, so the player clicks Close. It has no Show Log, though its text names the log's file. It is what is left when `TMPDIR` cannot be written or LaunchServices refuses both apps.

A watcher killed after LaunchServices accepted the instance and before it wrote the pid leaves a claim with zeros and no lock. A game that starts in the moment before the instance reads it would sweep it, and the instance would run the game with a watcher that starts at the applet. The watcher never starts `NSApplication` itself. In a process whose bundle has moved, `+[NSApplication sharedApplication]` crashes inside `CFBundleCopyExecutableURL`. With `promptsUserIfNeeded` on, LaunchServices would answer a request for a bundle that is gone with its own "The file can't be found." dialog.

## For the developer

The logs are `~/Library/Logs/<App>/run-<start>-<pid>.log`, the five newest runs and any run still going. Console.app lists them under Log Reports. They stay on the player's disk. A log grows without a bound while its game runs and is cut to 256 KiB when the game ends.

Fatal means a non-zero exit, whatever caused it. Recoverable faults are values and never exit: device loss stays on the session and [aion.recovery](../pkg/recovery/gate.blood).

`blood build aion.fatal_die.main` builds a game that ends in the way its first argument names. Copy it into `Die.app/Contents/MacOS/`, run it with `2>/dev/null` and read `~/Library/Logs/Die`. Its `overflow` and `exception` modes die by a signal, so macOS also writes a crash report in `~/Library/Logs/DiagnosticReports` and can show its own dialog. No test runs them for that reason.

## Guard

`aion-check build <artifact> <dev|production|review>` requires `aionios-fatal 1` in a Mach-O executable inside `<App>.app/Contents/MacOS/`, and in every architecture slice of a universal one ([Check C12](Build.md#check-c12)). It looks for the bundle in the path as given, resolved against the working folder, in the same file name in the folder that path resolves to and in the path the file system resolves the file to, so neither a symbolic link nor another casing of the bundle's folders hides a player. A game's packaging already runs that scan on the executable it is about to ship, so a player that never calls `guard` cannot ship.

## Tests

```sh
blood run aion.helper.main
blood test pkg/fatal
```

The first line builds the [helper programs](#helper-programs) that the second one runs.

- The unit tests hold every rule above on real files in a scratch folder: who a run reports to, the bundle lookup, the marker, the log's name, header, pruning and snapshot, the alert's texts, the claim, the applet's record, the sweep and the order of the three ways with a fake for each. One builds the `NSAlert` without running it and checks with `CGWindowListCopyWindowInfo` that the process owns no window. One asks LaunchServices for a bundle that does not exist and gets no process, and one for a background applet that says its pid and its environment.
- The process tests copy a helper program, `aion.fatal_die` for a production build and `aion.fatal_die.debug` for a development build, into a `Die.app` in a scratch home and run it with each ending that leaves no crash report. They wait on a pipe's end or on a kqueue `NOTE_EXIT` event and never on time. Each run gets its own `HOME` and `TMPDIR`, so no test touches the user's logs or sweeps the user's records.
- No test runs a bundle with an `Info.plist` and a discarded standard error, because its watcher could show the alert. The launcher tests run one with a piped standard error only for endings that never alert.
- [aion.mac](Metal.md#debug-label)'s client test checks that the window client and `aion.fatal_die` hold the fatal path's marks and pass the player scan inside a bundle.

The alert's `runModal`, Show Log, whether the alert takes focus after a death before a window, after one, in full screen and after its bundle moved, the applet after the bundle was deleted and for a bundle that declares a launcher, the notice when `TMPDIR` cannot be written, whether a failed exit with an alert up past 31 seconds shows a background notice, two instances dying side by side and a store launcher that reads standard error need one hand check on a packaged build with a missing asset.

### Helper programs

```sh
blood run aion.helper.main
```

[aion.helper](../pkg/helper/main.blood) builds every program that a test of the engine runs into the ignored folder `.blood/helpers`. Run it before `blood test`, and again after an edit to a source of one of those programs. It builds only the ones whose sources changed and removes the old ones.

A helper program is a package's `entry` that a test file names in quotes, where the test's package has `aion.helper` in its `test_deps`. No list names them, so a new one needs nothing more. A package whose `ffi` has a `Link` belongs to the systems it links for, and answers for the packages below it. An empty one, as `aion.gamepad` has for Linux, says that the package works there and needs no library. A program is built only on a system to which every such package that it takes belongs. So Linux builds none of the programs that take Metal or AppKit.

A test asks `aion.helper.built(entry)` for the path of a program, and that call never builds. `blood test` stops a case after 30 seconds, and a build takes as long as the machine is busy, so a test that built would pass on one run and fail on the next. The file name of a built program ends in a digest of its sources: `workspace.blood`, `package.lock` and every file except the tests in each package it is made of. `built` computes the digest of the sources as they are and looks for the program with that name. Without one the test fails at once and names the command, so a test never runs an old program.
