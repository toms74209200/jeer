#!/bin/bash
set -u

usage="usage: corpus-diff.sh [dev|holdout] [--base <rev>] | --print-base-bin <rev> | --print-dynamic-base-bin <rev>"
role=dev
base_rev=''
printed_rev=''
build=plain
args=("$@")
while [ $# -gt 0 ]; do
	case "$1" in
	dev | holdout) role=$1 ;;
	--base)
		[ $# -ge 2 ] || { echo "$usage" >&2; exit 2; }
		base_rev=$2
		shift
		;;
	--print-base-bin | --print-dynamic-base-bin)
		[ $# -eq 2 ] && [ ${#args[@]} -eq 2 ] && [ -n "$2" ] || { echo "$usage" >&2; exit 2; }
		if [ "$1" = --print-base-bin ]; then build=measured; else build=dynamic; fi
		printed_rev=$2
		shift
		;;
	*) echo "$usage" >&2; exit 2 ;;
	esac
	shift
done

root=$(git rev-parse --show-toplevel) || exit 2
cd "$root" || exit 2
mkdir -p out || exit 2
[ -n "${CORPUS_LOCKED:-}" ] || exec env CORPUS_LOCKED=1 flock out/corpus.lock "$0" "${args[@]}"
profile=gjf
bins="$root/out/corpus-bin"
mkdir -p "$bins" || exit 2

# keep_newest removes all but the given number of files of a directory, those used last
keep_newest() {
	(set -o pipefail; cd "$1" && ls -t | tail -n "+$(($2 + 1))" | xargs -r -d '\n' rm -f --) || exit 2
}

build_base_bin() {
	base_sha=$1
	base_bin="$bins/$base_sha"
	base_target="$root/out/base-target"
	if [ "$build" = dynamic ]; then
		base_bin="$base_bin-dynamic"
		base_target="$root/out/base-dynamic-target"
		export RUSTFLAGS=-Ctarget-feature=-crt-static
	fi
	base_build=(cargo build --quiet --release --bin jeer --target-dir "$base_target")
	base_built="$base_target/release/jeer"
	# The benchmark measures what the script of the base builds, and what cargo builds where the base has no such script.
	if [ "$build" = measured ] && git cat-file -e "$base_sha:scripts/build-profiled.sh" 2>/dev/null; then
		base_bin="$base_bin-profiled"
		base_build=(scripts/build-profiled.sh "$root")
		base_built=out/profiled/jeer
	fi
	if [ ! -e "$base_bin" ]; then
		tree=$(mktemp -d) || exit 2
		git worktree add --quiet --detach "$tree/src" "$base_sha" || exit 2
		if [ ! -e "$tree/src/Cargo.toml" ]; then
			printf '#!/bin/sh\nexit 3\n' >"$base_bin"
		elif ! (cd "$tree/src" && "${base_build[@]}" >&2); then
			git worktree remove --force "$tree/src"
			rm -rf "$tree"
			echo "corpus-diff: the base $base_sha does not build" >&2
			exit 2
		else
			(cd "$tree/src" && cp "$base_built" "$base_bin") || exit 2
		fi
		chmod +x "$base_bin"
		git worktree remove --force "$tree/src" || exit 2
		rm -rf "$tree"
	fi
	touch "$base_bin" || exit 2
	keep_newest "$bins" 10
}

if [ -n "$printed_rev" ]; then
	printed_sha=$(git rev-parse --verify "$printed_rev^{commit}") || exit 2
	build_base_bin "$printed_sha"
	echo "$base_bin"
	exit 0
fi

scripts/fetch-corpus.sh >/dev/null || exit 2
scripts/oracle.sh "$profile" "out/corpus/$role" "out/oracle/$profile/$role" || exit 2

if [ -z "$base_rev" ]; then
	default=$(git rev-parse --abbrev-ref origin/HEAD 2>/dev/null || echo origin/master)
	base_rev=$(git merge-base HEAD "$default") || exit 2
fi
base_sha=$(git rev-parse "$base_rev^{commit}") || exit 2

cargo build --quiet --release --bin jeer || exit 1
head_bin="$bins/head"
cp target/release/jeer "$head_bin" || exit 2

build_base_bin "$base_sha"

run_one() {
	bin=$1 corpus=$2 oracle=$3 rel=$4
	actual=$(mktemp) || exit 2
	timeout 10 "$bin" --stdin --profile gjf <"$corpus/$rel" >"$actual" 2>/dev/null
	status=$?
	if [ -e "$oracle/$rel.error" ]; then
		if [ $status -eq 2 ] && [ ! -s "$actual" ]; then verdict=match; else verdict=mismatch; fi
	elif [ $status -le 1 ] && cmp -s "$actual" "$oracle/$rel"; then
		verdict=match
	elif [ $status -eq 124 ]; then
		verdict=timeout
	elif [ $status -eq 2 ]; then
		verdict=rejected
	elif [ $status -gt 2 ]; then
		verdict=crash
	else
		verdict=mismatch
	fi
	rm -f "$actual"
	printf '%s\t%s\n' "$rel" "$verdict"
}
export -f run_one

results="$root/out/corpus-results"
mkdir -p "$results" || exit 2
for side in base head; do
	bin_var="${side}_bin"
	bin=${!bin_var}
	hash=$(sha256sum <"$bin" | cut -c1-16)
	file="$results/$role-$profile-$hash.tsv"
	if [ ! -s "$file" ]; then
		(cd "out/corpus/$role" && find . -name '*.java' | sed 's#^\./##' | LC_ALL=C sort) |
			xargs -d '\n' -P "$(nproc)" -I{} bash -c 'run_one "$@"' _ "$bin" "$root/out/corpus/$role" "$root/out/oracle/$profile/$role" {} |
			LC_ALL=C sort >"$file.tmp" || exit 2
		mv "$file.tmp" "$file"
	fi
	# A timeout in the parallel run can come from load alone, so rerun each one serially.
	if grep -q $'\ttimeout$' "$file"; then
		while IFS=$'\t' read -r rel verdict; do
			if [ "$verdict" = timeout ]; then
				run_one "$bin" "$root/out/corpus/$role" "$root/out/oracle/$profile/$role" "$rel"
			else
				printf '%s\t%s\n' "$rel" "$verdict"
			fi
		done <"$file" >"$file.tmp" || exit 2
		mv "$file.tmp" "$file"
	fi
	touch "$file" || exit 2
	printf -v "${side}_results" '%s' "$file"
done

cp "$head_results" "$results/latest-$role.tsv" || exit 2
keep_newest "$results" 20
total=$(wc -l <"$head_results")
head_match=$(grep -c $'\tmatch$' "$head_results")
base_match=$(grep -c $'\tmatch$' "$base_results")
summary=$(cut -f2 "$head_results" | sort | uniq -c | awk '{printf "%s=%s ", $2, $1}')
printf 'corpus %s (%s): %d/%d match (base %s: %d) — %s\n' "$role" "$profile" "$head_match" "$total" "${base_sha:0:7}" "$base_match" "$summary"
printf 'per-file verdicts: %s\n' "out/corpus-results/latest-$role.tsv"

regressions=$(LC_ALL=C join -t $'\t' <(grep $'\tmatch$' "$base_results" | cut -f1) <(LC_ALL=C sort "$head_results") | awk -F'\t' '$2 != "match" {print "- " $1 ": " $2}')
if [ -n "$regressions" ]; then
	echo "regressions (matched at the base, not now):"
	printf '%s\n' "$regressions" | head -50
	exit 1
fi
