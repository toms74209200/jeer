# Write type arguments behind the dimensions of a name in every declared type

Bounded context: `gjf`. Prerequisite: 217z22f (the tree holds them; the parser still refuses the type). 217z22h follows.

`DeclaredHead::Tested` in `src/gjf/visitor/declared.rs` has such arguments for the target of `instanceof`, and its writer and its last token know them. `DeclaredType::selected` has none to give. So two places change: `DeclaredType::selected` hands over the arguments of the `TypeRest`, and the walk of a `TypeRest` in `src/gjf/walk.rs` reads them before the names behind them.

## Done when
- A small test pins for a type with arguments behind its dimensions what `DeclaredType::selected` holds and which names the walk reads, and each expectation is the oracle's
- No source changes its answer in any profile; the fixtures come with 217z22h
- The dev corpus still matches every file, and every fixture passes
