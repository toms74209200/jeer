# Format the files given on the command line

Bounded contexts: `io` (`src/io.rs`) and `cli` (`src/cli.rs`, `src/cli/`). This task spans two contexts; see below.

jeer reads only stdin. The whole-project scenario of the benchmark, the configuration file and the post-edit hook on a file need files and directories given as arguments: `io` reads a file or walks a directory for `.java` files, and writes a file back only when its content changed; `cli` parses the paths, plans the `io::Request`s and turns each file's outcome into a write or a report. On a syntax error a file is left untouched and the error location is reported, with the exit codes jeer already uses.

## Done when
- `jeer --profile <profile> <path>...` formats each `.java` file given or found under a given directory in place, writing only changed files
- A medium test on a temporary directory covers a file, a directory, a missing path, an unreadable directory, a syntax error and a write that must not happen
- Small tests cover parsing the paths with `--profile` and with `--stdin`

## Cannot pass on its own
The new `io::Request` forms are constructed only by `cli::plan`, so `io` cannot gain them in a task of its own without `dead_code`, and `cli` cannot plan a request `io` does not have; `src/main.rs` only forwards the plan. This is the same shape as issue #442. The worker states it and stops before touching both contexts unless the owner rules on it.
