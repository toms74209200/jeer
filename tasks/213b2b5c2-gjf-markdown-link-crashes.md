# Reject the markdown comments on which the JDK's link transformer crashes

Bounded context: `gjf` (`src/gjf/unused_imports.rs`, `src/gjf/unused_imports/`). Depends on no open task.

The block parser in `src/gjf/javadoc/markdown.rs` takes the link reference definitions off a paragraph and hands their labels to `references` (`src/gjf/unused_imports/references.rs`). A link whose label has a definition names no program element, so none of its children matter.

In the unused-imports profile, the oracle rejects these comments above a class with an exception in `removeUnusedImports`, while jeer formats them:
- `/// [][B]`: `NullPointerException`; the link to a program element has no child
- `/// [B` then `/// ]`, `/// [` then `/// B]`, and `/// [x` then `/// ][B]`: `NoSuchElementException`; the first or last child of such a link is a line break, which has no source span
- `/// [C]: x` then `/// "y`, also with `/// w` after it, and `/// [C]: x` then `/// "y" z`: `NoSuchElementException`, with no link at all; a title that fails on the line after its definition leaves that line as a paragraph, whose source spans the definition has taken, and that paragraph is the last block of the text

The oracle formats `/// [](B)`, `/// ![][B]`, `/// [B#f(C,` then `/// D)]`, `/// [x\` then `/// ][B]`, `/// [C]: x` then `/// "y"`, and `/// [C]: x` then `/// "y` when a blank `///` line and `/// z` follow, when `/// ===` follows, or when both lines are in a block quote.

## Done when
- jeer rejects the inputs of the first list as the oracle does, by the condition under which the JDK reaches each exception
- Oracle fixtures of our own in the unused-imports table cover them, each next to a close input that is formatted, and small tests check each arm
