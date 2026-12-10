#!/bin/bash
set -u

# Tests .githooks/pre-commit on a scratch repository: the fixture rule's refusal, which exits before the small checks run,
# and the small checks on the staged tree; scripts/check-small.sh there stands in for the small checks, without a build.
root=$(git rev-parse --show-toplevel) || exit 2
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT
mkdir "$work/hooks" || exit 2
cp "$root/.githooks/pre-commit" "$work/hooks/pre-commit" || exit 2
cd "$work" || exit 2
git init -q -b master repo || exit 2
cd repo || exit 2
mkdir -p scripts src tests/fixtures/gjf/old || exit 2
cp "$root/scripts/check-fixture-commit.sh" scripts/ || exit 2
cat >scripts/check-small.sh <<'SMALL' || exit 2
#!/bin/bash
# judges src/lib.rs of the tree it runs in: fails when it holds "broken"
root=$(git rev-parse --show-toplevel) || exit 2
! grep -q broken "$root/src/lib.rs"
SMALL
chmod +x scripts/check-small.sh || exit 2
echo 'fn main() {}' >src/main.rs
echo 'pub fn base() {}' >src/lib.rs
echo 'class Old {}' >tests/fixtures/gjf/old/input.java
git add -A && git commit -q -m base || exit 2
git config core.hooksPath "$work/hooks" || exit 2
base=$(git rev-parse HEAD) || exit 2
failures=0
refusal='pre-commit: the staged changes break the fixture commit rule (docs/development.md §8.4)'
# refused runs git commit with the given arguments and expects the hook to refuse it with the §8.4 message
refused() {
	case=$1
	shift
	git commit -q -m "$case" "$@" >"$work/out" 2>&1
	actual=$?
	[ "$actual" -ne 0 ] || { echo "FAIL pre-commit ($case): git commit succeeded"; failures=$((failures + 1)); }
	grep -qF -- "$refusal" "$work/out" || { echo "FAIL pre-commit ($case) does not give the §8.4 message"; cat "$work/out"; failures=$((failures + 1)); }
	grep -qF -- '- tests/fixtures/gjf/old/input.java:' "$work/out" || { echo "FAIL pre-commit ($case) does not name the fixture"; cat "$work/out"; failures=$((failures + 1)); }
	[ "$(git rev-parse HEAD)" = "$base" ] || { echo "FAIL pre-commit ($case) moved HEAD"; failures=$((failures + 1)); }
	[ "$(git worktree list | wc -l)" -eq 1 ] || { echo "FAIL pre-commit ($case) left a worktree"; git worktree list; failures=$((failures + 1)); }
	git reset -q --hard "$base" || exit 2
}

echo 'class Old { }' >tests/fixtures/gjf/old/input.java
echo 'fn main() { run() }' >src/main.rs
git add -A || exit 2
refused staged-fixture-with-src

echo 'class Old { }' >tests/fixtures/gjf/old/input.java
echo 'fn main() { run() }' >src/main.rs
refused paths-fixture-with-src -- tests/fixtures/gjf/old/input.java src/main.rs

# hook runs git commit on what is staged and expects it to commit on base (pass) or to be refused (refuse), with each given line
# in its output and none of the lines given with a leading "!", then resets to base
hook() {
	expected=$1
	case=$2
	shift 2
	git commit -q -m "$case" >"$work/out" 2>&1
	actual=$?
	if [ "$expected" = pass ]; then
		[ "$actual" -eq 0 ] || { echo "FAIL pre-commit ($case): git commit exited $actual"; cat "$work/out"; failures=$((failures + 1)); }
		[ "$(git rev-parse HEAD^ 2>/dev/null)" = "$base" ] || { echo "FAIL pre-commit ($case) did not commit on base"; failures=$((failures + 1)); }
	else
		[ "$actual" -ne 0 ] || { echo "FAIL pre-commit ($case): git commit succeeded"; failures=$((failures + 1)); }
		[ "$(git rev-parse HEAD)" = "$base" ] || { echo "FAIL pre-commit ($case) moved HEAD"; failures=$((failures + 1)); }
	fi
	for line; do
		if [ "${line#!}" != "$line" ]; then
			! grep -qF -- "${line#!}" "$work/out" || { echo "FAIL pre-commit ($case) says: ${line#!}"; cat "$work/out"; failures=$((failures + 1)); }
		else
			grep -qF -- "$line" "$work/out" || { echo "FAIL pre-commit ($case) does not say: $line"; cat "$work/out"; failures=$((failures + 1)); }
		fi
	done
	[ "$(git worktree list | wc -l)" -eq 1 ] || { echo "FAIL pre-commit ($case) left a worktree"; git worktree list; failures=$((failures + 1)); }
	git reset -q --hard "$base" || exit 2
}
small='pre-commit: checks failed on what is staged; every commit must pass them on its own (docs/development.md §8.2)'

printf 'pub fn base() {}\n// broken\n' >src/lib.rs
git add -A || exit 2
echo 'pub fn base() {}' >src/lib.rs
hook refuse broken-staged-beside-clean-unstaged "$small"

printf 'pub fn base() {}\npub fn clean() {}\n' >src/lib.rs
git add -A || exit 2
printf 'pub fn base() {}\npub fn clean() {}\n// broken\n' >src/lib.rs
hook pass clean-staged-beside-broken-unstaged

[ $failures -eq 0 ] && echo "pre-commit: all cases pass"
[ $failures -eq 0 ]
