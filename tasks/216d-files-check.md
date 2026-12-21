# Report the files that need formatting without writing them

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on task 216b1.

The post-edit hook formats and checks a file; CI checks without writing. `--check` reports, for the files of task 216b1, which files need formatting and which are rejected with their location, and writes nothing, with distinct exit codes for already formatted, changed, syntax error and internal error. The check wraps the run of task 216b1 (composition): the verdicts are reported instead of written. Stdin, which `cli` owns, keeps printing the formatted output.

## Done when
- `--check` writes no file and no formatted output, and exits with the code of the worst outcome
- Small tests cover each outcome's report and exit code, and a medium test covers `--check` over files
