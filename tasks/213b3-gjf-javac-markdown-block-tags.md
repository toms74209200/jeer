# Reject the `///` block tags whose content javac's doc comment parser throws on

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2.

javac's block tag parsers start a tag's content after the tag name and its arguments, in the middle of a line, and `DocCommentParser.content` calls `Markdown.update` there over the rest of the line. In the unused-imports profile, `/// @foo -\ta` above a class is rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`. In the gjf profile GJF first writes it `/// @foo - a`, which javac reads without throwing.

## Done when
- jeer runs `update` where each block tag's content starts, as javac's tag parsers find it, and rejects with the oracle's message exactly where it throws
- Oracle fixtures of our own cover both sides for each way a tag parser starts its content, and small tests check them
