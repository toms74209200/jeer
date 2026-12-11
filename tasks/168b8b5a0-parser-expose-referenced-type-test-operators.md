# Hold a referenced type test's operators resolved and expose them to gjf

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). Found by task 168b8b5a1, before it.

Task 168b8b5a1 formats a pattern whose type is a method reference followed by operators (`a instanceof @A B<T>[]::m + c d`), which the parser reads since task 168b8b5a as `Referenced::continued` (src/parser/instanceof.rs). The gjf visitor cannot read it: `Referenced::continued` is `pub(super)`, and so are the types it holds, `continued::Operated` and `continued::Conditioning` (src/parser/continued.rs). Those hold the operators as unresolved steps (`operators::Stepped`, src/parser/operators.rs), which only the projection resolves by precedence, with `operators::resolve` over its own `Operating` tree, the reference at the leftmost operand (src/parser/projection.rs). Exposing the steps would make gjf resolve them again from javac's precedence table; this task resolves them in the parser's tree instead, so gjf reads resolved data only, and `Stepped`, `resolve` and `Operating` stay `pub(super)`.

In the resolved tree the reference is the leftmost operand, so the tree is the path from the reference to the root: each node on it encloses the subtree that holds the reference, either a binary operation with its operator and its right operand, or a type test with its keyword and target. `continued::Conditioning::Stepped` holds that path, innermost first, as a new `continued::Enclosing` in place of `Stepped`:
- `Enclosing::Binary(Lexeme, Operation)`: the operator and its right operand, an `operators::Operation` resolved as every other binary operation is
- `Enclosing::TypeTest(Lexeme, Target)`: the `instanceof` keyword and its target

The rest of `Operated` and `Conditioning` keep their non-empty shape: `Conditioning::Stepped(Enclosing, Vec<Enclosing>, Option<Branches>)` and `Conditioning::Branched(Branches)`, with `operators::Branches` and `operators::Assigned` for the branches and the assigned value, both already read by gjf. `OperatedGrammar` builds the path with `resolve` over a private `Operating` impl; the projection and `pretty` read the path instead of the steps (the projection folds it over the reference's tree; `pretty` prints each right operand as it prints an `Operation`), and neither `resolve` nor the `Operating` impl for `Tree` is left dead, as `Operators` and the projection of an `Operation` still read them. The grammar does not change.

Exposed by this task (`pub(crate)` with their fields), and listed in docs/design.md §7.1's parser row:
- the field `Referenced::continued`
- the types `continued::Operated`, `continued::Conditioning` and `continued::Enclosing`

`operators::Stepped`, `operators::resolve` and `operators::Operating` stay `pub(super)`.

Sites of gjf the change breaks (docs/development.md §8.7), from `cargo check --all-targets` on a scratch copy of the type change, cut from 18ab192 with the parser's own construction sites stubbed: none. gjf reads `Referenced` only through `rest` and `postfixes` (src/gjf/visitor/types.rs, src/gjf/visitor/declared.rs), and the changed types are not visible to it before this task, so no gjf compile-fix task sorts before this one. The other form, a leaf variant `Operation::Referenced` standing for the reference in a resolved `Operation`, was checked on a scratch copy too and breaks five exhaustive matches of gjf: `typed_concatenation` (src/gjf/visitor/expressions.rs:269), `operation_start` (expressions.rs:302), `parallel_kind` (expressions.rs:390), `infix` (src/gjf/visitor/operators.rs:41) and `typed_operation` (operators.rs:149). `operation_start` and `typed_operation` bind each variant's fields and have no arm a wildcard could take over, so no gjf task could make them compile both before and after the variant under clippy's `-D warnings` (a wildcard would be an unreachable pattern before it); that form would also let every `Operation` outside a referenced type test hold a reference that cannot occur there (the sum-types policy). It is not taken.

## Done when
- `continued::Conditioning::Stepped` holds `continued::Enclosing` values resolved by precedence, innermost first, in place of `operators::Stepped`, and the projection and `pretty` read them, with no change to the parser's grammar, to its accepted inputs or errors, or to the projected CST
- `Referenced::continued`, `continued::Operated`, `continued::Conditioning` and `continued::Enclosing` are `pub(crate)` with their fields and listed in docs/design.md §7.1's parser row; `operators::Stepped`, `operators::resolve` and `operators::Operating` stay `pub(super)`
- Every fixture and the dev corpus pass
