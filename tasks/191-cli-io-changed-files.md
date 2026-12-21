# Format only the files git reports as changed

Bounded contexts: `cli` (`src/cli.rs`, `src/cli/`) and `io` (`src/io.rs`, `src/io/`), wired by `src/main.rs`. Depends on task 216b1. This task spans two contexts; see below.

A mode processes only the `.java` files that `git diff` reports, for the working tree and index against HEAD or against a given revision, and writes them back in place as task 216b1 does, never writing broken output. `cli` parses the mode and its revision into a plan of its own that exposes the revision as a `String`; `io` gains a self-contained effect that runs git for a given revision and returns the changed `.java` paths. `src/main.rs` wires the revision into that effect and the paths into the file read and write of task 216b1, so `cli::run` and the read and write are reused unchanged.

## Done when
- The mode formats only the changed `.java` files, for both forms, and a syntax error leaves the file untouched and is reported with its location and exit code
- A medium test on a temporary git repository covers modified, added, deleted and renamed files, and paths outside the repository root
- Small tests cover parsing the mode and its revision

## Cannot pass on its own
Running git is a new effect triggered only by the new mode, and each half's only production reader is the other half: `cli`'s revision is read only by `io`'s git effect through `src/main.rs`, and the git effect is called only with that revision. No existing API stands in, since after task 216b1 `cli` plans only stdin and paths and `io` only reads and writes files, and `src/main.rs` cannot parse the mode itself because the layout policy keeps it the shell. Landing either half first leaves it dead (the dead-code policy). Splitting the revision form from the HEAD form does not help: the revision is a parameter of both halves at once, so it would be a second two-context step.
