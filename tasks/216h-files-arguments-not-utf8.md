# Accept a path argument that is not UTF-8

Bounded context: `files` (`src/files.rs`, `src/files/`), with the call in `src/main.rs`. Depends on task 216f.

`main` reads the command line with `std::env::args()`, which panics on an argument that is not UTF-8. So `jeer --profile gjf` with a path such as the bytes `B`, 0xFF, `.java`, which a shell gives for `*.java`, ends with a panic and exit code 101, and formats none of the other files. The same file is formatted when its directory is given.

`files` plans from the arguments as the system gives them. A path keeps its bytes. An option, a profile and a revision have to be UTF-8, and one that is not is an argument error that shows it escaped. The arguments that `files` hands to `cli` are text by then, so `cli` is unchanged.

## Done when
- A path that is not UTF-8 is formatted, or reported by `--check` as task 216f does it, together with the other files given
- Any other argument that is not UTF-8 is a usage error with its exit code, and no argument makes jeer panic
- Small tests cover each kind of argument with bytes that are not UTF-8, and `scripts/test-io.sh` covers such a path next to an ordinary one where the file system takes the name
