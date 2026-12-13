# Run javac's line start update through the `///` block tags that read a Java identifier

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b3b.

`@param` runs `skipWhitespace`, reads an optional `<`, a Java identifier (`identifier`: `skipWhitespace`, then `Character.isJavaIdentifierStart` and `isJavaIdentifierPart`, with the start class task 213b3b brings into `gjf` and a part class this task generates beside it with its first reader), and after a `<` a `>`, then runs `skipWhitespace` and reads its description with `blockContent`. `@serialField` reads an identifier, runs `skipWhitespace`, reads a reference with `reference(MEMBER_DISALLOWED)`, and reads its description with `blockContent` only when whitespace follows; otherwise `blockTags` goes on only if an `@` follows. A missing identifier throws `dc.identifier.expected` and a missing `>` throws `dc.gt.expected`, after which `blockTag` reads the content with `blockContent` from where the parser stopped. In the unused-imports profile, `/// @param a$-\ta` above a class is rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`.

Until this task `@param` is not in the block tag table (`BLOCKS` in `src/gjf/unused_imports/doc_comment_parser.rs`), so the scan reads it as an unknown tag, with `blockContent` right after the name. That keeps some inputs the oracle rejects, such as `/// @param a -\ta` and `/// @param` then `///     -\ta`, but rejects none the oracle keeps. This task adds `@param` to the table with its reader.

## Done when
- The scan reads these tags as their parsers do, with javac's Java identifier start and part classes, and runs `update` where their content starts, including after each throw
- The scan no longer stops at a block tag, other than at a signature whose verdict needs `JavacParser` (task 213b2b5b)
- Oracle fixtures of our own in the unused-imports table cover a list marker line after each tag's arguments, after an identifier part that only Java identifiers allow, and after each throw, on both sides, and small tests check each arm
