# Print the changes as a unified diff

Bounded context: `cli` (`src/cli.rs`, `src/cli/`). Depends on task 216d.

`--diff` prints, for stdin or for the files of task 216b1, the formatting changes as a unified diff and writes nothing; a rejected input is reported with its location as in `--check`. The exit codes are those of `--check`.

## Done when
- `--diff` prints a unified diff that `patch` applies to give the formatted output, and nothing for an unchanged input
- Small tests cover an unchanged, a changed and a rejected input, a change at the start and the end of a file, and a file without a final newline
