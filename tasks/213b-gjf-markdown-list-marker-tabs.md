# Reject the markdown list markers GJF throws on

Bounded context: `gjf` (`src/gjf/javadoc/`).

`markdown::parse` stops with `Stop::NotPorted` for a list marker followed by a tab, a marker not followed by whitespace, and a list item opened after a tab, and `gjf::step` returns the file unchanged. The oracle rejects these files at `LINE_UNDEFINED`:
- `/// -\ta` above a class: javac's doc comment parser (`Markdown.update`, run by RemoveUnusedImports on each declaration's `///` comment) takes the columns after the marker with tab stops and calls `substring` past the line's end, so Spotless reports `google-java-format(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3`; `/// -\tab` stays in range
- `/// - a` then `///   \t- b`: MarkdownPositions' `verify(matcher.lookingAt())` does not find the marker where it looks (its start plus the marker indent in columns, which the tab shifts), so Spotless reports `google-java-format(com.google.common.base.VerifyException) com.google.common.base.VerifyException`

## Done when
- jeer runs javac's container and list marker logic over the lines of each declaration's `///` comment and rejects with the oracle's message at `LINE_UNDEFINED` exactly where it throws, and rejects where MarkdownPositions' check throws
- Oracle fixtures of our own cover both sides of each condition, and small tests check the boundary between them
- The list marker paths of `markdown::parse` have no `Stop::NotPorted` outcome left
