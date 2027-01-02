#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
strace -qq -o /dev/null true || { echo "test-io: strace cannot trace processes here" >&2; exit 2; }
for tool in patch prlimit taskset; do
	command -v "$tool" >/dev/null || { echo "test-io: $tool not found" >&2; exit 2; }
done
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
(cd "$repo/sub" && "$bin" --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
status=$?
formatted=$(printf 'class A {\n  int x;\n}')
if [ $status -ne 2 ] || [ -s "$out/stdout" ] || [ "$(cat "$repo/Modified.java")" != "$formatted" ] || [ "$(cat "$repo/Added.java")" != "$formatted" ] || [ "$(cat "$repo/sub/Moved.java")" != "$formatted" ] || [ "$(cat "$repo/Kept.java")" != "class A{int x;}" ] || [ "$(cat "$repo/Untracked.java")" != "class A{int x;}" ] || [ "$(cat "$repo/Broken.java")" != "class A {" ] || [ "$(cat "$repo/notes.txt")" != "a  " ] || [ -e "$repo/Deleted.java" ] || [ "$(cat "$out/stderr")" != "jeer: ../Broken.java:1:10: reached end of file while parsing" ]; then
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

mkdir "$out/removed" || exit 2
(cd "$out/removed" && rmdir "$out/removed" && "$bin" --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: cannot find the working directory: No such file or directory (os error 2)" ]; then
	echo "FAIL changed files from a removed directory: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir -p "$out/report/folder" || exit 2
printf 'class A {}\n' >"$out/report/Formatted.java"
printf 'class A{int x;}\n' >"$out/report/Spaced.java"
printf 'class A {\n' >"$out/report/Broken.java"
printf 'class A {\n' >"$out/report/stdin"
touch -d @1000000 "$out/report/Formatted.java" "$out/report/Spaced.java" "$out/report/Broken.java" || exit 2
unread=$( { "$bin" --profile gjf "$out/report/Formatted.java" "$out/report/Spaced.java" "$out/report/Missing.java" "$out/report/folder" "$out/report/Broken.java" >"$out/stdout" 2>"$out/stderr"; echo $?; IFS= read -r line; printf '%s' "$line"; } <"$out/report/stdin")
status=${unread%%$'\n'*}
unread=${unread#*$'\n'}
if [ "$status" != 3 ] || [ "$unread" != 'class A {' ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "$(printf 'jeer: cannot read %s: No such file or directory (os error 2)\njeer: %s:1:10: reached end of file while parsing' "$out/report/Missing.java" "$out/report/Broken.java")" ] || [ "$(cat "$out/report/Formatted.java")" != 'class A {}' ] || [ "$(stat -c %Y "$out/report/Formatted.java")" != 1000000 ] || [ "$(cat "$out/report/Spaced.java")" != "$(printf 'class A {\n  int x;\n}')" ] || [ "$(stat -c %Y "$out/report/Spaced.java")" = 1000000 ] || [ "$(cat "$out/report/Broken.java")" != 'class A {' ] || [ "$(stat -c %Y "$out/report/Broken.java")" != 1000000 ]; then
	echo "FAIL files report without reading stdin: exit $status, unread $unread, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

walk="$out/walk"
mkdir -p "$walk/a/b" || exit 2
printf 'class A{int x;}\n' >"$walk/A.java"
printf 'class A{int x;}  \n' >"$walk/notes.txt"
printf 'class A {}\n' >"$walk/a/Formatted.java"
printf 'class A{int x;}\n' >"$walk/a/b/Nested.java"
printf 'class A {\n' >"$walk/a/b/Broken.java"
printf 'class A {\n' >"$walk/a/b/Ahead.java"
printf 'class A{int x;}\n' >"$walk/a/b/B.javax"
touch -d @1000000 "$walk/A.java" "$walk/notes.txt" "$walk/a/Formatted.java" "$walk/a/b/Nested.java" "$walk/a/b/Broken.java" "$walk/a/b/Ahead.java" "$walk/a/b/B.javax" || exit 2
"$bin" --profile gjf "$walk" "$walk/gone" >"$out/stdout" 2>"$out/stderr"
status=$?
unchanged=1
for name in notes.txt a/Formatted.java a/b/Broken.java a/b/Ahead.java a/b/B.javax; do
	[ "$(stat -c %Y "$walk/$name")" = 1000000 ] || unchanged=0
done
for name in A.java a/b/Nested.java; do
	[ "$(stat -c %Y "$walk/$name")" != 1000000 ] || unchanged=0
done
if [ $status -ne 3 ] || [ $unchanged -ne 1 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "$(printf 'jeer: %s:1:10: reached end of file while parsing\njeer: %s:1:10: reached end of file while parsing\njeer: cannot read %s: No such file or directory (os error 2)' "$walk/a/b/Ahead.java" "$walk/a/b/Broken.java" "$walk/gone")" ] || [ "$(cat "$walk/A.java")" != "$formatted" ] || [ "$(cat "$walk/a/b/Nested.java")" != "$formatted" ] || [ "$(cat "$walk/notes.txt")" != 'class A{int x;}  ' ] || [ "$(cat "$walk/a/Formatted.java")" != 'class A {}' ] || [ "$(cat "$walk/a/b/Broken.java")" != 'class A {' ] || [ "$(cat "$walk/a/b/B.javax")" != 'class A{int x;}' ]; then
	echo "FAIL directory walk report: exit $status, stderr $(head -c 300 "$out/stderr")"
	failures=$((failures + 1))
fi

linked="$out/linked"
mkdir -p "$linked/tree/sub" "$linked/outside" || exit 2
if ln -s ../outside "$linked/tree/link"; then
	ln -s .. "$linked/tree/sub/up" && ln -s missing "$linked/tree/dangling" || exit 2
	printf 'class A{int x;}\n' >"$linked/outside/Spaced.java"
	printf 'class A {\n' >"$linked/outside/Broken.java"
	printf 'class A {\n' >"$linked/tree/sub/Broken.java"
	"$bin" --profile gjf "$linked/tree" >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 2 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "$(printf 'jeer: %s:1:10: reached end of file while parsing\njeer: %s:1:10: reached end of file while parsing' "$linked/tree/link/Broken.java" "$linked/tree/sub/Broken.java")" ] || [ "$(cat "$linked/outside/Spaced.java")" != "$formatted" ] || [ "$(readlink "$linked/tree/link")" != ../outside ]; then
		echo "FAIL links to directories under a walked directory: exit $status, stderr $(head -c 300 "$out/stderr")"
		failures=$((failures + 1))
	fi
fi

mkdir "$out/whitespace" || exit 2
printf 'class A {}\n' >"$out/whitespace/Formatted.java"
printf 'class A {}  ' >"$out/whitespace/Spaced.java"
"$bin" --profile whitespace "$out/whitespace/Formatted.java" "$out/whitespace/Spaced.java" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$out/whitespace/Spaced.java")" != 'class A {}' ] || [ "$(wc -c <"$out/whitespace/Spaced.java")" -ne 11 ] || [ "$(cat "$out/whitespace/Formatted.java")" != 'class A {}' ]; then
	echo "FAIL changed files with the whitespace profile: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

config="$out/config"
mkdir -p "$config/src" || exit 2
cp tests/fixtures/whitespace/trailing-space-before-final-newline-missing/input.java "$config/src/Steps.java" || exit 2
printf '// copied from build.gradle.kts\ntrimTrailingWhitespace()\nendWithNewline()\n' >"$config/steps"
"$bin" --config "$config/steps" "$config/src" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || ! cmp -s "$config/src/Steps.java" tests/fixtures/whitespace/trailing-space-before-final-newline-missing/expected.java; then
	echo "FAIL files with a configuration of several steps: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

fenced="$out/fenced"
mkdir "$fenced" && git -C "$fenced" init -q || exit 2
cp tests/fixtures/toggle/off-on-keeps-whitespace/input.java "$fenced/Fenced.java" || exit 2
printf 'trimTrailingWhitespace()\ntoggleOffOn()\n' >"$fenced/steps"
git -C "$fenced" -c user.name=jeer -c user.email=jeer@example.com -c commit.gpgsign=false commit -q --allow-empty -m base && git -C "$fenced" add Fenced.java || exit 2
(cd "$fenced" && "$bin" --config steps --changed) >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || ! cmp -s "$fenced/Fenced.java" tests/fixtures/toggle/off-on-keeps-whitespace/expected.java; then
	echo "FAIL changed files with a configuration of a fence: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

unusable="$out/unusable"
mkdir "$unusable" || exit 2
printf 'class A {}  ' >"$unusable/Spaced.java"
printf 'trimTrailingWhitespace()\nlicenseHeader("/* c */")\n' >"$unusable/invalid"
"$bin" --config "$unusable/invalid" "$unusable/Spaced.java" "$unusable/Missing.java" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 4 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: invalid configuration $unusable/invalid: line 2: unsupported step or setting: licenseHeader(\"/* c */\")" ] || [ "$(cat "$unusable/Spaced.java")" != 'class A {}  ' ]; then
	echo "FAIL files with an invalid configuration: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

"$bin" --config "$unusable/gone" "$unusable/Spaced.java" "$unusable/Missing.java" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: cannot read $unusable/gone: No such file or directory (os error 2)" ] || [ "$(cat "$unusable/Spaced.java")" != 'class A {}  ' ]; then
	echo "FAIL files with an unreadable configuration: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

checked="$out/checked"
mkdir -p "$checked/tree/nested" || exit 2
printf 'class A {}\n' >"$checked/tree/Formatted.java"
printf 'class A{int x;}\n' >"$checked/tree/Spaced.java"
printf 'class A{int y;}\n' >"$checked/tree/nested/Deep.java"
printf 'class A {\n' >"$checked/tree/nested/Broken.java"
printf 'trimTrailingWhitespace()\n' >"$checked/steps"
git -C "$checked" init -q && git -C "$checked" -c user.name=jeer -c user.email=jeer@example.com -c commit.gpgsign=false commit -q --allow-empty -m base && git -C "$checked" add tree/Spaced.java || exit 2
find "$checked/tree" -exec touch -d @1000000 {} + || exit 2
cp -a "$checked/tree" "$out/checked-before" || exit 2
spaced="$checked/tree/Spaced.java"
deep="$checked/tree/nested/Deep.java"
rejected="jeer: $checked/tree/nested/Broken.java:1:10: reached end of file while parsing"
missing="jeer: cannot read $checked/Missing.java: No such file or directory (os error 2)"
check_case() {
	name=$1 code=$2 listed=$3 reported=$4
	shift 4
	(cd "$checked" && "$bin" --check "$@") >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne "$code" ] || [ "$(cat "$out/stdout")" != "$listed" ] || [ "$(cat "$out/stderr")" != "$reported" ] || ! diff -r "$out/checked-before" "$checked/tree" >/dev/null || [ "$(cd "$checked/tree" && find . -printf '%p %T@ %i\n' | sort)" != "$kept" ]; then
		echo "FAIL check of $name: exit $status, stdout $(head -c 200 "$out/stdout"), stderr $(head -c 200 "$out/stderr")"
		failures=$((failures + 1))
	fi
}
kept=$(cd "$checked/tree" && find . -printf '%p %T@ %i\n' | sort)
check_case "a formatted file" 0 '' '' --profile gjf "$checked/tree/Formatted.java"
check_case "files to format" 1 "$(printf '%s\n%s' "$deep" "$spaced")" '' --profile gjf "$deep" "$checked/tree/Formatted.java" "$spaced"
check_case "a directory with a rejected file" 2 "$(printf '%s\n%s' "$spaced" "$deep")" "$rejected" --profile gjf "$checked/tree"
check_case "a missing file before a directory" 3 "$(printf '%s\n%s' "$spaced" "$deep")" "$(printf '%s\n%s' "$missing" "$rejected")" --profile gjf "$checked/Missing.java" "$checked/tree"
check_case "changed files" 1 "$(git -C "$checked" diff --name-only HEAD)" '' --profile gjf --changed
check_case "changed files against an unknown revision" 3 '' "jeer: git diff --name-only --no-relative -z --diff-filter=d nosuch -- failed: fatal: bad revision 'nosuch'" --profile gjf --changed=nosuch
check_case "files a configuration leaves unchanged" 0 '' '' --config "$checked/steps" "$checked/tree"
check_case "files with an unreadable configuration" 3 '' "jeer: cannot read $checked/gone: No such file or directory (os error 2)" --config "$checked/gone" "$checked/tree"
check_case "stdin to format" 1 '<stdin>' '' --stdin --profile gjf <"$spaced"
check_case "formatted stdin" 0 '' '' --stdin --profile gjf <"$checked/tree/Formatted.java"
check_case "rejected stdin" 2 '' 'jeer: 1:10: reached end of file while parsing' --stdin --profile gjf <"$checked/tree/nested/Broken.java"

