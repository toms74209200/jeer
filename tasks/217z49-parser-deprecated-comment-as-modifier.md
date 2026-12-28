# Refuse a deprecated Javadoc comment in front of a case constant or a record component

Bounded context: `parser`. Prerequisite: none.

`JavacParser.modifiersOpt` (JDK 25) adds the flag `DEPRECATED` when a Javadoc comment in front of its first token holds a `@deprecated` tag (`Token.deprecatedFlag`). Nearly every caller masks that flag. Two do not:

- `parseCaseLabel` takes modifiers with any flag for the start of a pattern, so a constant behind such a comment is read as a pattern
- `formalParameter` refuses any flag in front of a record component. The error is at the place of the modifiers, which is none without an annotation

jeer accepts and formats all of these. Measured at master 04fb96904 with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { switch (a) { case /** @deprecated */ 1: } } }` | 1:59 illegal start of type | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ 1 -> g(); } } }` | 1:59 illegal start of type | accepted |
| `class A { int x = switch (a) { case /** @deprecated */ 1 -> 2; default -> 3; }; }` | 1:56 illegal start of type | accepted |
| `class A { void f() { switch (a) { case 1, /** @deprecated */ 2: } } }` | 1:62 illegal start of type | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ B: } } }` | 1:60 <identifier> expected | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ B.C: } } }` | 1:62 <identifier> expected | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ B.c + 1: } } }` | 1:62 <identifier> expected | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ f(1): } } }` | 1:61 illegal start of type | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ null: } } }` | 1:59 illegal start of type | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ "a": } } }` | 1:59 illegal start of type | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ -1: } } }` | 1:59 illegal start of type | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ (1): } } }` | 1:59 illegal start of type | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ /** d */ 1: } } }` | 1:68 illegal start of type | accepted |
| `class A { void f() { switch (a) { case /** @deprecated */ /* c */ 1: } } }` | 1:67 illegal start of type | accepted |
| `class A { void f() { switch (a) { case /** d */ /** @deprecated */ 1: } } }` | 1:68 illegal start of type | accepted |
| `record R(/** @deprecated */ int a) { }` | no place, record components cannot have modifiers | accepted |
| `record R(int a, /** @deprecated */ int b) { }` | no place, record components cannot have modifiers | accepted |
| `record R(/** @deprecated */ int... a) { }` | no place, record components cannot have modifiers | accepted |
| `class A { record R(/** @deprecated */ int a) { } }` | no place, record components cannot have modifiers | accepted |
| `record R(/** @deprecated */ @A int a) { }` | 1:29 record components cannot have modifiers | accepted |
| `record R(@A /** @deprecated */ int a) { }` | accepted | the same |
| `record R(/** @deprecated */) { }` | accepted | the same |
| `record R(/** d */ int a) { }` | accepted | the same |
| `class A { void f() { switch (a) { case /** @deprecated */ B b: } } }` | accepted | the same |
| `class A { void f() { switch (a) { case /** @deprecated */ R(int b): } } }` | accepted | the same |
| `class A { void f() { switch (a) { case /* @deprecated */ 1: } } }` | accepted | the same |
| `class A { void f() { switch (a) { case /** a @deprecated */ 1: } } }` | accepted | the same |
| `class A { void f() { switch (a) { case /** d */ 1: } } }` | accepted | the same |
| `class A { void f() { switch (a) { case B, /** @deprecated */ default: } } }` | 1:62 default label not allowed here | the same |
| `class A { void f() { switch (a) { /** @deprecated */ case 1: } } }` | accepted | the same |
| `class A { void f(/** @deprecated */ int a) { } }` | accepted | the same |
| `class A { boolean b = a instanceof /** @deprecated */ B; }` | accepted | the same |

What makes a comment deprecated is decided in `JavaTokenizer.BasicComment` (JDK 25). Read it before the change: the tag has to start a line of the comment.

## Done when
- Every row is reported as the oracle does, pinned by small tests, with an oracle fixture in the gjf table for a case constant and one for a record component
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
