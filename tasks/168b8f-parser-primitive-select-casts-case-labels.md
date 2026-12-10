# Accept primitive types with selects in casts and case labels

Bounded context: `parser` (`src/parser/`). Found by task 168b8, while checking type tests over a primitive type with selects (`a instanceof int.x`) on the oracle.

javac's parser reads a type that selects members of a primitive type (`int.x`, which only attribution rejects) wherever it reads a type: GJF formats `v = (int.x) a;` and `v = (int.x[]) a;` unchanged, and `switch (o) { case int.x y -> {} default -> {} }` as a case label with a binding (checked on the oracle). jeer's parser refuses the casts with `')' expected` (3:13) and the case label with `<identifier> expected` (3:26), while it reads the same types in a type test. A local variable declaration of such a type is refused by javac too (`int.x y = 1;`: `class expected`), as jeer does.

## Done when
- The parser accepts a cast to a primitive type with selects (`(int.x) a`, `(int.x[]) a`) and a case label pattern over one (`case int.x y`), with a small test of each in the parser's cast and pattern tables
- Every fixture and the dev corpus pass
