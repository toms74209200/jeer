# Report `this` as the name of a member behind type parameters as javac does

Bounded context: `parser`. Prerequisite: none.

In a class body javac reads type parameters behind the type of a member and then the name with `ident`, which logs the message of `this`. jeer asks for an identifier in front of the type parameters. This has nothing to do with the trial parse.

Measured at the head of 217z37a, profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { D @X(1) [] <D>this() { } }` | 1:25 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:21 <identifier> expected |
| `class A { int this() { } }` | 1:15 as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | the same |
| `class A { <D> this() { } }` | 1:15 illegal start of type | the same |

Both sides refuse every row. Rare: met once in the generated sources of 217z71.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
