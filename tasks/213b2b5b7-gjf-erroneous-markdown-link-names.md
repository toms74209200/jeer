# Take no names from an erroneous markdown reference link

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on task 213b2b5b4.

`references` (`src/gjf/unused_imports/references.rs`) finds the reference links of a `///` comment (`[B]`, `[x][B]`) and `reference` reads their names from the text by its own rules. The JDK's `MarkdownTransformer` makes a reference of an unresolved link label only when `ReferenceParser` accepts it with an optional member. In the unused-imports profile, `import a.B;` then `/// [B()]`, `/// [#a(@B int)]` or `/// [x][#a(@B int)]` above a class is formatted by the oracle without the import, while jeer keeps it.

Since task 213b2b5b4, `split` (`src/gjf/unused_imports/doc_comment_parser.rs`) decides a signature in that mode and gives the names of its type and its parameters as a `Signature`. The labels are decided by it too.

## Done when
- The names of a reference link come only from a label that `split` accepts, and are those of its type and its parameters
- Oracle fixtures of our own in the unused-imports table cover the three inputs above, each next to a valid link whose import is kept, and small tests check each arm
