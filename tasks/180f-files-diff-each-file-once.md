# Show each file once in a diff, by its own path

Bounded context: `files` (`src/files/`). Depends on task 180e.

A diff that names a file twice, or by a link, does not apply:
- `jeer --diff A.java ./A.java`, a file given beside its directory, and a file reached both directly and through a linked directory give the same hunks twice, and `git apply` refuses the second
- For a link `l/L.java` to `../A.java`, the headers name the link, and both `patch -p1` and `git apply` refuse to write through it, while formatting without `--diff` writes the target

`--diff` shows a file once, where it first comes up, and names it by the path of the file itself, relative to the working directory as task 180e does it. A file outside the working directory keeps the path that leads there. Only the diff changes: formatting, `--check` and the JSON report still name every path given.

## Done when
- The diff of each case above is applied by `git apply` and `patch -p1` and gives what formatting without `--diff` gives
- The exit code is the same as before
- Small tests cover choosing the files to show from paths and their resolved forms, and `scripts/test-io.sh` applies the diff of each case
