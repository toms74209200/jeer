# jeer Development Process

- Status: Accepted
- Created: 2026-11-17
- Related: [jeer Design Doc](design.md) — the product itself

This document describes how we build jeer with agents. What jeer is and how it is designed are covered in the design doc.

---

## 1. Purpose
Building jeer is also an experiment in how far an agent-driven software factory can go. jeer suits this because it has an oracle (Spotless / GJF). When implementation becomes cheap, verification becomes most of the work (one practitioner reports about 70% of daily tokens going to verification [1]).

## 2. Approach
The workflow is not designed up front. It starts minimal, and techniques are added — or removed — in response to the failures we actually observe.

Every technique has a cost: run time, tokens, maintenance, false positives. A technique earns its place only when an observed failure calls for it.

### 2.1 The SDLC as a state machine
The whole development lifecycle is a state machine. Work moves between states through transitions, and checks are the guards on those transitions. A check runs when, and only when, the transition it guards is attempted. Nightly or other calendar-based runs are not used, because they are not transitions of this machine.

```mermaid
stateDiagram-v2
    [*] --> Editing: task created
    Editing --> Editing: edit done / edit checks
    Editing --> TaskDone: task done / task checks
    TaskDone --> PR: PR opened or updated / PR checks
    PR --> Editing: PR checks fail
    PR --> Merged: merge
    Merged --> Milestone: milestone done / milestone checks
    Milestone --> [*]
    Editing --> HarnessRepair: budget exceeded
    HarnessRepair --> Editing: repaired
    HarnessRepair --> Human: not repairable
```

| Transition | Who attempts it | Guarded by | On fail |
|---|---|---|---|
| Edit done | Agent (changed files detected by a hook, §2.3) | Edit checks | Stay in Editing |
| Task done | Agent (claim caught by the Stop hook) | Task checks | Back to Editing |
| PR opened or updated | Agent | PR checks | Back to Editing |
| Milestone done | Human or agent | Milestone checks | New tasks for what failed |
| Escape | Any state, when the retry or workflow-failure budget is exceeded (§2.2) | — | Harness repair, then back to the original state; otherwise a human |

Triggers (§4) do not add a schedule. An observed trigger creates a task, which enters the machine at Editing like any other.

### 2.2 Budgets
Transitions are governed by budgets, in the manner of SRE error budgets. When to retry, escape, stop product work, or fix a check is not decided by ad hoc rules: each kind of cost has a budget, and exceeding it decides the next move.

| Budget | Charged by | When exceeded |
|---|---|---|
| Retry | Each failed attempt at a transition | Escape to harness repair |
| Workflow failure | Failures caused by the harness rather than the work: tool crashes, oracle nondeterminism, flaky tests | Stop product work and repair the harness |
| Time | A check's run time, against its test size's time limit [3] | Reorganize the check (§5) |
| False positive | Exceptions to a check (§4.1) | Fix the check |

Charging the right budget requires telling a task failure (the check found a problem in the work) from a workflow failure (the harness misbehaved). Every tool used as a check reports which one it is by exit code; otherwise the agent rewrites correct code because a tool misbehaved.

Initial values: retry 3 per transition, workflow failure 3 between milestones, false positive 3 open exceptions per check. All are adjusted from observation.

### 2.3 Realization
- **One guard CLI** (`factory`): hooks and CI only call `factory guard <transition>`. It runs the transition's checks, classifies each outcome (pass / task failure / workflow failure), records it, and decides: let through, send back, or escape. The state machine lives in this one place, and local runs and CI decide the same way

| Transition | Mechanism |
|---|---|
| Edit done | PostToolUse hook on every tool. It ignores which tool ran (agents also edit through Bash, Python, sed) and looks at files: what changed since the last passed guard, recorded as a git tree at each pass. If nothing changed, it does nothing |
| Task done | Stop hook. The agent declares the claim explicitly (`factory claim task-done`). A stop without a claim is let through (e.g. the agent is asking a question); the work stays in Editing |
| PR | CI on GitHub Actions |
| Merge | Branch protection with required checks |
| Milestone | A GitHub milestone, plus a manually dispatched workflow for large checks |