changed_json='"status":"changed","changes":[{"start_line":1,"line_count":1,"formatted_start_line":1,"formatted_line_count":3}]'
rejected_json='"status":"rejected","line":1,"column":10,"message":"reached end of file while parsing"'
check_case "every kind of file as JSON" 3 "$(printf '{"inputs":[\n%s,\n%s,\n%s,\n%s,\n%s\n]}' '{"path":"Missing.java","status":"failed","message":"No such file or directory (os error 2)"}' '{"path":"tree/Formatted.java","status":"unchanged"}' "{\"path\":\"tree/Spaced.java\",$changed_json}" "{\"path\":\"tree/nested/Broken.java\",$rejected_json}" "{\"path\":\"tree/nested/Deep.java\",$changed_json}")" '' --format=json --profile gjf Missing.java tree
check_case "rejected files as JSON" 2 "$(printf '{"inputs":[\n%s\n]}' "{\"path\":\"tree/nested/Broken.java\",$rejected_json}")" '' --format=json --profile gjf tree/nested/Broken.java
check_case "changed files as JSON" 1 "$(printf '{"inputs":[\n%s\n]}' "{\"path\":\"tree/Spaced.java\",$changed_json}")" '' --format=json --profile gjf --changed
check_case "a formatted file as JSON" 0 "$(printf '{"inputs":[\n%s\n]}' '{"path":"tree/Formatted.java","status":"unchanged"}')" '' --format=json --profile gjf tree/Formatted.java
check_case "files with an unreadable configuration as JSON" 3 '' "jeer: cannot read gone: No such file or directory (os error 2)" --format=json --config gone tree
check_case "stdin to format as JSON" 1 "$(printf '{"inputs":[\n%s\n]}' "{\"stdin\":true,$changed_json}")" '' --format=json --stdin --profile gjf <"$spaced"
check_case "rejected stdin as JSON" 2 "$(printf '{"inputs":[\n%s\n]}' "{\"stdin\":true,$rejected_json}")" '' --format=json --stdin --profile gjf <"$checked/tree/nested/Broken.java"
check_case "unreadable stdin as JSON" 3 "$(printf '{"inputs":[\n%s\n]}' '{"stdin":true,"status":"failed","message":"cannot read stdin: Is a directory (os error 21)"}')" '' --format=json --stdin --profile gjf <"$checked/tree"

