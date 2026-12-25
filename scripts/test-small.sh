#!/bin/bash
set -u

root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
strace -qq -o /dev/null true || { echo "test-small: strace cannot trace processes here" >&2; exit 2; }
host=$(rustc -vV | sed -n 's/^host: //p') || exit 2
runner="CARGO_TARGET_$(printf '%s' "$host" | tr 'a-z-' 'A-Z_')_RUNNER"
mkdir -p out || exit 2
[ -n "${SMALL_LOCKED:-}" ] || exec env SMALL_LOCKED=1 flock out/small.lock "$0" "$@"
rm -rf out/small.lcov out/traces && mkdir -p out/traces || exit 2
# scripts/check-compiles.sh builds the tests, so this run times the tests alone; the counts of earlier runs go, the build stays.
# A target dir set from outside is shared between trees, whose binaries would mix in one report, so it is built anew
keep=--no-clean
[ -z "${CARGO_TARGET_DIR:-}" ] || keep=
if [ -n "$keep" ]; then
	scripts/cargo-llvm-cov.sh clean --profraw-only || exit 2
else
	# cargo-llvm-cov names these after the directory of the tree, so it leaves those of every other tree behind
	rm -f "$CARGO_TARGET_DIR"/llvm-cov-target/*.profdata "$CARGO_TARGET_DIR"/llvm-cov-target/*-profraw-list || exit 2
fi
env "$runner=$root/scripts/trace-exec.sh" TRACE_DIR="$root/out/traces" TERM=dumb \
	scripts/cargo-llvm-cov.sh --quiet $keep --bins --lcov --output-path out/small.lcov
status=$?
[ $status -eq 0 ] && exit 0
[ $status -eq 2 ] && exit 2
[ -e out/small.lcov ] && exit 2
exit 1
