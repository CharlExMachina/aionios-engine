# Taking the engine by Git

A [planted sample](Game.md#play-a-sample) already has both files below and a lock. To add a package, copy a `Dep` in the sample, keep its `url` and `rev` and change its `name` and `path`. Then [update the lock](#the-two-files-of-a-game-library).

## The two files of a game library

Put `workspace.blood` beside [`aionios.json`](Game.md#the-game-in-aioniosjson). Use the Blood version from the engine's [workspace.blood](../workspace.blood).

```blood
Workspace {
    members: ["pkg/*"]
    toolchain: "0.0.23"
}
```

Put `package.blood` beside the library's Blood files, here in `pkg/canopy`. This game uses the player and binds a [controller](Player.md#controllers). Replace every `REVISION` with the same full commit as [`toolchain.revision`](Tool.md#the-pinned-revision).

```blood
Package {
    name: "canopy"
    src: "."
    deps: [
        Dep { name: "aion.core", source: .Git { url: "https://github.com/CharlExMachina/aionios-engine.git", rev: "REVISION", path: "pkg/core" } }
        Dep { name: "aion.game", source: .Git { url: "https://github.com/CharlExMachina/aionios-engine.git", rev: "REVISION", path: "pkg/game" } }
        Dep { name: "aion.input", source: .Git { url: "https://github.com/CharlExMachina/aionios-engine.git", rev: "REVISION", path: "pkg/input" } }
        Dep { name: "aion.player", source: .Git { url: "https://github.com/CharlExMachina/aionios-engine.git", rev: "REVISION", path: "pkg/player" } }
        Dep { name: "aion.scene", source: .Git { url: "https://github.com/CharlExMachina/aionios-engine.git", rev: "REVISION", path: "pkg/scene" } }
        Dep { name: "aion.session", source: .Git { url: "https://github.com/CharlExMachina/aionios-engine.git", rev: "REVISION", path: "pkg/session" } }
    ]
    caps: []
}
```

List each package the library names. The `path` is its folder in the engine. For example, `aion.world` lives in `pkg/world`, but `aion.world.sample` lives in `pkg/world-sample`. If Blood says a name such as `aion.audio.Sound` “is not bound”, check that `aion.audio` has a line here.

After writing or changing a manifest, run `blood pkg lock` from the folder with `workspace.blood`. Keep `package.lock` with the project.

## What a fetched package may do

Blood applies extra rules to a package fetched by Git. After changing an engine package, commit it and build [a sample](Game.md#play-a-sample) to check it as a game receives it.

- **C callbacks.** A `@c_fn` provides nothing. It may only name `needs { ... }` with extern services of its own package. So each package declares the few system functions its callbacks call, in a small service of its own: `Inbox` in [aion.mac](../pkg/mac/inbox.blood) and `Memory` in [aion.player.speakers](../pkg/player-speakers/foreign.blood). The sound callback mixes audio. On macOS `acquire_next` waits for a drawable. The audio and display-link callbacks allocate nothing and take no lock.
- **Capabilities.** The `caps` of a package cover everything its functions reach, and each `Dep` that names a package carries the same `caps` and `allow_ffi` in every manifest of the engine. A game's lock file has room for one grant per package, so two edges that differ make the lock impossible.
- **Layers of the standard library.** A library does not wire `std.tasks.PoolTasks` or another root layer. It names the service and the program provides it.
- **The `ffi` block.** A package has one when it declares a foreign service or a `@c_fn`. A package that only uses the services of others lists them as direct dependencies with `allow_ffi: true`, and its programs may then provide them without a block. `aion.player.metal` and `aion.tap` are the exceptions. A game's program provides the layer `Shown` of the first and calls the functions of the second from outside this workspace. Blood then refuses it with words such as "cannot provide `aion.player.metal.Shown`: package does not declare capability `.Ffi`". So both keep an empty block, `ffi: Ffi {}`.

## What a game writes

For a game that is [one library](Game.md), `aionios` writes the program's manifest with every grant. Follow the rules below only if you write your own program.

- The program lists each engine package it names, with that package's `caps` and `allow_ffi: true` when the package reaches a foreign service. That is every package with an `ffi` block or with a `Dep` of its own that carries `allow_ffi: true`, so `aion.tap` needs it too. Without it Blood refuses the package: "`aion.tap.Tap.compare` needs `aion.metal.Mtl` (`.Ffi`), which its external package was not granted".
- It also lists each package whose foreign services it wires through a layer. A window on macOS needs `aion.mac`, `aion.metal` and `aion.objc`, the bundle `aion.player.metal.Stage` needs `aion.gamepad` as well, and the program names `aion.metal.Live` in the needs of the function that shows it. A window on Linux needs `aion.vulkan` and `aion.vk`, the bundle `aion.vulkan.player.Stage` needs `aion.vulkan.player` and `aion.gamepad` as well, and the function names `aion.vk.Live`. That is the only thing of `aion.vk` that a game [may name](Check.md#raw-vulkan).
- A package that arrives only through another one gets a grant in `workspace.blood`, for example `Grant { via: ["aion.mac", "aion.settings"], caps: [.Env, .Fs] }`. `blood pkg lock` prints the exact line when one is missing.
- `aion.vulkan` and `aion.vulkan.player` need `caps: [.Clock, .Env, .Fs, .Scheduler, .Stdio]` and `allow_ffi: true`. Add `allow_callbacks: ["aion_vulkan_wayland_event"]` to `aion.vulkan`.
- A player decodes pictures on the pool, so `aion.player.native`, `aion.player.studio`, `aion.player.metal`, `aion.vulkan` and `aion.vulkan.player` list `.Scheduler` among their `caps`, and the program provides `std.tasks.PoolTasks`.
- `aion.fatal` needs `caps: [.Clock, .Env, .Fs, .Process, .Random, .Stdio]`, `allow_ffi: true` and `allow_callbacks: ["aion_fatal_opened"]`, and `aion.objc` beside it with `allow_ffi: true` and its two callbacks. The lines are the same on macOS and on Linux, where `aion.objc` links nothing.
- A game never names a foreign function. Its manifest needs no `ffi` block, and [the checker](Check.md) accepts only an empty one, `ffi: Ffi {}`. It never names `std.os.Libc`. An engine package that makes system calls declares each one in an extern service of its own, as `Kernel` in [aion.fatal](../pkg/fatal/kernel.blood) does, because Blood lets only a program with foreign authority provide the ones of the standard library.
- A game for Linux has a second small package, [the starter](Player.md#the-starter-on-linux), that depends on `aion.starter` with `caps: [.Clock, .Env, .Fs, .Process, .Random, .Stdio]` and `allow_ffi: true`, on `aion.start` with `caps: [.Env, .Fs, .Process]` and `allow_ffi: true`, and on `aion.fatal` as above, because the starter provides its foreign service.
- `aion.gamepad` needs `caps: [.Fs]`, `allow_ffi: true` and `allow_callbacks: ["aion_gamepad_state_ready"]`. `aion.player.pads` needs `caps: [.Fs, .Scheduler]` and `allow_ffi: true`. `aion.player.metal.Stage` and `aion.vulkan.player.Stage` bring `aion.player.pads` along, so a program with one of these bundles lists only `aion.gamepad`.
- `aion.gamepad.Live` and `aion.mac.Live` each provide `aion.objc.Runtime`, so a program gives each a `provide` block of its own. `aion.gamepad.Apple` takes the runtime from a block around it, so a player with a window provides it inside the block of `aion.mac.Live`.

## Programs in packages of their own

`aion.bake` is a program as well as a library. A game calls a few of its functions, so it is judged by what the game reaches. A package that a game checks whole keeps its program in a package of its own, as `aion.check` does with `aion.check_tool`, because Blood lets only the project itself provide `std.tasks.PoolTasks`.