changed_diff=$(printf '@@ -1,1 +1,3 @@\n-class A{int x;}\n+class A {\n+  int x;\n+}')
spaced_diff=$(printf -- '--- a/tree/Spaced.java\n+++ b/tree/Spaced.java\n%s' "$changed_diff")
deep_diff=$(printf -- '--- a/tree/nested/Deep.java\n+++ b/tree/nested/Deep.java\n%s' "${changed_diff//int x/int y}")
check_case "every kind of file as a diff" 3 "$(printf '%s\n%s' "$spaced_diff" "$deep_diff")" "$(printf 'jeer: cannot read Missing.java: No such file or directory (os error 2)\njeer: ./tree/nested/Broken.java:1:10: reached end of file while parsing')" --diff --profile gjf Missing.java ./tree
check_case "changed files as a diff" 1 "$spaced_diff" '' --diff --profile gjf --changed
check_case "a formatted file as a diff" 0 '' '' --diff --profile gjf tree/Formatted.java
check_case "files with an unreadable configuration as a diff" 3 '' "jeer: cannot read gone: No such file or directory (os error 2)" --diff --config gone tree
check_case "stdin to format as a diff" 1 "$(printf -- '--- a/<stdin>\n+++ b/<stdin>\n%s' "$changed_diff")" '' --diff --stdin --profile gjf <"$spaced"
check_case "rejected stdin as a diff" 2 '' 'jeer: 1:10: reached end of file while parsing' --diff --stdin --profile gjf <"$checked/tree/nested/Broken.java"
check_case "unreadable stdin as a diff" 3 '' 'jeer: cannot read stdin: Is a directory (os error 21)' --diff --stdin --profile gjf <"$checked/tree"

mkdir "$out/latin" || exit 2
printf 'class A{String s="\377";}\n' >"$out/latin/A.java"
printf 'class A{int x;}\n' >"$out/latin/B.java"
latin_error='jeer: ./A.java:1:19: Encoding error! Spotless uses UTF-8 by default.'
latin_diff=$(printf -- '--- a/B.java\n+++ b/B.java\n%s' "$changed_diff")
latin_json='{"path":"./A.java","status":"rejected","line":1,"column":19,"message":"Encoding error! Spotless uses UTF-8 by default."}'
cp -a "$out/latin" "$out/latin-before" || exit 2
latin_case() {
	name=$1 listed=$2 reported=$3
	shift 3
	(cd "$out/latin" && "$bin" "$@" --profile gjf .) >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 2 ] || [ "$(cat "$out/stdout")" != "$listed" ] || [ "$(cat "$out/stderr")" != "$reported" ] || ! cmp -s "$out/latin-before/A.java" "$out/latin/A.java" || [ "$(cat "$out/latin/B.java")" != "$left" ]; then
		echo "FAIL $name of a file that is not UTF-8: exit $status, stdout $(head -c 300 "$out/stdout"), stderr $(head -c 200 "$out/stderr")"
		failures=$((failures + 1))
	fi
}
left='class A{int x;}'
latin_case check ./B.java "$latin_error" --check
latin_case "check as JSON" "$(printf '{"inputs":[\n%s,\n%s\n]}' "$latin_json" "{\"path\":\"./B.java\",$changed_json}")" '' --check --format=json
latin_case diff "$latin_diff" "$latin_error" --diff
left=$formatted
latin_case formatting '' "$latin_error"

latin_stdin_case() {
	name=$1 listed=$2 reported=$3
	shift 3
	"$bin" --stdin "$@" --profile gjf <"$out/latin/A.java" >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 2 ] || [ "$(cat "$out/stdout")" != "$listed" ] || [ "$(cat "$out/stderr")" != "$reported" ]; then
		echo "FAIL $name of stdin that is not UTF-8: exit $status, stdout $(head -c 300 "$out/stdout"), stderr $(head -c 200 "$out/stderr")"
		failures=$((failures + 1))
	fi
}
latin_stdin_error=${latin_error/.\/A.java:/}
latin_stdin_json=${latin_json/'"path":"./A.java"'/'"stdin":true'}
latin_stdin_case formatting '' "$latin_stdin_error"
latin_stdin_case check '' "$latin_stdin_error" --check
latin_stdin_case diff '' "$latin_stdin_error" --diff
latin_stdin_case "check as JSON" "$(printf '{"inputs":[\n%s\n]}' "$latin_stdin_json")" '' --check --format=json

