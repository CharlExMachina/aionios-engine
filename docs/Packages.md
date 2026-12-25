# Taking the engine by Git

A game depends on engine packages with a `.Git` source and one pinned revision. Blood holds a fetched package to rules that it does not apply inside this workspace. So a green `blood check` here says nothing about a game, and `blood check` in a game skips what the game does not reach. So after a change to a package, commit it and build [a sample](Game.md#play-a-sample), which takes the engine by Git.

## What a fetched package may do

- **C callbacks.** A `@c_fn` provides nothing. It may only name `needs { ... }` with extern services of its own package. So each package declares the few system functions its callbacks call, in a small service of its own: `Inbox` in [aion.mac](../pkg/mac/inbox.blood) and `Memory` in [aion.player.speakers](../pkg/player-speakers/foreign.blood). The repeated declarations are the price of the rule, and a callback does nothing more than hand a value over and wake a waiter. The audio and display-link callbacks allocate nothing and take no lock.
- **Capabilities.** The `caps` of a package cover everything its functions reach, and each `Dep` that names a package carries the same `caps` and `allow_ffi` in every manifest of the engine. A game's lock file has room for one grant per package, so two edges that differ make the lock impossible.
- **Layers of the standard library.** A library does not wire `std.tasks.PoolTasks` or another root layer. It names the service and the program provides it.
- **The `ffi` block.** A package has one when it declares a foreign service or a `@c_fn`. A package that only uses the services of others lists them as direct dependencies with `allow_ffi: true`, and its programs may then provide them without a block. `aion.player.metal` and `aion.vulkan.player` are the exceptions. A game's program provides their bundles from outside this workspace, and Blood then refuses it with "cannot provide `aion.player.metal.Shown`: package does not declare capability `.Ffi`". So both keep an empty block, `ffi: Ffi {}`.

## What a game writes

A game that is [one library](Game.md) lists the engine packages that it names, without `caps` and without grants. `aionios` writes the manifest of the program with every grant below. A game with a program of its own writes them itself:

- The program lists each engine package it names, with that package's `caps` and `allow_ffi: true` when the package reaches a foreign service. That is every package with an `ffi` block or with a `Dep` of its own that carries `allow_ffi: true`, so `aion.tap` needs it too. Without it Blood refuses the package: "`aion.tap.Tap.compare` needs `aion.metal.Mtl` (`.Ffi`), which its external package was not granted".
- It also lists each package whose foreign services it wires through a layer. A window on macOS needs `aion.mac`, `aion.metal` and `aion.objc`, the bundle `aion.player.metal.Stage` needs `aion.gamepad` as well, and the program names `aion.metal.Live` in the needs of the function that shows it. A window on Linux needs `aion.vulkan` and `aion.vk`, the bundle `aion.vulkan.player.Stage` needs `aion.vulkan.player` and `aion.gamepad` as well, and the function names `aion.vk.Live`. That is the only thing of `aion.vk` that a game [may name](Check.md#raw-vulkan).
- A package that arrives only through another one gets a grant in `workspace.blood`, for example `Grant { via: ["aion.mac", "aion.settings"], caps: [.Env, .Fs] }`. `blood pkg lock` prints the exact line when one is missing.
- `aion.vulkan` and `aion.vulkan.player` need `caps: [.Clock, .Env, .Fs, .Scheduler, .Stdio]` and `allow_ffi: true`.
- A player decodes pictures on the pool, so `aion.player.native`, `aion.player.studio`, `aion.player.metal`, `aion.vulkan` and `aion.vulkan.player` list `.Scheduler` among their `caps`, and the program provides `std.tasks.PoolTasks`.
- `aion.fatal` needs `caps: [.Clock, .Env, .Fs, .Process, .Random, .Stdio]`, `allow_ffi: true` and `allow_callbacks: ["aion_fatal_opened"]`, and `aion.objc` beside it with `allow_ffi: true` and its two callbacks. The lines are the same on macOS and on Linux, where `aion.objc` links nothing.
- `aion.metal` needs `allow_ffi: true` and `allow_callbacks: ["aion_metal_finished"]`, the function that Metal calls when the chip is done with a piece of work.
- A game never names a foreign function. Its manifest needs no `ffi` block, and [the checker](Check.md) accepts only an empty one, `ffi: Ffi {}`. It never names `std.os.Libc`. An engine package that makes system calls declares each one in an extern service of its own, as `Kernel` in [aion.fatal](../pkg/fatal/kernel.blood) does, because Blood lets only a program with foreign authority provide the ones of the standard library.
- A game for Linux has a second small package, [the starter](Player.md#the-starter-on-linux), that depends on `aion.starter` with `caps: [.Clock, .Env, .Fs, .Process, .Random, .Stdio]` and `allow_ffi: true`, on `aion.start` with `caps: [.Env, .Fs, .Process]` and `allow_ffi: true`, and on `aion.fatal` as above, because the starter provides its foreign service.
- `aion.gamepad` needs `caps: [.Fs]` and `allow_ffi: true`, and `aion.player.pads` the same with `.Scheduler`. `aion.player.metal.Stage` and `aion.vulkan.player.Stage` bring `aion.player.pads` along, so a program with one of these bundles lists only `aion.gamepad`.
- `aion.gamepad.Live` and `aion.mac.Live` each provide `aion.objc.Runtime`, so a program gives each a `provide` block of its own. `aion.gamepad.Apple` takes the runtime from a block around it, so a player with a window provides it inside the block of `aion.mac.Live`.

## Programs in packages of their own

`aion.bake` is a program as well as a library. A game calls a few of its functions, so it is judged by what the game reaches. A package that a game checks whole keeps its program in a package of its own, as `aion.check` does with `aion.check_tool`, because Blood lets only the project itself provide `std.tasks.PoolTasks`.
