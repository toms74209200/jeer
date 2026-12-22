#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
command -v cargo >/dev/null || { echo "compiles: cargo not found" >&2; exit 2; }
log=$(mktemp) || exit 2
trap 'rm -f "$log"' EXIT
cargo check --quiet --all-targets --message-format=short >"$log" 2>&1
status=$?
if [ $status -eq 0 ]; then
	# builds the small tests with coverage for scripts/test-small.sh, by listing them
	mkdir -p out || exit 2
	flock out/small.lock scripts/cargo-llvm-cov.sh --quiet --no-clean --bins --summary-only -- --list >"$log" 2>&1 && exit 0
	cat "$log" >&2
	exit 2
fi
grep -E '^[^ :]+:[0-9]+:[0-9]+: error' "$log" || { cat "$log" >&2; exit 2; }
exit 1
