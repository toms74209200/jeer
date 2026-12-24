# Link the C library statically

Bounded context: none (build configuration and `scripts/`, no `src` change). Depends on task 217q1, which changes the same allocation rows of the benchmark.

The binary calls `malloc`, `free`, `memcpy` and `memcmp` of the shared C library through the procedure linkage table, and the loader resolves the library at each start. With `-Ctarget-feature=+crt-static` both go away. The instruction counts hardly move, the time does. Measured at a642e34e on this machine (i7-8700B, glibc 2.41), median of 40 alternating runs, the same output for all 5717 files of the dev corpus:

| | master | static | task 217q1's prototype | both |
|---|---|---|---|---|
| cold wall, p50 file | 3.85 ms | 3.24 ms | 3.50 ms | 2.79 ms |
| cold wall, p90 file | 16.53 ms | 14.75 ms | 14.06 ms | 12.42 ms |
| cold wall, p99 file | 47.59 ms | 42.95 ms | 37.55 ms | 33.75 ms |
| hook wall, p50 / p90 / p99 file | 7.42 / 26.96 / 72.83 ms | 6.35 / 23.76 / 66.12 ms | 6.78 / 22.68 / 56.58 ms | 5.51 / 19.86 / 50.72 ms |
| dev corpus on one processor, CPU | 22.22 s | 20.18 s | 21.69 s | 19.91 s |
| cold, p50 / p90 / p99 file, instructions | 6.83M / 73.44M / 225.02M | 6.54M / 73.11M / 223.86M | 6.70M / 74.20M / 226.29M | 6.45M / 73.73M / 224.60M |
| binary | 6254376 bytes | 7293776 bytes | | 7294952 bytes |

A loop of this machine shows where it comes from: appending 16 bytes to a vector takes 9.6 ns in a dynamic binary and 2.9 ns in a static one, a box and its drop 22.5 ns and 10.1 ns. A program that only returns starts in 1.03 ms dynamic and 0.75 ms static. How much of it another kernel or processor gives is not measured.

A binary without position independence (`-Crelocation-model=static`, still dynamic) gave less (42.57 ms for the p99 file) and is not part of this task.

Two things of the benchmark depend on the linking:

- The merge-base is built in a worktree of its own commit, so a setting checked in as `.cargo/config.toml` (`rustflags` of the target) links each side as its own tree says. Measured: with that file `ldd` says "statically linked" and the binary has 7294024 bytes. In the pull request of this task the merge-base is therefore still dynamic, and that run of the benchmark is the comparison of static against dynamic; later runs compare static with static
- dhat counts nothing in a static binary, since valgrind cannot replace a `malloc` that is linked in: 0 bytes in 0 blocks for the p50 file, with `--soname-synonyms=somalloc=NONE` as well (measured, with the symbols of `malloc` in the binary), against 3,530,658 bytes in a dynamic one. The row would pass without measuring. The bytes a run allocates do not depend on the linking, so the allocation rows are counted on a dynamic build of each side: `RUSTFLAGS=-Ctarget-feature=-crt-static` with a target directory of its own overrides the checked-in setting (measured: `ldd` lists `libc.so.6`, dhat counts again)

The rows of peak memory are read from `wait4` and need no change: 22.5 MiB static against 23.5 MiB dynamic for the p99 file.

- The setting is checked in, so that every script that builds the binary links it the same way with no change of its own
- `scripts/benchmark.sh` and the build of the merge-base in `scripts/corpus-diff.sh` build a second, dynamic binary of each side for the allocation rows

## Done when
- `ldd` reports the release binary as not dynamic
- The benchmark run of this task's pull request, whose merge-base is still linked dynamically, shows the p50 file's cold time at 0.90x of its merge-base or less
- The allocation rows still measure: both sides report more than zero bytes, counted on dynamic builds, and the benchmark stops if a count is zero
- The dev corpus still matches every file, and every fixture passes
