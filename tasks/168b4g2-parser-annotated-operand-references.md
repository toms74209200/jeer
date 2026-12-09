# Carry an annotated operand's method reference beside its operand

Bounded context: `parser` (`src/parser/`). Found by the review of task 168b4's annotated reference qualifiers slice; after task 168b4g1.

`Monkeys` (`src/parser/annotated.rs`) already tells that an annotated operand ends in a method reference (`Tag::Reference`), but `Operand::Annotated` keeps only the boxed operand, so gjf's typed visit finds the reference again and falls back to `Unformatted::Deferred` on shapes the parser never builds: an operand without its reference, a selected qualifier that is a cast, prefix, postfix or annotated operand, and no annotations. The parser adds the split it found as a third field, `Operand::Annotated(Vec<Annotation>, Box<Operand>, Box<AnnotatedReference>)`, beside the boxed operand gjf still reads (the staging of docs/development.md §8.7); the CST projection reads the split in place of the boxed operand, so neither field is dead. gjf moves onto the split in task 168b4g3 and the boxed operand goes in task 168b4g4.

`AnnotatedReference` holds the annotations, the reference and its qualifier, and states in its type only what `Monkeys` builds: at least one annotation, and a qualifier that is the names of a `Read::Referenced` operand (`@A a.B::m`), `super` (`@A super::m`), the names and `super` of a qualified super (`@A a.B.super::m`), or an operand with the selectors before the reference (`@A this::m`, `@A f().g::m`, `@A a::m::n`). That operand is only a lambda, a named, a primitive or `void` term or a headed operand: never a parenthesized one (`@A (` reads the annotation's arguments), a cast, a prefix, a postfix, an annotated name or another annotated operand, and never a `Read::Referenced` name without its reference.

The gjf sites this type change breaks are listed in task 168b4g1, which makes them compile with it; `cargo check` on a scratch copy of the type change is run again before this task is taken, and any other site becomes a gjf task sorted before it.

## Done when
- `Operand::Annotated` carries the split beside the boxed operand, in `pub(crate)` types with their fields (`annotated` is listed in docs/design.md §7.1), with a small test of each qualifier shape (a named, a selected operand, `super::m` and `A.super::m`) and of the projected tree
- No gjf file changes
- Every fixture and the dev corpus pass