diff_case() {
	name=$1 source=$2
	shift 2
	rm -rf "$out/by-jeer" "$out/by-tool" && cp -a "$source" "$out/by-jeer" && cp -a "$source" "$out/by-tool" || exit 2
	(cd "$out/by-tool" && "$bin" --diff --profile gjf .) >"$out/stdout" 2>"$out/stderr"
	status=$?
	"$bin" --profile gjf "$out/by-jeer" >/dev/null 2>&1
	if [ $status -ne 1 ] || [ -s "$out/stderr" ] || ! diff -r "$source" "$out/by-tool" >/dev/null || ! (cd "$out/by-tool" && GIT_CEILING_DIRECTORIES="$out" "$@") <"$out/stdout" >"$out/applied" 2>&1 || ! diff -r "$out/by-jeer" "$out/by-tool" >"$out/differs"; then
		echo "FAIL $name: exit $status, stderr $(head -c 200 "$out/stderr"), applied $(head -c 200 "$out/applied"), differs $(head -c 200 "$out/differs")"
		failures=$((failures + 1))
	fi
}
applied="$out/applied-tree"
mkdir -p "$applied/a b" || exit 2
python3 -I -c 'print("class A{\n" + "\n".join("  int x%d;%s" % (i, " " * (i % 9 == 0)) for i in range(99)) + "\n  }")' >"$applied/Long.java" || exit 2
printf 'class A{int x;}' >"$applied/a b/c d.java"
printf 'class A {\r\n  int x;\r\n  int  y;\r\n}' >"$applied/"$'t\tq"b\\.java'
printf 'class A {\n  int x;\n}' >"$applied/"$'\346\227\245\346\234\254'.java
printf '' >"$applied/Empty.java"
printf 'class A {}\n' >"$applied/Formatted.java"
{ printf 'class A{int x;}\n' >"$applied/B"$'\377'.java; } 2>/dev/null
diff_case "diff applied by patch" "$applied" patch -p1
printf 'class A{int x;}\n' >"$applied/a"$'\n'b.java || exit 2
diff_case "diff applied by git" "$applied" git apply

once="$out/once"
mkdir -p "$once/d" "$once/l" || exit 2
printf 'class A{int x;}\n' | tee "$once/A.java" >"$once/d/B.java" || exit 2
ln -s ../A.java "$once/l/L.java" && ln -s d "$once/linked" || exit 2
once_case() {
	name=$1
	shift
	rm -rf "$out/once-by-jeer" && cp -a "$once" "$out/once-by-jeer" || exit 2
	(cd "$out/once-by-jeer" && "$bin" --profile gjf "$@") >/dev/null 2>&1
	for tool in 'git apply' 'patch -p1'; do
		rm -rf "$out/once-by-tool" && cp -a "$once" "$out/once-by-tool" || exit 2
		(cd "$out/once-by-tool" && "$bin" --diff --profile gjf "$@") >"$out/stdout" 2>"$out/stderr"
		status=$?
		if [ $status -ne 1 ] || [ -s "$out/stderr" ] || ! (cd "$out/once-by-tool" && GIT_CEILING_DIRECTORIES="$out" $tool) <"$out/stdout" >"$out/applied" 2>&1 || diff -r "$once" "$out/once-by-tool" >/dev/null || ! diff -r --no-dereference "$out/once-by-jeer" "$out/once-by-tool" >"$out/differs"; then
			echo "FAIL diff of $name applied by $tool: exit $status, stderr $(head -c 200 "$out/stderr"), applied $(head -c 200 "$out/applied"), differs $(head -c 200 "$out/differs")"
			failures=$((failures + 1))
		fi
	done
}
once_case "a file given twice" A.java ./A.java
once_case "a file beside its directory" d/B.java d
once_case "a file reached directly and through a linked directory" linked d
once_case "a link to a file" l/L.java
once_case "a tree with links" .
(cd "$once" && "$bin" --diff --profile gjf <(printf 'class A{int x;}\n')) >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ -s "$out/stderr" ] || [ "$(tail -n +3 "$out/stdout")" != "$changed_diff" ]; then
	echo "FAIL diff of a pipe: exit $status, stdout $(head -c 200 "$out/stdout"), stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

versioned="$out/versioned"
mkdir -p "$versioned/sub/deep" "$versioned/beside" || exit 2
for name in Top.java sub/Here.java sub/deep/Below.java beside/There.java; do
	printf 'class A{int x;}\n' >"$versioned/$name"
done
git -C "$versioned" init -q && git -C "$versioned" -c user.name=jeer -c user.email=jeer@example.com -c commit.gpgsign=false commit -q --allow-empty -m base && git -C "$versioned" add -A || exit 2
ln -s versioned/sub "$out/versioned-link" || exit 2
for from in "$versioned/sub" "$out/versioned-link"; do
	(cd "$from" && "$bin" --check --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 1 ] || [ -s "$out/stderr" ] || [ "$(cat "$out/stdout")" != "$(printf '../Top.java\n../beside/There.java\nHere.java\ndeep/Below.java')" ]; then
		echo "FAIL changed files from $from: exit $status, stdout $(head -c 200 "$out/stdout"), stderr $(head -c 200 "$out/stderr")"
		failures=$((failures + 1))
	fi
done
cp -a "$versioned" "$out/versioned-by-jeer" || exit 2
ln -s versioned-by-jeer/sub "$out/versioned-by-jeer-link" || exit 2
(cd "$out/versioned-by-jeer-link" && "$bin" --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$out/versioned-by-jeer/Top.java")" != "$formatted" ]; then
	echo "FAIL changed files formatted through a link: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi
for tool in 'git apply' 'patch -p1'; do
	rm -rf "$out/versioned-by-tool" && cp -a "$versioned" "$out/versioned-by-tool" || exit 2
	(cd "$out/versioned-by-tool" && "$bin" --diff --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 1 ] || [ -s "$out/stderr" ] || ! (cd "$out/versioned-by-tool" && $tool) <"$out/stdout" >"$out/applied" 2>&1 || ! diff -r -x .git "$out/versioned-by-jeer" "$out/versioned-by-tool" >"$out/differs"; then
		echo "FAIL diff of changed files applied by $tool: exit $status, stderr $(head -c 200 "$out/stderr"), applied $(head -c 200 "$out/applied"), differs $(head -c 200 "$out/differs")"
		failures=$((failures + 1))
	fi
