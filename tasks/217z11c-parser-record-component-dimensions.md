# Accept the annotated dimensions of a record component

Bounded context: `parser` (`Component` and `ComponentGrammar` of `src/parser/type_declarations.rs`). After `217z11b-gjf-declarator-id-view.md`: before it, `unused-imports` would remove the import of an annotation that stands only on such a dimension.

`variableDeclaratorId` of javac (`JavacParser` of JDK 25) refuses a record component when the token after its name is `[`. Then `bracketsOpt` reads the dimensions in every case, so a dimension with an annotation before its first `[` is accepted. The refusal is in jeer already; `ComponentGrammar` reads nothing after it.

`Component` gets the dimensions, `ComponentGrammar` reads them with `DIMENSIONS` after the refusal of `[`, and the view of `217z11a-parser-declarator-id-view.md` returns them.

Measured over 36464 sources on the parser that already refuses `[`. `T` is one of `int`, `int.x`, `A`, `a.b`, `A.B<T>`, `A<T>`, `int[]`, `A @Y []`, `void`, also with `@X` before it; `D` is `@X []`, `@X [] []` or `@X(1) []`, also with comments and newlines between any two tokens.

| record component | oracle | jeer |
| --- | --- | --- |
| `T a D`, first, last or in between | formats | `',', ')', or '[' expected` |
| `T... a D`, last | formats | the same message |
| `T... a D`, before another one | `varargs parameter must be the last parameter` | the same message |
| `A<@Y(new int[] @Z {}) S>... a D` | `expected token` of GJF | the same message |
| `T a[]`, `T a[] D` | `legacy array notation not allowed on record components` | the oracle's message |
| `T... a[]`, `T... a[] D` | `legacy array notation not allowed on variable-arity parameter` | the oracle's message |

A throwaway change with all three tasks gave the oracle's result for all of these rows, and no source differed anew.

## Done when
- Each row gives the oracle's output or its rejection
- Oracle fixtures of our own cover an annotated dimension with and without an ellipsis, with a comment inside and in a long header in the gjf table, and an import that only such a dimension uses in the `unused-imports` table
- White-box tests of the parser cover a component with annotated dimensions
- The dev corpus still matches every file, and every fixture passes
