# Match the brackets of markdown links as commonmark does

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5c1c.

`references` (`src/gjf/unused_imports/references.rs`) reads a label from each `[` on its own and takes any `(` after it for a link destination. commonmark-java keeps a stack of the open brackets (`InlineParserImpl.parseOpenBracket`, `parseBang`, `parseCloseBracket`) and at each `]` tries a destination with an optional title, then a second label, then the text between the brackets (`LinkScanner`). In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle keeps the import and jeer removes it for:
- `/// [B](x y)`, `/// [B](`, `/// [B](x(y)` and `/// [B](x "y" z)`: the text after the label is no valid destination and title, so `[B]` stands as a reference
- `/// [B](x y)`, a blank `///` line, then `///     [B]`: jeer kept it before only for the second `[B]`, which it then took for a link though it is an indented code block

The oracle removes it and jeer keeps it for:
- `/// ![B]`, `/// ![x][B]` and `/// ![][B]`: an image, not a link
- `/// [x]([B])`: the second `[B]` is the destination

`inlines` in `src/gjf/javadoc/markdown.rs` has the stack of brackets and the destination with its title for the javadoc formatter, where a label alone makes no link. It copies the stack at each `[`, so a comment with 160,000 open brackets takes all the memory there; the import step reads such a comment today. commonmark-java 0.29, which google-java-format has, chooses the link by a `LinkProcessor`; `parseCloseBracket` of 0.22, which the JDK has, does it itself.

Both keep it for `/// ![[B]](x)`, `/// [[B]](x)`, `/// [x ![y](z)][B]`, `/// [x](y [B])`, `/// [1][B]` and `/// [a [B] c]`, and both remove it for `/// [B](x)`, `/// [B](x "y")` and `/// [B](<x y>)`.

## Done when
- The links of a block's text are found by the control flow of `parseCloseBracket`, with the brackets it disallows around a link and the bracket that rules out the first label
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm, the label, destination and title scans included
