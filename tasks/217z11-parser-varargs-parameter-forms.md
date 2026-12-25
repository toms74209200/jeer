# Reject the parameters that javac refuses beside an ellipsis

Bounded context: `parser` (`ParameterGrammar` and `VarargsGrammar` of `src/parser/declarations.rs`, and `ComponentGrammar` of `src/parser/type_declarations.rs`).

jeer formats two kinds of parameters that the oracle rejects:

- `class A { void m(final int ... a[]) {} }`: `legacy array notation not allowed on variable-arity parameter`
- `class A { void m(final void @X ... a) {} }`: `<identifier> expected`

javac's rules, all in `JavacParser`:

- `formalParameter` reads the type with `parseType`, and for an ellipsis it sets the flag `VARARGS`. Then `variableDeclaratorId` reads the name. With that flag and a `[` as the next token it reports `legacy array notation not allowed on variable-arity parameter`. For a record component with a `[` as the next token it reports `legacy array notation not allowed on record components`. Then `bracketsOpt` reads the dimensions in every case, so neither check sees a `[` behind an annotation. The error is logged before the one of a varargs parameter that is not the last.
- The annotations before an ellipsis are read by `bracketsOpt`, which `term3` calls after a primitive type or a name, and pushed back for `formalParameter` (`typeAnnotationsPushedBack`). For `void`, `term3` returns right after the keyword and never calls `bracketsOpt`. The `@` is then the next token where `variableDeclaratorId` wants a name, whether an ellipsis follows or not.

`ParameterGrammar` reads the dimensions after the name without a look at the ellipsis. `ComponentGrammar` reads no dimensions. `VarargsGrammar` reads annotations after any type, `void` included. The grammar of a lambda parameter (`src/parser/lambdas.rs`) already reports `VarargsLegacyArray` and reads no annotations after `void`.

Measured at ec5525d0, whose parser is that of master 20ef44dc. A method stands for the first or a later parameter of a method, a constructor, a method of an interface or a record, and an element of an annotation type, which all give the same. The messages are the first ones; "bracket" is `',', ')', or '[' expected`.

| parameter | place | oracle | jeer |
| --- | --- | --- | --- |
| `T... a[]`, `T... a[][]` or `T... a // d`, a newline and `[]`, with `T` one of `int`, `int.x`, `A`, `a.b`, `A.B<T>`, `int[]`, `void`; also `final int ... a[]`, `int /* d */ ... a[]`, `int @X ... a[]` | method | `legacy array notation not allowed on variable-arity parameter` | formats |
| the same | method, before another parameter | the same message | `varargs parameter must be the last parameter` |
| the same, without `final` | record component, last or not | the same message | bracket |
| the same | lambda, last or not | the same message | the same message |
| `int a[]`, `int[] a[]`, `void a[]` | record component | `legacy array notation not allowed on record components` | bracket |
| the same | method, lambda | formats | formats |
| `int a @X []`, `int... a @X []` | record component | formats | bracket |
| the same | method, lambda | formats | formats |
| `void @X ... a`, `void @X @Y ... a`, with a line comment before the `@X` or before the `...` | method, record component | `<identifier> expected` | formats |
| `final void @X ... a`, `void @X ... a[]` | method | `<identifier> expected` | formats |
| `void @X ... a` | method or record component, before another one | `<identifier> expected` | `varargs parameter must be the last parameter` |
| `void @X ... a[]` | record component | `<identifier> expected` | bracket |
| `void @X a`, `void @X [] a` | method, record component | `<identifier> expected` | `illegal start of type` |
| `void @X ... a`, `void @X a`, `void @X [] a` | lambda | rejects | the same message |
| `int @X ... a`, `int.x @X ... a`, `A @X ... a`, `void... a`, `@X void... a`, `void a` | method, lambda, record component | formats | formats |
| `int @X a`, `A @X a`, `void[] a`, `void[] @X ... a`, `var... a[]` | method, lambda, record component | rejects | the same message |

The name `this` of a parameter that is not the first or of a record component is the rule of `allowThisIdent`, which `217z10b-parser-receiver-of-several-names.md` describes. It is no part of this task.

An annotated dimension of a record component is accepted, so the parsed component needs a place for it that `gjf` reads. Slice that row off if the change would touch both contexts at once.

## Done when
- Each row that differs gives the oracle's output or its rejection, and each row that agrees still does
- Oracle fixtures of our own in the gjf table cover each message for a method and for a record component, and an annotated dimension of a record component, and white-box tests of the parser cover each arm
- The dev corpus still matches every file, and every fixture passes
