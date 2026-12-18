# Flaky tests

A flaky test passes on one run and fails on another with the same code. [Rule 10](../AGENTS.md) makes every flaky test a defect, fixed at its cause in the change that finds it. A retry, a rerun, a longer wait, a sleep, an ignore or an unconditional skip hides the failure and leaves the cause in place, so none of them counts as a fix.

## How flakes are caught

- **C5** rejects the ways to hide a flake in the tree. These are a `retries` or `retry` property in a JS test file or test-runner config, the `--retries`, `--test-retries` and `--rerun` flags in shell, workflow `run` blocks and `package.json` scripts, `retries` in a `nextest.toml`, `continue-on-error` in a workflow, and skip and focus calls such as `test.skip(` and `it.only(`. Literal options such as `{skip: true}` or `{skip: 'slow'}` are rejected too. A skip that depends on a probe, such as `{skip: reason}` with `reason` set when a platform capability is absent, is a rule 3 fallback and stays legal.
- **The rerun guard.** The first step of each job in [checks](../.github/workflows/checks.yml) fails when `GITHUB_RUN_ATTEMPT` is not 1. A red check turns green only through a new commit, and that commit has to fix the cause.
- **The nightly repeat.** [repeat](../.github/workflows/repeat.yml) runs every day at 05:17 UTC on `main`. It runs the Linux and macOS test commands ten times each, with `--no-fail-fast` and no retries. It is not a required check. When a test fails, the job's last step opens an issue labelled `flaky` titled `Flaky test: <name>`, or comments on the open issue with that title. The issue names the test, the runner, the failed attempts and the run. A run takes about 20 runner minutes, and the repository is public, so the minutes are free.

## Acting on a flaky issue

1. **Reproduce it.** Run the named test in a loop on the issue's runner until it fails, and count the attempts:

   ```sh
   for i in $(seq 100); do cargo test --locked -p <crate> --test <file> -- --exact <name> || break; done
   ```

   If it never fails alone, run its whole test binary in the loop, or add `-- --test-threads=1` to separate an ordering cause from a timing cause. `gh workflow run repeat.yml --ref <branch>` runs the nightly on a branch. Do not change the code until it fails on demand.
2. **Find the cause.** Ask what differs between a passing run and a failing one. Common causes are wall-clock time, an unseeded random stream, thread scheduling, test order, state or files shared between tests, map iteration order, a deadline on a GPU, window or process event, and float paths that differ by target ([rule 8](../AGENTS.md)). The fix removes the nondeterminism. Pass the clock or seed in, wait for the event itself rather than a deadline, give each test its own state, or sort what is compared.
3. **Fix it with a test that fails on the old code.** Make the cause controllable, for example by passing the clock value or seed that failed, so the new test fails on every run of the old code and passes on every run of the fix. Show both runs in the PR.
4. **Close the issue from the fixing PR.** Put `Fixes #<number>` in the PR body, so merging the fix closes the issue. If the test fails again in a later nightly, the repeat opens a new issue.
