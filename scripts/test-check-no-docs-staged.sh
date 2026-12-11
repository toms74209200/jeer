#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
check="$root/scripts/check-no-docs-staged.sh"
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 2
git init -q -b master repo || exit 2
cd repo || exit 2
mkdir -p docs src || exit 2
echo 'text' >docs/design.md
echo 'fn main() {}' >src/main.rs
git add -A && git commit -q -m base || exit 2
failures=0
expect() {
	expected=$1
	shift
	"$check" "$@" >"$work/out" 2>&1
	actual=$?
	[ "$actual" -eq "$expected" ] || { echo "FAIL check-no-docs-staged.sh $*: exit $actual, expected $expected"; cat "$work/out"; failures=$((failures + 1)); }
}
names() {
	for path in "$@"; do
		grep -qF "FAIL $path: " "$work/out" || { echo "FAIL check-no-docs-staged.sh does not name $path"; cat "$work/out"; failures=$((failures + 1)); }
	done
	[ "$(grep -c '^FAIL ' "$work/out")" -eq $# ] || { echo "FAIL check-no-docs-staged.sh names other paths than $*"; cat "$work/out"; failures=$((failures + 1)); }
}
expect 0
echo 'fn main() { run() }' >src/main.rs
echo 'more' >>docs/design.md
git add src/main.rs || exit 2
expect 0
git add docs/design.md || exit 2
echo 'new' >'docs/new file.md'
git add 'docs/new file.md' || exit 2
expect 1
names docs/design.md 'docs/new file.md'
expect 2 extra
[ $failures -eq 0 ] && echo "check-no-docs-staged: all cases pass"
[ $failures -eq 0 ]
