# Link the C library statically

Bounded context: none (build configuration and `scripts/`, no `src` change).

The binary calls `malloc`, `free`, `memcpy` and `memcmp` of the shared C library through the procedure linkage table, and the loader resolves the library at each start. With `-Ctarget-feature=+crt-static` both go away. The instruction counts hardly move, the time does. Measured at 4cb5aaa1 on this machine (i7-8700B, glibc 2.41), median of 200 alternating runs for the files, least of 5 for the corpus, with the files behind the quantiles of the benchmark's cold sample:

| | master | static | |
|---|---|---|---|
| cold wall, p50 file | 3.33 ms | 2.93 ms | 0.88x |
| cold wall, p90 file | 12.68 ms | 11.55 ms | 0.91x |
| cold wall, p99 file | 35.73 ms | 33.05 ms | 0.93x |
| hook wall, p50 / p90 / p99 file | 5.89 / 20.01 / 52.39 ms | 5.08 / 18.06 / 48.28 ms | 0.86x / 0.90x / 0.92x |
| dev corpus on one processor, CPU | 19.80 s | 18.34 s | 0.93x |
| cold, p50 / p90 / p99 file, instructions | 5.7M / 58.2M / 203.2M | 5.5M / 57.8M / 202.3M | |
| binary | 6256560 bytes | 7295976 bytes | |

A loop of this machine, measured at a642e34e, shows where it comes from: appending 16 bytes to a vector takes 9.6 ns in a dynamic binary and 2.9 ns in a static one, a box and its drop 22.5 ns and 10.1 ns. A program that only returns starts in 1.03 ms dynamic and 0.75 ms static. How much of it another kernel or processor gives is not measured.

A binary without position independence (`-Crelocation-model=static`, still dynamic) is not part of this task.

Two things of the benchmark depend on the linking:

- The merge-base is built in a worktree of its own commit, so a setting checked in as `.cargo/config.toml` (`rustflags` of the target) links each side as its own tree says. Measured: with that file `ldd` says "statically linked" and the binary has 7295976 bytes. In the pull request of this task the merge-base is therefore still dynamic, and that run of the benchmark is the comparison of static against dynamic; later runs compare static with static
- dhat counts nothing in a static binary, since valgrind cannot replace a `malloc` that is linked in: 0 bytes in 0 blocks for the p50 file, with `--soname-synonyms=somalloc=NONE` as well (measured, with the symbols of `malloc` in the binary), against 61,435,811 bytes in a dynamic one, most of them the heap that jeer reserves at its start. The benchmark stops at a count of zero, so it could not run at all. The bytes a run allocates do not depend on the linking, so the allocation rows are counted on a dynamic build of each side: `RUSTFLAGS=-Ctarget-feature=-crt-static` with a target directory of its own overrides the checked-in setting (measured: `ldd` lists `libc.so.6`, dhat counts again)

The rows of peak memory are read from `wait4` and need no change: 27.6 MiB static against 28.6 MiB dynamic for the p99 file.

- The setting is checked in, so that every script that builds the binary links it the same way with no change of its own
- `scripts/benchmark.sh` and the build of the merge-base in `scripts/corpus-diff.sh` build a second, dynamic binary of each side for the allocation rows

## Done when
- `ldd` reports the release binary as not dynamic
- The benchmark run of this task's pull request, whose merge-base is still linked dynamically, shows the p50 file's cold time at 0.90x of its merge-base or less
- The allocation rows still measure: both sides report more than zero bytes, counted on dynamic builds, and the benchmark stops if a count is zero
- The dev corpus still matches every file, and every fixture passes
