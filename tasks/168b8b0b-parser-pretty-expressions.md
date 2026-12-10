# Print expressions as javac's Pretty does in the parser

Bounded context: `parser` (`src/parser/`). Second stage of moving gjf's printer into the parser (168b8b0a-168b8b0d), after task 168b8b0a, which adds the printer of types.

The parser's printer (`src/parser/pretty.rs`, task 168b8b0a) leaves an annotation's expression value `Unprinted`. This part ports the expression printing of gjf's printer (`src/gjf/visitor/pretty.rs`) with its text: `expression`, `assigned` and its precedences, `operation` (binary operators, type tests with their insertAnnotationsToMostInner printing of leading annotations when selects follow the type, record and binding targets), `modified`, `deconstructed`, `pattern`, `operand` (prefix, postfix, cast, parenthesized, primitive and void terms, names, literals, `this`), `quoted` and the `floating` module (`pretty/floating.rs`, with its tests). An operand followed by selectors, a call, a reference, a creator or `super` stays `Unprinted` until task 168b8b0c, as does a tested type with a method reference.

The new functions are reached from `element_value`, so the reader of task 168b8b0a covers them.

## Done when
- The parser's printer prints expressions as gjf's printer does, with a small test table in `src/parser/pretty.rs` over annotated tested types whose annotation values are expressions, such as `@A(a+b*c) B` (`a + b * c`), `@A(x = y += 1) B`, `@A((int)x) B`, `@A(x instanceof @B C.D) B`, `@A(1.0e10) B`, `@A("\t") B` and `@A(x.y()) B` (`Unprinted`: a call), and every production line it adds runs in a small test
- Every fixture and the dev corpus pass
