# Experiments

Use an experiment when several versions of the same game are worth playing. A game supplies the alternatives and a repeatable test. Aionios remembers each edition, checks what changed, transfers playtest notes between machines and records explicit production decisions. It never ranks the results.

## Try the sample

The [Bonus Run adapter](../crates/aion-experiments/examples/bonus.rs) plays the same six ring pickups and misses under two scoring rules. The [test](../tools/experiments-test/check.py) exercises the whole CLI in a temporary project, including an old edition and a rollback.

```sh
cargo build --locked -p aionios-cli --features experiments
cargo build --locked -p aion-experiments --example bonus
python3 tools/experiments-test/check.py
```

For a game, install the CLI at its pinned revision. Compile just the tools you need. From an engine checkout use `cargo install --locked --path crates/aionios-cli --features experiments`. Register [modules.experiments](../tools/experiments-test/aionios.json) in the game's `aionios.json`. Each target has a description, edition and adapter argument vector. The CLI launches this trusted code in the project root directly, without a shell. Review unfamiliar adapters before running them.

```sh
aionios experiments list
aionios experiments freeze scoring
aionios experiments inspect scoring
aionios experiments run scoring streak
aionios experiments verify scoring
aionios experiments open scoring --prepare
aionios experiments compare scoring v1/flat production
```

Add `--project DIR` after the command to work from another directory. Each command emits one JSON object. Exit 0 means success, 2 indicates a bad request or failed operation, and 3 means a completed comparison found drift. Adapters send progress to stderr.

## Open from a checkout

Commit the experiment catalog, game sources and chosen evaluations to the game repository. After pulling that revision, run `aionios experiments open NAME` with the pinned tools. The command verifies the catalog, prepares the game with that edition's recorded feedback and asks the platform to open it. It leaves drafts, the comparison state and the production decision alone. There is no automatic Git operation or notebook import.

- `list` reports each target's `players`. A headless target can leave this list empty.
- `open NAME --player web --prepare` builds without opening a window. Agents get absolute `path` and optional `inline` paths, a session identifier, player name, evaluation count and reproduction count. Default opening uses the game’s automatic player selection. The system accepting an open request does not guarantee a rendered frame.
- The package is private to the checkout. Keep it in an ignored build directory. Use a separate build for distribution so it contains no project feedback.
- `history NAME` reads recorded reviews. Blind entries require `--reveal` to display the notes. Reviews from older editions remain in history.

## Connect a game

- **report** runs all cases. Write one [Report](../crates/aion-experiments/src/lib.rs) with a rules version, the shared fixture (include course and input digests), a reference ID and a list of variants. Each variant contains a stable ID, a settings object and an evidence object. Use integers in declared units or decimal strings. Keep wall time and device details out of reproducible evidence. For code variants include a versioned behavior identifier.
- **prepare PLAYER** is optional. Declare player IDs in the target's `players` array. The CLI supplies the requested ID or `auto`. Read one UTF-8 JSON object from stdin, up to 16 MiB. It has `schema: 1`, `engine`, `identity`, `head`, `selected`, `session` and `evaluations` containing checksummed [project records](../crates/aion-experiments/src/store.rs) for this edition. Render notes as plain text and keep them hidden during blind trials. Return `{"player":"web","path":"artifacts/lab.html","session":"…"}` on stdout, optionally including an `inline` path for an embedded host. Echo the supplied session and choose a declared player. All paths must resolve inside the project. The CLI checks the session, project registration and evaluation IDs again before opening. It rejects stale or mismatched builds. The adapter is trusted to use the supplied data.
- **prove ID** independently exercises the chosen configuration through the product path and returns one Variant. Verify a lab replay in the single-configuration build and read back the actual settings. A cached copy of the report provides no independent check. The small example invokes its game for that ID again.
- **Build** with `Experiment::open(...).production()?` on the build host. Validate the settings against the game's typed schema and current inputs. Emit just that configuration into the shipping target. The engine cannot enforce what an adapter measures or what the game links. Test the binary and its dependency graph. Only the lab needs the comparison UI and full catalog.

