# Experiments

Use an experiment when several versions of the same game are worth playing. A game supplies the alternatives and a repeatable run. Aionios freezes each edition, checks what changed, transfers playtest notes between machines and records explicit production decisions. It never ranks the results.

## Set up a game

[Install the launcher](Tool.md#install-the-launcher) once. It installs the game's pinned revision on first use. The commands live in [aion.experiments](../pkg/experiments/commands.blood). `aionios --version` prints the engine revision the CLI was built from, or `local` for one the launcher did not install. Reading a catalog needs no game, device, renderer or clock. Register `modules.experiments` in the game's `aionios.json`:

```json
{
  "schema": 1,
  "project": "Bonus Run",
  "modules": {
    "experiments": {
      "targets": {
        "scoring": { "description": "Rings", "edition": "v1", "adapter": ["rings", "go"], "players": ["web"] }
      }
    }
  }
}
```

Each target has a description, edition and adapter argument vector. The CLI launches this trusted code in the project root directly, without a shell. Review unfamiliar adapters before running them.

```sh
aionios experiments list
aionios experiments freeze scoring
aionios experiments inspect scoring
aionios experiments run scoring streak
aionios experiments verify scoring
aionios experiments open scoring --prepare
aionios experiments compare scoring flat production
```

Add `--project DIR` after the command to work from another directory. Each command emits one JSON object. Exit 0 means success, 2 indicates a bad request or failed operation, and 3 means a completed comparison found drift. Adapters send progress to stderr.

## Open from a checkout

Commit the experiment catalog, game sources and chosen evaluations to the game repository. After pulling that revision, run `aionios experiments open NAME` with the pinned tools. The command verifies the catalog, prepares the game with that edition's recorded feedback and asks the platform to open it. It leaves drafts, the comparison state and the production decision alone. There is no automatic Git operation or notebook import.

- `list` reports each target's `players`. A headless target can leave this list empty.
- `open NAME --player web --prepare` builds without opening a window. Agents get absolute `path` and optional `inline` paths, a session identifier, player name, evaluation count and reproduction count. Default opening uses the game’s automatic player selection. The system accepting an open request does not guarantee a rendered frame.
- The package is private to the checkout. Keep it in an ignored build directory. Use a separate build for distribution so it contains no project feedback. A native player bundle carries the notes at `Contents/Resources/project-notes.json`. Its packaging runs `aion-check build <executable> review`, and every other packaging path runs the production scan, which refuses a bundle that carries them ([Check C12](Build.md#check-c12)).
- `history NAME` reads recorded reviews. Blind entries require `--reveal` to display the notes. Reviews from earlier editions stay in history. Their checksums are verified, and only reviews of the active edition can be exported.
- The session identifier is a digest of the engine revision, the catalog identity, the decision head and the IDs of the active edition's evaluations. An evaluation ID is a digest of its full contents, so any change to the feedback gives a new session.
- On macOS an application bundle always opens as a new instance, so a running player with other evaluations is never reused. On Windows use `open` with `--prepare`. The tool cannot launch the player there. The returned paths drop the `\\?\` prefix when the plain spelling names the same file.

## Connect a game

- **report** runs all cases. Write one [Report](../pkg/experiments/catalog.blood) with a rules version, the shared fixture (include course and input digests), a reference ID and a list of variants. Each variant contains a stable ID, a settings object and an evidence object. Use integers in declared units or decimal strings. Keep wall time and device details out of reproducible evidence. For code variants include a versioned behavior identifier.
- **prepare PLAYER** is optional. Declare player IDs in the target's `players` array. The CLI supplies the requested ID or `auto`. Read one UTF-8 JSON object from stdin, up to 16 MiB. It has `schema: 1`, `engine`, `identity`, `head`, `selected`, `session` and `evaluations` containing checksummed [project records](../pkg/experiments/store.blood) for this edition. Render notes as plain text and keep them hidden during blind comparisons. Return `{"player":"web","path":"artifacts/lab.html","session":"…"}` on stdout, optionally including an `inline` path for an embedded host. Echo the supplied session and choose a declared player. All paths must resolve inside the project. The CLI checks the session, project registration and evaluation IDs again before opening. It rejects stale or mismatched builds. The adapter is trusted to use the supplied data.
- **prove ID** independently exercises the chosen configuration through the product path and returns one Variant. Verify a lab replay in the single-configuration build and read back the actual settings. A cached copy of the report provides no independent check. The small example invokes its game for that ID again.
- **Build** with the variant that `Experiment.production` returns for an opened [Experiment](../pkg/experiments/store.blood) on the build host. Validate the settings against the game's typed schema and current inputs. Emit just that configuration into the shipping target. The engine cannot enforce what an adapter measures or what the game links. Check the binary and its dependency graph. Only the lab needs the comparison UI and full catalog.

IDs use 1–64 lowercase ASCII letters, digits, hyphens or underscores, starting with a letter or digit. `reference` and `production` are reserved variant names. Use 1–4096 variants. Records have a 16 MiB limit. In UTF-8, an author’s name takes at most 128 bytes and a note or decision reason at most 4,096 bytes.

## Preserve work

Commit `experiments/<name>/catalogs/<edition>.json` with the game code and its dependency pins. Freeze derives this file from the adapter. A second freeze of the same edition fails. Aionios reads only the catalog of the edition named in `aionios.json`. When you freeze a new edition, delete the earlier catalog in the same commit. The game revision that froze it keeps it. A rules ID and variant ID must always expand to the same settings, so give changed settings a new ID or version the rules. The reference supplies common inputs even after another variant ships.

A variant fingerprint covers rules, fixture and settings. The catalog digest also covers the variant IDs, reference and evidence. The lock seal separately records the engine revision used at freeze. Updating only the engine keeps variant identity intact. Verification runs on the installed project revision and reports changes by field and variant. To replay or compare with an earlier edition, check out the game revision that froze it with its engine pin.

Every digest is a domain-separated BLAKE3 hash of compact JSON with recursively sorted keys. Fractional JSON numbers are rejected, so measurements shared across hosts use integers in fixed units or decimal strings.

## Save chosen observations

Use `aionios experiments record scoring streak --by Lee --note "The third ring feels rewarding"` to preserve just one observation. When the source is a private notebook, `record scoring --file notebook.json --only flat --only streak --by Lee` saves only the specified variants' notes in one evaluation. Use stable IDs after ending a blind comparison. Repeated or missing selections fail before writing.

A selected review starts with empty preferences and a fresh pair derived from the chosen IDs. A single ID pairs with the comparison reference or the next available alternative. The original bookmarks, pick, slot and blind order stay private. Each selected note is saved in full. For a single sentence out of a longer note, use the direct command. Passing `--file` without `--only` intentionally records the whole notebook.

Review the new file under `experiments/<name>/evaluations/` before committing. Git carries it to other checkouts. Anyone with access to the project or a prepared build can read project reviews.

## Optional notebook transfer

Embed `Catalog.binding()` in the lab. A [Binding](../pkg/experiments/notebook.blood) holds only the catalog identity and the variant IDs, with no settings, evidence or CLI code, so it is small enough to ship with a player. It exports and imports a checksummed UTF-8 JSON file up to 64 KiB. Send the file with the matching player to another machine. This works offline. It carries the pair, active slot, blind shuffle seed, bookmarks, notes and optional pick. Stable IDs remain in the file, so blind mode hides labels during play and offers no secrecy against someone reading the file.

Merge resumes the incoming comparison and keeps saved contenders from both computers. Two different picks conflict. If both notebooks have a note for the same variant, the texts must match, even if one is empty. Let the tester save a copy before explicitly replacing local state. To replace local state, import without merging. An incompatible or corrupted file must leave the live notebook intact.

```sh
aionios experiments record scoring --file notebook.json --by Lee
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

The head is a digest of the active catalog's seal and the newest decision, so a new catalog or any new decision, a rollback included, makes a pending `--expect` stale. Both operations reproduce every variant, require a matching proof for the intended product, recheck the decision head and add a numbered file under `decisions/`. The latest valid entry drives the build. Rollback adds a decision that repeats the choice before the latest one. Promote A, promote B and roll back to get A. Roll back again and you get B. With only one decision, rolling back restores the unselected state. In that state `selected` is null and `effective` is the reference. A decision from an earlier edition stays in history with its checksum and chain verified. It selects nothing in the active edition and blocks a production build until a current candidate is promoted. Rolling back to the unselected state needs the first decision to belong to the active edition. An unresolved configuration has a null `effective`.

Commit the new decision with the game. Concurrent writers cannot replace the same decision file. A conflicting Git merge requires a fresh decision against the accepted head. Publishing uses an atomic hard link on a local filesystem that supports links. Catalogs and decisions are checksummed and decisions are chained. Keep them in version control to detect deletion of the newest entry and preserve authorship. Checksums detect changes. Authenticating the author requires separate controls. Aionios makes no automatic Git commits or network calls.
