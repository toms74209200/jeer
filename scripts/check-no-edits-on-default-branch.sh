#!/bin/bash
set -u

[ $# -eq 0 ] || { echo "usage: check-no-edits-on-default-branch.sh" >&2; exit 2; }
root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
branch=$(git symbolic-ref --quiet --short HEAD) || exit 0
[ "$branch" = master ] || exit 0
changes=$(git -c core.quotePath=false status --porcelain) || exit 2
[ -n "$changes" ] || exit 0
while IFS= read -r line; do
	echo "FAIL ${line:3}: the working tree changes on the default branch master; create the task branch first with git switch -c <name>, which carries these changes over to it"
done <<<"$changes"
exit 1