- **State** is derived from git and GitHub (a branch per task in its own worktree, the PR, whether it is merged). There is no separate state file to drift
- **Ledger**: SQLite (WAL mode) in the git common directory, shared by all worktrees and not tracked. Each transition attempt is recorded: task, transition, check, outcome, duration. Retry, workflow-failure, and time budgets are counted from it, and it is kept as the evidence for tuning budgets
- **Not in the ledger**: false-positive exceptions are counted from the code itself; the freeze flag is a labeled issue on GitHub, so CI can enforce it too; PR failures come from GitHub's check history

## 3. Minimal workflow (starting point)
The initial guards for each transition (§2.1, §2.3):

| Transition | Checks | On fail |
|---|---|---|
| Edit done | rustfmt, clippy, custom lints (below), small tests near the change | Back to edit |
| Task done | Diff against pinned Spotless on the full corpus (a sample once the full run becomes the slowest part of this gate); regression corpus; idempotency | Back to edit |
| PR | Diff against the full corpus | Back to task |

Custom lints on the code agents write:
- **Single-expression functions**: reject functions whose body is a single expression, such as a name for a condition used in one place, a call one level down to another function, a thin entry point that only hands values to a shared function, or a tiny formatting helper. These appear in 20–40% of named functions regardless of design instructions [2]
- **Results that callers branch on to recover a fact**: reject functions whose result callers inspect (as a condition, a comparison, or a match) to recover something the function had already established. That fact should be returned as a type, so later code can require it and branching stays in one place
- **Restating comments**: reject comments that restate the code or narrate the change

Custom lints are implemented by what each rule needs: ast-grep rules for the syntactic ones (single-expression functions, comments), and a dylint lint for results that callers branch on, since that needs to look at call sites.

Two things are part of the minimal setup from day one:
- **A pinned oracle**: Spotless with the latest GJF release on the latest JDK LTS, run in a fixed container, with outputs cached. Without this, nothing else is reproducible. Re-pinned when GJF releases
- **Budgets** (§2.2): retry, workflow failure, time, and false positive. Without a retry budget, a Stop hook that keeps refusing to let the agent stop can loop forever

## 4. Checks
### 4.1 Rules for every check
- **A check failure always sends the claim back.** No warnings
- **False positives are budgeted.** A false positive passes only through an explicit exception with a written reason (e.g. `#[allow(...)]` with a reason, an entry in the oracle-bug list, an equivalent-mutant mark). Exceptions are counted against that check's budget
- **Exceeding the budget means fixing the check**, not adding more exceptions: narrow the rule, change how it decides, or drop it
- **Adding an exception goes through a human**, since exceptions are also an escape hatch for agents

### 4.2 Catalog
Checks follow test sizes [3]. A check's size decides the earliest transition it can guard: small from edit done, medium from task done, large from PR.

The minimal workflow (§3) is the starting point. The rest are added when their trigger appears.

| Check | Size | Why (failure it prevents) | When | Risk | False positive |
|---|---|---|---|---|---|
| Custom lints (§3) | Small | Single-expression functions, results that discard facts, restating comments (agents write them regardless of instructions) | Every edit | Agents dodge the rule (an extra expression, inlining into one large function) | Flagged code that is right → exception with reason |
| Small tests | Small | Local breakage | Every edit | Flaky tests; tests that assert implementation details | Flaky failure → quarantine, counted against the budget |
| Diff against Spotless | Medium | Output mismatch | Every task, every PR | Once sampled at the task gate, rare constructs are missed until the PR | Mismatch caused by an oracle bug → oracle-bug list |
| Idempotency | Medium | Output that changes on a second run | Every task | Cheap; little risk | GJF itself is non-idempotent on the input → oracle-bug list |
| Normalized token comparison | Medium | A change that alters tokens it shouldn't | Every task, after a semantics bug is found | Normalization drifts from what GJF legitimately changes | Legitimate change not covered → fix the normalization |
| Bytecode comparison | Medium | Formatting that changes program meaning | Every PR, after a semantics bug is found | Heavy; only covers the compilable part of the corpus | Build-environment differences → fix the harness |
| Metamorphic (whitespace perturbation) | Medium | Output depending on input whitespace it shouldn't | Every task, after such a bug is found | Rests on our model of which whitespace GJF respects | The model was wrong → fix the model |
| Fuzzing campaign | Medium | Bugs the corpus never reaches (comments, lexical edge cases) | As a task created on trigger: the corpus stops finding new mismatches | Floods of low-value findings on inputs nobody writes | Input the oracle itself mishandles → excluded as oracle failure |
| GJF coverage (JaCoCo) | Medium | Spec the corpus never exercises | As a task created on trigger: same as above | Chasing defensive or unreachable branches | Unreachable branch → exclusion list |
| Lint against special-casing | Small | Fixes tailored to specific inputs | Every edit, once tailoring is seen | Legitimate literal tables (e.g. keywords) get flagged | Legitimate literal → exception with reason |
| Holdout set | Medium | Overfitting to the dev corpus | Every milestone | Leaks into the dev set as its failures get fixed | — (rotate it instead) |
| Separate verification agent | Large | An implementer passing its own wrong work | Every PR, after self-passed work proved wrong | Non-deterministic; tokens | A rejection with no reproducible failing input or check |
| Mutation testing | Large | Meaningless functions and missed bugs | Every milestone, and after a bug slipped past the gates | Heavy; tests written to kill mutants by asserting implementation details | Equivalent mutant → mark, counted against the budget |
| Shadow mode on real projects | Large | "High match rate" without being switchable | Before claiming drop-in compatibility | Needs cooperating projects | Diff caused by a mismatched oracle profile → fix the profile |
| Oracle determinism | Medium | Unreproducible expected outputs | As a task created on trigger: oracle output differs between runs | Cheap; little risk | — |

