# Print selectors as javac's Pretty does in the parser

Bounded context: `parser` (`src/parser/`). Third stage of moving gjf's printer into the parser (168b8b0a-168b8b0d), after task 168b8b0b, which adds the printer of expressions.

This part ports the rest of gjf's printer (`src/gjf/visitor/pretty.rs`) with its text: `selected`, `chosen`, `supered`, `referenced`, `explicit`, `created` and `applied`, so the operands and tested types that tasks 168b8b0a and 168b8b0b leave `Unprinted` for their selectors, calls, references, creators and `super` print, and the parser's printer prints every tree gjf's printer prints, with the same `Unprinted` cases as gjf's `Unformatted::Deferred` (a lambda, a switch expression, an array creator, ...).

It also adds the reader gjf moves to in task 168b8b0d: `pub(crate) struct Printing<'a>(pub(crate) &'a Annotation, pub(crate) &'a Translated);` and `impl TryFrom<Printing<'_>> for String` (`type Error = Unprinted`), which prints an annotation as gjf's `pretty::annotation` does (a trait impl on `String`, which rustc's `dead_code` passes before gjf reads it; checked on a scratch copy in task 168b8b0a).

## Done when
- The parser's printer prints every tree gjf's printer prints, with the same text, with small tests in `src/parser/pretty.rs`: the tested types of task 168b8b1 (`B<T>[]::m`, `B[].x[]::m`, `B<T, U>[]::<V>m`, `B<T>[]::m.n(a + b)[0]`, `B<T>[]::m++`), and `String::try_from(Printing(..))` over the annotation values of gjf's segment call annotation fixtures (`reject-annotated-segment-call-annotation-*`), and every production line it adds runs in a small test
- docs/design.md §7.1 lists `Printing` and its impl among the parser's API
- Every fixture and the dev corpus pass
