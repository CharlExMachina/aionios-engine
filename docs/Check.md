# The rule checker

[aion.check](../pkg/check/check.blood) reads every tracked file of a repository and reports each place that breaks one of the [engine rules](../AGENTS.md) or the game's own. It is a library that a test calls. [aion.check_tool](../pkg/check_tool/main.blood) is the program `aion-check`.

## Run it

```sh
aion-check <root> <engine|game> [built-dir]
aion-check build <artifact> <dev|production|review>
```

Each finding is one line with the check, the path and the line, separated by tabs. A line of 0 means the whole file. A count for each check follows. The exit code is 0 without findings, 1 with findings and 2 when the scan could not finish, for example because a file does not lex. `built-dir` adds the comment scan of a packaged page.

The second form reads one built file and reports what [Check C12](Build.md#check-c12) finds in it.

The files are what `git ls-files` names, tracked and new, without the ignored ones. A folder that is no repository is walked instead.

## Call it from a test

```blood
test "every tracked file follows the rules" {
    provide { std.sys.Host, std.tasks.PoolTasks } {
        let found = aion.check.scan(aion.check.repository()?, .Game)?
        for f in found { std.sys.Stdio.eprintln("$f") }
        assert found.is_empty()
    }
}
```

`repository()` is the folder above the test that holds `.git`. The package that owns the test lists the checker under `test_deps` and gives it, and its own tests, the capabilities `.Env`, `.Fs`, `.Process`, `.Scheduler` and `.Stdio`.

| Function | Reports |
| --- | --- |
| `scan(root, repo)` | every finding in a repository, sorted by check, path and line |
| `scan_built(dir)` | comments in the `.html`, `.js`, `.mjs`, `.css` and `.svg` files a packaging step wrote |
| `scan_build(artifact, build)` | the dev strings an executable, a Wasm module or a page holds or lacks |
| `scan_wasm(module)` | a browser module whose exports are not the fixed ones, or that imports anything but the [bridge](Wasm.md) |
| `paths(root)` | the files Git tracks or would track, or every file when `root` is no repository |
| `building_tests(root)` | each line of a test file that starts a build |

## How it reads files

Blood sources, `package.blood`, `workspace.blood` and `package.lock` go through one lexer. It knows plain, raw, byte and block strings and lexes the code inside `${}`, so a rule about names never fires on text and a comment inside a hole is still a comment. JSON, YAML, shell, Markdown, markup, scripts and styles each have a small reader of their own. In a Dockerfile, a line that starts with `#` is a comment, parser directives included. In a workflow the shell reader sees exactly what the runner would run, whichever way the `run` value is quoted or folded.

A file is mapped, not copied, and files are examined in parallel. Only the lengths decide which files are hashed for duplicates.

## The pinned Blood skill

`.agents/skills/blood` is Blood's own guide for coding agents. Its examples carry comments, so C2 and the other text rules skip those files while their bytes match the digests in [pinned.blood](../pkg/check/pinned.blood). A changed file is a C2 finding. A `workspace.blood` that names another version than `SKILL_VERSION` there is a C9 finding, so the skill cannot fall behind the language.

When `workspace.blood` moves to another toolchain, copy the skill again from `share/skill` in that toolchain's folder under `~/.blood/toolchains`, leave out `.version` and the `.sig` indexes, and write the new version and digests. The copy in Blood's repository can name an older version.

## Unsafe code

C3 refuses four things in every Blood file of the engine and of a game, tests included. There is no list of exceptions.

- `std.Unsafe`, wherever a function needs it or provides it
- `@indirect`, on a foreign function or among the symbols of a manifest
- the calls that need `std.Unsafe` and name a raw pointer type, such as `Ptr.from_raw`, `MutPtr.write` and `CFn.from_raw`
- `mmap`, `munmap`, `mremap`, `mprotect`, `madvise` and every name that starts with `mach_vm_` or `vm_`, as a foreign function or among the symbols of a manifest

The last group can take away or replace the memory behind a value that Blood holds, and the compiler sees a call with two numbers. `std.sys.Fs.mmap_ro_os`, which maps a file to read, stays allowed: the standard library ties the bytes to the map that lends them.

A call such as `p.read()` does not show the type of `p`. It needs no rule: the compiler accepts it only in a function that names `std.Unsafe`.

Foreign functions are not unsafe code, and the packages in `BOUNDARY` in [policy.blood](../pkg/check/policy.blood) may declare them. Everywhere else C3 refuses them as well.

Blood asks for an `ffi` field in every package that provides a layer from one of those packages. C3 lets any package write the empty `ffi: Ffi {}`, which names no function and no library.

### Raw Vulkan

Any program that draws on Linux lists `aion.vk` in its manifest, because Blood gives foreign functions only to a program that depends on their package directly. C3 lets such a program name `aion.vk.Live` and nothing else of the package. Only the engine's `pkg/vulkan` calls it.

## Reach of foreign code

C4 answers one question about the packages that may hold foreign code. Does a test get to every foreign function?

It starts at each `test` in those packages and follows names. A function, a layer, a bundle or a constant that is named counts as reached, and so does everything it names. A callback counts as reached when a test reaches the `c_symbol` that hands its address out. An `impl` counts as reached from the start, because the language calls it.

The walk joins functions that share a last name, so it can call a function reached when it is not. It never calls a function unreached that a test does call by name. A finding is therefore certain and silence is not proof.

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

A test marked `@skip` passes `blood test`, and an entry in `blood-lint.json` silences a lint, so C5 rejects both.
