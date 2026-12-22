#!/bin/bash
set -u

[ $# -eq 1 ] || { echo "usage: base-bin.sh <sha>" >&2; exit 2; }
base_sha=$1
root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
bins="$root/out/corpus-bin"
mkdir -p "$bins" || exit 2

base_bin="$bins/$base_sha"
if [ ! -e "$base_bin" ]; then
	tree=$(mktemp -d) || exit 2
	git worktree add --quiet --detach "$tree/src" "$base_sha" || exit 2
	if [ ! -e "$tree/src/Cargo.toml" ]; then
		printf '#!/bin/sh\nexit 3\n' >"$base_bin"
	elif ! (cd "$tree/src" && cargo build --quiet --release --bin jeer --target-dir "$root/out/base-target"); then
		git worktree remove --force "$tree/src"
		rm -rf "$tree"
		echo "base-bin: the base $base_sha does not build" >&2
		exit 2
	else
		cp "$root/out/base-target/release/jeer" "$base_bin" || exit 2
	fi
	chmod +x "$base_bin"
	git worktree remove --force "$tree/src" || exit 2
	rm -rf "$tree"
fi
echo "$base_bin"
