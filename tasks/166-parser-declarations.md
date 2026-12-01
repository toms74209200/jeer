# Read declarations and compact source files

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

Classes, interfaces, enums (with javac's enumBody), records (headers, compact constructors), annotation types, their members and modifiers (in javac's flag order for its messages), type parameters and the annotations after them (annosAfterParams), and javac's top-level choice for a compact source file (a type declaration start, else a method or field, else `class, interface, annotation type, enum, record, method or field expected`). The three top-level forms with annotations after type parameters (`<T> @A void f() {}`, `<T> @A int f() {}`, and `<T>` then `@Q B() {}` in an implicit class) are still rejected here as the first parser rejects them, since their fixtures pass on that rejection until gjf's token check for them exists (task 168a); task 168aa reads them.

The first parser's tasks recorded this case, oracle against the first parser:
- `abstract` then `;` at top level: `L2 ... class, interface, annotation type, enum, record, method or field expected` (task 155n, no fixture yet)

## Done when
- Oracle fixtures for the case above, across a newline and a comment, are added in a fixtures task first
- `parse` reads these constructs through the combinators into types of their own, projected into the current tree as task 161 does, with small tests per construct, and the first parser's procedures for them are gone
- The fixtures of the case above pass with javac's message and line, their skip markers deleted, each with a row in `when_parse_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and an offset row in `when_parse_with_invalid_input_then_returns_an_error_at_its_offset`
- Every fixture and the dev corpus pass
- The parse-scaling check passes on deep nesting of these constructs, and docs/design.md §8.6's recursion item records how nesting is read
