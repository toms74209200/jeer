# Record token usage in CI, not from the author's machine

Bounded context: `scripts/` and `.github/workflows/` (no `src` change); a workflow-file change, which the human pushes.

`scripts/token-usage.sh` both counts a branch's tokens from the session transcripts, which only the author's machine has, and writes the records issue on GitHub, so a run by hand can overwrite a record: 155co, run after its merge, was recorded as +0/-0. Task 155cqa patched the count with `scripts/src-lines.sh` and a script test, which a script run by hand should not need; the code owner rejected tests for such scripts. The work is split by where it runs instead.

## Done when
- `scripts/token-usage.sh` only counts: it writes `out/token-usage/<branch>.json` and prints it with a `<!-- token-usage {...} -->` line for the PR body, and touches no GitHub state
- A CI job takes that line from the PR's body and the PR's src lines from its files, and replaces the branch's line in the records issue, before the chart
- `scripts/src-lines.sh`, `scripts/test-src-lines.sh`, the src-lines-check check and rule, its `scripts/check-small.sh` entry and its docs row are removed
