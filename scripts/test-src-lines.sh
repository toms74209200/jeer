#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
lines="$root/scripts/src-lines.sh"
usage="$root/scripts/token-usage.sh"
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT
mkdir "$work/repo" "$work/other" || exit 2
cd "$work/other" || exit 2
git init -q -b main || exit 2
git commit -q --allow-empty -m base || exit 2
cd "$work/repo" || exit 2
git init -q -b master || exit 2
mkdir src tests || exit 2
printf 'a\nb\n' >src/lib.rs || exit 2
git add . && git commit -q -m base || exit 2
git branch empty || exit 2
git switch -q -c task master || exit 2
printf 'a\nc\nd\n' >src/lib.rs || exit 2
git commit -q -am task || exit 2
git switch -q -c fixtures master || exit 2
echo x >tests/fixture || exit 2
git add . && git commit -q -m fixtures || exit 2
git switch -q --orphan unrelated || exit 2
git commit -q --allow-empty -m unrelated || exit 2
git switch -q master || exit 2
echo e >src/other.rs || exit 2
git add . && git commit -q -m later || exit 2
failures=0
for case in "task|2 1" "fixtures|0 0" "empty|0 0"; do
	branch=${case%%|*}
	expected=${case#*|}
	actual=$("$lines" "$branch") && [ "$actual" = "$expected" ] || { echo "FAIL src-lines.sh $branch before the merges: printed '$actual', expected '$expected'"; failures=$((failures + 1)); }
done
git merge -q --no-ff -m "merge task" task || exit 2
git merge -q --no-ff -m "merge fixtures" fixtures || exit 2
git switch -q -c forward master || exit 2
echo g >src/forward.rs || exit 2
git add . && git commit -q -m forward || exit 2
git switch -q master || exit 2
git merge -q --ff-only forward || exit 2
echo f >>src/other.rs || exit 2
git commit -q -am after || exit 2
for case in "task|2 1" "fixtures|0 0" "forward|0 0"; do
	branch=${case%%|*}
	expected=${case#*|}
	actual=$("$lines" "$branch") && [ "$actual" = "$expected" ] || { echo "FAIL src-lines.sh $branch after the merges: printed '$actual', expected '$expected'"; failures=$((failures + 1)); }
done
git update-ref refs/remotes/origin/master master || exit 2
git switch -q task && git branch -q -D master || exit 2
actual=$("$lines" task) && [ "$actual" = "2 1" ] || { echo "FAIL src-lines.sh task with origin/master only: printed '$actual', expected '2 1'"; failures=$((failures + 1)); }
"$lines" unrelated >/dev/null 2>"$work/err"
[ $? -eq 2 ] && ! grep -q "src-lines" "$work/err" || { echo "FAIL src-lines.sh unrelated: expected exit 2 from a failing git, with no src-lines message"; failures=$((failures + 1)); }
"$lines" missing >/dev/null 2>"$work/err"
[ $? -eq 2 ] && grep -qx "src-lines: no branch missing" "$work/err" || { echo "FAIL src-lines.sh missing: expected exit 2 with 'src-lines: no branch missing'"; failures=$((failures + 1)); }
"$lines" >/dev/null 2>"$work/err"
[ $? -eq 2 ] && grep -qx "usage: src-lines.sh <branch>" "$work/err" || { echo "FAIL src-lines.sh with no argument: expected exit 2 with its usage"; failures=$((failures + 1)); }
transcripts="$work/home/.claude/projects/$(git rev-parse --show-toplevel | sed 's#[^A-Za-z0-9]#-#g')"
mkdir -p "$transcripts" || exit 2
HOME="$work/home" "$usage" missing >/dev/null 2>"$work/err"
[ $? -eq 2 ] && grep -qx "src-lines: no branch missing" "$work/err" || { echo "FAIL token-usage.sh missing: expected exit 2 from src-lines.sh's 'no branch missing'"; failures=$((failures + 1)); }
cd "$work/other" || exit 2
"$lines" main >/dev/null 2>"$work/err"
[ $? -eq 2 ] && grep -qx "src-lines: no master" "$work/err" || { echo "FAIL src-lines.sh with no master: expected exit 2 with 'src-lines: no master'"; failures=$((failures + 1)); }
[ $failures -eq 0 ] && echo "src-lines: all cases pass"
[ $failures -eq 0 ]
