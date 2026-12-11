#!/bin/bash
set -u

[ $# -eq 0 ] || { echo "usage: check-no-docs-staged.sh" >&2; exit 2; }
root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
staged=$(git -c core.quotePath=false diff --cached --name-only -- docs) || exit 2
[ -n "$staged" ] || exit 0
while IFS= read -r path; do
	echo "FAIL $path: docs/ holds the basic development policy, not what the code, rules or policies already state; unstage it with git restore --staged docs/ and put that content in the code, a rule or a policy"
done <<<"$staged"
exit 1
