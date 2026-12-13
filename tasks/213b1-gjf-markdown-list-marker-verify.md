# Reject the markdown list items whose marker GJF's check does not find

Bounded context: `gjf` (`src/gjf/javadoc/`, `src/gjf/visitor/declarations.rs`).

MarkdownPositions looks for a list item's marker at the item's start plus commonmark's marker indent, which counts a tab's columns, not its characters, and checks it with `verify(matcher.lookingAt())` against `([-+*]|[0-9]+[.)])(?:\s|$)`. Where the check fails, Spotless reports `google-java-format(com.google.common.base.VerifyException) com.google.common.base.VerifyException (...)` at `LINE_UNDEFINED`: `/// - a` then `///   \t- b` above a class is rejected, and `/// - a` then `///  \t- b` too, while `/// - a` then `///   - b` is formatted. `markdown::parse` stops with `Stop::NotPorted` there (the marker token of `Block::Item`), and `gjf::step` returns the file unchanged.

## Done when
- `markdown::parse` returns the failed check as an outcome of its own, and the visitor turns it into a rejection with the oracle's message at `LINE_UNDEFINED`
- Oracle fixtures of our own cover both sides, and small tests check the boundary: no marker where the check looks, and a marker not followed by whitespace
- The marker token of `Block::Item` has no `Stop::NotPorted` outcome left