### 4.3 Workflow mechanisms
Not checks, but added the same way, when their trigger appears:
- **Mismatch minimization and clustering**: when there are too many mismatches to decide what to fix first
- **WIP limits / backpressure**: when parallel agents start queueing on CI or review
- **Performance loop (§6)**: when a task touches a hot path, or a performance requirement is not met
- **OTel instrumentation of tests** (phase timing per test): when a gate exceeds its latency budget, or flakiness is suspected

## 5. Adding and reorganizing techniques
- **Add** a technique when its trigger is observed, starting with the cheapest one that addresses the trigger
- **Record each check's cost**: execution time, and failure cost (false positives, flaky failures). Decisions about checks are made on cost
- **When execution time exceeds the size's limit or slows a gate, reorganize**: split the check, move it to the right size and gate, or cut redundant cases
- **When failure cost exceeds the budget, fix the check** (§4.1)
- **A check is not removed for catching nothing.** Catching nothing does not show that a check is ineffective
- **Changes to the workflow itself go through a human.** Agents propose; they don't change the checks that judge their own work

## 6. Performance loop
Once adopted (§4.3), the loop is: measure → hypothesize → change → re-measure.

- **Locate with OTel**: the product's instrumentation (design doc §10), summarized into agent-readable tables by `jeer-perf explain`, points to the phase and inputs to work on
- **Judge with benchmarks**:
  - Never a number in isolation: always compare against the merge-base, built and run on the same machine
  - Keep the measured work from being optimized away (`std::hint::black_box`)
  - Pass/fail on deterministic metrics (instruction counts, bytes allocated); wall-clock time is compared as distributions over multiple runs
- A performance change that lowers the match rate or breaks semantics is rejected
- Benchmark scenarios follow the performance requirements in the design doc (§5). Outlier inputs found with OTel are added to the benchmark corpus

## 7. References
- [1] Lauren Tan, "All Code Is Slop (Except Mine)", AI Engineer CODE 2026. https://ai.engineer/code/2026/talks/lauren-tan
- [2] toms74209200, 実験レポート「APoSD 指示は設計を変えるか」の要点. https://gist.github.com/toms74209200/3eb817af4656d1cf72370dfef55eee37
- [3] Google Testing Blog, "Test Sizes", 2010. https://testing.googleblog.com/2010/12/test-sizes.html

