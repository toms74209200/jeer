# Charge a broken build to the compiles rule alone

Bounded context: `scripts` (`scripts/`, `tools/`, `.shampoo/checks/`), with the rules' text in `.shampoo/rules/` and `docs/development.md` §8.1 that describe them.

When the code does not compile, `scripts/lint.sh` and `scripts/check-branching-results.sh` (run through `scripts/brief.sh`) exit 1 with one line pointing at `scripts/check-compiles.sh`. `scripts/test-small.sh` exits 1 on the build error too. So one edit that leaves the build broken is charged to four rules: compiles, lint, branching-results and small-tests. Each charge spends that rule's budget. A multi-step refactor passes through broken builds by nature, and the four budgets then burn together. That is how shampoo's review-workflow found nine tasks that repaired the harness (165, 165a, 165aa, 165c, 165ca, 166a, 166c, 166d and 167a).
- Their ledger counts show the echo: 167c has compiles 7, branching-results 7, small-tests 7 and lint 6; 166d has compiles 12, branching-results 12, small-tests 14 and lint 14.
- The repairs were budget breaches (lint at edit, 10 in 20 runs), not distinct lint, branching or test failures.

## Done when
- With a broken build, `scripts/lint.sh`, `scripts/check-branching-results.sh` and `scripts/test-small.sh` print one line pointing at `scripts/check-compiles.sh` and exit 0. Their rules' judges charge exit 1 as a task failure and any other non-zero exit as a workflow failure, so exit 0 is the only one they leave uncharged. Only the compiles rule is charged, and the transition is still refused because compiles fails.
- The checks that read small-tests' output defer the same way on a broken build, instead of exiting 2 (a workflow failure) on a missing file. These are `scripts/judge-small-test-coverage.sh` (`out/small.lcov`), `scripts/judge-side-effects.sh` (`out/traces`) and `scripts/check-diff-coverage.sh`, which runs `scripts/test-small.sh` itself.
- §8.1 says why `scripts/test-small.sh` is not gated on its own: these rules read its output. The new behavior is described there, and in the compiles rule's text, instead of "fail on a broken build".
- A script test covers each check above on a broken build and on a building one.
