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
| Task done | Agent (caught by the Stop hook) | Task checks | Back to Editing |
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
| Time | A check's run time, against its test size's time limit [2] | Reorganize the check (§5) |
| False positive | Exceptions to a check (§4.1) | Fix the check |

Charging the right budget requires telling a task failure (the check found a problem in the work) from a workflow failure (the harness misbehaved). Every tool used as a check reports which one it is by exit code; otherwise the agent rewrites correct code because a tool misbehaved.

### 2.3 Realization
- **One guard CLI** (`factory`): hooks and CI only call `factory guard <transition>`. It runs the transition's checks, classifies each outcome (pass / task failure / workflow failure), records it, and decides: let through, send back, or escape. The state machine lives in this one place, and local runs and CI decide the same way

| Transition | Mechanism |
|---|---|
| Edit done | PostToolUse hook on every tool. It ignores which tool ran (agents also edit through Bash, Python, sed) and looks at files: what changed since the last passed guard, recorded as a git tree at each pass. If nothing changed, it does nothing |
| Task done | Stop hook |
| PR | CI on GitHub Actions |

- **State** is derived from git and GitHub (a branch per task in its own worktree, the PR, whether it is merged). There is no separate state file to drift

## 3. Minimal workflow (starting point)
The initial guards for each transition (§2.1, §2.3):

| Transition | Checks | On fail |
|---|---|---|
| Edit done | rustfmt, clippy, custom lints, small tests near the change | Back to edit |
| Task done | Diff against pinned Spotless on the full corpus (a sample once the full run becomes the slowest part of this gate); regression corpus; idempotency | Back to edit |

Two things are part of the minimal setup from day one:
- **A pinned oracle**: Spotless with the latest GJF release on the latest JDK LTS. Without this, nothing else is reproducible. Re-pinned when GJF releases
- **Budgets** (§2.2): retry, workflow failure, time, and false positive. Without a retry budget, a Stop hook that keeps refusing to let the agent stop can loop forever

## 4. Checks
### 4.1 Rules for every check
- **A check failure always sends the claim back.** No warnings
- **False positives are budgeted.** A false positive passes only through an explicit exception with a written reason (e.g. an entry in the oracle-bug list, an equivalent-mutant mark). Exceptions are counted against that check's budget
- **Exceeding the budget means fixing the check**, not adding more exceptions: narrow the rule, change how it decides, or drop it
- **Adding an exception goes through a human**, since exceptions are also an escape hatch for agents

### 4.2 Catalog
Checks follow test sizes [2]. A check's size decides the earliest transition it can guard: small from edit done, medium from task done, large from PR.

The minimal workflow (§3) is the starting point. The rest are added when their trigger appears.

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
- [2] Google Testing Blog, "Test Sizes", 2010. https://testing.googleblog.com/2010/12/test-sizes.html
