# Measure what is left to the performance targets

Bounded context: none (`scripts/benchmark.sh` only). Depends on tasks 217d to 217p.

The prototypes of tasks 217e, 217f, 217g, 217j, a part of 217k, 217n and 217p, together with the mimalloc allocator, took the p99 file from 604.9M to 335.2M instructions and from 104.3 ms to 51.7 ms. The target is 50.0M and 10 ms, and guesses for the rest end at 130M to 170M.

The allocator alone gave 17% to 20% fewer instructions and 10%, 24% and 31% less time at p50, p90 and p99. It costs a dependency with C code and about three times the memory (28 to 86 MB for the p99 file). It gains less with every allocation the other tasks remove, so it is judged after them.

## Done when
- The full benchmark is run, with and without the allocator, and its table is in the pull request with a profile by stage of what remains
- Each row that still fails has either a task with a measured gain, or the measured reason why none is left
- The targets stay as they are; whether to change one is asked of a human with these numbers
