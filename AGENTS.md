# Aionios Engine

A game engine in [Blood](.agents/skills/blood/SKILL.md) that calls Vulkan and Wayland, Metal and AppKit, and WebGPU itself, and gives the same game on Linux, macOS and the web.

A change is ready when these pass and you started the real thing and looked at it:

```sh
blood check
blood lint
blood run aion.tools.check.tool.main -- . engine
```

The last one checks the engine's rules. Each finding says what to do instead, and `-- --help` lists the rules. Where the Blood guide says otherwise, this file and the rules win.

No program sees these:

- Fix a problem at its cause. Nothing hides a bug that sits elsewhere, handles a state that cannot occur or waits for a later use.
- What a machine may lack is a `Feature` in `aion.scene.present`. Without it the game still starts and runs.
- A game asks for a capability, and the engine chooses the path on each platform.
- Name features for outcomes and keep each vendor in one native folder.
- A backend's first tuning goes in `tuning.blood`. Ask once at start and keep both paths for the same picture.
- What you replace goes in the same change, with every trace.
- C code resizes or frees only a block that the same package took with the same C calls.
- A clock measures and reports. It decides nothing, also where its reading arrives as an argument.
- A test earns its place. It guards something that worked and that nobody may lose, most often because it broke once.
- Only high signal tests have a place here. Red means that something is actually broken, every time. A test that can turn red on good code goes, and so does one that stays green when the thing it guards breaks.
- A test plays the real thing from start to end, and you saw it fail on the break it guards. One long test beats many short ones.
- A feature brings no test by habit. A character that learns to jump does not bring ten tests of jumping. A test that nobody would miss goes.
- A list in `pkg/tools/check` that allows something grows only when the owner says so.
