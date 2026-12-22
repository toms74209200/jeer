# Read the escapes, code spans, autolinks and raw HTML around markdown links

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5c1b.

`references` (`src/gjf/unused_imports/references.rs`) takes every backtick for the start or the end of a code span, a `[` after any backslash for an escaped one, and knows no autolink or raw HTML. commonmark-java runs `BackslashInlineParser`, `BackticksInlineParser`, `AutolinkInlineParser` and `HtmlInlineParser` from left to right over the text of a block. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle keeps the import and jeer removes it for:
- `/// \\[B]`: the first backslash escapes the second, not the bracket
- `` /// \`[B]` ``: the first backtick is escaped, so no code span opens
- `` /// `x [B] ``: an unmatched backtick opens no code span
- ```` /// ``a ` b`` [B] ````: a code span closes only at a run of backticks of the same length

The oracle removes it and jeer keeps it for:
- `/// <http://x[B]>`: an autolink
- `/// x <a href="[B]">`, `/// x <!-- [B] -->`, `/// x <? [B] ?>`, `/// x <!X [B]>` and `/// x <![CDATA[[B]]]>`: raw HTML

Both keep it for `/// x <a [B]>`, `/// x </a [B]>`, `/// x <!-- [B]`, `/// x <a@b> [B]`, and `` /// `a\` [B]` `` (a backslash escapes nothing in a code span).

jeer now hides the links after an unclosed backtick fence as an open code span. Once a run of backticks has to be matched, only the fenced code block of task 213b2b5c1b hides them, so this task waits for it.

## Done when
- A `[` opens a label only where commonmark-java's inline parsers leave it outside an escape, a code span, an autolink and raw HTML
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm of the four parsers