done

"$bin" --profile $'gj\377' A.java >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 4 ] || [ -s "$out/stdout" ] || [ "$(head -n 1 "$out/stderr")" != 'jeer: the argument is not UTF-8: gj\xff' ]; then
	echo "FAIL profile that is not UTF-8: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

named="$out/named"
mkdir "$named" || exit 2
printf 'class A{int x;}\n' >"$named/A.java"
if { printf 'class A{int x;}\n' >"$named/B"$'\377'.java; } 2>/dev/null; then
	printf 'class A {}\n' >"$named/C"$'\377'.java || exit 2
	printf 'class A{int x;}\n' >"$named/a"$'\n'b.java || exit 2
	printf 'class A {}\n' >"$named/c"$'\n'd.java || exit 2
	"$bin" --check --profile gjf "$named" >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 3 ] || [ "$(cat "$out/stdout")" != "$named/A.java" ] || [ "$(cat "$out/stderr")" != "$(printf 'jeer: cannot list %s as a file to format: the path is not UTF-8\njeer: cannot list %s as a file to format: the path has a line break' "$named/B\xff.java" "$named/a\nb.java")" ] || [ "$(cat "$named/a"$'\n'b.java)" != 'class A{int x;}' ]; then
		echo "FAIL check of names that cannot be listed: exit $status, stdout $(head -c 200 "$out/stdout"), stderr $(head -c 400 "$out/stderr")"
		failures=$((failures + 1))
	fi
	"$bin" --check --format=json --profile gjf "$named" >"$out/stdout" 2>"$out/stderr"
	status=$?
	listed=$(python3 -I -c 'import json, os, sys; print(*[ascii(os.path.basename(bytes(i["path_bytes"]) if "path_bytes" in i else i["path"])) + " " + i["status"] for i in json.load(open(sys.argv[1]))["inputs"]], sep="\n")' "$out/stdout")
	if [ $status -ne 1 ] || [ -s "$out/stderr" ] || [ "$listed" != "$(printf '%s\n' "'A.java' changed" "b'B\\xff.java' changed" "b'C\\xff.java' unchanged" "'a\\nb.java' changed" "'c\\nd.java' unchanged")" ]; then
		echo "FAIL check as JSON of names that cannot be listed: exit $status, inputs $listed, stderr $(head -c 400 "$out/stderr")"
		failures=$((failures + 1))
	fi
	"$bin" --profile gjf "$named" >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$named/B"$'\377'.java)" != "$formatted" ] || [ "$(cat "$named/a"$'\n'b.java)" != "$formatted" ]; then
		echo "FAIL formatting of names that cannot be listed: exit $status, stderr $(head -c 400 "$out/stderr")"
		failures=$((failures + 1))
	fi
	printf 'class A{int x;}\n' >"$named/A.java"
	printf 'class A{int x;}\n' >"$named/B"$'\377'.java || exit 2
	"$bin" --check --profile gjf "$named/B"$'\377'.java "$named/A.java" >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 3 ] || [ "$(cat "$out/stdout")" != "$named/A.java" ] || [ "$(cat "$out/stderr")" != "jeer: cannot list $named/B\xff.java as a file to format: the path is not UTF-8" ]; then
		echo "FAIL check of a given path that is not UTF-8: exit $status, stdout $(head -c 200 "$out/stdout"), stderr $(head -c 400 "$out/stderr")"
		failures=$((failures + 1))
	fi
	"$bin" --profile gjf "$named/B"$'\377'.java "$named/A.java" >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$named/B"$'\377'.java)" != "$formatted" ] || [ "$(cat "$named/A.java")" != "$formatted" ]; then
		echo "FAIL formatting of a given path that is not UTF-8: exit $status, stderr $(head -c 400 "$out/stderr")"
		failures=$((failures + 1))
	fi
fi

bytes="$out/bytes"
mkdir "$bytes" && git -C "$bytes" init -q || exit 2
printf 'class A {}\n' >"$bytes/A.java"
if { printf 'class A {}\n' >"$bytes/B"$'\377'.java; } 2>/dev/null; then
	git -C "$bytes" add -A && git -C "$bytes" -c user.name=jeer -c user.email=jeer@example.com -c commit.gpgsign=false commit -qm base || exit 2
	printf 'class A{int x;}\n' | tee "$bytes/A.java" >"$bytes/B"$'\377'.java || exit 2
	(cd "$bytes" && "$bin" --check --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 3 ] || [ "$(cat "$out/stdout")" != "A.java" ] || [ "$(cat "$out/stderr")" != "jeer: cannot list B\xff.java as a file to format: the path is not UTF-8" ]; then
		echo "FAIL check of a changed file whose name is not UTF-8: exit $status, stdout $(head -c 200 "$out/stdout"), stderr $(head -c 400 "$out/stderr")"
		failures=$((failures + 1))
	fi
	(cd "$bytes" && "$bin" --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$bytes/B"$'\377'.java)" != "$formatted" ] || [ "$(cat "$bytes/A.java")" != "$formatted" ]; then
		echo "FAIL formatting of a changed file whose name is not UTF-8: exit $status, stderr $(head -c 400 "$out/stderr")"
		failures=$((failures + 1))
	fi
	mv "$bytes" "$bytes"$'\377' || exit 2
	bytes="$bytes"$'\377'
	printf 'class A{int x;}\n' | tee "$bytes/A.java" >"$bytes/B"$'\377'.java || exit 2
	(cd "$bytes" && "$bin" --profile gjf --changed) >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$bytes/B"$'\377'.java)" != "$formatted" ] || [ "$(cat "$bytes/A.java")" != "$formatted" ]; then
		echo "FAIL changed files in a repository whose path is not UTF-8: exit $status, stderr $(head -c 400 "$out/stderr")"
		failures=$((failures + 1))
	fi
fi

refusals="$out/refusals"
mkdir "$refusals" || exit 2
printf 'class A {\n' >"$refusals/a"$'\n'b.java || exit 2
printf 'class A {\n' >"$refusals/"$'\346\227\245\346\234\254'.java || exit 2
refused=$(printf 'jeer: %s:1:10: reached end of file while parsing\njeer: %s:1:10: reached end of file while parsing' "$refusals/a\nb.java" "$refusals/"$'\346\227\245\346\234\254'.java)
if { printf 'class A {\n' >"$refusals/B"$'\377'.java; } 2>/dev/null; then
	refused=$(printf 'jeer: %s:1:10: reached end of file while parsing\n%s' "$refusals/B\xff.java" "$refused")
