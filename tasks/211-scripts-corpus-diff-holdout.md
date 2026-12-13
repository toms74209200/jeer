# Run the holdout corpus when asked for it

Bounded context: `scripts/` (`scripts/corpus-diff.sh`, no `src` change).

`scripts/corpus-diff.sh holdout` reports the dev corpus. The script shifts its arguments away while it parses them, then re-runs itself under `flock` with `"$0" "$@"`, so the locked run gets no arguments and falls back to `dev` (and to the default base when `--base` was given). Run with `CORPUS_LOCKED=1` already set, the parse is not repeated and the holdout runs: 2494/2494 match at 33658f3.

## Done when
- `scripts/corpus-diff.sh holdout` reports the holdout corpus and `--base <rev>` is honoured, whether or not `CORPUS_LOCKED` is set
- `scripts/corpus-diff.sh` with no argument still reports the dev corpus
