# Carry only field segments in a plain qualified read

Bounded context: `parser` (`src/parser/`). Split from task 168b4e, whose printer of annotation values (`src/gjf/visitor/pretty.rs`) has to defer a `Segment::Typed` segment of `Read::Qualified { end: None }` that cannot occur.

`NameTerm` (`src/parser/names.rs`) rejects a name with no end and any `Typed` segment with `IllegalStartOfExpression` (`a.@A(x.<T>y.z) b();` is rejected by the oracle and by jeer alike), so a plain qualified read only ever holds field segments, yet its type `Vec<(Lexeme, Segment)>` admits `Typed` ones.

## Done when
- A plain qualified read (no end) carries a type that holds field segments only, so no consumer handles a `Typed` segment there
- The `let Segment::Field(field) = segment else { return Err(Unformatted::Deferred) }` branch of `src/gjf/visitor/pretty.rs` is removed (in a follow-up `gjf` task if this one stays in `parser`)
- Every fixture and the dev corpus pass