fi
for mode in '' --check; do
	"$bin" $mode --profile gjf "$refusals" >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 2 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "$refused" ]; then
		echo "FAIL rejected files with names to escape with mode '$mode': exit $status, stdout $(head -c 200 "$out/stdout"), stderr $(head -c 600 "$out/stderr")"
		failures=$((failures + 1))
	fi
done

"$bin" --config "$refusals/no"$'\n'steps "$refusals" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: cannot read $refusals/no\nsteps: No such file or directory (os error 2)" ]; then
	echo "FAIL unreadable configuration with a line break in its name: exit $status, stderr $(head -c 300 "$out/stderr")"
	failures=$((failures + 1))
fi

broken_case() {
	name=$1 links=$2 before=$3 after=$4
	shift 4
	broken="$out/$name"$'\n'dir
	mkdir "$broken" || exit 2
	broken=$(cd "$broken" && pwd -P)
	printf 'class A{int x;}\n' >"$broken/A.java"
	[ "$links" -eq 1 ] || ln "$broken/A.java" "$broken/B.java" || exit 2
	strace -f -qq -o /dev/null "$@" "$bin" --profile gjf "$broken/A.java" >"$out/stdout" 2>"$out/stderr"
	status=$?
	left=$(ls -A "$broken" | grep '^\.jeer-[0-9]*-[0-9]*\.tmp$')
	shown=${broken//$'\n'/\\n}
	if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ -z "$left" ] || [ "$(cat "$out/stderr")" != "jeer: cannot write $shown/A.java: $before $shown/$left$after" ]; then
		echo "FAIL $name in a directory with a line break in its name: exit $status, stderr $(head -c 400 "$out/stderr")"
		failures=$((failures + 1))
	fi
}
broken_case "failing rename" 1 'Input/output error (os error 5); cannot remove' ': Read-only file system (os error 30)' -e 'inject=/^rename:error=EIO' -e 'inject=/^unlink:error=EROFS'
broken_case "failing write in place" 2 'No space left on device (os error 28); the whole text is kept in' '' -e 'inject=/^ftruncate:error=ENOSPC'
broken_case "failing removal" 2 'cannot remove' ': Read-only file system (os error 30)' -e 'inject=/^unlink:error=EROFS'

mkdir "$out/full" || exit 2
printf 'class A{int x;}\n' >"$out/full/Spaced.java"
written=$( (ulimit -f 0 && trap '' XFSZ && exec "$bin" --profile gjf "$out/full/Spaced.java" 2>&1 >/dev/null) )
status=$?
case "$written" in
"jeer: cannot write $out/full/Spaced.java: "?*) prefixed=1 ;;
*) prefixed=0 ;;
esac
if [ $status -ne 3 ] || [ $prefixed -ne 1 ] || [ "$(printf '%s\n' "$written" | wc -l)" -ne 1 ] || [ "$(ls -A "$out/full")" != Spaced.java ] || [ "$(cat "$out/full/Spaced.java")" != 'class A{int x;}' ]; then
	echo "FAIL failing file write: exit $status, stderr $(printf '%s' "$written" | head -c 200)"
	failures=$((failures + 1))
fi

mkdir "$out/swap" "$out/links" || exit 2
printf 'class A{int x;}\n' >"$out/swap/Spaced.java"
chmod 751 "$out/swap/Spaced.java" && ln -s ../swap/Spaced.java "$out/links/Linked.java" || exit 2
exec 3<"$out/swap/Spaced.java"
"$bin" --profile gjf "$out/links/Linked.java" >"$out/stdout" 2>"$out/stderr"
status=$?
original=$(cat <&3)
exec 3<&-
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$out/swap/Spaced.java")" != "$formatted" ] || [ "$original" != 'class A{int x;}' ] || [ "$(stat -c %a "$out/swap/Spaced.java")" != 751 ] || [ "$(readlink "$out/links/Linked.java")" != ../swap/Spaced.java ] || [ "$(ls -A "$out/swap")" != Spaced.java ] || [ "$(ls -A "$out/links")" != Linked.java ]; then
	echo "FAIL file replaced through a link: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir "$out/taken" || exit 2
printf 'class A{int x;}\n' >"$out/taken/Spaced.java"
(mkdir "$out/taken/.jeer-$BASHPID-$(stat -c %i "$out/taken/Spaced.java").tmp" && exec "$bin" --profile gjf "$out/taken/Spaced.java") >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: cannot write $out/taken/Spaced.java: File exists (os error 17)" ] || [ "$(cat "$out/taken/Spaced.java")" != 'class A{int x;}' ] || [ "$(find "$out/taken" -mindepth 1 -type d -name '.jeer-*.tmp' | wc -l)" -ne 1 ] || [ "$(ls -A "$out/taken" | wc -l)" -ne 2 ]; then
	echo "FAIL directory in place of the temporary file: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

printf 'class A{int x;}\n' | "$bin" --profile gjf /dev/stdin >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: cannot write /dev/stdin: No such file or directory (os error 2)" ]; then
	echo "FAIL file without a path to replace: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir "$out/busy" || exit 2
busy=$(cd "$out/busy" && pwd -P)
printf 'class A{int x;}\n' >"$busy/A.java"
strace -f -qq -o /dev/null -P "$busy/A.java" -e 'inject=/^open:error=ETXTBSY:when=2' "$bin" --profile gjf "$busy/A.java" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: cannot write $busy/A.java: Text file busy (os error 26)" ] || [ "$(cat "$busy/A.java")" != 'class A{int x;}' ] || [ "$(ls -A "$busy")" != A.java ]; then
	echo "FAIL file that cannot be opened for writing: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir "$out/faults" || exit 2
printf 'class A{int x;}\n' >"$out/faults/Spaced.java"
for call in fchmod rename; do
	strace -f -qq -o /dev/null -e "inject=/^$call:error=EIO" "$bin" --profile gjf "$out/faults/Spaced.java" >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ "$(cat "$out/stderr")" != "jeer: cannot write $out/faults/Spaced.java: Input/output error (os error 5)" ] || [ "$(cat "$out/faults/Spaced.java")" != 'class A{int x;}' ] || [ "$(ls -A "$out/faults")" != Spaced.java ]; then
		echo "FAIL replacement with a failing $call: exit $status, stderr $(head -c 200 "$out/stderr")"
		failures=$((failures + 1))
	fi
