# Skip the character behind a run of backticks that closes no code span

Bounded context: `gjf` (`src/gjf/unused_imports/doc_comment_parser.rs`). Depends on no open task.

`DocCommentParser.Markdown.skipCode` of the JDK looks for the end of a code span to find the block tags outside it. Behind a run of backticks of another length than the first it calls `nextChar()` once more, so it skips the character there too. When that is the end of the line, it does not look at the next line, so a blank line, a thematic break or a list item there ends no code span. `skip_code` goes on right behind the run. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle keeps the import and jeer removes it for:
- `` /// a ` `` ``, a blank `///` line, then `` /// @see ` [B] `` or `` /// @see ` {@link B} ``: the `@see` is text in a code span, not a tag in error
- `` /// a ` `` `` and `/// * * *`, then `` /// @see ` [B] ``, and `` /// a ` `` `` then `` /// - @see ` [B] ``

With `import a.C;` too, the oracle removes `a.C` and jeer keeps it for `` /// a ` `` ``, a blank `///` line, then `` /// @see C ` [B] ``.

Both remove `a.B` for `` /// a ` ``x ``, a blank `///` line, then `` /// @see ` [B] ``, and both keep it for `` /// a ` `` `` then `` /// @see ` [B] ``.

## Done when
- A code span is looked for with the character behind a run of another length skipped, as `skipCode` does
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm
