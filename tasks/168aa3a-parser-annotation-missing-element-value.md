# Report a missing `}` of an annotation's element value array as javac does

Bounded context: `parser` (`src/parser.rs`, `src/parser/`). Found by task 168aa3's check of the annotation recovery on the oracle.

javac's annotationValue accepts the `}` closing an element value array with its own message, `accept(RBRACE, tk -> Errors.AnnotationMissingElementValue)` (JavacParser.java, annotationValue), so a missing `}` is `annotation is missing element value` at the token found instead. jeer's `ElementValueGrammar` in `src/parser/modifiers.rs` takes the `}` with `Is(Accept::RightBrace)`, which reports `'}' expected` at the same position.

The oracle (`scripts/oracle.sh gjf`, line L1) and `javac -XDrawDiagnostics` (column) on JDK 25, with jeer's result today:

| source | javac | oracle | jeer today |
| --- | --- | --- | --- |
| `class C { @A({1 int f() {} }` | 1:16 `annotation is missing element value` | L1 `annotation is missing element value` | 1:16 `'}' expected` |
| `class C { @A({,) int f() {} }` | 1:16 `annotation is missing element value` | L1 `annotation is missing element value` | 1:16 `'}' expected` |
| `<T> @A({,) int f() {}` | 1:10 `annotation is missing element value` | L1 `annotation is missing element value` | 1:10 `'}' expected` |

## Done when
- `parse` reports `annotation is missing element value` at the token found in place of an element value array's `}`, with a small test of each source above
- Every fixture and the dev corpus pass
