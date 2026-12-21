# Report the check as JSON

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on task 216d. Like `--check`, it wraps `cli`'s outcome for stdin and the verdicts of the files.

Agents and CI read the check's result by machine. `--check --format=json` reports, for stdin or for the files of task 216b1, the inputs needing formatting with their changed line ranges, and the rejected inputs with their syntax error location and message, and writes nothing. The exit codes are those of `--check`.

## Done when
- `--check --format=json` prints one JSON document over every input, and `--format` without `--check` or with an unknown value is an argument error
- Small tests cover the report of an unchanged, a changed and a rejected input, the changed ranges, and the exit code of each
