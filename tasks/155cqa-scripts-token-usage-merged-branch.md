# Measure a merged branch's src lines from its merge commit

Bounded context: `scripts` (`scripts/`, `tools/`, `.shampoo/checks/`).

`scripts/token-usage.sh` takes a branch's src lines from `git diff` against `git merge-base origin/master <branch>`. Once the branch is merged with a merge commit, its tip is an ancestor of origin/master, the merge base is the tip itself, and the script records `+0/-0` lines and `null` tokens per line, replacing the branch's record in the records issue. Found in shampoo's review-workflow after task 155cq's fixtures (#201): a run on the merged branch of task 155co (#200, +400/-22 lines in src) recorded `+0/-0`, and the record was set back by hand.

## Done when
- On a branch that is an ancestor of origin/master, `scripts/token-usage.sh` takes the base from the merge commit that brought the branch in (the merge base of its first parent and the branch), and records the src lines the PR changed
- A script test in a scratch repository, like `scripts/test-check-merge-commits.sh`, covers an unmerged branch, a branch merged with a merge commit, and a branch with no src change (a fixtures branch), which still records `+0/-0`
