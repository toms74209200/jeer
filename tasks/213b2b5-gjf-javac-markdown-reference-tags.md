# Run javac's line start update through the `///` tags that read a reference

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on tasks 213b2b3 and 213b2b4.

`{@link}`, `{@linkplain}`, `{@inheritDoc}` and `{@value}` read a reference with `reference`, which stops at whitespace outside parentheses and angle brackets and has `ReferenceParser` check the signature, `{@value}` after an optional format read with `inlineWord` or `quotedString` (task 213b2b4). When the signature is valid, the label of `{@link}` and `{@linkplain}` is read with `inlineContent` (task 213b2b2), and the rest of `{@inheritDoc}` and `{@value}` is skipped without `Markdown.update`; when `ReferenceParser` throws, `inlineTag` returns an erroneous tree and the body's content loop resumes after the signature. In the unused-imports profile, `/// {@link A -\t}` above a class is rejected with `removeUnusedImports(java.lang.StringIndexOutOfBoundsException) Range [4, 3) out of bounds for length 3 (...)` at `LINE_UNDEFINED`, while `/// {@link 1 -\t}` is kept.

## Done when
- The scan reads these tags as their parsers do, decides a signature's validity as `ReferenceParser` does in each of its modes, and runs `update` where javac runs it in a label and after the tag
- The scan no longer stops at an inline tag
- Oracle fixtures of our own in the unused-imports table cover a list marker line in a label after a valid and an invalid signature, and after each tag, on both sides, and small tests check each arm