## 8. Conventions
The workflow above runs on [shampoo](https://github.com/toms74209200/shampoo): `.shampoo/` holds the rules, checks and policies, hooks in `.claude/settings.json` call `shampoo guard` and `shampoo policies`, and `shampoo next` drives tasks from `tasks/` to merged PRs. shampoo is the `factory` of §2.3. This section records the conventions its checks enforce, so they live in the repository and in executable checks rather than in agent memory.

### 8.1 Checks
Every check is a script under `scripts/`; shampoo calls it through `scripts/brief.sh`, which keeps the first 30 lines of its output so a failing check does not flood the agent's context, while CI calls it directly and keeps the full log. Each is called directly (not through `make`, which exits 2 on any recipe failure). Each exits 0 on pass, 1 on a task failure (the work is wrong) and anything else on a workflow failure (the check misbehaved). Tools are pinned in the scripts that run them: the Rust toolchain in `rust-toolchain.toml`, ast-grep in `scripts/ast-grep.sh`, cargo-llvm-cov in `scripts/cargo-llvm-cov.sh`, Gradle, Spotless and GJF in `oracle/`. Local runs and CI judge the same way.

| Script | Size | Checks |
|---|---|---|
| `scripts/check-compiles.sh` | Small | The crate and its tests compile (`cargo check --all-targets`), errors in short form. Run through `brief.sh` (which sets `BRIEF=1`, as shampoo runs every check), `lint.sh` and `check-branching-results.sh` fail on a broken build with one line pointing here instead of repeating the compiler errors; called directly, as CI calls them, they print the errors themselves. `test-small.sh` is not gated, since its judges read its output |
| `scripts/lint.sh` | Small | rustfmt and clippy with the lints of `Cargo.toml`, warnings denied; writes `#[expect]` exceptions to `out/exceptions/lint.txt` |
| `scripts/check-sg.sh <rule>` | Small | The ast-grep rules of §3 in `sg/rules/`: comments, single-expression functions, test names, test helpers, exceptions |
| `scripts/check-branching-results.sh` | Small | The dylint lint of §3 in `tools/branching-results/` (pinned nightly and dylint in `scripts/dylint.sh`): results callers branch on |
| `scripts/check-dependencies.sh` | Small | Every crate is in `scripts/allowed-crates.txt` |
| `scripts/check-mut.sh` | Small | No production function holds more than two mutable bindings (ast-grep rules in `sg/count/`); the functions over it are listed in `scripts/mut-baseline.txt` with counts that only go down (a lower count fails until its entry is lowered) |
| `scripts/check-diff-coverage.sh [--lcov <file>]` | Small | Every line of production code the diff against the merge-base adds runs in a small test (`out/small.lcov`, written by a `test-small.sh` run the check starts, or the given file a run on the same tree already wrote), outside `#[cfg(test)]` and the side-effect modules; `scripts/test-check-diff-coverage.sh`, a small check, checks on a scratch repository its usage error, a missing coverage file, and both inputs |
| `scripts/check-one-context.sh` | Small | The diff's production code changes at most one `src/<context>` root (docs/design.md §7.1), src/main.rs excepted |
| `scripts/check-skip-markers.sh` | Medium | A skip marker the diff adds sits on a fixture jeer does not pass yet |
| `scripts/token-usage.sh [branch]` | Small | Observation only, run on the author's machine, where the session transcripts are: sums the branch's token usage from them (main and subagents, deduplicated by message) into `out/token-usage/<branch>.json` and prints it, with a `<!-- token-usage {...} -->` line for the PR body; touches no GitHub state; passes without transcripts (CI) |
| `scripts/token-usage-chart.py <issue body> <prs.json> [pr]` | Small | Observation only: draws one self-contained HTML page from the records of the `token-usage-records` issue, with each branch's PR from `gh` JSON output (number, title, headRefName): each PR's tokens stacked by kind on a log scale, the same without cache reads, and a table, with the given PR highlighted; the charts scroll sideways and open on the given PR, or on the latest one. A PR after the first recorded one without a record is listed as not charted, and reported on stderr when it is the given PR |
| `scripts/test-small.sh` | Small | Unit tests in `src/`, with coverage to `out/small.lcov`; `scripts/judge-small-test-coverage.sh` requires 95% outside `scripts/side-effect-modules.txt`; `scripts/coverage-summary.sh` reports per module; `scripts/judge-coverage.sh` charges the coverage budget when the share of pure code drops more than one standard deviation below the base (`scripts/coverage-baseline.txt`, updated by CI) |
| `scripts/judge-side-effects.sh out/traces` | Small | Small tests run under strace (`scripts/trace-exec.sh` as the cargo runner); no network, files outside a temp dir and `target/`, or other processes. `scripts/test-judge-side-effects.sh` checks the judge on labelled traces |
| `scripts/check-commit.sh --rev <commit>` | Small | §8.2 |
| `scripts/check-fixture-commit.sh --rev <commit>` or `--staged` | Small | §8.4, on one commit (`--rev`) or on what is staged (`--staged`), with the same messages; `scripts/test-check-fixture-commit.sh`, a small check, checks both modes on a scratch repository, and `scripts/test-pre-commit.sh`, another, checks there that `.githooks/pre-commit` refuses a staged fixture beside `src/`, given to `git commit` with or without paths, with the §8.4 message, that it runs the small checks on what is staged, whatever is left unstaged, and that it accepts a staged covered line of `src/` and refuses an uncovered one with the diff-coverage message, judging the coverage the small checks wrote even when they fail, and gives that message only when a staged line is uncovered |
| `scripts/check-merge-commits.sh [<base> <head>]` | Small | The branch's commits after its merge-base with master (or after `<base>`) hold no merge commit (§8.2, §8.5); `scripts/test-check-merge-commits.sh`, a small check, checks it on a scratch repository |
| `scripts/test-fixtures.sh` | Medium | Every fixture without a skip marker passes, idempotently |
| `scripts/test-io.sh` | Medium | The binary on real pipes: stdin to stdout, a rejection to stderr, and a failing stdout write (exit 3) |
| `scripts/check-fixtures-oracle.sh` | Medium | Every expected output is the oracle's |
| `scripts/corpus-diff.sh [dev\|holdout]` | Medium | Match against the oracle on a pinned corpus; fails on files that matched at the merge-base and no longer do |

The only exception to a lint is `#[expect(<lint>, reason = "<reason>")]`; lint levels are set in `Cargo.toml`, never in code.

### 8.2 Commits
A task (a PR) is made of minimal commits: one commit, one subject, and everything staged is needed either for the subject to be true or for the checks to pass. A commit that changes a policy or a rule (`.shampoo/policies/`, `.shampoo/rules/`) records, in a body paragraph starting with "Walk", one line per step the change asks for: who does it, where, and how a review sees it; `scripts/check-commit.sh --rev` checks the paragraph is there, in CI and at the PR transition (the commit-msg hook cannot list the files of an amended commit, so it leaves this to them). Every commit passes the checks on its own (`.githooks/pre-commit` applies what is staged to a clean worktree, refuses it at once when it breaks the fixture rule of §8.4, then runs the small checks there and `scripts/check-diff-coverage.sh --lcov out/small.lcov` on the coverage they wrote, against the merge-base with master); fixtures never share a commit with the implementation they judge (§8.4).

```
:<gitmoji>: <Verb> <what>

<optional body: why, not what, with the evidence a review needs>

<optional trailers>
```

- The subject is at most 72 characters and does not end with a period
- The subject describes one change: outside `code spans` it contains no `and`, `,` or `&`
- The message has no directive that skips CI (`[skip ci]`, `[ci skip]`, `[no ci]`, `[skip actions]`, `[actions skip]`, `skip-checks: true`)
- A body, if any, is separated from the subject by a blank line, and explains why; the evidence a review needs belongs there too, such as the GJF bug a change reproduces or the mapping of a ported list (§8.7)
- Emoji are written as `:code:`. Merge commits are written by GitHub from the PR title and are not checked

### 8.3 Emoji and verbs
`scripts/check-commit.sh` holds the authoritative lists, taken from shampoo's development guide.

| Emoji | Use for |
|---|---|
| `:sparkles:` | New feature |
| `:bug:` | Bug fix |
| `:recycle:` | Refactoring |
| `:art:` | Code structure or format |
| `:white_check_mark:` | Tests and fixtures |
| `:memo:` | Documentation |
| `:hammer:` | Development scripts and tooling (scripts, oracle, corpus, hooks) |
| `:construction_worker:` | CI |
| `:rotating_light:` | Linter config or lint fixes |
| `:see_no_evil:` | `.gitignore` |
| `:wrench:` | Configuration |
| `:heavy_plus_sign:` / `:heavy_minus_sign:` / `:arrow_up:` | Add / remove / upgrade a dependency |
| `:fire:` | Remove code or files |
| `:truck:` | Move or rename |
| `:zap:` | Performance |
| `:pencil2:` | Typo |
| `:rewind:` | Revert |

Verbs, in the imperative: Add, Change, Update, Bump, Fix, Remove, Rename, Move, Refactor, Clean, Replace, Apply, Revert.

### 8.4 The oracle, fixtures and corpora
- **The spec** is the pinned oracle: jeer reproduces its output byte for byte, bugs included, and rejects what it rejects, at its line with its message. The spec is Spotless and the options of its steps, an option the pinned oracle profile leaves off among them. Every branch of reference code jeer reproduces behaves as the reference's for every input reaching it, or jeer never reaches it. The fixtures, the corpus and the checks decide this, not a review
- **The oracle** is `oracle/`: Spotless 8.12.0 with google-java-format 2.0.0 through the Gradle wrapper, on JDK 25. `scripts/oracle.sh <profile> <in> <out>` writes the formatted file, or `<file>.error` when the oracle rejects it, caching results by content and oracle configuration under `out/oracle-cache/`. A profile names a Spotless step setup in `oracle/build.gradle.kts`
- **Fixtures** are the spec CI runs, independent of any corpus: `tests/fixtures/<profile>/<name>/input.java` is Java of our own, and `expected.java` or `expected.error` is generated by `scripts/generate-fixture.sh`, never written by hand. jeer is run as `jeer --stdin --profile <profile>` on them
- **Fixtures change in commits of their own.** A commit that changes fixtures changes no production code. A new fixture carries a `skip` marker so that it can land before its implementation; the implementation deletes the markers it makes pass, in the same commit as the code. A marker is never added to an existing fixture. `scripts/check-fixture-commit.sh` judges this three times: the author's `git commit` runs `--staged` in `.githooks/pre-commit`, before the small checks, and is refused with the rule's message; shampoo's PR transition runs `--rev` on each commit, seen in the ledger's fixture-commit outcome; CI runs `--rev` on each commit of the PR, seen as a failed job on it. The hook sees only what an amend adds over the commit it amends, so the last two judge the whole commit
- **Corpora** are pinned in `corpus/sources.tsv` and fetched locally into `out/` by `scripts/fetch-corpus.sh`; they are never committed and CI does not use them. `dev` corpora are worked against; `holdout` corpora are only measured at the milestone (§4.2); `reference` sources are read, never measured
- **The reference sources** a port and its review read are pinned there too: GJF at the `google-java-format` row's commit, read from `out/corpus/dev/google-java-format/`, and javac's parser at the `javac-parser` row, jdk25u's `jdk-25.0.5.1+2`, a JDK 25 build (the spec is the messages of JDK 25's javac, which the oracle runs on any build of; the source is where a port and its review read its logic, not a build the oracle must match, and where it and the oracle's output disagree, the oracle's output decides), read from `out/corpus/reference/javac-parser/`. A ported branch's reference lines are those of these files
- **JDK library behavior** that GJF or javac only calls, such as `Float.toString` and `Double.toString` in javac's Pretty, is not ported line by line: jeer implements its javadoc specification, backed by oracle fixtures and by a differential run against the oracle's JDK whose size and result the commit body records (task 168b4e2b, issue #418). GJF's and javac's own logic is always ported

### 8.5 Branches, merging and CI
- One task per branch and PR, branched from `master` with `git switch -c`, made of ordinary commits: a merge commit in the branch fails `scripts/check-merge-commits.sh`, at the task transition and in CI. Nothing is pushed to `master`
- Review findings are fixed whole: a fix covers every case of the class a finding names, found in the diff by the fixer, not only the listed ones, before the next review. The reviewer's procedure is `reviewer` in `.shampoo/settings.toml`
- The `master` ruleset requires a PR and merge commits, and forbids force pushes and deletion. No check is required: shampoo merges a PR once the workflows its changed paths call for have passed
- A PR is waited on with `shampoo next` alone, which judges its checks: it ignores runs that wait for approval, such as those of the coverage baseline commit CI pushes to the branch, and merges once the branch's own commits pass. That push can still leave a workflow with no finished run on the branch's own commits (its run there is cancelled in the same concurrency group), and `shampoo next` then stops once the checks have waited past shampoo's `max-wait-minutes` (60 by default; `.shampoo/settings.toml` does not change it). The fix is to force-push the branch back to its last own commit, which drops the baseline commit and runs the workflows again (CI pushes the baseline again); a stalled wait is a workflow failure to fix, never a question for the human (task 168b4-gjf-typed-array-access asked in issue #379 instead)
- Workflows follow shampoo's layout: `on-pullrequest-*.yml` decide when to run from the changed paths, `job-*.yml` hold the steps. A run may apply the formatter and push the result; it then checks what it pushed in the same run. Nothing skips CI. The oracle's Gradle dependencies come from a cache made on master: `on-push-gradle.yml` runs on every push to master and saves it under a key dated by the UTC day, skipping when that day's key exists, so Maven Central (which answers heavy shared runners with 429) is reached at most once a day; the pull request job only restores the newest cache of the same Gradle files
- `on-pullrequest-token-usage.yml` runs on every PR event, body edits and merging included: it first records the PR's token usage (`job-token-usage-record.yml`: the `<!-- token-usage {...} -->` line of its body, with its src lines from the PR's files, replacing the branch's line of the JSONL block of the `token-usage-records` issue, with tokens per changed line of `src`; done in the job's own steps with jq and awk, and the only job that writes the issue), then charts the records of the `token-usage-records` issue for the merged PRs and this one (`scripts/token-usage-chart.py`), uploads the page unzipped (`archive: false`, viewable in the browser) and links it from one PR comment it keeps updated and from the job summary, with a line when this PR is not charted. Its jobs continue on error, and it has no concurrency group, so no run of it is cancelled: a chart that cannot be drawn never holds a merge, and the failed run says why

