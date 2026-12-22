# Report stdin as JSON through the outcome of cli

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on task 180c.

Since task 180a the arguments of `--stdin` are read in two ways: by `cli`, and by `files` for `--format=json`. With the location of task 180c the JSON report wraps `cli`'s outcome as the plain `--check` does, and the second way goes.

## Done when
- The arguments of `--stdin` are read by `cli` alone, and an error in them has the same message with and without `--format=json`
- The JSON document for stdin is the same as before
