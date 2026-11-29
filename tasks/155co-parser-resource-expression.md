# Reject a try resource that is not a variable as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`).

javac's resource() reports a term that is neither an IDENT nor a SELECT (`this` and `A.this` are) as `the try-with-resources resource must either be a variable declaration or an expression denoting a reference to a final or effectively final variable`, at the tree's position (TreeInfo: the `(` of a call, the `[` of an index, the operator of an assignment). Task 155cf reports a bare parameterized type there; jeer formats the rest. Found in task 155cf and its review, oracle against jeer, each in a method body:
- `try (f()) {}`: `L3 ...` that message, against jeer formatting it
- `try (f` then `()) {}`, `try (a.b` then `()) {}`, `try (a` then `[0]) {}`, `try (x` then `= y) {}`: `L4 ...` that message
- `try (this) {}` and `try (A.this) {}` format
- `try (a<b>[].class) {}`: `L3 ...` that message at the `[`, against jeer formatting it; after type arguments the term stays in TYPE mode, so `.class` is left unread and the tree is the array type (found in task 155cn; `try (a[].class) {}` and `try (int[].class) {}` format)
- `try (a` then `[]` then `+ 1) {}`: `L4 ...` that message, against `4:2: illegal start of expression`; `try (a` then `[]` then `::f) {}` and `try (a<b>[]::new) {}`: `L3 ...` that message, against jeer formatting them; `try (int` then `[]` then `= x) {}`: `L4 ...` that message, against jeer formatting it (found in task 155cn's review)

## Done when
- Oracle fixtures, added in a fixtures task first, cover each case above across a newline and a comment, and pass
- The parser reports each with javac's message at javac's line, and formats the ones that javac accepts
