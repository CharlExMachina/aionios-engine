# The rule checker

[aion.check](../pkg/check/check.blood) reads every tracked file of a repository and reports each place that breaks one of the [engine rules](../AGENTS.md) or the game's own. It is a library. [aion.check_tool](../pkg/check_tool/main.blood) is the program `aion-check`.

## Run it

```sh
aion-check <root> <engine|game|game-without-tests> [built-dir]
aion-check build <artifact> <dev|production|review>
```

Each finding is one line with the check, the path and the line, separated by tabs. A line of 0 means the whole file. A count for each check follows. The exit code is 0 without findings, 1 with findings and 2 when the scan could not finish, for example because a file does not lex. `built-dir` adds the comment scan of a packaged page.

`game-without-tests` is `game` with one more check, C14, which the engine always has. [No automated tests](#no-automated-tests) says what it refuses.

The second form reads one built file and reports what [Check C12](Build.md#check-c12) finds in it.

The files are what `git ls-files` names, tracked and new, without the ignored ones. A folder that is no repository is walked instead.

A submodule or another repository inside the folder is a C1 finding, because Git names it without its files. So are a link to anything but a listed file or folder, a data file that starts with `#!`, and a data or text file whose name hides another type, such as `run.py.bin`.

## Call it

| Function | Reports |
| --- | --- |
| `scan(root, repo, bans_tests)` | every finding in a repository, sorted by check, path and line. `bans_tests` turns C14 on |
| `scan_built(dir)` | comments in the `.html`, `.js`, `.mjs`, `.css` and `.svg` files a packaging step wrote |
| `scan_build(artifact, build)` | the dev strings an executable, a Wasm module or a page holds or lacks |
| `scan_wasm(module)` | a browser module whose exports are not the fixed ones, or that imports anything but the [bridge](Wasm.md) |
| `paths(root)` | the files Git tracks or would track, or every file when `root` is no repository |

## How it reads files

Blood sources, `package.blood`, `workspace.blood` and `package.lock` go through one lexer. It knows plain, raw, byte and block strings and lexes the code inside `${}`, so a rule about names never fires on text and a comment inside a hole is still a comment. JSON, YAML, shell, Markdown, markup, scripts and styles each have a small reader of their own. In a Dockerfile, a line that starts with `#` is a comment, parser directives included. 
In a workflow or an action the shell reader gets every `run` value: a block, a quoted or plain scalar, or a member of `{ }`, with or without an anchor or a tag. It takes quotes and backslashes out of a word as the shell does and looks past `sudo`, `env` and the like for the command. It also reads the script that `bash -c`, a here-document or a here-string hands to a shell. It knows `sh`, `bash`, `dash` and `zsh`, so a step whose `shell` names any other program is a C1 finding.

A file is mapped, not copied, and files are examined in parallel. Only the lengths decide which files are hashed for duplicates.

## Comments in other clothes

C2 also reports these:

- a shebang that names no path, such as `#! This file draws`
- a string bound to a name that starts with `_`, such as `let _ = "adds one"`
- a JSON key that starts with `//`, and `comment` in any case with `_`, `$` or a number around it
- a Markdown reference that leads nowhere, such as `[//]: # (note)`

## What no check sees

A check reads names and shapes. These pass, so they are review items:

- a clock reading that a function of the engine returns, and one compared with `==`, `!=` or `match`
- the key form `? run` in YAML, an alias such as `run: *name`, and a script in the input of an action
- a shell comment or a wait in a `RUN` line of a Dockerfile
- a step that hides its own failure, for example with `|| true`
- the content of a data file

## The pinned Blood skill

`.agents/skills/blood` is Blood's own guide for coding agents. Its examples carry comments, so C2 and the other text rules skip those files while their bytes match the digests in [pinned.blood](../pkg/check/pinned.blood). A changed file is a C2 finding. A `workspace.blood` that names another version than `SKILL_VERSION` there is a C9 finding, so the skill cannot fall behind the language.

When `workspace.blood` moves to another toolchain, copy the skill again from `share/skill` in that toolchain's folder under `~/.blood/toolchains`, leave out `.version` and the `.sig` indexes, and write the new version and digests. The copy in Blood's repository can name an older version.

## Unsafe code

C3 refuses four things in every Blood file of the engine and of a game. There is no list of exceptions.

- `std.Unsafe`, wherever a function needs it or provides it
- `@indirect`, on a foreign function or among the symbols of a manifest
- the calls that need `std.Unsafe` and name a raw pointer type, such as `Ptr.from_raw`, `MutPtr.write` and `CFn.from_raw`
- `mmap`, `munmap`, `mremap`, `mprotect`, `madvise` and every name that starts with `mach_vm_` or `vm_`, as a foreign function or among the symbols of a manifest

The last group can take away or replace the memory behind a value that Blood holds, and the compiler sees a call with two numbers. `std.sys.Fs.mmap_ro_os`, which maps a file to read, stays allowed: the standard library ties the bytes to the map that lends them.

A call such as `p.read()` does not show the type of `p`. It needs no rule: the compiler accepts it only in a function that names `std.Unsafe`.

Foreign functions are not unsafe code, and the packages in `BOUNDARY` in [policy.blood](../pkg/check/policy.blood) may declare them. Everywhere else C3 refuses them as well, also in a package that lies in a folder below one of them. A foreign symbol is written as one plain string without escapes, so that C3, C9, C11 and C13 can read it.

Blood asks for an `ffi` field in every package that provides a layer from one of those packages. C3 lets any package write the empty `ffi: Ffi {}`, which names no function and no library.

A package whose name starts with `aion.` may set `allow_ffi: true`. C3 refuses such a name for a package from any other Git repository than the engine's.

### Raw Vulkan

Any program that draws on Linux lists `aion.vk` in its manifest, because Blood gives foreign functions only to a program that depends on their package directly. C3 lets such a program name `aion.vk.Live` and nothing else of the package. Only the engine's `pkg/vulkan` calls it.

## No automated tests

The engine has none, and neither has a game whose maker asks for `game-without-tests`. C14 reports each of these:

- a `test` block, on its line
- a file whose name ends in `_tests.blood`, on line 0
- a `test_deps` field in a manifest
- the command `blood test` in a `run` value of a workflow

Under the word `game` a repository may have tests, and C14 stays silent.

## What the language already refuses

These need no check, because the code does not compile or `blood lint` fails.

| Mistake | Refused by |
| --- | --- |
| A foreign service wired in a package without an `ffi` field | `blood check`, `service_wiring` |
| A production entry that reaches dev-only code | `blood check`, `service_wiring` |
| A package that uses the file system, a process or the network without saying so | `blood check`, from `caps` |
| A linear value that is dropped, such as a file or a GPU object | `blood check` |
| An unused local or a failure that is dropped without a name | `blood lint` |
| A definition that nothing calls | `blood lint --dead` |
| Two packages with one name | `blood check` |

An entry in `blood-lint.json` silences a lint, and a `continue-on-error` key in a workflow hides a failed step, so C5 rejects both.
