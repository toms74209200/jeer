# Build the measured binary with profile-guided optimization

Bounded context: none (`scripts/`, no `src` change). Depends on task 217q2, whose build it extends, and on tasks 217q3 to 217q5, whose code the profile is made from.

The release profile has fat LTO and one codegen unit, and the compiler still lays out and inlines the code without knowing which paths run. Measured at 2690349a, with glibc linked statically on both sides: an instrumented build (`-Cprofile-generate`), run over 114 files of the dev corpus that `scripts/benchmark.sh` does not sample (every 50th by size from the 25th: each from stdin, then all in place, then all with `--check`), its profiles merged with the `llvm-profdata` of the toolchain's `llvm-tools-preview`, and a build with `-Cprofile-use`:

| | master | with the profile |
|---|---|---|
| cold sample, instructions | 2426.3M | 2124.7M (0.876x) |
| cold p50 / p90 / p99 | 5.5M / 57.8M / 202.2M | 4.9M / 52.8M / 177.4M |
| hook sample, instructions | 4031.7M | 3527.8M (0.875x) |
| hook p50 / p90 / p99 | 10.1M / 89.6M / 288.1M | 9.3M / 81.6M / 255.5M |
| cold wall, p50 / p90 / p99 file, median of 40 | 3.12 / 11.84 / 33.77 ms | 2.91 / 10.81 / 30.05 ms |
| binary | 7295976 bytes | 6996592 bytes |

It costs two builds and a training run instead of one build (a little over three minutes here instead of about one and a half), and the build needs the fetched dev corpus. The static linking is a setting of `.cargo/config.toml` that the variable `RUSTFLAGS` replaces, so the flags of the profile must reach the compiler another way. Other target CPUs are not part of this task.

- The files that train the profile are not the files the benchmark samples
- The dynamic binaries that task 217q2 builds for the allocation rows need no profile: the bytes a run allocates do not depend on it
- `scripts/benchmark.sh` builds each side as its own tree says: with the tree's build script when it has one, with a plain `cargo build --release` otherwise. Later runs then compare profile with profile, each trained on its own code, and the run of this task's pull request, whose merge-base has no such script, compares a build with a profile against one without

## Done when
- One script builds the binary with a profile made from dev corpus files that the benchmark does not sample, and `scripts/benchmark.sh` measures the binary built by it, and builds the merge-base with the merge-base's own script when it has one
- The benchmark run of this task's pull request, whose merge-base is built without a profile, shows the cold sample at 0.90x of its merge-base or less
- The dev corpus still matches every file with that binary