done

strace -f -qq -o /dev/null -e 'inject=/^rename:error=EIO' -e 'inject=/^unlink:error=EROFS' "$bin" --profile gjf "$out/faults/Spaced.java" >"$out/stdout" 2>"$out/stderr"
status=$?
left=$(ls -A "$out/faults" | grep '^\.jeer-[0-9]*-[0-9]*\.tmp$')
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ -z "$left" ] || [ "$(cat "$out/stderr")" != "jeer: cannot write $out/faults/Spaced.java: Input/output error (os error 5); cannot remove $out/faults/$left: Read-only file system (os error 30)" ] || [ "$(cat "$out/faults/Spaced.java")" != 'class A{int x;}' ]; then
	echo "FAIL temporary file that cannot be removed: exit $status, stderr $(head -c 300 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir "$out/owned" || exit 2
printf 'class A{int x;}\n' >"$out/owned/Spaced.java"
chmod 640 "$out/owned/Spaced.java" || exit 2
owner=$(stat -c '%u, %g' "$out/owned/Spaced.java")
strace -f -qq -o "$out/trace" -e 'trace=/^(fchown|rename)' "$bin" --profile gjf "$out/owned/Spaced.java" >"$out/stdout" 2>"$out/stderr"
status=$?
calls=$(sed -n 's/^[0-9]* *\(fchown\)([0-9]*, \(.*\)) *= 0$/\1 \2/p; s/^[0-9]* *\(rename\).* = 0$/\1/p' "$out/trace")
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$calls" != "$(printf 'fchown %s\nrename' "$owner")" ] || [ "$(cat "$out/owned/Spaced.java")" != "$formatted" ] || [ "$(stat -c %a "$out/owned/Spaced.java")" != 640 ] || [ "$(ls -A "$out/owned")" != Spaced.java ]; then
	echo "FAIL replacement that keeps the owner: exit $status, calls $calls, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir "$out/twins" || exit 2
printf 'class A{int x;}\n' >"$out/twins/A.java"
chmod 640 "$out/twins/A.java" && ln "$out/twins/A.java" "$out/twins/B.java" || exit 2
inode=$(stat -c %i "$out/twins/A.java")
"$bin" --profile gjf "$out/twins/A.java" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$out/twins/A.java")" != "$formatted" ] || [ "$(cat "$out/twins/B.java")" != "$formatted" ] || [ "$(stat -c '%i %h %a' "$out/twins/A.java")" != "$inode 2 640" ] || [ "$(ls -A "$out/twins")" != "$(printf 'A.java\nB.java')" ]; then
	echo "FAIL file with two links: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir "$out/refused" || exit 2
{ printf 'class A{int x;}'; printf '%100s\n' ''; } >"$out/refused/Spaced.java"
inode=$(stat -c %i "$out/refused/Spaced.java")
strace -f -qq -o /dev/null -e 'inject=/^fchown:error=EPERM' "$bin" --profile gjf "$out/refused/Spaced.java" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$out/refused/Spaced.java")" != "$formatted" ] || [ "$(stat -c %i "$out/refused/Spaced.java")" != "$inode" ] || [ "$(ls -A "$out/refused")" != Spaced.java ]; then
	echo "FAIL replacement with a refused change of owner: exit $status, stderr $(head -c 200 "$out/stderr")"
	failures=$((failures + 1))
fi

for call in ftruncate write; do
	mkdir "$out/half-$call" || exit 2
	half=$(cd "$out/half-$call" && pwd -P)
	printf 'class A{int x;}\n' >"$half/A.java"
	ln "$half/A.java" "$half/B.java" || exit 2
	strace -f -qq -o /dev/null -P "$half/A.java" -e "inject=/^$call:error=ENOSPC" "$bin" --profile gjf "$half/A.java" >"$out/stdout" 2>"$out/stderr"
	status=$?
	left=$(ls -A "$half" | grep '^\.jeer-[0-9]*-[0-9]*\.tmp$')
	if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ -z "$left" ] || [ "$(cat "$out/stderr")" != "jeer: cannot write $half/A.java: No space left on device (os error 28); the whole text is kept in $half/$left" ] || [ "$(cat "$half/$left")" != "$formatted" ] || [ "$(stat -c %a "$half/$left")" != 600 ]; then
		echo "FAIL write in place with a failing $call: exit $status, stderr $(head -c 300 "$out/stderr")"
		failures=$((failures + 1))
	fi
done

mkdir "$out/after" || exit 2
after=$(cd "$out/after" && pwd -P)
printf 'class A{int x;}\n' >"$after/A.java"
printf 'class A{int x;}\n' >"$after/C.java"
ln "$after/A.java" "$after/B.java" || exit 2
strace -f -qq -o /dev/null -P "$after/A.java" -e 'inject=/^write:error=ENOSPC' "$bin" --profile gjf "$after/A.java" "$after/C.java" >"$out/stdout" 2>"$out/stderr"
status=$?
left=$(ls -A "$after" | grep '^\.jeer-.*\.tmp$')
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ -z "$left" ] || [ "$(cat "$out/stderr")" != "jeer: cannot write $after/A.java: No space left on device (os error 28); the whole text is kept in $after/$left" ] || [ "$(cat "$after/$left")" != "$formatted" ] || [ "$(cat "$after/C.java")" != "$formatted" ]; then
	echo "FAIL file after a failing write in place: exit $status, stderr $(head -c 400 "$out/stderr")"
	failures=$((failures + 1))
fi

mkdir "$out/stuck" || exit 2
stuck=$(cd "$out/stuck" && pwd -P)
printf 'class A{int x;}\n' >"$stuck/A.java"
ln "$stuck/A.java" "$stuck/B.java" || exit 2
strace -f -qq -o /dev/null -e 'inject=/^unlink:error=EROFS' "$bin" --profile gjf "$stuck/A.java" >"$out/stdout" 2>"$out/stderr"
status=$?
left=$(ls -A "$stuck" | grep '^\.jeer-[0-9]*-[0-9]*\.tmp$')
if [ $status -ne 3 ] || [ -s "$out/stdout" ] || [ -z "$left" ] || [ "$(cat "$out/stderr")" != "jeer: cannot write $stuck/A.java: cannot remove $stuck/$left: Read-only file system (os error 30)" ] || [ "$(cat "$stuck/B.java")" != "$formatted" ]; then
	echo "FAIL write in place that cannot remove its temporary file: exit $status, stderr $(head -c 300 "$out/stderr")"
	failures=$((failures + 1))
