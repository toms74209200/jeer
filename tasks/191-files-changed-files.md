# Format only the files git reports as changed

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on task 216b1.

A mode processes only the `.java` files that `git diff` reports, for the working tree and index against HEAD or against a given revision, and writes them back in place as task 216b1 does, never writing broken output. `files` owns the whole mode: its argument parse recognizes the mode and its revision as a form of its plan, its side-effect module runs git for the revision and passes the changed `.java` paths to the read, format and write of task 216b1, and `src/main.rs` is unchanged since it already wires `files::plan` and `files::run`.

## Done when
- The mode formats only the changed `.java` files, for both forms, and a syntax error leaves the file untouched and is reported with its location and exit code
- A medium test on a temporary git repository covers modified, added, deleted and renamed files, and paths outside the repository root
- Small tests cover parsing the mode and its revision
