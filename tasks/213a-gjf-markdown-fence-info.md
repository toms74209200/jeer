# Write a markdown fence's info string as GJF does

Bounded context: `gjf` (`src/gjf/javadoc/`).

`markdown::parse` (`src/gjf/javadoc/markdown.rs`) stops with `Stop::NotPorted` in `fence_info` when the decoded info string of a fenced code block holds a lone surrogate (`&#xDE00;`) together with an escape, an entity that keeps decoding over Spotless's runs, a backslash before the lone surrogate, or a backtick in a backtick fence; `gjf::step` then returns the file unchanged. The oracle instead:
- writes the lone surrogate as `?` after a backslash: `/// ```a&#92;&#xDE00;b` is written `/// ```a\?b`
- writes an info string whose decoding yields a line break (`&amp;NewLine;`, `&amp;#13;`) and rejects the result, which no longer parses: `class, interface, annotation type, enum, record, method or field expected` at line 2 when the comment opens the file
- throws `VerifyException` at `LINE_UNDEFINED` for a backtick fence whose info decodes to a backtick and a line separator (`/// ```a &#96;a &#x2028;b&#96;`)

## Done when
- Oracle fixtures of our own cover each of the three behaviours above, and jeer gives their expected output or rejection
- `fence_info` has no `Stop::NotPorted` outcome left, and the cases of `when_parse_with_a_construct_not_ported_yet_then_returns_none` that reach it are checked against the oracle's behaviour instead
