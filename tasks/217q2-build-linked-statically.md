# Link the C library statically

Bounded context: none (build configuration and `scripts/`, no `src` change).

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

- Every build of the binary that is measured or released is linked the same way: `scripts/benchmark.sh`, the build of its merge-base in `scripts/corpus-diff.sh`, and the scripts that test the binary

## Done when
- `ldd` reports the release binary as not dynamic
- `scripts/benchmark.sh` shows the p50 file's cold time at 0.90x of its merge-base or less
- The dev corpus still matches every file, and every fixture passes
