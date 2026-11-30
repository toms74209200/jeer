# Run the src-lines test in CI's small-test job

Bounded context: `.github/workflows/` (no `src` change); a workflow-file change, which the human pushes.

Task 155cqa added `scripts/test-src-lines.sh`, a small check run by `scripts/check-small.sh` and the src-lines-check rule, but `.github/workflows/job-test-small.yml` runs `scripts/test-check-merge-commits.sh` and not it, so CI does not judge it the way local runs do (§8.1). Found in the review of task 155cqa.

## Done when
- `.github/workflows/job-test-small.yml` has a step running `scripts/test-src-lines.sh`, beside the merge-commits test's step
