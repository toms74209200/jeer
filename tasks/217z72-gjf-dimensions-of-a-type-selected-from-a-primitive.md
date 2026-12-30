# Indent the dimensions of a type selected from a primitive or from dimensions as the oracle does

Bounded context: `gjf`. Prerequisite: none.

A parameter whose type is selected from a primitive type or behind dimensions and has dimensions at its end is written with the wrong indentation once the type breaks. jeer indents the parts of the type by 4 more than the oracle and may break in front of the dimensions, where the oracle keeps them on the last name. Both stay on one line without a break, so the difference shows only behind a forced one, such as a class body in an annotation.

Measured at the head of 217z63 with the profile gjf. The numbers are the leading spaces of `new B() {` and of the line that holds the dimensions:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f(int.@X(new B() { int d; }) x [] c) { } }` | 14, 10 `x[]` | 18, 14 `x[]` |
| `class A { void f(int.@X(new B() { int d; }) x [] ... c) { } }` | 14, 10 `x[]...` | 18, 14 `x[]...` |
| `class A { void f(int.@X(new B() { int d; }) x.y [] c) { } }` | 18, 14 `.y[]` | 22, 14 `[]` on its own line |
| `class A { void f(int.@X(new B() { int d; }) x<B> [] c) { } }` | 18, 14 `B>[]` | 22, 14 `[]` on its own line |
| `class A { void f(C[].@X(new B() { int d; }) x [] c) { } }` | 14, 10 `x[]` | 18, 14 `x[]` |
| `class A { void f(C[].@X(new B() { int d; }) x [] ... c) { } }` | 14, 10 `x[]...` | 18, 14 `x[]...` |
| `class A { void f(C[].@X(new B() { int d; }) x.y [] c) { } }` | 18, 14 `.y[]` | 22, 14 `[]` on its own line |
| `class A { void f(C @X(new B() { int d; }) [].x [] c) { } }` | 22, 14 `.x[]` | 26, 14 `[]` on its own line |
| `class A { void f(C[].@X(new B() { int d; }) x c) { } }` | as jeer | the same |
| `class A { void f(A.@X(new B() { int d; }) x [] c) { } }` | as jeer | the same |
| `class A { void f(int.@X(new B() { int d; }) x c) { } }` | as jeer | the same |
| `class A { void f() { Object o = (int.@X(new B() { int d; }) x []) y; } }` | as jeer | the same |
| `class A { void f(int.@X x [] c) { } }` | as jeer | the same |

## Done when
- Every row is written as the oracle does, pinned by small tests, with an oracle fixture
- No generated source that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
