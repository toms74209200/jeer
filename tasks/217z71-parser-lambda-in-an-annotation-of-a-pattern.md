# Refuse implicit lambdas in the annotations of the type of a pattern

Bounded context: `parser`. Prerequisite: none.

`parsePattern` of `JavacParser` (JDK 25) reads the type of a pattern in the mode `TYPE | NOLAMBDA`. `selectExprMode` and `selectTypeMode` keep `NOLAMBDA`, so it holds for the value of an annotation inside this type too. There a lambda whose parameters have no type is not read as one. An explicit lambda, a lambda without parameters and the annotations in front of the type are not touched. An argument and an initializer are read with a fresh mode. jeer reads these values with lambdas and accepts the sources.

Measured at the head of 217z63, the same in the profiles unused-imports and gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { boolean b = o instanceof R(A @X(a -> 1) [] c); }` | 1:44 ')' expected | accepted |
| `class A { boolean b = o instanceof R(A @X((a, b) -> 1) [] c); }` | 1:45 ')' expected | accepted |
| `class A { boolean b = o instanceof R(int @X(a -> 1) [] c); }` | 1:46 ')' expected | accepted |
| `class A { boolean b = o instanceof R(A<B> @X(a -> 1) [] c); }` | 1:47 ')' expected | accepted |
| `class A { boolean b = o instanceof R(A[] @X(a -> 1) [] c); }` | 1:46 ')' expected | accepted |
| `class A { boolean b = o instanceof R(A.@X(a -> 1) B c); }` | 1:44 ')' expected | accepted |
| `class A { boolean b = o instanceof R(A<@X(a -> 1) B> c); }` | 1:44 ')' expected | accepted |
| `class A { boolean b = o instanceof R(A @X({a -> 1}) [] c); }` | 1:45 annotation is missing element value | accepted |
| `class A { boolean b = o instanceof R(A @X(x = a -> 1) [] c); }` | 1:48 ')' expected | accepted |
| `class A { void f() { switch (o) { case R(A @X(a -> 1) [] c) -> { } } } }` | 1:48 ')' expected | accepted |
| `class A { void f() { switch (o) { case A @X(a -> 1) [] c -> { } } } }` | 1:46 ')' expected | accepted |
| `class A { boolean b = o instanceof R(A @X(y ? a -> 1 : z) [] c); }` | 1:48 : expected | accepted |
| `class A { boolean b = o instanceof R(A @X((Object) a -> 1) [] c); }` | 1:53 ')' expected | accepted |
| `class A { boolean b = o instanceof R(A @X(@Y(a -> 1)) [] c); }` | 1:47 ')' expected | accepted |
| `class A { boolean b = o instanceof R(S(A @X(a -> 1) [] c)); }` | 1:46 ')' expected | accepted |
| `class A { void f() { switch (o) { case A.@X(a -> 1) B c -> { } } } }` | 1:46 ')' expected | accepted |
| `class A { void f() { switch (o) { case A @X((a) -> 1) [] c -> { } } } }` | 1:48 ')' expected | accepted |
| `class A { boolean b = o instanceof R(@X(a -> 1) A c); }` | accepted | the same |
| `class A { boolean b = o instanceof R(A @X((int a) -> 1) [] c); }` | accepted | the same |
| `class A { boolean b = o instanceof R(A @X(() -> 1) [] c); }` | accepted | the same |
| `class A { boolean b = o instanceof R(A @X(1) [] c); }` | accepted | the same |
| `class A { boolean b = o instanceof R(A @X(f(a -> 1)) [] c); }` | accepted | the same |
| `class A { boolean b = o instanceof A @X(a -> 1) [] c; }` | accepted | the same |
| `class A { boolean b = o instanceof R(A @X(new B(a -> 1)) [] c); }` | accepted | the same |
| `class A { boolean b = o instanceof R(A @X(new B() { Object p = a -> 1; }) [] c); }` | accepted | the same |
| `class A { boolean b = o instanceof final A @X(a -> 1) [] c; }` | accepted | the same |
| `class A { boolean b = (A @X(a -> 1) []) o; }` | accepted | the same |
| `class A { void f() { for (A @X(a -> 1) [] c : d) { } } }` | accepted | the same |
| `class A { void f() { switch (o) { case @X(a -> 1) A c -> { } } } }` | accepted | the same |

## Done when
- Every row is reported as the oracle does in both profiles, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
