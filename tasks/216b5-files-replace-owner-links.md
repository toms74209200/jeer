# Keep the owner and the hard links of a file that is replaced

Bounded context: `files` (`src/files/disk.rs`). Depends on task 216b3.

Since task 216b3 `replace` (`src/files/disk.rs`) writes a changed file beside the target and renames it over it, which makes a new inode. Before, `std::fs::write` kept the inode, so two things were kept that are now lost:
- The owner and the group. A file whose group is another one of the user's groups ends in the user's primary group, and a file of another user formatted by root, as in a container with a mounted work tree, ends owned by root.
- The hard links. After `ln A.java B.java`, formatting `A.java` leaves `B.java` with the text from before.

The new file takes the owner and the group of the target before it replaces it. Where that is refused, and where the target has more than one link, the file is written in place instead, since no rename can keep those. A write in place can leave a half-written file when it fails, as before task 216b3, so its text is kept in the temporary file until the write is done, and the report names that file when the write fails.

## Done when
- A replaced file keeps its owner and its group, and every hard link of it reads the formatted text
- A write in place that fails reports where the whole text is kept, and a write that ends leaves no temporary file
- Medium tests in `scripts/test-io.sh` cover a file with two links, a failing write in place, and a refused change of owner through an injected system call, without depending on the user or its groups
