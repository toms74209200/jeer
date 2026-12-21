# Format the `.java` files under the directories given on the command line

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on task 216b1.

After task 216b1 a directory given as a path is reported as unreadable. The whole-project scenario of the benchmark needs a directory: the side-effect module of `files` walks a directory it is given for its `.java` files and reads each, so `src/main.rs`, the argument parse and the verdicts are unchanged and each file found is judged as a file given one by one.

## Done when
- `jeer --profile <profile> <path>...` formats each `.java` file given or found under a given directory in place, writing only changed files, and ignores other files under a directory
- A medium test on a temporary directory covers a directory, a nested directory, a non-`.java` file under it and an unreadable directory
