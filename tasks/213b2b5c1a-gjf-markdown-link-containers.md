# Read the markdown links per paragraph and heading, inside lists and block quotes

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5b9.

`references` (`src/gjf/unused_imports/references.rs`) looks for the links of a `///` comment in one text, after trimming the whitespace and every `>` at the start of each line, so a link label runs on into the next block. The JDK reads the text with commonmark-java: `DocumentParser.parseLine` continues the open blocks, starts new ones and adds the rest of the line to a paragraph, and the inline parser then reads each paragraph and heading on its own. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle removes the import and jeer keeps it for:
- `/// [B#f(C,` then `/// > D)]`, and `/// [B#f(C,`, a blank `///` line, then `/// D)]`
- `/// # [B#f(C,` then `/// D)]`, also after `@since`, `@param c` or `@throws C`

The oracle and jeer both remove it for `/// [B#f(C,` then `/// - D)]` or `/// 1. D)]`, and both keep it for `/// - [B#f(C,` then `///   D)]` or `/// D)]` (a lazy continuation), and for `/// > [B#f(C,` then `/// > D)]`.

This task ports the frame of `DocumentParser` (columns, tabs, lazy continuation), the document, block quote, list, list item and paragraph blocks and the ATX headings. The remaining leaf blocks are left to task 213b2b5c1b. Until then a fence is paragraph text, so the open code span is carried from one text to the next as it is now: a fence holding a blank line still hides its links.

For `/// @see C # [B#f(D,` then `/// E)]` both keep the import. javac's list for `@see` starts with the reference, so its text starts with U+FFFC and the `#` starts no heading; `doc_comment_parser::parse` gives the text without it, and has to give it from this task on.

## Done when
- The links are looked for in the text of each paragraph and ATX heading as commonmark-java builds it, and `references` trims no line start of its own
- The markdown text of an `@see` with a reference starts with U+FFFC
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm of the block starts and continuations, tabs included
