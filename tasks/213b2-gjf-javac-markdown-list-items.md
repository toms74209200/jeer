# Reject the `///` comments whose list items javac's doc comment parser throws on

Bounded context: `gjf` (`src/gjf/unused_imports.rs`, `src/gjf/unused_imports/`, `src/gjf/javadoc/`). Depends on task 213b0.

RemoveUnusedImports, which runs on GJF's output in the gjf profile and on the input in the unused-imports profile, has javac parse each declaration's doc comment. For a `///` comment, `DocCommentParser.Markdown.update` runs at each line start. At a list marker it counts the columns of the whitespace after the marker with tab stops of 4 and calls `line.substring` with that count, which goes past the line's end when a tab precedes short content. Spotless reports `google-java-format(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED` (`removeUnusedImports(...)` in the unused-imports profile):
- `/// -\ta` above a class or a method throws, and `/// -\tab` does not; `/// 1.\t\ta` throws with `Range [8, 5) out of bounds for length 5`, and `/// 1.\ta` does not
- the line is examined against javac's open containers and leaf block: inside a fenced code block (`/// ~~~` then `/// -\ta`) or an indented code block it is not; after a closed fence, in an unterminated code span, and after a paragraph line it is
- javac reads the comment it attaches (task 213b0), without `///` and without the run's common indentation (`///   -\ta` then `///  b` does not throw); a local variable's doc comment is not parsed
- javac skips a marker by reading the comment's characters up to a space or tab, not the line's. On a line where it reads a nested marker twice (`/// - - a`) it reads on into the next lines and counts their characters: `/// - - a` then `/// bb\t\tc` throws with `Range [12, 5) out of bounds for length 5`, and `/// - - a` then `/// b\tc` does not (the unused-imports fixtures `javadoc-markdown-nested-marker-next-line-throws`, skipped until this task, and `javadoc-markdown-nested-marker-next-line`). When no space or tab follows before the comment's end (`/// - - a` as its last line), javac loops forever and the oracle hangs

`markdown::parse` stops with `Stop::NotPorted` for a bullet followed by a tab, so `gjf::step` returns these files unchanged. GJF formats the ones javac does not throw on (`/// -\tab` as is, `///   -\ta` then `///   b` as `/// -\ta b`), and jeer's writer gives that output once the stop is gone; `/// 1.\t\ta` is formatted by jeer today where the oracle rejects it.

A block tag's content starts mid-line, where javac calls `update` again; that is task 213b3.

## Done when
- Unused import removal runs javac's line kinds and `update` over the lines of each declaration's doc comment, reading on past a line end as javac does, and rejects with the oracle's message at `LINE_UNDEFINED` exactly where it throws
- Where javac would loop forever, jeer rejects at `LINE_UNDEFINED` with the message `javac's doc comment parser does not terminate on this list marker`, since no oracle output exists; a small test pins it
- The skip marker of `javadoc-markdown-nested-marker-next-line-throws` is gone
- `markdown::parse` has no `Stop::NotPorted` outcome for a bullet followed by a tab
- Oracle fixtures of our own in the gjf and unused-imports tables cover both sides of each condition above, and small tests check the boundaries
