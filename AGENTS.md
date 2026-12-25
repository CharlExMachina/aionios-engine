# Aionios Engine

A game engine in [Blood](.agents/skills/blood/SKILL.md) that calls Vulkan and Wayland, Metal and AppKit, and WebGPU itself, and gives the same game on Linux, macOS and the web.

A change is ready when these pass and you started the real thing and looked at it:

```sh
blood check
blood lint
blood run aion.check_tool.main -- . engine
```

The last one checks the engine's rules. Each finding says what to do instead, and `-- --help` lists the rules. Where the Blood guide advises a comment or a test, the rules win.

No program sees these:

- Fix a problem at its cause. Nothing hides a bug that sits elsewhere, handles a state that cannot occur or waits for a later use.
- An optional feature has a probe, a fallback and a reported reason. Without it the game still starts and runs.
- A game asks for a capability, and the engine chooses the path on each platform.
- What you replace goes in the same change, with every trace.
- C code resizes or frees only a block that the same package took with the same C calls.
- A clock measures and reports. It decides nothing, also where its reading arrives as an argument.
- A list in `pkg/check` that allows something grows only when the owner says so.
