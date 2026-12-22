# Take no names from a markdown link inside a tag that hides it

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5b7.

`references` (`src/gjf/unused_imports/references.rs`) finds the reference links of a `///` comment over its whole text, whatever tag they stand in. javac makes a link only from text its doc comment tree holds as markdown. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle removes the import for each of these, while jeer keeps it:
- `/// @throws 1 [B]`, `/// @see 1 [B]` and `/// @see [B]x`: the block tag is erroneous
- `/// {@inheritDoc C [B]}` and the unclosed `/// {@summary [B]`: the inline tag is erroneous
- `/// {@code [B]}`, `/// {@literal [B]}` and `/// {@foo [B]}`: the content of the tag is text

Both keep the import for `/// @throws C [B]`, `/// {@link C [B]}`, `/// {@summary [B]}` and `/// {@value C x [B]}`.

Task 213b2b5b7 covers only labels that `split` rejects; `B` is a label it accepts.

## Done when
- The names of a reference link are taken only from the parts of the comment that the tree of `src/gjf/unused_imports/doc_comment_parser.rs` holds as markdown
- Oracle fixtures of our own in the unused-imports table cover the inputs above, both those that lose the import and those that keep it, and small tests check each arm
