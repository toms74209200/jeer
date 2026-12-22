# Format the files of a run on every processor

Bounded context: `files` (`src/files/disk.rs`). Depends on task 217a.

`scripts/benchmark.sh` asks for the whole dev corpus at least 10 times as fast as Spotless with a warm Gradle daemon. Both format the same 5717 files in place and give the oracle's output. The least of three alternating runs, on 12 processors with a load average between 1.0 and 3.3:

| | wall | CPU |
|---|---|---|
| Spotless, every task rerun | 76.0 s | 97.0 s |
| jeer | 70.5 s | 70.5 s |
| ratio | 1.08x | 1.38x |

Wall and CPU time of jeer are equal: `judge_each` formats one file after the other on one thread, so 11 of the 12 processors stay idle. The work for one file is in `parser` (47.5% of the instructions of every 50th file by size), `gjf` and `lexer`, which tasks 217a, 217b and 217e reduce.

The benchmark judges the ratio of the CPU times, since load changes the wall time much more. Threads do not lower the CPU time, so its row passes only with those tasks; this one shortens the wall time, which the benchmark shows beside it.

## Done when
- jeer formats the files of a run on as many threads as there are processors, each with the stack one file has today
- The output, the order of the messages and the reports, and the exit code are the same as before, also with a rejected file, a file that cannot be read and one given twice
- On 12 processors with a load average near 1, the wall time of the whole dev corpus that `scripts/benchmark.sh` shows is at most a fifth of that of the merge-base, and no row regresses
