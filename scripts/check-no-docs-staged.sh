#!/bin/bash
set -u

[ $# -eq 0 ] || { echo "usage: check-no-docs-staged.sh" >&2; exit 2; }
staged=$(git diff --cached --name-only -- docs) || exit 2
[ -n "$staged" ] || { echo "no-docs-staged: the index holds no change under docs/"; exit 0; }
for path in $staged; do
	echo "FAIL $path: a staged change under docs/; no commit changes docs/"
done
exit 1
