# Parse a receiver parameter whose qualifier has several names

Bounded context: `parser` (`ParameterGrammar` of `src/parser/declarations.rs`, `ParameterName` of `src/parser/lambdas.rs`, `ComponentGrammar` of `src/parser/type_declarations.rs`).

javac compiles `class A { class B { class C { C(A.B A.B.this) { } } } }`, the receiver of a constructor two classes deep, and the oracle keeps `A.B.this` as it is. jeer rejects the file with `',', ')', or '[' expected` at the `.` after the first name.

## javac's rule

All in `JavacParser` of JDK 25.

- `formalParameters` sets `allowThisIdent` for the first parameter of a method, a constructor or an element of an annotation type. The flag is unset for every later parameter, for a lambda and for a record component.
- `variableDeclaratorId` reads the name with `qualident(false)`: names with a `.` between them and no annotations. `ident` takes `this` as one of the names, at any place, only with the flag. Without it, `this` is reported at its place. `assert` and `enum` are reported there too.
- The `_` is refused there for a parameter of a method and a component of a record, alone or among other names. A lambda or a `catch` reads one `_` before it looks for names, so a `.` after it is refused instead.
- One name other than `this` is the name of the parameter. Everything else is the expression of a receiver, whatever the flag is. With the flag, the token after the last name is the place of up to one error, the first of these that holds: an ellipsis was read, the token is a `[`, the last name is not `this`.
- A receiver has no dimensions, so a `[` after it is left for `formalParameters`, which refuses it.
- A lambda parameter with neither a modifier nor an ellipsis reads no name at all unless the token is an identifier, `_`, `assert` or `enum`. A `this` there is left for `formalParameters`.
- A `catch` calls the same function without the flag.

## jeer

`ParameterGrammar` looks for `this` or for one identifier, a `.` and `this`, at any parameter, and reads anything else as one name. The grammars of a lambda parameter, a record component and a `catch` read one name.

`Parameter::Receiver` holds its qualifier as an `Option` of a name with its dot. The visitor of `gjf` reads it with `as_slice` and writes any number of pairs, so a `Vec` of the same pairs in its place needs no change of `gjf`. A throwaway change of `parser` alone confirmed it, with the counts below.

## Measured

At master d2f9b42f. "this", "wrong", "array", "varargs" and "bracket" stand for `as of release 8, 'this' is allowed as the parameter name for the receiver type only`, `wrong receiver parameter name`, `legacy array notation not allowed on receiver parameter`, `varargs notation not allowed on receiver parameter` and `',', ')', or '[' expected`. The messages are the first ones.

"First" is the first parameter of a method, a constructor, a method of an interface or a record, or an element of an annotation type, alone or before another one. "Later" is any other parameter of these.

| name | place | oracle | jeer |
| --- | --- | --- | --- |
| `A.B.this`, `a.b.this`, `A.B.C.this` or `a.b.C.D.this`, with no modifier, `final` or `@X`, also with a comment before a name or beside a `.` | first | formats | bracket |
| `this.this`, `A.this.this` | first | formats | bracket |
| `this`, `A.this` | first | formats | formats |
| `A.B`, `A.B.C`, `A.this.B`, `this.A` | first | wrong | bracket |
| `this[]`, `A.this[]`, `A.B.this[]`, `A.B[]` | first | array | bracket |
| `A.B.this`, `A.B`, `A.B[]` after an ellipsis | first | varargs | bracket |
| `this`, `A.this`, `this[]`, `A.this[]` after an ellipsis | first | varargs | the same message |
| `this`, `A.this` | later | this | formats |
| `this`, `A.this`, `this.this`, `A.this.B`, `A.this[]` after an ellipsis | later | this | varargs |
| `A.B.this`, `this.this`, `A.this.B`, `this[]`, `A.this[]` | later | this | bracket |
| `this`, `this.this`, `this.A`, `this[]`, also after an ellipsis | record component, first or later | this | `<identifier> expected` |
| `A.this`, `A.B.this`, `A.this[]` | record component, lambda parameter | this | bracket |
| `this`, `this.A`, `this[]` with no modifier and no ellipsis | lambda parameter | rejects | the same message |
| `A.int`, `A.super`, `A.`, `A.@X B` | all | `<identifier> expected` | bracket |
| `A.assert`, `A.enum` | all | the message of the keyword | bracket |
| `enum.A` | first, later, record component | the message of the keyword | `<identifier> expected` |
| `A._` | all | `underscore not allowed here` | bracket |
| `_`, `_[]` | first, later | `underscore not allowed here` | formats |
| `_` | record component | `underscore not allowed here` | formats |
| `_[]` | record component | `underscore not allowed here` | bracket |
| `_.A`, `_.this` | first, later, record component | `underscore not allowed here` | bracket |
| `A.B`, `A.B.C` | later, record component, lambda parameter | javac accepts it, then GJF fails on its own output: `expected token: 'A'; generated B instead` or `did not generate token`; after an ellipsis and before another parameter: `varargs parameter must be the last parameter` | bracket |
| the rows of a record component | `catch` | the same messages | `')' expected` or `<identifier> expected` |

jeer rejects the last two rows already, with another message. No source of the kind before the last can be formatted, so the parser may keep the message of the `.` there.

Over 26000 generated sources with zero to four names before `this`, the oracle and jeer differ on 20652. For 10931 of them the oracle formats and jeer rejects, and for 306 the other way around. With the throwaway change 642 differ, all of them a rejection with another message for a name that does not end in `this` where the flag is unset. No source differs anew.

The `_` alone is one more name that `qualident` refuses. A grammar that kept accepting it would need a branch that javac does not have. The dimensions after an ordinary name belong to `217z11-parser-varargs-parameter-forms.md`.

## Done when
- Each row but the last two gives the oracle's output or its rejection, and the last two still reject
- Oracle fixtures of our own in the gjf table cover a qualifier of two and of three names and each rejection, and white-box tests of the parser cover each arm
- The dev corpus still matches every file, and every fixture passes
