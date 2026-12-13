# Run javac's line start update through the `///` index tags

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b2.

`{@index}` reads its term with `quotedString` or `inlineWord`, which read on across line breaks without `Markdown.update` and give up at an `@` at a line start, and its description with `inlineContent` as in task 213b2b2. A missing term throws `dc.no.content`, and the body's content loop resumes where the term reader stopped. In the unused-imports profile, `/// {@index a -\t}` above a class is rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`.

## Done when
- The scan reads `{@index}` as its parser does, with `quotedString` and `inlineWord`, and runs `update` where javac runs it in its description and after the tag
- Oracle fixtures of our own in the unused-imports table cover a list marker line inside a quoted and a bare term, in the description and after a term reader gives up, on both sides, and small tests check each arm
