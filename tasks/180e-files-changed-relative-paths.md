# Show the changed files relative to the working directory

Bounded context: `files` (`src/files/changed.rs`, `src/files/git.rs`). Depends on task 180b.

`--changed` joins each path git reports to the top level of the work tree, so its files have absolute paths. The list of `--check` is long to read, and the diff of `jeer --diff --changed` has headers such as `a/home/user/project/src/A.java`: `git apply` in the work tree finds no such file, and the diff applies only from `/`. The same file given as an argument gives `a/src/A.java`, which applies.

The files of `--changed` are named relative to the working directory, as if they had been given as arguments there. A file outside the working directory, when jeer runs in a directory below the top level, starts with `../`; in a diff such a path is refused by `patch` and `git apply`, as it is for an argument.

## Done when
- In the top level of a work tree, the output of `jeer --diff --changed` is applied by `git apply` and by `patch -p1` there, and `--check --changed` lists the paths as `git diff --name-only` gives them
- In a directory below it, every path leads from there to its file, through a link to the work tree too
- Small tests cover the top level, a directory below it and one beside the file, and `scripts/test-io.sh` applies the diff of a repository
