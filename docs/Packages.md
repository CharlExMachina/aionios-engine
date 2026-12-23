# Taking the engine by Git

A game depends on engine packages with a `.Git` source and one pinned revision. Blood holds a fetched package to rules that it does not apply inside this workspace. So a green `blood check` here says nothing about a game, and `blood check` in a game skips what the game does not reach. The [Git game](#the-git-game) closes that gap.

## What a fetched package may do

- **C callbacks.** A `@c_fn` provides nothing. It may only name `needs { ... }` with extern services of its own package. So each package declares the few system functions its callbacks call, in a small service of its own: `Inbox` in [aion.mac](../pkg/mac/inbox.blood) and `Memory` in [aion.player.speakers](../pkg/player-speakers/foreign.blood). The repeated declarations are the price of the rule, and a callback does nothing more than hand a value over and wake a waiter. The audio and display-link callbacks allocate nothing and take no lock.
- **Capabilities.** The `caps` of a package cover everything its functions reach, and each `Dep` that names a package carries the same `caps` and `allow_ffi` in every manifest of the engine. A game's lock file has room for one grant per package, so two edges that differ make the lock impossible.
- **Layers of the standard library.** A library does not wire `std.tasks.PoolTasks` or another root layer. It names the service and the program provides it.

## What a game writes

- The program lists each engine package it names, with that package's `caps` and `allow_ffi: true` when the package has an `ffi` block.
- It also lists each package whose foreign services it wires through a layer. A window needs `aion.mac`, `aion.metal` and `aion.objc`.
- A package that arrives only through another one gets a grant in `workspace.blood`, for example `Grant { via: ["aion.mac", "aion.settings"], caps: [.Env, .Fs] }`. `blood pkg lock` prints the exact line when one is missing.
- `aion.fatal` needs `caps: [.Clock, .Env, .Fs, .Process, .Random, .Stdio]`. It forks and watches processes through `std.os.Libc`, `std.os.KqueueSys` and `std.sys.ProcSys`, and Blood lets only a program with foreign authority provide those, so the program that calls `guard` carries `ffi: Ffi {}` and `std.os.Libc` in the needs of its `main`.
- `aion.gamepad.Live` and `aion.mac.Live` each provide `aion.objc.Runtime`, so a program gives each a `provide` block of its own. `aion.player.speakers.Live` takes the runtime from the block around it: a player with a window provides it beside `aion.mac.Live`.

## The Git game

```sh
blood test pkg/git_client_debug
```

The tests of [aion.git_client.debug](../pkg/git_client_debug/fetched_tests.blood) commit the working tree to a private repository in the ignored folder `target/git_games`, write games that take the packages from it by Git, and hold four games against the engine:

- One is the program [main.blood](../pkg/git_client_debug/main.blood) with every macOS package. It is built, its symbols must hold every callback that the packages define, and it runs offscreen: it arms the fatal path, polls controllers, plays a silent tone and presents one frame.
- Three take the remaining packages: play, tools and browser. Blood checks every definition of each fetched library, including those no game reaches yet.

A last test fails when a package of the engine is in none of the games, so a new package cannot stay out by accident. Nothing uses the network: the source is a local repository, and the same tree always gives the same revision.

The check is a test and not a CI step because the fault exists only in a separately built program, and a test also sees edits that are not committed yet, on every Mac that runs the tests. It builds once, into a folder that stays warm. It needs macOS and Xcode's `git`.

Three kinds of package stand apart:

- `aion.bake` and `aion.check` are programs as well as libraries. A game calls a few of their functions, so they are judged by what the game reaches.
- `aion.helper` builds programs for tests, and no game takes it.
- `aion.vk` and `aion.vulkan` are refused in every game today: their services need `.Unsafe`, and no manifest can grant that to a fetched package.
