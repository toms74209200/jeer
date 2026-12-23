# Build the release binary with link-time optimization

Bounded context: the build (`Cargo.toml`); no file of `src/` changes.

Measured for `lto = "fat"` with `codegen-units = 1`: 3% fewer instructions, 5% to 7% less time, about twice the build time. `panic = "abort"` gave no less time and changes how an internal error ends, so it stays out.

Numbers are instructions (callgrind) at master 3c3081ab, for the p50, p90 and p99 file of `scripts/benchmark.sh` (18.1M, 206.3M, 604.9M cold) and for every 50th dev corpus file by size (7474M). "Measured" means a throwaway prototype whose output matched the oracle on the whole dev corpus; "guessed" means read off the profile.

## Done when
- The release profile sets both; the build times before and after are in the pull request
- `scripts/benchmark.sh` reports fewer instructions than the merge-base in the cold and hook samples and no regression in any other row; the pull request gives the wall times beside the counts
- The dev corpus still matches every file, and every fixture passes, those of rejected files with their messages included
