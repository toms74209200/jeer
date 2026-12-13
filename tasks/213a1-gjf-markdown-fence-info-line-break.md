# Write a fence info with a lone surrogate and a later line break as GJF does

Bounded context: `gjf` (`src/gjf/javadoc/`).

`fence_info` (`src/gjf/javadoc/markdown.rs`) collapses Spotless's runs over a fence info holding a lone surrogate (`&#xDE00;`) and writes their settled result, with `?` for the surrogate. When the last run's decoding yields a line break (`&amp;NewLine;`, `&amp;#13;`), it stops with `Stop::NotPorted` instead, and `gjf::step` returns the file unchanged. The oracle writes the info and reads the rest of the line as Java on the next run, with the surrogate still in the comment line:
- `/// ```a&#xDE00;&amp;NewLine;b` opening the file is rejected with `class, interface, annotation type, enum, record, method or field expected` at line 2, and `/// ```a&#xDE00;&amp;#13;b` too
- inside a class, `/// ```a&#xDE00;&amp;NewLine;b` is rejected with `<identifier> expected` at line 3, and `/// ```a&amp;NewLine;&#xDE00;b` with `illegal start of type` at line 3
- inside a class, `/// ```a&#xDE00;&amp;NewLine;int x;` is formatted, with `int x;` as a field after the comment `/// ```a?`

Writing the last run's result, with `?` for the surrogate, lets jeer's next run read the line as Java as the oracle's does.

## Done when
- `fence_info` writes the last run's result when it holds a line break, and has no `Stop::NotPorted` outcome for it
- Oracle fixtures of our own cover a rejection and a formatted field above, and jeer gives their expected output or rejection
- The cases of `when_parse_with_a_construct_not_ported_yet_then_returns_none` with a line break on a later run are checked as decoded fence infos instead
