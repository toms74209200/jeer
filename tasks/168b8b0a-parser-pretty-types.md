# Print types as javac's Pretty does in the parser

Bounded context: `parser` (`src/parser/`). Split from task 168b8b1, first of the stages that move gjf's printer into the parser (168b8b0a-168b8b0d).

Task 168b8b1 reports javac's crash `Unexpected type tree: <tree> (...)`, whose tree is printed by javac's Pretty. The only printer of parser trees is gjf's (`src/gjf/visitor/pretty.rs` and `pretty/floating.rs`, about 930 lines), which prints them for GJF's own AssertionError messages and returns `Unformatted::Deferred` for the trees it does not print yet. The parser cannot read gjf, so the printer moves into the parser in stages of one context each (docs/development.md §8.7): the parser adds it in three parts (168b8b0a types, 168b8b0b expressions, 168b8b0c selectors), gjf reads it and deletes its own (168b8b0d), then the parser's crash reads it (168b8b1).

The cut was checked on a scratch copy of master 282d71f: the types part below, the whole printer copied into `src/parser/pretty.rs` with the annotation reader of 168b8b0c, and gjf's move of 168b8b0d each passed `cargo check` and `scripts/lint.sh` on their own, and the copy printed every example of task 168b8b1 with the oracle's text.

This part adds `src/parser/pretty.rs` with:
- `pub(crate) struct Unprinted;`, the failure for a tree the printer does not print yet (gjf maps it to `Unformatted::Deferred` in 168b8b0d)
- `pub(crate) struct Tree<'a>(pub(crate) &'a TestedType, pub(crate) &'a Translated);` and `impl TryFrom<Tree<'_>> for String` (`type Error = Unprinted`), the reader the parser's crash calls in 168b8b1. It is a trait impl on `String` because rustc's `dead_code` passes it before any caller, while a `pub(crate)` function or a trait impl on a type of the parser's own that nothing constructs fails clippy `-D warnings` (checked on the scratch copy)
- the type printing of gjf's printer, ported with its text: `annotation`, `element_value` (its expression value is `Unprinted` until 168b8b0b), `cast_type`, `typed`, `argued`, `argument_type`, `type_rest`, `bracketed`, `annotated`, and a tested type without a method reference (`TestedType::Void` and `TestedType::Type` with `referenced: None`; `referenced: Some(_)` is `Unprinted` until 168b8b0c)

## Done when
- `String::try_from(Tree(..))` prints a tested type as gjf's printer does, with a small test table in `src/parser/pretty.rs` over tested types read from source, such as `B<T, U>` (from `B<T,U>`), `B<T>[] @C []`, `B<T>.@C D[]`, `B[]<T>[]`, `List<? extends @A T>`, `@A(x = {1}) B` (`Unprinted`: an expression value) and `B<T>[]::m` (`Unprinted`: a reference), and every production line it adds runs in a small test
- docs/design.md §7.1 lists `Tree`, `Unprinted` and the impl among the parser's API
- Every fixture and the dev corpus pass
