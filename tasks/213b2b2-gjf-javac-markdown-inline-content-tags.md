# Run javac's line start update through the `///` inline tags read as content

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b1.

`{@summary}` and `{@return}` are read with `inlineContent`: `skipWhitespace` reads on across line breaks without `update`, then `content(Phase.INLINE)` calls `initMarkdownLine` where the content starts, in the middle of a line, and at each line start inside the tag. That loop counts unmatched `{` that open no tag, ends at the `}` that closes the tag, reads nested inline tags with their own parsers, does not end at an `@` at a line start, skips code spans with `Markdown.skipCode`, and reads to the comment's end when unterminated. In the unused-imports profile, `/// {@summary -\t}`, `/// {@summary` then `/// -\t}`, and `/// {@summary a` then `/// -\t}` above a class are rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`, while `/// {@summary a` then `/// -\ta}` is kept.

## Done when
- The scan reads `{@summary}` and `{@return}` as `inlineContent` does, runs `update` where their content starts and at each line start inside them, and goes on past them
- Oracle fixtures of our own in the unused-imports table cover a list marker line where the content starts, at a line start inside it, past a nested brace and inside a nested tag, on both sides, and small tests check each arm
