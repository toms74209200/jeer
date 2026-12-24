# Build the measured binary with profile-guided optimization

Bounded context: none (`scripts/`, no `src` change). Depends on task 217q2, whose build it extends, and on tasks 217q3 to 217q5, whose code the profile is made from.

The release profile has fat LTO and one codegen unit, and the compiler still lays out and inlines the code without knowing which paths run. Measured at a642e34e: an instrumented build (`-Cprofile-generate`), run over 114 files of the dev corpus that `scripts/benchmark.sh` does not sample (every 50th by size from the 25th: each from stdin, then all in place, then all with `--check`), its profiles merged with the `llvm-profdata` of the toolchain's `llvm-tools-preview`, and a build with `-Cprofile-use`. The output is the same for all 5717 files of the dev corpus:

| | master | with the profile |
|---|---|---|
| cold sample, instructions | 2793.0M | 2478.1M (0.887x) |
| cold p50 / p90 / p99 | 6.80M / 73.47M / 224.70M | 6.21M / 67.44M / 201.40M |
| cold wall, p50 / p90 / p99 file, median of 40 | 3.86 / 16.47 / 47.08 ms | 3.38 / 14.82 / 41.75 ms |
| binary | 6254376 bytes | 5935456 bytes |

On top of the prototypes of tasks 217q1 and 217q3 to 217q5 together it gives 2440.1M to 2134.0M (0.875x), cold p90 58.33M to 53.09M, hook p90 90.37M to 82.06M. Linked statically as in task 217q2 as well, the p50, p90 and p99 files take 2.53, 9.71 and 28.22 ms cold (master 3.85, 16.53 and 47.59 ms) and the dev corpus 16.41 s of CPU on one processor (master 22.22 s).

It costs two builds and a training run instead of one build (about five minutes here instead of under two), and the build needs the fetched dev corpus. Other target CPUs were measured too and are not part of this task: `-Ctarget-cpu=x86-64-v3` gives 0.964x alone.

- The files that train the profile are not the files the benchmark samples
- `scripts/benchmark.sh` builds both of its binaries the same way, so that its rows of regression compare like with like

## Done when
- One script builds the binary with a profile made from dev corpus files that the benchmark does not sample, and `scripts/benchmark.sh` measures binaries built by it, the merge-base's included
- `scripts/benchmark.sh` shows the cold sample of that binary at 0.90x of the build without a profile or less
- The dev corpus still matches every file with that binary
