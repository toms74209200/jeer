#!/bin/bash
set -u -o errexit -o pipefail
trap 'exit 2' ERR

[ $# -eq 1 ] || { echo "usage: src-lines.sh <branch>" >&2; exit 2; }
tip=$(git rev-parse --verify -q "$1^{commit}") || { echo "src-lines: no branch $1" >&2; exit 2; }
master=$(git rev-parse --verify -q origin/master || git rev-parse --verify -q master) || { echo "src-lines: no master" >&2; exit 2; }
merges=$(git rev-list --merges --ancestry-path --reverse "$tip..$master")
merge=${merges%%$'\n'*}
landing=${merge:+$merge^1}
base=$(git merge-base "${landing:-$master}" "$tip")
numstat=$(git diff --numstat "$base" "$tip" -- src)
awk '{a += $1; d += $2} END {print a + 0, d + 0}' <<<"$numstat"
