#!/bin/bash
set -u

rare_forms=$(dirname "$0")/rare-forms.py
empty_tree=$(git hash-object -t tree /dev/null) || exit 2
case "$#:${1-}" in
2:--rev)
	changes=$(git diff-tree --no-commit-id --root -r --name-status -M "$2") || exit 2
	subject=$(git log -1 --format='%h %s' "$2") || exit 2
	before=$(git rev-parse --verify --quiet "$2^^{tree}") || before=$empty_tree
	after=$2
	;;
1:--staged)
	changes=$(git diff --cached --name-status -M) || exit 2
	subject='the staged changes'
	before=$(git rev-parse --verify --quiet 'HEAD^{tree}') || before=$empty_tree
	after=$(git write-tree) || exit 2
	;;
*)
	echo "usage: check-fixture-commit.sh --rev <commit> | --staged" >&2
	exit 2
	;;
esac

violations=''
touches_src=$(printf '%s\n' "$changes" | awk -F'\t' '$NF ~ /^src\// {print "y"; exit}')
while IFS=$'\t' read -r status path rest; do
	[ -n "$status" ] || continue
	[ -n "$rest" ] && path=$rest
	case "$path" in
	tests/fixtures/*/*/skip)
		dir=${path%/skip}
		case "$status" in
		A)
			printf '%s\n' "$changes" | grep -qP "^A\t\Q$dir/input.java\E$" ||
				violations="$violations
- $path: a skip marker is added only with its new fixture; an existing fixture is never skipped again"
			;;
		D) ;;
		*) ;;
		esac
		;;
	tests/fixtures/*/rare-forms/*.txt) ;;
	tests/fixtures/*)
		[ -n "$touches_src" ] && violations="$violations
- $path: a commit that changes fixtures changes no production code (src/); only deleting skip markers goes with an implementation"
		;;
	esac
done <<<"$changes"
if printf '%s\n' "$changes" | grep -qP '\ttests/fixtures/[^/\t]+/rare-forms/[^\t]+\.txt(\t|$)'; then
	marks=$(python3 -I "$rare_forms" remarked "$before" "$after") || exit 2
	[ -n "$marks" ] && violations="$violations
$marks"
	if [ -n "$touches_src" ]; then
		beyond=$(python3 -I "$rare_forms" beyond-unmarking "$before" "$after") || exit 2
		[ -n "$beyond" ] && violations="$violations
$beyond"
	fi
fi

if [ -n "$violations" ]; then
	echo "fixture rule violations in $subject:$violations" >&2
	exit 1
fi
