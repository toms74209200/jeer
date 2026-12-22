#!/bin/bash
set -u

# Tests scripts/check-diff-coverage.sh on a scratch repository: its usage error, a missing coverage file, and the coverage it judges.
root=$(git rev-parse --show-toplevel) || exit 2
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 2
git init -q -b master repo || exit 2
cd repo || exit 2
mkdir -p scripts src || exit 2
cp "$root/scripts/check-diff-coverage.sh" "$root/scripts/side-effect-modules.txt" scripts/ || exit 2
echo 'pub fn base() {}' >src/lib.rs
printf 'out/\n' >.gitignore
git add -A && git commit -q -m base || exit 2
repo=$(git rev-parse --show-toplevel) || exit 2
failures=0
# expect runs the check with the given arguments and expects the given exit status and output line
expect() {
	expected=$1
	line=$2
	shift 2
	scripts/check-diff-coverage.sh "$@" >"$work/out" 2>&1
	actual=$?
	[ "$actual" -eq "$expected" ] || { echo "FAIL check-diff-coverage.sh $* ($case): exit $actual, expected $expected"; cat "$work/out"; failures=$((failures + 1)); }
	grep -qF -- "$line" "$work/out" || { echo "FAIL check-diff-coverage.sh $* ($case) does not say: $line"; cat "$work/out"; failures=$((failures + 1)); }
}
# given writes out/given.lcov with the given hit count for every line of src/lib.rs
given() {
	{ echo "SF:$repo/src/lib.rs"; awk -v hits="$1" '{ print "DA:" NR "," hits }' src/lib.rs; echo end_of_record; } >out/given.lcov
}
# reset drops what a case left behind
reset() {
	rm -rf out
	git checkout -q -- src || exit 2
}
usage='usage: check-diff-coverage.sh <lcov>'
pass='diff-coverage: every added line of production code runs in a small test'
fail='diff-coverage: 1 added line(s) of production code no small test runs'

case=usage
expect 2 "$usage"
expect 2 "$usage" out/given.lcov extra
reset

case=missing-lcov
expect 2 'check-diff-coverage: no coverage at out/none.lcov' out/none.lcov
reset

case=given-covered
printf 'pub fn base() {}\npub fn added() {}\n' >src/lib.rs
mkdir -p out && given 1
expect 0 "$pass" out/given.lcov
reset

case=given-uncovered
printf 'pub fn base() {}\npub fn added() {}\n' >src/lib.rs
mkdir -p out && given 0
expect 1 'src/lib.rs:2: pub fn added() {}' out/given.lcov
grep -qF -- "$fail" "$work/out" || { echo "FAIL check-diff-coverage.sh ($case) does not say: $fail"; cat "$work/out"; failures=$((failures + 1)); }
reset

[ $failures -eq 0 ] && echo "check-diff-coverage: all cases pass"
[ $failures -eq 0 ]
