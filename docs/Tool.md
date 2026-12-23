# The aionios tool

`aionios` is the one program a person installs. It packages a game for the browser, runs experiments, opens scenes, records and renders takes and measures GPU budgets. `aionios --help` lists the commands, and each module has its own `--help`.

| Command | Module | Guide |
| --- | --- | --- |
| `aionios web build` | `aion.web.build` | [Browser player](WebPlayer.md) |
| `aionios experiments` | `aion.experiments` | [Experiments](Experiments.md) |
| `aionios scenes`, `aionios play`, `aionios capture` | `aion.movie` | [Record and render gameplay](Capture.md) |
| `aionios profile` | `aion.profile` | [GPU frame budgets](Profiling.md) |
| `aionios toolchain path` | `aion.project` | below |

## Install the launcher

This is the only manual step on a machine. It needs Git and [Blood](https://github.com/anomalyco/blood).

```sh
git clone --depth 1 https://github.com/CharlExMachina/aionios-engine.git
cd aionios-engine
blood pkg fetch
blood run aion.install.main
```

The last command builds `aionios` and `aion-check` from the commit the clone stands on, puts them with the installed toolchains and writes the launcher to `~/.local/bin/aionios`. It prints that path. A launcher or a symlink that already stands there is replaced as a whole, so nothing ever runs half a file. When `~/.local/bin` is not on PATH, or another `aionios` comes first on PATH, it says so.

Uncommitted edits in the clone take no part. The build starts from a fresh checkout of the commit.

## The pinned revision

A game's `aionios.json` names one engine commit under `toolchain.revision`, written in full. In that game every module and every command the launcher does not know runs in the `aionios` of that commit, so a launcher serves games on any revision, later ones included.

When the commit is not on the machine, the launcher installs it first. It fetches that one commit, builds both tools with Blood and moves them into `~/.local/share/aionios/toolchains/REVISION/bin` in one step. A lock file makes a second request wait and then use the same result. A failed or interrupted install leaves no toolchain, and the next request starts over. The first use of a revision needs the network and takes a minute or two. Later uses take a few milliseconds and no network.

Scripts, workflows and tests reach the pinned tools through the launcher, never through PATH:

```sh
"$(aionios toolchain path)/aion-check" . game
```

`aionios toolchain path` prints the `bin` folder of the project's pin and installs the pin when it is missing. `--project DIR` names another project.

## What the version says

`aionios --version` prints the version and the engine commit the tool was built from. A tool that an install did not build says `local`, whatever commit its folder stands on, because edits could have changed it.

No pinned tool can report another commit than its own:

- The install writes the name of the commit it checked out into [revision.blood](../pkg/project/revision.blood) before it builds. The commit comes from Git, not from the request.
- A pin that Git resolves to a commit with another name, such as a tag object, is refused with the name to pin.
- The finished tool is asked for its version. If it names another commit, the install is refused and leaves nothing.
- A tool that is asked to hand over to itself refuses and says which folder to remove.

## How a command reaches the pinned tool

The launcher becomes the pinned tool. It replaces its own program image, so there is one process with one process ID from start to end. The terminal, standard input, open files, environment and exit code belong to the tool, Ctrl-C arrives once, and ending the process ends the tool.

That call is the reason [the package](../pkg/cli/package.blood) has an `ffi` field. The field is empty and the package binds no symbol. Blood asks for it wherever a program provides `std.sys.ProcSys`, the service behind `std.sys.exec_replace`. A child process would need no such field, but a script could tell: a launcher that is killed leaves the child running with the script's pipe still open, and Ctrl-C reaches a watched child twice.

## Answers and exit codes

`experiments`, `capture` and `profile` answer with one line of JSON on standard output. `scenes` and `play` pass on what the player prints. All five refuse with one line of JSON on standard output. `web` and `toolchain` write plain text, and their refusals go to standard error.

| Exit code | Meaning |
| --- | --- |
| 0 | Done |
| 1 | The work failed, a player ended badly, or a pin could not be installed |
| 2 | The request was refused: an unknown command, a missing module or project, a bad option |
| 3 | The work ended and its gate did not pass |

An argument that is not UTF-8 is refused with exit code 2 before any command reads it.

## Test the tool

The behaviour of each module is tested in its own package. The tests of `pkg/cli` run the built tool as a process, against a real pin, a real adapter, a real Git clone and [a real player](Capture.md#test-the-command-path). They build nothing, so build the programs first:

```sh
blood run aion.helper.main
blood test pkg/cli
```

They need the [media tools](Capture.md#test-the-command-path).
