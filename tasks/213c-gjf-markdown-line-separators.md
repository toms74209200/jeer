# Reject the markdown comments with a line separator GJF throws on

Bounded context: `gjf` (`src/gjf/javadoc/`, `src/gjf/visitor/declarations.rs`). Depends on tasks 213a and 213b.

`markdown::parse` returns `None` for any comment holding U+0085, U+2028 or U+2029, and the visitor turns it into `Unformatted::Deferred`, so `gjf::step` returns the file unchanged. GJF's markdown lexer throws `VerifyException` when one of them starts a word in a code span (WORD_IN_CODE_SPAN_PATTERN starts with Java's `.`, which does not match them), which Spotless reports at `LINE_UNDEFINED`, as for ``/// `a  b` `` above a class; elsewhere in a comment GJF formats them.

## Done when
- jeer rejects with the oracle's message at `LINE_UNDEFINED` exactly where GJF throws, and formats the comments holding these characters where GJF does, as oracle fixtures of our own show on both sides
- `markdown::parse` returns no `Option`, and `Stop::NotPorted` and the visitor's `Unformatted::Deferred` for a markdown comment are gone
