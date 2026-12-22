# Read no markdown link inside code blocks and HTML blocks

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5c1a.

commonmark-java reads no inline content in a fenced code block, an indented code block or an HTML block, and no code span crosses from one block to the next. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle removes the import and jeer keeps it for:
- `/// ~~~`, `/// [B]`, then `/// ~~~` or the end of the comment, and `/// ~~~ [B]`: a fenced code block
- `/// Text.`, a blank `///` line, then `///     [B]`: an indented code block; also `///     [B]` right after `/// # a`, after `/// a` then `/// ===`, and after `/// * * *` with a blank `///` line between
- `/// <div>`, `/// [B]`, then `/// </div>`; `/// <a href="[B]">` alone on its line; and `/// <pre>`, a blank `///` line, `/// [B]`, then `/// </pre>`: an HTML block. The same holds for a comment, a processing instruction, a declaration and a CDATA section around a blank line

The oracle keeps it and jeer removes it where a backtick is left open in the block before:
- `` /// a ` ``, a blank `///` line, then `/// [B]`
- `` /// # a ` `` then `` /// [B] ` ``, `` /// - a ` `` then `` /// - [B] ` ``, and `` /// a ` ``, `/// ***`, then `` /// [B] ` ``

Both keep it for `/// - a`, a blank `///` line, then `///     [B]` (the list item's paragraph), for `/// a` then `///     [B]`, for `/// <pre>`, `/// ~~~`, `/// </pre>`, then `/// [B]`, and for `/// x`, `/// <a>`, then `/// [B]` (this kind of HTML block does not interrupt a paragraph).

These blocks are ported together: each one decides whether the opener of another inside it counts, so one without the others would lose links that are found now.

## Done when
- The fenced code, indented code, HTML and thematic break blocks and the setext headings are read as commonmark-java's block parsers read them, in the order it tries them
- Each paragraph and heading is read with no code span carried over from another
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm, each kind of HTML block with its end included
