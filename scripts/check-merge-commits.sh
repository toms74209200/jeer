#!/bin/bash
set -u

case $# in
0)
	base=$(git merge-base HEAD origin/master 2>/dev/null || git merge-base HEAD master) || exit 2
	head=HEAD
	;;
2)
	base=$1
	head=$2
	;;
*)
	echo "usage: check-merge-commits.sh [<base> <head>]" >&2
	exit 2
	;;
esac
merges=$(git rev-list --merges "$base..$head") || exit 2
short=$(git rev-parse --short "$base") || exit 2
[ -n "$merges" ] || { echo "merge-commits: no merge commit after $short"; exit 0; }
for commit in $merges; do
	line=$(git log -1 --format='%h %s' "$commit") || exit 2
	echo "FAIL $line: a merge commit; a task branch is ordinary commits on master (docs/development.md §8.5)"
done
exit 1
