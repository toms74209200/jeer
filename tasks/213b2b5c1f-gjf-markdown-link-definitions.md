# Leave the markdown links that the comment defines itself

Bounded context: `gjf` (`src/gjf/unused_imports/`). Depends on no open task.

commonmark-java takes the link reference definitions off the start of each paragraph (`LinkReferenceDefinitionParser`), and the JDK turns a label into a program reference only when no definition in the same text has it. The block parser in `src/gjf/javadoc/markdown.rs` takes them off as it does, in `definition`, but it does not keep their labels. `inlines` there asks its caller what a label names, and `references` (`src/gjf/unused_imports/references.rs`) answers with the names of the program element. A label with a definition makes a link or an image too, one that names nothing, even when it is no program reference. In the unused-imports profile, with `import a.B;` and the comment above a class, the oracle removes the import and jeer keeps it for:
- `/// [B]: http://x`, with a blank `///` line and `/// [B]` before or after it
- the same definition written `/// [b]: x`, `/// [ B ]: x`, `/// [B]: x "y"`, `/// [B]:` then `/// x`, `/// > [B]: x` or `/// - [B]: x`, with a blank `///` line and `/// [B]` behind it, and `/// [B]: x`, `/// ===`, then `/// [B]`
- `/// [B#f(C)]: x`, a blank `///` line, then `/// [B#f(C)]`
- `/// [x y]: u`, a blank `///` line, then `/// ![x y][B]`
- `` /// a` ``, `/// [B]: x`, then `/// [B]`, with a blank `///` line between them: jeer removed it before it read an open backtick as text, by two errors that cancelled out
- `/// [B]: x`, a blank `///` line, then `` /// | ` | [B] ` | `` and `/// |---|---|`: jeer removed it before it read each cell of a table by itself, by two errors that cancelled out

The oracle keeps it and jeer removes it for `/// [x y]: u`, a blank `///` line, then `/// [[x y]]([B])`, also with `[[x y][]]([B])`: no link may hold the link `[x y]`, so `([B])` is no destination. jeer kept it before it read destinations, by two errors that cancelled out.

Both keep it for `/// [x y]: u`, a blank `///` line, then `/// [x y][B]`, for `/// [B]: x y`, for `/// a` then `/// [B]: x`, for `/// [C]: x` then `/// [B]`, for `/// [B#f(C)]: x`, a blank `///` line, then `/// [B#f( C )]`, for `/// @since [B]: x` then `/// @param c [B]` (two texts), for `/// @see C [B]: x` (the reference precedes the label), and for `/// [B#f(C\[\])]: x`, a blank `///` line, then `/// [B#f(C\[\])]`: the JDK looks the label up with its `\[\]` replaced by `[]`, while the definition keeps the escapes.

## Done when
- A link names a program element only when its label, normalized as commonmark-java does it, has no definition in the same text
- Oracle fixtures of our own in the unused-imports table cover the inputs above, and small tests check each arm
