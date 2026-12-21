# Print the changes as a unified diff

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on task 216d. Like `--check`, it wraps `cli`'s outcome for stdin and the verdicts of the files.

`--diff` prints, for stdin or for the files of task 216b1, the formatting changes as a unified diff and writes nothing; a rejected input is reported with its location as in `--check`. The exit codes are those of `--check`.

## Done when
- `--diff` prints a unified diff that `patch` applies to give the formatted output, and nothing for an unchanged input
- Small tests cover an unchanged, a changed and a rejected input, a change at the start and the end of a file, and a file without a final newline
