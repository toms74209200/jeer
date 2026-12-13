# Run javac's line start update through the inline tags of `///` comments

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2a.

After task 213b2a, the scan of a `///` doc comment stops at its first inline tag without rejecting. javac reads an inline tag (`{@` and a tag name) with the tag's parser. `inlineText`, `inlineWord` and `quotedString` read on across line breaks without calling `Markdown.update`, while `inlineContent` (the label of `{@link}` and `{@linkplain}`, the content of `{@summary}` and `{@return}`, among others) runs `content(Phase.INLINE)`, which calls `initMarkdownLine` at each line start. So a list marker line inside `{@code ...}` and one inside `{@summary ...}` can differ; each case is checked against the oracle before it is pinned.

## Done when
- The scan reads each inline tag as javac's tag parser for it does, runs `update` at the line starts javac runs it on inside and after the tag, and goes on past it to the first block tag
- Oracle fixtures of our own in the unused-imports table cover, for each way a tag parser reads across a line break, a list marker line that throws and one that does not, and small tests check them