fi

processors=$(nproc) || exit 2
crowd="$out/crowd"
mkdir "$crowd" || exit 2
for index in $(seq $((processors + 4))); do
	printf 'class A{int x;}\n' >"$crowd/A$index.java"
done
crowd_case() {
	name=$1 least=$2 most=$3 paths=$4
	shift 4
	rm -rf "$out/crowd-run" && cp -a "$crowd" "$out/crowd-run" || exit 2
	(cd "$out/crowd-run" && "$@" strace -f -qq -o "$out/trace" -e 'trace=/^clone' "$bin" --profile gjf $paths) >"$out/stdout" 2>"$out/stderr"
	status=$?
	threads=$(grep 'CLONE_THREAD' "$out/trace" | grep -vc '= -1 ')
	[ "$paths" = . ] && left=$(grep -Lx '  int x;' "$out/crowd-run"/*) || left=''
	if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$threads" -lt "$least" ] || [ "$threads" -gt "$most" ] || [ -n "$left" ]; then
		echo "FAIL threads of $name: exit $status, $threads threads, not formatted $left, stderr $(head -c 300 "$out/stderr")"
		failures=$((failures + 1))
	fi
}
first=$(taskset -cp $$ | sed 's/.*: //; s/[-,].*//')
crowd_case "one file" 1 1 A1.java env
crowd_case "more files than processors" $((processors > 1 ? 2 : 1)) "$processors" . env
crowd_case "files on one processor" 1 1 . taskset -c "$first"
crowd_case "files without the memory for a second stack" 1 1 . prlimit --as=$((3 << 29))

mkdir "$out/deep" || exit 2
for index in $(seq 8); do
	python3 -I -c 'print("class A {\n  int x = " + "(" * 2000 + "1" + ")" * 2000 + ";\n}")' >"$out/deep/A$index.java" || exit 2
done
"$bin" --profile cst-roundtrip "$out/deep" >"$out/stdout" 2>"$out/stderr"
status=$?
if [ $status -ne 0 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ]; then
	echo "FAIL deeply nested files on every thread: exit $status, stderr $(head -c 300 "$out/stderr")"
	failures=$((failures + 1))
fi

shared="$out/shared"
mkdir -p "$shared/d" "$shared/links" || exit 2
printf 'class A{int x;}\n' >"$shared/d/A.java"
ln -s ../d/A.java "$shared/links/Soft.java" && ln -s d "$shared/linked" || exit 2
cp -a "$shared" "$out/shared-hard" && ln "$out/shared-hard/d/A.java" "$out/shared-hard/d/B.java" || exit 2
shared_case() {
	name=$1 tree=$2
	shift 2
	rm -rf "$out/shared-run" && cp -a "$tree" "$out/shared-run" || exit 2
	(cd "$out/shared-run" && strace -f -qq -o /dev/null -e 'inject=/^(rename|unlink):delay_enter=200000' "$bin" --profile gjf "$@") >"$out/stdout" 2>"$out/stderr"
	status=$?
	if [ $status -ne 1 ] || [ -s "$out/stdout" ] || [ -s "$out/stderr" ] || [ "$(cat "$out/shared-run/d/A.java")" != "$formatted" ] || [ "$(ls -A "$out/shared-run/d")" != "$(ls -A "$tree/d")" ]; then
		echo "FAIL $name while its replacement is slow: exit $status, stderr $(head -c 300 "$out/stderr")"
		failures=$((failures + 1))
	fi
}
shared_case "a file given twice" "$shared" d/A.java ./d/A.java
shared_case "a file beside its directory" "$shared" d/A.java d
shared_case "a file beside a link to it" "$shared" links/Soft.java d/A.java
shared_case "a file in a directory reached twice" "$shared" linked d
shared_case "two links of one file" "$out/shared-hard" d/A.java d/B.java

ordered="$out/ordered"
mkdir "$ordered" || exit 2
python3 -I -c 'print("class A {\n" + "  int x;\n" * 20000 + "}}")' >"$ordered/A.java" || exit 2
printf 'class A {\n' >"$ordered/C.java"
printf 'class A{int x;}\n' >"$ordered/D.java"
printf 'class A {\n' >"$ordered/E.java"
"$bin" --check --profile gjf "$ordered/A.java" "$ordered/B.java" "$ordered" >"$out/stdout" 2>"$out/stderr"
status=$?
named=$(sed -n 's/^jeer: .*\([A-E]\)\.java:.*/\1/p' "$out/stderr" | tr -d '\n')
if [ $status -ne 3 ] || [ "$(cat "$out/stdout")" != "$ordered/D.java" ] || [ "$named" != ABACE ]; then
	echo "FAIL order of the messages after a slow file: exit $status, order $named, stdout $(head -c 200 "$out/stdout"), stderr $(head -c 600 "$out/stderr")"
	failures=$((failures + 1))
fi

fill() {
	python3 -I -c 'import sys; print("class A { int[] x = {" + ", ".join(["1"] * int(sys.argv[1])) + "}; }")' "$1" >"$2"
}
fastest_fill() {
	best=''
	for _ in 1 2 3; do
		start=$(date +%s%N)
		"$bin" --stdin --profile gjf <"$1" >/dev/null 2>&1
		[ $? -eq 1 ] || return 1
		elapsed=$(($(date +%s%N) - start))
		[ -z "$best" ] || [ "$elapsed" -lt "$best" ] && best=$elapsed
	done
	echo "$best"
}
fill 10000 "$out/fill-small.java" && fill 40000 "$out/fill-large.java" || exit 2
small=$(fastest_fill "$out/fill-small.java") && large=$(fastest_fill "$out/fill-large.java")
filled=$?
ratio=$(awk -v s="${small:-0}" -v l="${large:-0}" 'BEGIN { printf "%.1f", l / (s > 0 ? s : 1) }')
if [ $filled -ne 0 ] || awk -v r="$ratio" 'BEGIN { exit !(r >= 10) }'; then
	echo "FAIL large fill doc in linear time: 4x the doc took ${ratio}x the time"
	failures=$((failures + 1))
fi

[ $failures -eq 0 ] && { echo "io: all cases pass"; exit 0; }
exit 1
