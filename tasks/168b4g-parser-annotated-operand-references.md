# Carry an annotated operand's method reference in its type

Bounded context: `parser` (`src/parser/`). Found by the review of task 168b4's annotated reference qualifiers slice.

`Monkeys` (`src/parser/annotated.rs`) already tells that an annotated operand ends in a method reference (`Tag::Reference`), but `Operand::Annotated` keeps only the boxed operand, so gjf's typed visit finds the reference again and falls back to `Unformatted::Deferred` on shapes the parser never builds. Carry the split (the reference's qualifier and its selectors before it) in `Operand::Annotated`'s type, then gjf's fallback arms and their white-box Deferred test go (a gjf task after this one).

## Done when
- `Operand::Annotated` carries the method reference the parser found, with a small test of each tree shape (a named, primary, `super::m` and `A.super::m` qualifier)
- Every fixture and the dev corpus pass
