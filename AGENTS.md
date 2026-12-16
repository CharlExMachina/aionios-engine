# Engine rules

`cargo test --locked` runs `aion-check` (`crates/aion-check/tests/engine.rs`) over every tracked file. Each rule below names the check that fails when it is broken.

1. Each platform talks to its own GPU and windowing API: Vulkan and Wayland on Linux, Metal and AppKit on macOS, WebGPU or WebGL in the browser. No translation layers. Check: C9 rejects `winit`, `sdl2`, `x11`, `x11rb`, `xcb`, `ash`, and `wgpu` outside `aion-metal` and `aion-capture-gpu`.
2. Platform strengths are exposed as capabilities a game asks for, never as platform calls in game code. Check: C4 requires every `Capability::fallback` literal to appear in a test.
3. Every optional feature has a probe, a fallback and a reported reason; a missing feature never crashes or blocks startup. Check: C4, as above, plus the unsafe site maps in each boundary crate's `tests/reach.rs`.
4. When something is replaced, every trace of it goes in the same change. Git history is the archive. Check: C8 (gravestone vocabulary in docs, identifiers, strings and file names; revisions in docs; broken relative links) and C10 (duplicate files and digests).
5. No comments in any source, script, shader, build or config file. Prose lives in `docs/*.md`. The only exemptions are Cargo's two-line `Cargo.lock` header, the pinned `aion-vk-sys/registry/vk.xml`, and a shebang at byte 0. Check: C2. Every file must have a lexer or a listed data type: C1.
6. Everything has a current user. No dead code, unused-item allows, `missing_docs`, ignored tests, deprecation attributes or work markers. Check: C5, C6, C7, C9 (unused dependencies, unnamed scripts), and workspace lints `unused` and `dead_code` at `deny`.
7. `unsafe` appears only in `aion-vk-sys`, `aion-metal`, `aion-wasm` and the `apple` module of `aion-input`, behind a safe API, and every unsafe block is reached by a test. Check: C3 and the workspace `unsafe_code = "forbid"` table; C4 site maps.

`crates/aion-check/tests/pending.tsv` lists findings that later cleanup units remove. Rows may only be lowered or deleted; `tests/engine.rs` fails on a row that is added or raised.

The unsafe allowlist, the comment exemptions and the C6 in-flight crates are constants in `crates/aion-check/src/policy.rs`. Changing any of them is an owner decision.
