# Read a method reference as the type of a nested pattern

Bounded context: `parser`. Prerequisite: none. An acceptance difference: jeer rejects what the oracle formats. If the layout of such a type needs a change in `gjf` as well, slice the task.

`parsePattern` of `JavacParser` (JDK 25) reads the type of a nested pattern with `unannotatedType(allowVar, TYPE | NOLAMBDA)`, as it reads the one of a target of `instanceof`. So the type can be a method reference with selectors and operators behind it. `TypeTestTarget` in `src/parser/instanceof.rs` reads this form, `patterned` in `src/parser/patterns.rs` does not.

Measured at the head of 217z77, profile gjf; the rows with `*` were measured in unused-imports too and give the same:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { boolean b = o instanceof R(B<T>[]::m(int x)); }` * | accepted | 1:44 <identifier> expected |
| `class A { boolean b = o instanceof R(B<T>[]::m x); }` * | accepted | 1:44 <identifier> expected |
| `class A { boolean b = o instanceof R(@X B<T>[]::m x); }` | accepted | 1:47 <identifier> expected |
| `class A { boolean b = o instanceof R(@X B<T>[]::m(int x)); }` | 1:38 annotations not allowed on record patterns | 1:47 <identifier> expected |
| `class A { boolean b = o instanceof R(final B<T>[]::m x); }` | accepted | 1:50 <identifier> expected |
| `class A { boolean b = o instanceof R(B<T>[]::<@X E>m(int x)); }` | 1:47 annotations not allowed on record patterns | 1:44 <identifier> expected |
| `class A { boolean b = o instanceof R(B<T>[]::m[0].f()::n x); }` | accepted | 1:44 <identifier> expected |
| `class A { boolean b = o instanceof R(B<T>[]::m + 1 x); }` | accepted | 1:44 <identifier> expected |
| `class A { boolean b = o instanceof R(B<T>[]::m ? 1 : p x); }` | accepted | 1:44 <identifier> expected |
| `class A { boolean b = o instanceof R(B<T>[]::m = p x); }` | accepted | 1:44 <identifier> expected |
| `class A { boolean b = o instanceof R(int.F[]::m x); }` | accepted | 1:45 <identifier> expected |
| `class A { boolean b = o instanceof R(S(B<T>[]::m x)); }` | accepted | 1:46 <identifier> expected |
| `class A { boolean b = o instanceof R(int y, B<T>[]::m x); }` | accepted | 1:51 <identifier> expected |
| `class A { void f() { switch (o) { case @X B<T>[]::m x -> { } } } }` | accepted | 1:49 <identifier> expected |
| `class A { void f() { switch (o) { case final B<T>[]::m x -> { } } } }` | accepted | 1:52 <identifier> expected |
| `class A { void f() { switch (o) { case final B<T>[]::m(int x) -> { } } } }` | 1:40 modifier final not allowed here | 1:52 <identifier> expected |
| `class A { boolean b = o instanceof R(B[]::m x); }` | 1:41 <identifier> expected | the same |
| `class A { void f() { switch (o) { case R(B<T>[]::m x) -> { } } } }` * | 1:51 ')' or ',' expected | the same |
| `class A { void f() { switch (o) { case B<T>[]::m x -> { } } } }` | 1:49 : or -> expected | the same |
| `class A { void f() { switch (o) { case int.F[]::m x -> { } } } }` | 1:44 class expected | the same |

## Done when
- Every row is answered as the oracle does in both profiles, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
