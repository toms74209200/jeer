# Read a method reference as the type of a declaration

Bounded context: `parser` first, to hold it, then `gjf`, then `parser`, to accept it; slice the task, one branch for each. Prerequisites: 217z22d, 217z22e. An acceptance difference: jeer rejects what the oracle formats. 217z85 is the same for the type of a nested pattern.

javac's rule (`JavacParser` of JDK 25): `term3Rest` reads brackets in the mode `TYPE`, and when `::` follows them it selects the mode `EXPR` and goes on. So every place that reads a type with `parseType` or `unannotatedType` takes the method reference with the selectors and operators behind it. The case of a name or a primitive type without type arguments takes its brackets itself, without that choice, so `B[]::m` is no type there.

`TypeTestTarget` in `src/parser/instanceof.rs` reads this form for the target of `instanceof`, and `Referenced` of `TestedType` holds it. An `ArgumentType` has no place for it, and its size must not grow (217z3b, "Shared with").

Measured at the head of 217z22c with the profile gjf. Every accepted source is written with the type as it is:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { int.x[]::m y; }` | accepted | 1:18 <identifier> expected |
| `class A { B<T>[]::m y; }` | accepted | 1:17 <identifier> expected |
| `class A { B<T>[]::new y; }` | accepted | 1:17 <identifier> expected |
| `class A { B<T>[]::m.x y; }` | accepted | 1:17 <identifier> expected |
| `class A { B<T>[]::m + 1 y; }` | accepted | 1:17 <identifier> expected |
| `class A { B<T>[]::m ? 1 : 2 y; }` | accepted | 1:17 <identifier> expected |
| `class A { <T> B<T>[]::m y() { } }` | accepted | 1:21 <identifier> expected |
| `class A { void f(int.x[]::m y) { } }` | accepted | 1:25 <identifier> expected |
| `class A { void f(B<T>[]::m y) { } }` | accepted | 1:24 <identifier> expected |
| `record R(B<T>[]::m y) { }` | accepted | 1:16 <identifier> expected |
| `class A { void f() { final B<T>[]::m y; } }` | accepted | 1:34 <identifier> expected |
| `class A { void f() { for (final B<T>[]::m y : z) { } } }` | accepted | 1:39 <identifier> expected |
| `class A { void f() { try (final B<T>[]::m y = z) { } } }` | accepted | 1:39 <identifier> expected |
| `class A { void f() { try { } catch (B<T>[]::m y) { } } }` | accepted | 1:43 <identifier> expected |
| `int.x[]::m y;` | accepted | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `B<T>[]::m y;` | accepted | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `B<T>[]::m f() { }` | accepted | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `class A extends B<T>[]::m { }` | accepted | 1:23 '{' expected |
| `class A implements B<T>[]::m { }` | accepted | 1:26 '{' expected |
| `class A { int.x @X []::m y; }` | 1:11 expected token: '@'; generated : instead | 1:22 <identifier> expected |
| `class A { void f(int.x[]::m... y) { } }` | Unexpected type tree: int.x[]::m (...) | 1:25 <identifier> expected |
| `class A<T extends B<T>[]::m> { }` | 1:30 illegal start of expression | 1:25 > expected |
| `class A { C<B<T>[]::m> y; }` | 1:25 > or ',' expected | 1:19 > or ',' expected |
| `class A { B<T>[]::m(int x); }` | 1:20 <identifier> expected | 1:17 <identifier> expected |
| `int.x[]:: #` | 1:11 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `class A { B[]::m y; }` | 1:14 <identifier> expected | the same |
| `class A { int[]::m y; }` | 1:16 <identifier> expected | the same |
| `class A { B<T>::m y; }` | 1:15 <identifier> expected | the same |

## Done when
- Every row is answered as the oracle does, pinned by small tests, with an oracle fixture in gjf and one in unused-imports for the names of such a type
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
