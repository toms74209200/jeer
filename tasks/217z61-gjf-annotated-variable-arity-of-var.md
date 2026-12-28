# Write the type var of a variable arity parameter with annotations

Bounded context: `gjf`. Prerequisite: none.

javac wraps the type of a variable arity parameter into an annotated type when annotations stand before the ellipsis. A type `var` in it is no longer the inferred type: javac keeps it as the type of the parameter. google-java-format asks for the type whenever the tree has one, and writes `var` by itself only if the next token is `var` and the name is another one. jeer drops the type `var` of a parameter named `var` when it has no dimensions, and forgets that it is written when it has annotations before the ellipsis. The profile unused-imports accepts all of these in both. Measured with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = (var @B ... var) -> 1; }` | accepted, the type written as `var @B ... var` | 1:22 expected token: '@'; generated ) instead |
| `class A { Object o = (int y, var @B ... var) -> 1; }` | accepted | 1:23 expected token: '@'; generated ) instead |
| `class A { Object o = (final var @B ... var) -> 1; }` | accepted | 1:22 expected token: '@'; generated ) instead |
| `class A { Object o = (v\u0061r @B ... x) -> 1; }` | 1:23 expected token: 'v\u0061r'; generated var instead | 1:22 expected token: 'v\u0061r'; generated x instead |

These are written as the oracle writes them:

| source | oracle |
| --- | --- |
| `class A { Object o = (var @B ... x) -> 1; }` | 1:22 expected token: '@'; generated x instead |
| `class A { Object o = (var[] @B ... var) -> 1; }` | accepted |

## Done when
- Every row is reported or written as the oracle does, pinned by small tests and a fixture
- No other parameter, local variable or pattern of the type `var` changes its output
- The dev corpus still matches every file, and every fixture passes
