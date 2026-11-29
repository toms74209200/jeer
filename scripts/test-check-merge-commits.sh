#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
check="$root/scripts/check-merge-commits.sh"
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 2
git init -q -b master || exit 2
git commit -q --allow-empty -m base || exit 2
for side in based landed first second; do
	git switch -q -c "$side" master || exit 2
	git commit -q --allow-empty -m "$side" || exit 2
done
git switch -q master || exit 2
git merge -q --no-ff -m "based on master" based || exit 2
git switch -q -c task master || exit 2
git commit -q --allow-empty -m ordinary || exit 2
git switch -q master || exit 2
git merge -q --no-ff -m "landed on master" landed || exit 2
git switch -q task || exit 2
failures=0
expect() {
	expected=$1
	shift
	"$check" "$@" >"$work/out" 2>&1
	actual=$?
	[ "$actual" -eq "$expected" ] || { echo "FAIL check-merge-commits.sh $*: exit $actual, expected $expected"; cat "$work/out"; failures=$((failures + 1)); }
}
names() {
	for commit in "$@"; do
		grep -q "^FAIL $commit " "$work/out" || { echo "FAIL check-merge-commits.sh does not name $commit"; cat "$work/out"; failures=$((failures + 1)); }
	done
	[ "$(grep -c '^FAIL ' "$work/out")" -eq $# ] || { echo "FAIL check-merge-commits.sh names other commits than $*"; cat "$work/out"; failures=$((failures + 1)); }
}
expect 0 master task
expect 0
git merge -q --no-ff -m "first merge" first || exit 2
first=$(git rev-parse --short HEAD) || exit 2
git merge -q --no-ff -m "second merge" second || exit 2
second=$(git rev-parse --short HEAD) || exit 2
expect 1 master task
names "$first" "$second"
expect 1
names "$first" "$second"
git update-ref refs/remotes/origin/master master || exit 2
git branch -q -D master || exit 2
expect 1
names "$first" "$second"
git update-ref -d refs/remotes/origin/master || exit 2
expect 2
expect 2 task missing
expect 2 task
[ $failures -eq 0 ] && echo "check-merge-commits: all cases pass"
[ $failures -eq 0 ]
