# Read the expressions with no ambiguity point

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

The expressions of javac's term with no ambiguity point of docs/design.md §8.2: literals, names and selectors, calls with explicit type arguments, `this` and `super` with their suffixes, instance and array creation, array initializers, unary, binary by javac's precedence, conditional and assignment. A long operator chain is read as javac's term2Rest reads it, with no recursion per operator (§8.6), so the parse-scaling check holds.

The first parser's tasks recorded this case with no fixture yet, oracle against the first parser (task 155k, from task 155b's review):
- `<T> this` then `.x();` on the next line in a constructor: `L4 ... '(' expected`; `<T> super // c`, a blank line, then `.x();`: `L5 ... '(' expected` (javac's arguments(typeArgs, t) reports the missing `(` at the next token)

An expression's type arguments (`a.<T>f()`, `this.<T>f()`, a member reference's, a creator's `new <T>A()` and an explicit constructor invocation's `<T>this()`) are read in javac's EXPR mode by parseType, which takes no wildcard; task 162b reads them with the type grammar's TYPE_ARGUMENTS, which takes one, as the first parser did (`a.<? extends T>f()` passes jeer, javac rejects it).

## Done when
- Oracle fixtures for an expression's wildcard type argument (a call `a.<? extends T>f()`, a member reference `A::<? extends T>f`, a creator `new <? extends T>A()` and an explicit constructor invocation `<? extends T>this();`) are added in a fixtures task first, and they pass with javac's message and line
- Oracle fixtures for the case above, across a newline and a comment, are added in a fixtures task first
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures for them are gone
- The fixtures of the case above pass with javac's message and line, their skip markers deleted, each with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
- The parse-scaling check passes on long operator chains, and docs/design.md §8.6's recursion item records how chains are read
