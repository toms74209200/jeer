# Write each changed file through a temporary file

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on task 216b1.

Since task 216b1 the side-effect module of `files` writes a changed file with `std::fs::write`, which truncates the file before writing: a write that fails halfway leaves the file corrupt. It writes the formatted text to a temporary file beside the target instead and renames it over the target, so a failure leaves the original intact and removes the temporary file. The medium test of the write failure then no longer relies on the running test binary being busy: a directory in place of the temporary file's path makes the write fail for any user, root included.

## Done when
- A changed file is replaced only by a complete formatted text; a failed write leaves the file and its directory as they were, and is reported with exit code 3
- A medium test on a temporary directory covers a successful replacement and a failure provoked independently of the user's permissions
