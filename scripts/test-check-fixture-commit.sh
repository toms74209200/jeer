#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
check="$root/scripts/check-fixture-commit.sh"
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 2
git init -q -b master repo || exit 2
cd repo || exit 2
set=tests/fixtures/gjf/rare-forms/names.txt
mkdir -p src tests/fixtures/gjf/old tests/fixtures/gjf/marked "${set%/*}" || exit 2
printf '# names\n\n~\n< a\n! 1:1: x\n\n< b\n! 1:1: y\n' >$set
echo 'fn main() {}' >src/main.rs
echo 'class Old {}' >tests/fixtures/gjf/old/input.java
echo 'class Marked {}' >tests/fixtures/gjf/marked/input.java
touch tests/fixtures/gjf/marked/skip
git add -A && git commit -q -m base || exit 2
base=$(git rev-parse HEAD) || exit 2
failures=0
expect() {
	expected=$1
	shift
	"$check" "$@" >"$work/out" 2>&1
	actual=$?
	[ "$actual" -eq "$expected" ] || { echo "FAIL check-fixture-commit.sh $* ($case): exit $actual, expected $expected"; cat "$work/out"; failures=$((failures + 1)); }
}
names() {
	for out in staged out; do
		grep -qF -- "- $1: $2" "$work/$out" || { echo "FAIL check-fixture-commit.sh ($case, $out) does not name $1 with: $2"; cat "$work/$out"; failures=$((failures + 1)); }
	done
}
# judge stages a case, runs --staged on it, commits it, runs --rev on the commit, then resets to base
judge() {
	expected=$1
	case=$2
	git add -A || exit 2
	expect "$expected" --staged
	[ "$expected" -eq 1 ] && { grep -q '^fixture rule violations in the staged changes:' "$work/out" || { echo "FAIL --staged ($case) does not name the staged changes"; cat "$work/out"; failures=$((failures + 1)); }; }
	cp "$work/out" "$work/staged"
	git commit -q --allow-empty -m "$case" || exit 2
	expect "$expected" --rev HEAD
	[ "$expected" -eq 1 ] && { grep -q "^fixture rule violations in $(git rev-parse --short HEAD) $case:" "$work/out" || { echo "FAIL --rev ($case) does not name the commit"; cat "$work/out"; failures=$((failures + 1)); }; }
	git reset -q --hard "$base" || exit 2
}
mixed='a commit that changes fixtures changes no production code (src/); only deleting skip markers goes with an implementation'
remarked='a skip marker is added only with its new fixture; an existing fixture is never skipped again'

judge 0 nothing

mkdir -p tests/fixtures/gjf/new || exit 2
echo 'class New {}' >tests/fixtures/gjf/new/input.java
touch tests/fixtures/gjf/new/skip
judge 0 new-fixture-with-marker

echo 'fn main() { run() }' >src/main.rs
rm tests/fixtures/gjf/marked/skip
judge 0 implementation-deletes-marker

echo 'class Old { }' >tests/fixtures/gjf/old/input.java
echo 'fn main() { run() }' >src/main.rs
judge 1 fixture-with-src
names tests/fixtures/gjf/old/input.java "$mixed"

git mv tests/fixtures/gjf/old tests/fixtures/gjf/renamed || exit 2
echo 'fn main() { run() }' >src/main.rs
judge 1 renamed-fixture-with-src
names tests/fixtures/gjf/renamed/input.java "$mixed"

touch tests/fixtures/gjf/old/skip
judge 1 marker-on-existing-fixture
names tests/fixtures/gjf/old/skip "$remarked"

sed -i '/^~$/d' $set
echo 'fn main() { run() }' >src/main.rs
judge 0 implementation-deletes-mark

printf '\n~\n< c\n! 1:1: z\n' >>$set
judge 0 new-source-with-mark

printf '\n< c\n! 1:1: z\n' >>$set
echo 'fn main() { run() }' >src/main.rs
judge 1 source-with-src
names $set 'a commit that changes the set changes no production code (src/); only deleting marks goes with an implementation'

sed -i 's/^< b$/~\n< b/' $set
judge 1 mark-on-existing-source
names $set 'a source that is in the set without a mark never gets one; only a new source comes with one'

case=usage
expect 2
expect 2 --rev
expect 2 --staged extra
expect 2 --rev HEAD extra
expect 2 --other HEAD
case=missing
expect 2 --rev missing
case=outside-repository
cd "$work" || exit 2
export GIT_CEILING_DIRECTORIES="${work%/*}"
expect 2 --staged
unset GIT_CEILING_DIRECTORIES
[ $failures -eq 0 ] && echo "check-fixture-commit: all cases pass"
[ $failures -eq 0 ]
