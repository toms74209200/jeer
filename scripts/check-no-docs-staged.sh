#!/bin/bash
set -u

[ $# -eq 0 ] || { echo "usage: check-no-docs-staged.sh" >&2; exit 2; }
staged=$(git diff --cached --name-only -- docs) || exit 2
[ -n "$staged" ] || { echo "no-docs-staged: the index holds no change under docs/"; exit 0; }
while IFS= read -r path; do
	echo "FAIL $path: a staged change under docs/; no commit changes docs/"
done <<<"$staged"
exit 1
