# Format only the files git reports as changed

Bounded contexts: `io` (`src/io.rs`) and `cli` (`src/cli.rs`, `src/cli/`). Depends on task 216b. This task spans two contexts; see below.

A mode processes only the `.java` files that `git diff` reports, for the working tree and index against HEAD or against a given revision, and writes them back in place as task 216b does, never writing broken output. `io` runs git and reads the files; `cli` parses the mode and plans the request.

## Done when
- The mode formats only the changed `.java` files, for both forms, and a syntax error leaves the file untouched and is reported with its location and exit code
- A medium test on a temporary git repository covers modified, added, deleted and renamed files, and paths outside the repository root
- Small tests cover parsing the mode and its revision

## Cannot pass on its own
The new `io::Request` form is constructed only by `cli::plan`, so `io` cannot gain it in a task of its own without `dead_code`, and `cli` cannot plan a request `io` does not have; this is the shape of task 216b and of issue #442. The worker states it and stops before touching both contexts unless the owner rules on it.
