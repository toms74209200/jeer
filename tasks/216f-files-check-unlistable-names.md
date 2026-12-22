# Report a file whose name cannot stand in the list of the check

Bounded context: `files` (`src/files/`). Depends on task 216d.

`--check` lists the path of each file that needs formatting, one per line. Two kinds of names, found by walking a directory, give a line that names no file:
- A name that is not UTF-8, such as the bytes `B`, 0xFF, `.java`: the byte is shown as U+FFFD
- A name with a line break, such as `a`, a newline, `b.java`: it takes two lines

A program that reads the list cannot open these. `--check` reports such a file on stderr with exit code 3 instead, with its name escaped so that every byte can be read back, and leaves it out of the list. This is what `--changed` already does with a name git reports that is not UTF-8. Formatting such a file without `--check` stays as it is.

## Done when
- Every line of the list is the path of one file that needs formatting, and a file with one of the names above is reported with the exit code of an internal error
- A file with such a name that needs no formatting is not reported
- Small tests cover both kinds of names and an ordinary one, and `scripts/test-io.sh` covers a walked directory with them where the file system takes such names
