# Add the benchmark

Bounded context: `scripts/` (no `src` change). Depends on tasks 216b2 and 216d.

No benchmark exists. The script compares the current tree with its merge-base, built and run on the same machine: instruction counts and bytes allocated pass or fail, wall time is compared as distributions over several runs. The requirements it reports:
- a cold single file, process startup included, under 10 ms
- the post-edit hook (format and `--check`) under 20 ms per run, with no significant p99 degradation at 64-way parallelism
- the whole dev corpus an order of magnitude faster than Spotless with a warm Gradle daemon (the oracle's setup)
- near-linear time in input size, including deep nesting, long method chains and huge files
- memory proportional to file size, with no resident process

## Done when
- The script reports each requirement above for the current tree and the merge-base
- Each requirement that fails becomes a task file named after this one (217a, ...), naming its bounded context
