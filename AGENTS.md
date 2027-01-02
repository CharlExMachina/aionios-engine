# Aionios Engine

[Blood](.agents/skills/blood/SKILL.md) on Vulkan/Wayland, Metal/AppKit and WebGPU. One game on Linux, macOS and the web.

## Replace means remove

**Never keep an API or format just for old callers or files.** Migrate every caller, sample, tool, reader and writer together. Delete replaced code, flags, tests and docs. No aliases, wrappers, duplicate types, name tables or extra readers.

Keep compatibility only for a named, tested game need like player saves or a pinned engine. Get owner approval for public API breaks unless already granted.

## Use Blood as designed

Check the pinned guide and `blood show`. Prove a gap with a small example before building custom machinery. Prefer enum payloads, Option, Result, moves, standard collections, parsers and derives like std.Json and std.SoA.

Share typed reports. Base build decisions on compiler symbols, assets and render graphs. Never guess from field names, comments or diagnostic text. Strip only proven unused features.

## Checks

Play and inspect the real thing. Pass all three.

```sh
blood check
blood lint
blood run aion.tools.check.tool.main -- . engine
```

Use `-- --help` for rules. They and this file outrank the guide.

- [Packages](pkg/tools/check/layout.blood) separate permissions, foreign code or optional parts. Otherwise use folders.
- Fix causes. No masking bugs, impossible cases or speculative code.
- Games request outcomes. The engine chooses paths. Use `aion.core.present.Feature` for optional capabilities. Games must run without them.
- One native folder per vendor. Read backend `tuning.blood` once at startup. Both paths give the same picture.
- Only the allocating package may resize or free C blocks. Match C calls.
- Clocks only measure and report. Never decide from a reading, even indirectly.
- Protect behavior. Prefer one end-to-end test. See each test fail on the break and pass on the fix.
- Only the owner may approve growing a `pkg/tools/check` allowlist.