### 8.6 Records of the HOOTL run
For the experiment of §1, the evidence is kept where it survives the container: shampoo's ledger and statistics under `.git/`, GitHub's PRs, issues and workflow runs, and the agents' session transcripts copied to `.hootl/` (untracked). Match rates are recomputed from git history, since the oracle and the corpora are pinned.

### 8.7 Tasks, pull requests and ports

These are the workflow: how a task is cut, carried through a pull request and its review, and how a port records what it ported. The policies in `.shampoo/policies/` say how the code must be; a review checks the diff against them and the commits and task files against this section, and reports a breach of this section as a finding that cites it.

**Tasks.** Tasks are the files in tasks/, taken in the order of their names. A task that turns out too large for one reviewable PR is split: do the first part, and in the same PR add task files for the rest, named so they sort right after it, or after a later task their Done-when needs (below), each with its own "Done when". A finding outside the task, such as a mismatch class for later, becomes a task file in the PR, not a change.
- A task changes one bounded context (one module root, `src/<context>.rs` and `src/<context>/`) plus the fixtures and tests that judge it; a change that needs another context's internals is a task of its own. The context is the one jeer changes to match the oracle, not the stage that prints the message (a javac message the lexer gives is the lexer's; GJF's reparse of its own output, and an error GJF reports of its own, such as its token check's `expected token: '<x>'; generated <y> instead`, which javac never prints, with the position it reports it at, are `gjf`'s; a javac error's position is the parser's; only placing an offset at a line and column, and `LINE_UNDEFINED`, are `pipeline`'s; a formatting mismatch is the context of the Spotless step that formats it, `gjf` for google-java-format and `steps` for the others), and it is decided before any code: whoever writes a task file names, on its `Bounded context:` line, the context every case and every Done-when item needs, and cuts a file whose cases need two into one file per context; a review's `task` finding names the context of its cases, one finding per context
- The cut is checked again with the oracle's messages in hand: the fixtures task in its first `:memo:` commit, and an implementation whose fixtures already exist before its first code commit, each move a case or Done-when item of another context into a task file of that context (named by the next rule) in a `:memo:` commit; the moved cases' fixtures stay, skipped, and the new file's Done-when names them; the review of that PR judges every case and Done-when item against the `Bounded context:` line
- A change to a context's API that other contexts call is staged so that each PR stays in one context and adds no dead code: the context first adds the new form beside the old one in a way its own code or a trait impl reads (as `From<&Unit> for Node` did for `Unit`'s field, tasks 168 and 167h-167j), each caller moves to it in a task of its own context, and the old form goes in a last task of the owning context. A task whose code reads types another context does not expose yet is preceded by a task of that context that exposes exactly those types (`pub(crate)` with their fields, listed in docs/design.md §7.1, as task 167k did before 168a); neither is a question for the human. Whoever cuts a task that changes a type another context reads lists in its file the sites of that context the change breaks, from `cargo check` on a scratch copy of the type change, before any task is taken; when there are any, a task of that context that makes them compile with the new form (no behavior change) sorts before it (tasks 168b4e1z and 168b4e2a, whose first cut stopped twice on gjf's exhaustive patterns)
- Whoever cuts a staged change checks each stage on a scratch copy before any stage is taken: the copy is cut stage by stage and each stage passes `cargo check` and `scripts/lint.sh` on its own. In particular the old form must still have a reader in the owning context once every caller has moved to the new one; if it has none, the stage that moves the last caller leaves the old form dead and the removal cannot follow it as a task of its own. A cut that fails this check is not staged: it is recorded as an open question, naming the stage that fails and the check, before any of its stages is taken (task 168b4g, whose stages 168b4g3 and 168b4g4 were cut without it, issue #442)
- A change to a type or a function signature that other functions name, in the same file or in others (a field's type, an enum's variants, a visit's parameters), is made in one edit that compiles, a script over every site, not site by site: each build broken in between charges the compiles, lint and branching-results budgets at edit (tasks 167f and 167m, and 168b4-gjf-typed-method-calls, which reshaped the dot chain's types in `src/gjf/visitor/` edit by edit and entered harness repair). The sites are listed before the first edit, by searching for the type's constructors, patterns and readers, or from `cargo check` on a scratch copy of the type change; then the type and every site change in the one script, and the build is checked once after it
- A task file added in a PR is named so it sorts after every task that provides what its Done-when needs: another context's API, a construct of its own context, or a rejection position, such as `pipeline`'s `LINE_UNDEFINED`, which comes with the task that adds it. Check the tasks sorted before the name against the Done-when before choosing it
- A task's PR stays small enough to review in one pass, a few hundred changed lines of src; when it grows past that, the rest becomes task files
- A review reads the change with `git diff` and `git show` on the commits it names, in a worktree of its own when it needs to build one, and never switches the branch of the checkout it was started in: the work's branch stays checked out, as `shampoo review` records the findings against it (task 167n)
- A review checks the diff against the policies and the commits and task files against this section; whether the task is done, and any mismatch with the spec, is decided by the checks, fixtures and corpus, and a mismatch outside the task becomes a task file
- A fixtures task uses only constructs of tasks sorted at or before the implementation it specifies. When an implementation task finds a fixture that needs a later task's construct, it stops and does a fixtures task first, from master on a branch named after its file (`<number>-fixtures-<subject>`, sorted right before the implementation): its first commit adds the task file with its Done-when (`:memo:`), which the review judges; the PR names the blocked fixture, still skipped, in the later task's Done-when and adds a replacement of the implementation's own constructs; its last commit deletes the task file as done. The implementation resumes on its branch, rebased, once that PR is merged
- Adding fixtures is a task of its own (a spec change), merged before the implementation that passes them, with the skip markers of §8.4

- An option the pinned oracle profile leaves off is a task (an oracle profile, its fixtures, the port), never a question for the human
- Adding a crate goes through `shampoo ask` with the reason, and into scripts/allowed-crates.txt; porting the part of a library the reference uses is part of the task, not a choice to ask about, and a crate is asked for only when that port would be unreasonable (the dependencies policy)

**Pull requests.** A pull request is one task, on its own branch, made of minimal commits (§8.2).
- A task's branch is named after its task file (branching: §8.5)
- Every commit passes the checks on its own; one subject per commit, with the format of §8.2
- Each commit that adds code paths (a branch, a match arm, a visit method) lists them in its body, each with the committed test or un-skipped fixture that guards it, so the review checks the lists against the diff once (the tests policy asks for the guard itself). The small test that runs a new code path is in the commit that adds it, as `scripts/check-diff-coverage.sh` requires of every production line the diff adds; a test left for a later commit fails it (task 168b4b-gjf-array-creation-row-length)
- A commit that reproduces a GJF bug says so in its message
- The PR title follows the commit format; its body says what the task was, what was decided, the corpus match rate before and after (`scripts/corpus-diff.sh dev`) and the tokens the task spent (`scripts/token-usage.sh`: total and output, with the `<!-- token-usage {...} -->` line it prints, from which CI records the tokens per changed line of src)
- The pull request is done when its checks pass, and shampoo merges it (merging and CI: §8.5)

**Ports.**
- A port of a list in the reference (GJF's `sync` calls, its visit methods, its cleanup passes) maps every entry in the message of the commit that adds the port: the reference site, and the jeer site or why jeer never reaches it, so the review checks the mapping once. An op the port adds to the builder is mapped on both sides: where the visitor emits it and where LayoutBuilder.buildTree places it in the Doc tree.
- A port of a function of the reference (javac's analyzeParens, analyzePattern), one entry of a list above included, keeps each of its conditions with the set of values the reference gives it (`parenDepth != 0` is not `parenDepth > 0`: a negative depth takes the first), and the message of the commit that adds the port maps each case or condition of the reference to the jeer arm or guard that takes it, so the review checks the mapping once.
