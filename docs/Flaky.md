# Flaky tests

A flaky test passes on one run and fails on another with the same code. [Rule 10](../AGENTS.md) makes every flaky test a defect, fixed at its cause in the change that finds it. A retry, a rerun, a longer wait, a sleep, an ignore or a skip hides the failure and leaves the cause in place, so none of them counts as a fix.

## How flakes are caught

- **C5** rejects the ways to hide a flake in the tree. These are `@skip` on a test, a `retries` or `retry` argument or call in a test file, the `--retries` and `--test-retries` flags and every flag that starts with `--rerun` in a workflow `run` value (block, quoted, plain and multi-line), the `--failed`, `--last` and `--skip-tag` flags of a `blood` command there, and a `continue-on-error` key in a workflow. A test file is any `*_tests.blood` file and any file under a `tests` folder. A reason does not make a skip legal: a capability a host lacks gets a layer that stands in for it. A name or a text that only mentions a retry stays legal.
- **The rerun guard.** The first step of each job in [checks](../.github/workflows/checks.yml) and [repeat](../.github/workflows/repeat.yml) fails when `GITHUB_RUN_ATTEMPT` is not 1. A red check turns green only through a new commit, and that commit has to fix the cause.
- **The nightly repeat.** [repeat](../.github/workflows/repeat.yml) runs every day at 05:17 UTC on `main`. It runs the Linux and macOS test commands ten times each, with `--no-fail-fast` and no retries. It is not a required check. Each failed command records every target cargo names as failed and every test libtest names in it, with the runner and the attempt. One `report` job then files them, so the two runners never race. It opens one issue labelled `flaky` per failure, or comments on the open issue with the same title:
  - `Flaky test: <test> in <target>` for a named test, where `<target>` is what cargo prints after `to rerun pass`;
  - `Flaky test target: <target>` for a target that failed without naming a test, such as a crashed test binary;
  - `Flaky command: <command>` for a command that failed without naming a target, and `Flaky command: <command> (did not finish)` for one that was running when the step stopped.

  The issue lists the failed attempts per runner and command, and links the run. A green run takes about 7 runner minutes, and about 10 with a cold cache. The repository is public, so the minutes are free.

## Acting on a flaky issue

1. **Reproduce it.** Run the issue's target and test in a loop on the issue's runner until it fails, and count the attempts:

   ```sh
   export BLOOD_NO_VERDICT_CACHE=1
   for i in $(seq 100); do blood test <package> -k '<test>' --exact || break; done
   ```

   Blood remembers the verdict of a test that touches nothing outside itself, so the variable is what makes each round run. The tests of `pkg/fatal` and `pkg/mac` also need the [helper programs](Fatal.md#helper-programs), so run `blood run aion.helper.main` first. For a `Flaky test target` issue, drop `-k '<test>' --exact`; for a `Flaky command` issue, loop the command. If it never fails alone, run its whole package in the loop. A test that takes `(seed: u64)` runs over a hundred seeds with `--seeds 0:100`, and a failure prints the seed that `--seed` replays. `gh workflow run repeat.yml --ref <branch>` runs the nightly on a branch. Do not change the code until it fails on demand.
2. **Find the cause.** Ask what differs between a passing run and a failing one. Common causes are wall-clock time, an unseeded random stream, thread scheduling, test order, state or files shared between tests, map iteration order, a deadline on a GPU, window or process event, and float paths that differ by target ([rule 8](../AGENTS.md)). The fix removes the nondeterminism. Pass the clock or seed in, wait for the event itself rather than a deadline, give each test its own state, or sort what is compared.
3. **Fix it with a test that fails on the old code.** Make the cause controllable, for example by passing the clock value or seed that failed, so the new test fails on every run of the old code and passes on every run of the fix. Show both runs in the PR.
4. **Close the issue from the fixing PR.** Put `Fixes #<number>` in the PR body, so merging the fix closes the issue. If the test fails again in a later nightly, the repeat opens a new issue.
