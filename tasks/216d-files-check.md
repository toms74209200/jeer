# Report the files that need formatting without writing them

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on task 216b1.

The post-edit hook formats and checks a file; CI checks without writing. `--check` reports, for stdin or for the files of task 216b1, which inputs need formatting and which are rejected with their location, and writes nothing, with distinct exit codes for already formatted, changed, syntax error and internal error. `files` owns the flag: since task 216b1 it wraps `cli`'s plan and run for stdin, so the check wraps `cli`'s outcome for stdin and the verdicts of the files instead of writing them (composition), and `cli` is unchanged.

## Done when
- `--check` writes no file and no formatted output, and exits with the code of the worst outcome
- Small tests cover each outcome's report and exit code, and a medium test covers `--check` over files
