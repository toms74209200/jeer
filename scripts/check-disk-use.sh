#!/bin/bash
set -u
set -o pipefail

[ $# -eq 0 ] || { echo "usage: check-disk-use.sh" >&2; exit 2; }
root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
user=$(id -u) || exit 2
errors=$(mktemp) || exit 2
trap 'rm -f "$errors"' EXIT
export LC_ALL=C
result=0

# judge adds up directories, of which some may be absent, against a limit in MB; over it, it names the largest directories
# down to the given depth
judge() {
	name=$1 limit=$2 depth=$3
	shift 3
	present=()
	for dir; do
		[ -e "$dir" ] && present+=("$dir")
	done
	[ ${#present[@]} -gt 0 ] || { echo "disk-use: $name: 0 MB of $limit MB"; return; }
	sizes=$(du -xm --max-depth="$depth" --total -- "${present[@]}" 2>"$errors")
	# a build or an agent that runs meanwhile removes files under du
	grep -v 'No such file or directory$' "$errors" >&2
	[ $? -eq 1 ] || exit 2
	total=$(printf '%s\n' "$sizes" | sed -n '$s/\ttotal$//p') || exit 2
	[ -n "$total" ] || { echo "check-disk-use: du gives no total for $name" >&2; exit 2; }
	if [ "$total" -le "$limit" ]; then
		echo "disk-use: $name: $total MB of $limit MB"
		return
	fi
	result=1
	echo "FAIL $name: $total MB, over the limit of $limit MB; delete what is not needed, the largest directories are:"
	printf '%s\n' "$sizes" | sed '$d' | sort -rn | sed -n '1,12s/\t/ MB\t/p' || exit 2
}

ignored=$(git -c core.quotePath=false ls-files --others --ignored --exclude-standard --directory | sed -n 's#/$##p') || exit 2
mapfile -t built <<<"$ignored" || exit 2
# full after every build, check and benchmark, cargo test in target/debug included: 3.3 GB; a quarter more, rounded up, is
# room for what grows with the sources
judge "git-ignored directories of the workspace" $((5 * 1024)) 2 "${built[@]}"
# a finished task leaves 0.1 to 0.3 GB, and one that runs may hold builds of its own
judge "/tmp/claude-$user" $((3 * 1024)) 4 "/tmp/claude-$user"
exit $result