IDs use 1–64 lowercase ASCII letters, digits, hyphens or underscores, starting with a letter or digit. `reference` and `production` are reserved variant names. Use 1–4096 variants. Records have a 16 MiB limit.

## Preserve work

Commit `experiments/<name>/catalogs/<edition>.json` with the game code and its dependency pins. Freeze derives this file from the adapter. A second freeze requires another edition. A rules ID and variant ID must always expand to the same settings across editions. Give changed settings a new ID or version the rules. The reference supplies common inputs even after another variant ships.

A variant fingerprint covers rules, fixture and settings. The catalog digest also covers the variant IDs, reference and evidence. The lock seal separately records the engine revision used at freeze. Updating only the engine keeps variant identity intact. Verification runs on the installed project revision and reports changes by field and variant. To replay an archived implementation use the corresponding game revision and engine pin. Comparing archived measurements only needs the catalog files.

## Save chosen observations

Use `aionios experiments record scoring streak --by Lee --note "The third ring feels rewarding"` to preserve just one observation. When the source is a private notebook, `record scoring --file test.json --only flat --only streak --by Lee` saves only the specified variants' notes in one evaluation. Use stable IDs after ending a blind test. Repeated or missing selections fail before writing.

A selected review starts with empty preferences and a fresh pair derived from the chosen IDs. A single ID pairs with the comparison reference or the next available alternative. The original bookmarks, pick, slot and blind order stay private. Each selected note is saved in full. For a single sentence out of a longer note, use the direct command. Passing `--file` without `--only` intentionally records the whole notebook.

Review the new file under `experiments/<name>/evaluations/` before committing. Git carries it to other checkouts. Anyone with access to the project or a prepared build can read project reviews.

## Optional notebook transfer

Embed `Catalog::binding()` in the lab. [Binding](../crates/aion-experiments/src/notebook.rs) exports and imports a checksummed UTF-8 JSON file up to 64 KiB. Send the file with the matching player to another machine. This works offline. It carries the pair, active slot, blind shuffle seed, bookmarks, notes and optional pick. Stable IDs remain in the file, so blind mode hides labels during play and offers no secrecy against someone reading the file.

Merge resumes the incoming comparison and keeps saved contenders from both computers. A disagreement between nonempty picks or notes on the same variant returns an error. Let the tester save a copy before explicitly replacing local state. An incompatible or corrupted file must leave the live notebook intact.

```sh
aionios experiments record scoring --file test.json --by Lee
aionios experiments record scoring streak --by Lee --note "Rewards combos"
aionios experiments history scoring
aionios experiments export scoring EVALUATION_ID --out copy.json
```

Record writes an immutable evaluation keyed by content. Repeating the import is safe. History hides blind evaluations' choices and notes until `--reveal`. Store private comments only in a project where sharing them is appropriate. Files remain local until you explicitly transfer or commit them.

## Decide what ships

Ask the decision maker for an explicit choice. Use the head from a fresh inspect. A pick in a notebook never triggers this operation.

```sh
aionios experiments inspect scoring
aionios experiments promote scoring streak --expect HEAD --by Lee --reason "Prefer the combo reward"
aionios experiments inspect scoring
aionios experiments rollback scoring --expect NEW_HEAD --by Lee --reason "Return to the previous scoring rule"
```

Both operations reproduce every variant, require a matching proof for the intended product, recheck the decision head and add a numbered file under `decisions/`. The latest valid entry drives the build. Rollback records the preceding choice again. The first rollback restores the original unselected state. In that state `selected` is null and `effective` is the reference. A decision from an earlier edition remains visible but blocks a new product until a current candidate passes. An unresolved configuration has a null `effective`.

Commit the new decision with the game. Concurrent writers cannot replace the same decision file. A conflicting Git merge requires a fresh decision against the accepted head. Publishing uses an atomic hard link on a local filesystem that supports links. Catalogs and decisions are checksummed and decisions are chained. Keep them in version control to detect deletion of the newest entry and preserve authorship. Checksums detect changes. Authenticating the author requires separate controls. Aionios makes no automatic Git commits or network calls.
