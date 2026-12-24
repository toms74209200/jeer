# Reserve the worker's heap in one step

Bounded context: `files` (`src/files.rs`, `src/files/disk.rs`), with the allocation rows of `scripts/benchmark.py`.

`main` runs `files::run` on a thread of its own with a large stack (`STACK` in `src/files/disk.rs`). glibc gives that thread a heap that grows by one `mprotect` call per small step and is touched page by page, so a large file pays for its memory in the kernel, which no instruction count shows. Measured at a642e34e, cold, median of 40 alternating runs:

| file | wall | system time | page faults | `mprotect` calls |
|---|---|---|---|---|
| p50 (4150 bytes) | 3.86 ms | 1.54 ms | 559 | 83 |
| p90 (Files.java, 33734 bytes) | 16.47 ms | 3.46 ms | 2157 | 336 |
| p99 (ModuleDescriptor.java, 102795 bytes) | 47.08 ms | 9.42 ms | 6238 | 1097 |

A prototype allocates and frees two blocks at the start of `files::run`, in safe Rust: one just under 32 MiB, which glibc serves by `mmap` and whose release raises its thresholds for `mmap` and for trimming, then one of 24 MiB, which now comes from the thread's heap and makes it grow in one step. The output is the same for all 5717 files of the dev corpus:

| | master | prototype | mimalloc as the global allocator |
|---|---|---|---|
| cold wall p50 / p90 / p99 file | 3.86 / 16.47 / 47.08 ms | 3.52 / 14.03 / 37.99 ms | 3.97 / 14.39 / 37.18 ms |
| hook wall p50 / p90 / p99 file | 7.42 / 26.96 / 72.83 ms | 6.78 / 22.68 / 56.58 ms | 8.46 / 23.44 / 56.68 ms |
| system time, p99 file | 9.42 ms | 2.26 ms | 3.54 ms |
| page faults, p99 file | 6238 | 680 | 294 |
| peak memory, p50 / p90 / p99 file | 12.1 / 12.1 / 23.5 MiB | 12.1 / 14.6 / 26.5 MiB | 26.7 / 49.0 / 71.0 MiB |
| cold sample, instructions | 2793.0M | 2799.7M (1.002x) | 2754.7M (0.986x) |
| dev corpus, all processors, wall | 5.17 s | 5.10 s | 5.54 s |

Either block alone gives half of it (43.3 ms for the p99 file), and a second block of 8 MiB gives 40.4 ms. The gain depends on glibc: with another allocator the two lines do nothing.

The helper threads of a run over several files were measured with the second block too and gain nothing (dev corpus on all processors 5.15 s without, 5.09 s with, master 5.18 s), so only the worker reserves.

The two blocks are allocated bytes: dhat counts 58,654,718 more in every process, so the p50 file goes from 3,530,658 to 62,185,376 bytes and the rows "no regression: bytes allocated" would fail at 17.6x, and once both sides reserve they would hide a real growth behind the fixed amount. The rows keep their limit and count what a file costs: for each side, the bytes of an empty input from stdin, counted with that side's binary, are taken off each count. Measured, bytes beyond an empty input (21,328 on master, 58,676,046 with the prototype):

| file | master | prototype |
|---|---|---|
| p50 | 3,509,330 | 3,509,330 |
| p90 | 33,423,105 | 33,423,105 |
| p99 | 89,797,066 | 89,797,066 |

The instruction rows stay within their limit: cold sample 1.0024x, hook sample 1.0016x (4666.2M against 4658.7M). The growth rows of peak memory were not measured with the prototype.

- The reservation is made in `files`, where the worker's work starts, and its two sizes are named constants beside `STACK`, with the reason for each. `src/main.rs` does not change
- `scripts/benchmark.py` takes the bytes of an empty input off both sides of its allocation rows, and stops if a count is zero

## Done when
- The worker's heap grows in one step: a cold run of the p99 file of `scripts/benchmark.sh` takes fewer than 1000 page faults (6238 before)
- `scripts/benchmark.sh` shows the p99 file's cold time at 0.85x of its merge-base or less, with every judged row that passes at the merge-base still passing: the instruction rows, the allocation rows as counted above, the growth rows of peak memory
- The dev corpus still matches every file
