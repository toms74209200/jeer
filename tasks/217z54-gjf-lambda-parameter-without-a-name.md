# Refuse an implicit lambda parameter without a name

Bounded context: `gjf`. Prerequisite: none.

`implicitParameter` of `JavacParser` (JDK 25) gives a parameter that is missing in front of a comma the name `<error>` and logs nothing. google-java-format then writes that name where the source has the comma, and `OpsBuilder` refuses it. jeer reads the parameter without a name as the parser should, and its formatter writes nothing for it, so the source is accepted.

Measured at master 82e510f0f with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = (, b) -> 1; }` | 1:22 expected token: ','; generated <error> instead | accepted |
| `class A { Object o = ( , b, c) -> 1; }` | 1:22 expected token: ','; generated <error> instead | accepted |
| `class A { Object o = (, _) -> 1; }` | 1:22 expected token: ','; generated <error> instead | accepted |
| `class A { Object o = (a, , b) -> 1; }` | 1:22 expected token: ','; generated <error> instead | accepted |
| `class A { Object o = (a, , , b) -> 1; }` | 1:22 expected token: ','; generated <error> instead | accepted |
| `class A { Object o = (a, /* c */, b) -> 1; }` | 1:22 expected token: ','; generated <error> instead | accepted |
| `class A { Object o = f((, b) -> { }); }` | 1:24 expected token: ','; generated <error> instead | accepted |
| `class A { Object o = b ? (, a) -> 1 : c; }` | 1:26 expected token: ','; generated <error> instead | accepted |
| `class A { Object o = (B) (, a) -> 1; }` | 1:26 expected token: ','; generated <error> instead | accepted |
| `class A { void f() { return (, a) -> 1; } }` | 1:29 expected token: ','; generated <error> instead | accepted |
| `enum E { X((, a) -> 1) }` | 1:12 expected token: ','; generated <error> instead | accepted |
| `class A { Object o = (a, ) -> 1; }` | 1:24 ')' expected | the same |
| `class A { Object o = (a, , ) -> 1; }` | 1:24 ')' expected | the same |
| `class A { Object o = (,) -> 1; }` | 1:23 illegal start of type | the same |

The profile unused-imports accepts the first row, as jeer does: the parser stays as it is.

## Done when
- Every row is reported as the oracle does, pinned by small tests, with an oracle fixture in the gjf table
- The profile unused-imports still accepts the first row, pinned by an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
