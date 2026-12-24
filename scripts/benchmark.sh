#!/bin/bash
set -u

[ $# -eq 0 ] || { echo "usage: benchmark.sh" >&2; exit 2; }
root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
mkdir -p out || exit 2
[ -n "${CORPUS_LOCKED:-}" ] || exec env CORPUS_LOCKED=1 flock out/corpus.lock "$0"
strace -qq -o /dev/null true || { echo "benchmark: strace cannot trace processes here" >&2; exit 2; }
command -v taskset >/dev/null || { echo "benchmark: taskset not found" >&2; exit 2; }
scripts/valgrind.sh --version >/dev/null || exit 2
scripts/fetch-corpus.sh >/dev/null || exit 2
scripts/oracle.sh gjf out/corpus/dev out/oracle/gjf/dev || exit 2

base=$(git merge-base HEAD origin/master 2>/dev/null || git merge-base HEAD master) || exit 2
base_bin=$(scripts/corpus-diff.sh --print-base-bin "$base") || exit 2
# The measured binary is the one with a profile, not the one of cargo build --release.
scripts/build-profiled.sh "$root" || exit
# valgrind counts no allocation of a malloc that is linked in, so the allocation rows run a dynamic build of each side.
dynamic_base_bin=$(scripts/corpus-diff.sh --print-dynamic-base-bin "$base") || exit 2
RUSTFLAGS=-Ctarget-feature=-crt-static cargo build --quiet --release --bin jeer --target-dir out/dynamic-target || exit 1

# A shared mount of the work tree can take longer to start a program than jeer runs: measure on the temporary file system.
work=$(mktemp -d) || exit 2
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin/base" "$work/bin/head" "$work/gradle" || exit 2
cp "$base_bin" "$work/bin/base/jeer" || exit 2
cp out/profiled/jeer "$work/bin/head/jeer" || exit 2
cp "$dynamic_base_bin" "$work/bin/base/jeer-dynamic" || exit 2
cp out/dynamic-target/release/jeer "$work/bin/head/jeer-dynamic" || exit 2
cp -r oracle/gradle oracle/gradlew oracle/build.gradle.kts oracle/settings.gradle.kts "$work/gradle" || exit 2
for role in accepted measured; do
	python3 -I scripts/corpus-files.py out/corpus/dev out/oracle/gjf/dev "$role" >"$work/$role" || exit 2
done
echo "benchmark: the current tree at $(git describe --always --dirty) against its merge-base ${base:0:8}"
python3 -Iu scripts/benchmark.py "$work" "$root"
