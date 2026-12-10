#!/bin/bash
set -u

# Tests scripts/check-diff-coverage.sh on a scratch repository: its usage error, a missing coverage file, and the coverage it judges,
# from its own run of scripts/test-small.sh or from the file --lcov gives; scripts/test-small.sh there stands in for the small tests, without a build.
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
cat >scripts/test-small.sh <<'SMALL' || exit 2
#!/bin/bash
# writes the coverage of src/lib.rs to out/small.lcov and records that it ran: a line holding "uncovered" never runs, every other line does
root=$(git rev-parse --show-toplevel) || exit 2
mkdir -p "$root/out" || exit 2
touch "$root/out/test-small-ran"
{ echo "SF:$root/src/lib.rs"; awk '{ print "DA:" NR "," ($0 ~ /uncovered/ ? 0 : 1) }' "$root/src/lib.rs"; echo end_of_record; } >"$root/out/small.lcov"
SMALL
chmod +x scripts/test-small.sh || exit 2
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
# ran expects scripts/test-small.sh to have run (yes) or not (no) since the last reset, then resets
ran() {
	if [ "$1" = yes ]; then
		[ -f out/test-small-ran ] || { echo "FAIL check-diff-coverage.sh ($case) did not run scripts/test-small.sh"; failures=$((failures + 1)); }
	else
		[ ! -f out/test-small-ran ] || { echo "FAIL check-diff-coverage.sh ($case) ran scripts/test-small.sh"; failures=$((failures + 1)); }
	fi
	rm -rf out
	git checkout -q -- src || exit 2
}
usage='usage: check-diff-coverage.sh [--lcov <file>]'
pass='diff-coverage: every added line of production code runs in a small test'
fail='diff-coverage: 1 added line(s) of production code no small test runs'

case=usage
expect 2 "$usage" --other
expect 2 "$usage" --lcov
expect 2 "$usage" --lcov out/given.lcov extra
expect 2 "$usage" out/given.lcov
ran no

case=missing-lcov
expect 2 'check-diff-coverage: no coverage at out/none.lcov' --lcov out/none.lcov
ran no

case=given-covered
printf 'pub fn base() {}\npub fn added() {}\n' >src/lib.rs
mkdir -p out && given 1
expect 0 "$pass" --lcov out/given.lcov
ran no

case=given-uncovered
printf 'pub fn base() {}\npub fn added() {}\n' >src/lib.rs
mkdir -p out && given 0
expect 1 'src/lib.rs:2: pub fn added() {}' --lcov out/given.lcov
grep -qF -- "$fail" "$work/out" || { echo "FAIL check-diff-coverage.sh ($case) does not say: $fail"; cat "$work/out"; failures=$((failures + 1)); }
ran no

case=own-run-covered
printf 'pub fn base() {}\npub fn covered() {}\n' >src/lib.rs
expect 0 "$pass"
ran yes

case=own-run-uncovered
printf 'pub fn base() {}\npub fn uncovered() {}\n' >src/lib.rs
expect 1 "$fail"
ran yes

[ $failures -eq 0 ] && echo "check-diff-coverage: all cases pass"
[ $failures -eq 0 ]
