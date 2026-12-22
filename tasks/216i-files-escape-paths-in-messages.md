# Show a path in every message so that it names its file

Bounded context: `files` (`src/files/`). Depends on task 216h.

The messages about a rejected file, an unreadable one, one that cannot be written, and an unreadable or invalid configuration show the path with `display()`. For a path that is not UTF-8 or holds a line break, the message names no file: the byte becomes U+FFFD, and the line break splits the message, whose second line then reads as one about another file. Since task 216f the check escapes such a path in its own report only.

Every message shows such a path escaped as task 216f does it. Any other path stays as it is, so that a name such as `日本.java` remains readable.

## Done when
- A message about a file takes one line, and a path that is not UTF-8 or holds a line break is shown escaped in it, with and without `--check`
- Paths without either are shown as before
- Small tests cover both kinds of names in a message for a rejected, an unreadable and an unwritable file and for both messages about a configuration, and `scripts/test-io.sh` covers a rejected one where the file system takes the name
