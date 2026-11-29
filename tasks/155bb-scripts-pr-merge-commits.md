# Fail a PR whose branch holds a merge commit

Bounded context: `scripts` (a new branch check in `scripts/`, its rule and check in `.shampoo/`, and its CI job).

docs/development.md §8.5 branches a task from `master`, and §8.2 makes it minimal commits, leaving merge commits to GitHub. Nothing checks that. The commit checks judge one commit at a time: CI picks the commits with `git rev-list --reverse --no-merges "$BASE..$HEAD"` (`.github/workflows/job-commit-message.yml` and `job-fixture-commit.yml`, line 32), so it never looks at a merge, and `scripts/check-commit.sh --rev` and `scripts/check-fixture-commit.sh --rev` list a commit's files with `git diff-tree --no-commit-id --root -r`, which prints nothing for a merge. A branch whose change sits in a merge commit therefore passes every commit check. Found by shampoo's review-workflow, which flagged task 155aa's fixtures PR as costly:
- #103 (155aa fixtures): the branch was made from 155a's branch tip, and its one commit was a merge; the first review round found it
- #105 (155ab): round 1 found the change in a rewritten merge commit

## Done when
- A check over the branch fails, as a task failure, when `master..HEAD` holds a commit with more than one parent, and names the commit
- It runs at shampoo's PR transition and in CI on every PR, so a branch holding a merge commit fails both locally and in CI
- The check has a test for a branch with a merge commit and one without
- The commit adding its rule has the Walk paragraph of docs/development.md §8.2
