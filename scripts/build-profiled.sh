#!/bin/bash
set -u

# Builds this tree's jeer with a profile of its own runs over dev corpus files that scripts/benchmark.sh does not measure,
# into out/profiled/jeer. Nothing else uses a profile: cargo build --release and cargo install do not.
usage="usage: build-profiled.sh [<checkout whose out/ holds the dev corpus as the oracle formats it>]"
[ $# -le 1 ] || { echo "$usage" >&2; exit 2; }
root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
mkdir -p out || exit 2
[ -n "${CORPUS_LOCKED:-}" ] || exec env CORPUS_LOCKED=1 flock out/corpus.lock "$0" "$@"

fail() {
	echo "build-profiled: $1" >&2
	exit 2
}

command -v taskset >/dev/null || fail "taskset not found"
profdata="$(rustc --print target-libdir)/../bin/llvm-profdata"
[ -x "$profdata" ] || fail "no llvm-profdata in the toolchain; rust-toolchain.toml names its component, llvm-tools-preview"
if [ $# -eq 0 ]; then
	scripts/fetch-corpus.sh >/dev/null || exit 2
	scripts/oracle.sh gjf out/corpus/dev out/oracle/gjf/dev || exit 2
fi
checkout=$(cd "${1:-.}" && pwd) || exit 2
corpus="$checkout/out/corpus/dev"

# cargo does not see that a profile has changed, so each build is a new one.
dir="$root/out/profiled"
rm -rf "$dir" && mkdir -p "$dir/files" || exit 2
python3 -I scripts/corpus-files.py "$corpus" "$checkout/out/oracle/gjf/dev" training >"$dir/training.txt" || exit 2

# The flags of a target join those of .cargo/config.toml. RUSTFLAGS would replace them, and the static C library with them.
host=$(rustc --print host-tuple) || exit 2
build() {
	env -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS cargo build --quiet --release --bin jeer --target-dir "$dir/$1" --config "target.$host.rustflags=[$2]"
}

# With LLVM's default of one counter for a call site's targets, the training runs out of them and says so on each run.
build instrumented "'-Cprofile-generate', '-Cllvm-args=-vp-counters-per-site=4'" || fail "the instrumented build fails"
# Threads lose counts of each other, and on one processor jeer formats on one thread.
processor=$(taskset -cp $$ | sed 's/.*: //; s/[,-].*//') || exit 2
train() {
	LLVM_PROFILE_FILE="$dir/runs/%m.profraw" taskset -c "$processor" "$dir/instrumented/release/jeer" --profile gjf "$@" >/dev/null
	[ $? -le 1 ] || fail "a training run fails: jeer --profile gjf $*"
}
trained=0
while IFS= read -r name; do
	trained=$((trained + 1))
	cp "$corpus/$name" "$dir/files/F$trained.java" || exit 2
	train --stdin <"$corpus/$name"
done <"$dir/training.txt"
train "$dir/files"
train --check "$dir/files"

"$profdata" merge --output="$dir/jeer.profdata" "$dir/runs" || fail "the training runs left no profile to merge"
# The compiler only warns when it cannot read the profile or finds a function missing in it.
build optimized "'-Cprofile-use=$dir/jeer.profdata', '-Cllvm-args=-pgo-warn-missing-function'" 2>"$dir/warnings.txt" || { cat "$dir/warnings.txt" >&2; fail "the build with the profile fails"; }
[ ! -s "$dir/warnings.txt" ] || { head -5 "$dir/warnings.txt" >&2; fail "the profile does not fit the code; every warning is in $dir/warnings.txt"; }
cp "$dir/optimized/release/jeer" "$dir/jeer" || exit 2
