#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
cargo build --quiet --release --bin jeer || exit 1
bin="$root/target/release/jeer"
out=$(mktemp -d) || exit 2
trap 'rm -rf "$out"' EXIT
failures=0

printf 'class A{int x;}\n' | "$bin" --stdin --profile gjf >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ "$(cat "$out/stdout")" != "$(printf 'class A {\n  int x;\n}')" ] || [ -s "$out/stderr" ]; then
	echo "FAIL stdin to stdout: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

printf 'class A {\n' | "$bin" --stdin --profile gjf >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 2 ] || [ -s "$out/stdout" ] || ! grep -qF 'jeer: 1:10:' "$out/stderr"; then
	echo "FAIL rejection to stderr: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

printf 'class A {}\n' | "$bin" --stdin --profile gjf 2>"$out/stderr" >/dev/full
status=$?
if [ $status -ne 3 ] || ! grep -qF 'jeer: cannot write stdout:' "$out/stderr"; then
	echo "FAIL failing stdout write: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

printf 'class A {\n' | "$bin" --stdin --profile gjf >"$out/stdout" 2>/dev/full
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ]; then
	echo "FAIL failing stderr write: exit $status"
	failures=$((failures + 1))
fi

mkdir "$out/files" || exit 2
printf 'class A{int x;}\n' >"$out/files/Spaced.java"
printf 'class A {\n' >"$out/files/Broken.java"
"$bin" --profile gjf "$out/files/Spaced.java" "$out/files/Broken.java" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 2 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/files/Spaced.java")" != "$(printf 'class A {\n  int x;\n}')" ] || [ "$(cat "$out/files/Broken.java")" != "class A {" ] || ! grep -qF "jeer: $out/files/Broken.java:1:10:" "$out/stderr"; then
	echo "FAIL files in place: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir -p "$out/tree/nested" || exit 2
printf 'class A{int x;}\n' >"$out/tree/nested/Deep.java"
printf 'a  \n' >"$out/tree/notes.txt"
"$bin" --profile gjf "$out/tree" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$out/tree/nested/Deep.java")" != "$(printf 'class A {\n  int x;\n}')" ] || [ "$(cat "$out/tree/notes.txt")" != "a  " ]; then
	echo "FAIL directory in place: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

repo="$out/repo"
mkdir -p "$repo/sub" "$out/plain" || exit 2
git -C "$repo" init -q || exit 2
printf 'class A{int x;}\n' >"$repo/Kept.java"
printf 'class A {}\n' >"$repo/Modified.java"
printf 'class A {}\n' >"$repo/Deleted.java"
printf 'class A{int x;}\n' >"$repo/Renamed.java"
printf 'a\n' >"$repo/notes.txt"
git -C "$repo" add -A && git -C "$repo" -c user.name=jeer -c user.email=jeer@example.com -c commit.gpgsign=false commit -qm base || exit 2
printf 'class A{int x;}\n' >"$repo/Modified.java"
git -C "$repo" rm -q Deleted.java || exit 2
git -C "$repo" mv Renamed.java sub/Moved.java || exit 2
printf 'class A{int x;}\n' >"$repo/Added.java"
printf 'class A {\n' >"$repo/Broken.java"
git -C "$repo" add Added.java Broken.java || exit 2
printf 'class A{int x;}\n' >"$repo/Untracked.java"
printf 'a  \n' >"$repo/notes.txt"
root=$(git -C "$repo" rev-parse --show-toplevel) || exit 2
(cd "$repo/sub" && "$bin" --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
status=$?
formatted=$(printf 'class A {\n  int x;\n}')
if [ $status -ne 2 ] || [ -s "$out/stdout" ] || [ "$(cat "$repo/Modified.java")" != "$formatted" ] || [ "$(cat "$repo/Added.java")" != "$formatted" ] || [ "$(cat "$repo/sub/Moved.java")" != "$formatted" ] || [ "$(cat "$repo/Kept.java")" != "class A{int x;}" ] || [ "$(cat "$repo/Untracked.java")" != "class A{int x;}" ] || [ "$(cat "$repo/Broken.java")" != "class A {" ] || [ "$(cat "$repo/notes.txt")" != "a  " ] || [ -e "$repo/Deleted.java" ] || [ "$(cat "$out/stderr")" != "jeer: $root/Broken.java:1:10: reached end of file while parsing" ]; then
	echo "FAIL changed files against HEAD: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

rm "$repo/Broken.java" || exit 2
git -C "$repo" add -A && git -C "$repo" -c user.name=jeer -c user.email=jeer@example.com -c commit.gpgsign=false commit -qm change || exit 2
(cd "$repo/sub" && "$bin" --profile gjf --changed=HEAD~1) >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$repo/Untracked.java")" != "$formatted" ] || [ "$(cat "$repo/Kept.java")" != "class A{int x;}" ]; then
	echo "FAIL changed files against a revision: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

(cd "$out/plain" && GIT_CEILING_DIRECTORIES="$out" "$bin" --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || ! grep -qF 'jeer: git rev-parse --show-toplevel failed: fatal: not a git repository' "$out/stderr"; then
	echo "FAIL changed files outside a repository: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

(cd "$repo" && "$bin" --profile gjf --changed=nosuch) >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: git diff --name-only --no-relative -z --diff-filter=d nosuch -- failed: fatal: bad revision 'nosuch'" ]; then
	echo "FAIL changed files against an unknown revision: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

(cd "$repo" && env PATH=/nonexistent "$bin" --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: cannot run git: No such file or directory (os error 2)" ]; then
	echo "FAIL changed files without git: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir "$out/empty" && git -C "$out/empty" init -q || exit 2
(cd "$out/empty" && "$bin" --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: git diff --name-only --no-relative -z --diff-filter=d HEAD -- failed: fatal: bad revision 'HEAD'" ]; then
	echo "FAIL changed files in a repository without commits: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

[ $failures -eq 0 ] && { echo "io: all cases pass"; exit 0; }
exit 1
