#!/bin/bash
set -u

[ $# -eq 0 ] || { echo "usage: check-no-script-tests.sh" >&2; exit 2; }
root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
staged=$(git -c core.quotePath=false diff --cached --name-only --diff-filter=A -- 'scripts/test-check-*.sh' 'scripts/test-judge-*.sh') || exit 2
[ -n "$staged" ] || exit 0
while IFS= read -r path; do
	echo "FAIL $path: scripts under scripts/ get no tests; a script is checked by the rule that runs it; unstage it with git restore --staged $path and delete it"
done <<<"$staged"
exit 1
