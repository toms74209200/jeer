# Read the escapes, code spans, autolinks and raw HTML around markdown links

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on no open task.

`references` (`src/gjf/unused_imports/references.rs`) takes the text of each paragraph, heading and table row from `texts` (`src/gjf/javadoc/markdown.rs`), the block parser it shares with the javadoc formatter. In it, it takes every backtick for the start or the end of a code span, a `[` after any backslash for an escaped one, and knows no autolink or raw HTML. An open code span is carried from one text to the next, whatever block stands between them. commonmark-java runs `BackslashInlineParser`, `BackticksInlineParser`, `AutolinkInlineParser` and `HtmlInlineParser` from left to right over the text of a block. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle keeps the import and jeer removes it for:
- `/// \\[B]`: the first backslash escapes the second, not the bracket
- `` /// \`[B]` ``: the first backtick is escaped, so no code span opens
- `` /// `x [B] ``: an unmatched backtick opens no code span
- ```` /// ``a ` b`` [B] ````: a code span closes only at a run of backticks of the same length
- `` /// a ` ``, a blank `///` line, then `/// [B]`; `` /// # a ` `` then `` /// [B] ` ``; `` /// - a ` `` then `` /// - [B] ` ``; and `` /// a ` ``, `/// ***`, then `` /// [B] ` ``: no code span crosses from one block to the next
- `/// \\[B]`, a blank `///` line, then `///     [B]`: jeer kept it before only for the second `[B]`, which it then took for a link though it is an indented code block. A comment with an unclosed or escaped backtick and such a `[B]` in a code or HTML block differs in the same way

The oracle removes it and jeer keeps it for:
- `/// <http://x[B]>`: an autolink
- `/// x <a href="[B]">`, `/// x <!-- [B] -->`, `/// x <? [B] ?>`, `/// x <!X [B]>` and `/// x <![CDATA[[B]]]>`: raw HTML

Both keep it for `/// x <a [B]>`, `/// x </a [B]>`, `/// x <!-- [B]`, `/// x <a@b> [B]`, and `` /// `a\` [B]` `` (a backslash escapes nothing in a code span).

`inlines` in `src/gjf/javadoc/markdown.rs` is a port of the four parsers, and of the brackets of task 213b2b5c1d, that the javadoc formatter reads its code spans with. The sources of the four parsers have the same rules in commonmark-java 0.22 (the JDK) and 0.29 (google-java-format), so one port serves both. The four belong in one change: with the runs of backticks matched and the escapes or the raw HTML still unread, ```` /// \`` [B] `` ```` loses a link that is found now.

## Done when
- Each text is read with no code span carried over from another
- A `[` opens a label only where commonmark-java's inline parsers leave it outside an escape, a code span, an autolink and raw HTML
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm of the four parsers
