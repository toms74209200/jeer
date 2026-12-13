# Write a backtick fence's info that decodes to a backtick as GJF does

Bounded context: `gjf` (`src/gjf/javadoc/`).

`fence_info` (`src/gjf/javadoc/markdown.rs`) stops with `Stop::NotPorted` for a backtick fence whose info holds a backtick on some run of its decoding, and `gjf::step` returns the file unchanged. GJF writes the decoded info after the fence on that run; on the next run commonmark no longer reads the line as a fence but as a paragraph, and Spotless's runs settle there. Inside a class, `/// ```a&#96;b` is written as the paragraph `` /// ```a`b ``, a blank line, and an empty fence `` /// ``` `` closed by `` /// ``` ``; jeer's next run already reads the written line as that paragraph.

A backtick fence whose info decodes to a backtick and a line separator (`/// ```a &#96;a &#x2028;b&#96;`) is rejected by the oracle with `VerifyException` at `LINE_UNDEFINED` on its next run, where the line separator starts a word in a code span; that rejection is task 213c's.

## Done when
- `fence_info` writes the first run's result for a backtick fence whose info holds a backtick on some run, as for any info without a lone surrogate, and has no `Stop::NotPorted` outcome for it
- An oracle fixture of our own covers `/// ```a&#96;b` inside a class, and jeer gives its expected output
- With a lone surrogate, `fence_info` writes the run where a backtick first appears, not the last run, with `?` for the surrogate: the line is a paragraph from the next run on, so the later runs decode nothing. Inside a class the oracle writes `` /// ```a&#96;&#xDE00;&amp;amp;b `` as the paragraph `` /// ```a`?&amp;b `` (the first run), `` /// ```a&amp;#96;&#xDE00;&amp;amp;b `` as `` /// ```a`?&b `` (the second run) and `` /// ```a&#xDE00;&amp;amp;#96;b `` as `` /// ```a?`b `` (the third run), each followed by a blank line and an empty fence, as for `/// ```a&#96;b`; an oracle fixture of our own covers one where the backtick appears before the last run
- The backtick case of `when_parse_with_a_construct_not_ported_yet_then_returns_none` is checked as a decoded fence info instead
