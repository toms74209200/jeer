# Format the files given on the command line

Bounded contexts: `cli` (`src/cli.rs`, `src/cli/`) and `io` (`src/io.rs`, `src/io/`), wired by `src/main.rs`. This task spans two contexts; see below.

jeer reads only stdin. The post-edit hook on a file, the configuration file of task 216c and the changed-files mode of task 191 need files given as arguments. `cli` parses `<path>...` into a plan of its own that exposes the paths as `PathBuf`s, and turns each file's bytes, or the reason it could not be read, into a report and the list of changed files with their formatted text; it writes nothing itself. `io` gains a self-contained effect that reads the given paths, one result per path, and one that writes the given texts to the given paths. `src/main.rs` wires `cli::plan`'s paths into the read, the read into `cli::run`, and `cli::run`'s changed files into the write, as it wires stdin today; no type of one context appears in the other. On a syntax error a file is left untouched and the error location is reported, with the exit codes jeer already uses.

## Done when
- `jeer --profile <profile> <file>...` formats each file given in place, writing only changed files
- A medium test on a temporary directory covers a file, a missing path, a directory given as a path (reported as unreadable), a syntax error and a write that must not happen
- Small tests cover parsing the paths with `--profile` and with `--stdin`, and the report and changed files `cli::run` returns for unchanged, changed, rejected and unreadable files

## Cannot pass on its own
The new effect is triggered only by the new command-line form, and each half's only production reader is the other half: `cli`'s paths are read only by `io`'s file read through `src/main.rs`, and `io`'s file read is called only with `cli`'s paths. Neither existing API can stand in, since `io` reads only stdin and `cli` plans only stdin, and `src/main.rs` cannot find the paths itself because the layout policy keeps it the shell that only wires `cli::plan`, `io::read`, `cli::run` and `io::write`. Landing either half first leaves it dead (the dead-code policy), and landing `cli`'s half with an error for every path would be a placeholder that does nothing real. The slice is therefore kept to the irreducible pair: paths of files in, changed files out. Directories are left to task 216b2, which needs `io` alone.
