# Take the changed files git reports whose names are not UTF-8

Bounded context: `files` (`src/files/changed.rs`, `src/files/git.rs`). Depends on tasks 216h and 216i.

`--changed` ends with exit code 3 when git reports one path that is not UTF-8, such as the bytes `B`, 0xFF, `.java`, and formats or checks none of the other files. The same file given as an argument is formatted since task 216h. git gives the names as bytes, ended by NUL, so a path can keep them.

## Done when
- `--changed` handles a file with such a name as if it had been given as an argument, together with the other changed files, and the error for it is gone from `changed.rs`
- The top level of the work tree may hold such bytes too
- Small tests cover names and a top level that are not UTF-8, and `scripts/test-io.sh` a repository with such a file next to an ordinary one where the file system takes the name
