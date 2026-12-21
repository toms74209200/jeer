# Follow the links to directories under a walked directory

Bounded context: `files` (`src/files.rs`, `src/files/`). Depends on task 216b2.

Since task 216b2 the side-effect module of `files` lists a directory given on the command line through `std::fs::metadata`, which follows a link, but tells the entries of a walked directory apart with `DirEntry::file_type`, which does not. A link to a directory given as a path is walked, while the same link found inside a walked directory is taken for a file and its `.java` files are skipped without a word. The walk follows a link to a directory wherever it is found, and stops at a directory it is already inside, so a link back to an ancestor ends the walk instead of looping.

## Done when
- A link to a directory is walked alike whether it is given or found under a walked directory, and a cycle of links ends with each `.java` file judged once along each path, with no endless walk
- Small tests cover the walk of a link to a directory and of a cycle through an injected listing, and a medium test on a temporary directory covers a link to a directory under a walked directory where the platform lets the test create one, without depending on the user's permissions
