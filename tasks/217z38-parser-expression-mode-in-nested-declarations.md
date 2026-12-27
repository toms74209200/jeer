# Name the expression where a declaration stands inside one

Bounded context: `parser`. Prerequisite: 217z27.

`JavacParser.illegal` (JDK 25) says "illegal start of expression" or "illegal start of type" by the parser's mode. `term` sets the mode and puts it back when it returns, so a declaration in the body of an anonymous class, of a lambda or of a switch expression is still read in the mode of the expression around it. `bracketsOpt` refuses annotations without brackets behind a name there, and `typeArgumentsOpt` the type arguments of an enum constant. jeer always says "illegal start of type".

Measured at the head of 217z28 with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { Object o = new B() { int x @A; }; }` | 1:38 illegal start of expression | 1:38 illegal start of type |
| `class A { Object o = new B() { int x = 1, y @A; }; }` | 1:45 illegal start of expression | 1:45 illegal start of type |
| `class A { Object o = new B() { int f() @A { } }; }` | 1:40 illegal start of expression | 1:40 illegal start of type |
| `class A { Object o = new B() { void f(int a @A) { } }; }` | 1:45 illegal start of expression | 1:45 illegal start of type |
| `class A { Object o = new B() { void f() { int x @A; } }; }` | 1:49 illegal start of expression | 1:49 illegal start of type |
| `class A { Object o = new B() { class C { int x @A; } }; }` | 1:48 illegal start of expression | 1:48 illegal start of type |
| `class A { Object o = new B() { enum E { X { int x @A; } } }; }` | 1:51 illegal start of expression | 1:51 illegal start of type |
| `class A { Object o = new B() { enum E { <T> X } }; }` | 1:41 illegal start of expression | 1:41 illegal start of type |
| `class A { Object o = () -> { int x @A; }; }` | 1:36 illegal start of expression | 1:36 illegal start of type |
| `enum E { X(new B() { int x @A; }) }` | 1:28 illegal start of expression | 1:28 illegal start of type |
| `class A { @X(new B() { int x @A; }) int z; }` | 1:30 illegal start of expression | 1:30 illegal start of type |
| `class A { Object o = switch (a) { default -> { int x @A; } }; }` | 1:54 illegal start of expression | 1:54 illegal start of type |
| `class A { int x @A; }` | 1:17 illegal start of type | the same |
| `enum E { X(1) { int x @A; } }` | 1:23 illegal start of type | the same |
| `class A { void f() { int x @A; } }` | 1:28 illegal start of type | the same |

Rare: of 80,000 sources generated for the bodies of anonymous classes and enum constants 28 differ this way, 2 of 20,455 generated sources with an error anywhere, and no prefix of a fixture input.

The mode belongs to the place where the declaration stands, so it is known when the expression is entered. Carry it to the refusal; do not look for the enclosing expression afterwards.

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
