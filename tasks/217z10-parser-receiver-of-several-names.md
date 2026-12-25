# Parse a receiver parameter whose qualifier has several names

Bounded context: `parser` (`Parameter::Receiver` of `src/parser/declarations.rs`).

javac compiles `class A { class B { class C { C(A.B A.B.this) { } } } }`, the receiver of a constructor two classes deep, and the oracle keeps `A.B.this` as it is. jeer rejects the file with `',', ')', or '[' expected` at the `.` after the first name.

The rule: `variableDeclaratorId` of javac reads the name of any parameter with `qualident(false)`. An identifier other than `this` is the name of the parameter, and everything else is the expression of a receiver, so the names before `this` may be any number. When `allowThisIdent` is set, it reports `wrong receiver parameter name` for a select that does not end in `this`. It is unset after the first parameter, for a lambda and for a record component. The grammar of jeer looks for `this` or for one identifier, a `.` and `this`, and reads anything else as a name.

Measured at master 20ef44dc:

| source | oracle | jeer |
| --- | --- | --- |
| `A.B.this`, `a.b.this`, `a.B.this`, `A.B.C.this` or `a.b.C.D.this` after the type of the first parameter of a method or a constructor, with no modifier, `final` or `@X`, alone or before a second parameter | formats | rejects |
| the same with a comment before the first name, before a `.` or after a `.` | formats | rejects |
| `A.this` or `this` in the same places | formats | formats |
| `this.this` or `A.this.this`, which javac parses | formats | rejects |
| `A.B`, `A.b` or `A.B.C` as the name of the first parameter | rejects: `wrong receiver parameter name` | rejects: `',', ')', or '[' expected` |
| `A.B[]`, `A.this[]` or `A.B.this[]` as the name of the first parameter | rejects: `legacy array notation not allowed on receiver parameter` | rejects: `',', ')', or '[' expected` |
| `A.this` as the name of the second parameter | rejects: `as of release 8, 'this' is allowed as the parameter name for the receiver type only` | formats |
| `A.B.this` as the name of the second parameter | the same rejection | rejects: `',', ')', or '[' expected` |

The visitor of `gjf` writes the names of the qualifier through `typed_names`, which already takes any number of fields, so it only has to follow the shape of the parsed qualifier. A change of that shape has to be sliced if it would touch both contexts at once.

## Done when
- Each row gives the oracle's output or its rejection
- Oracle fixtures of our own in the gjf table cover a qualifier of two and of three names and each rejection, and white-box tests of the parser cover each arm
- The dev corpus still matches every file, and every fixture passes
