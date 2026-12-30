# Read lambdas behind explicit type arguments in a guard or a case constant as javac does

Bounded context: `parser`. Prerequisite: none. An acceptance difference: jeer formats what the oracle refuses.

`JavacParser` (JDK 25) reads a guard and a case constant in the mode `EXPR | NOLAMBDA`. `selectExprMode` keeps `NOLAMBDA`, but `typeArgumentsOpt(int useMode)` calls `setMode(useMode)`, which drops it. So behind an operand that starts with explicit type arguments (`<D>this()`, `<D>super().a()`) the rest of the same expression is read with lambdas again: a later operand that is a name or an implicit parameter list in front of the `->` of the case becomes a lambda, and the arrow of the case is missing at the end. Type arguments behind a dot, behind `::` or behind `new` do not drop the mode, nor do those in parentheses or in arguments, which are read with a mode of their own. jeer keeps the mode for the whole guard.

## Measured

With the Spotless oracle at 0c99e8c5b, in the profile gjf. The mode is one of the parser, so the profile unused-imports refuses the same sources.

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { switch (x) { case D d when <D>this() | b -> { } } } }` | 1:69 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when <D>this()::m | b -> { } } } }` | 1:72 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when <D>super().a() && b -> { } } } }` | 1:75 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when <D>this() + b -> { } } } }` | 1:69 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when <D>this() ? a : b -> { } } } }` | 1:73 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when a | <D>this() | b -> { } } } }` | 1:73 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when !<D>this() | b -> { } } } }` | 1:70 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when <D>this() | (b) -> { } } } }` | 1:71 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when <D>this() | 1 -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when <D>this() | b.c -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when <D>this() | b() -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when <D>this() | b + 1 -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when <D>this() -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when <D>this() instanceof D -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when (<D>this() | b) -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when a.<D>f() | b -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when this() | b -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when D::<D>m | b -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when f(<D>this()) | b -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when f(<D>this(), b) -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when <D>this() instanceof D && b -> { } } } }` | 1:83 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when <D>this() | (b) + b -> { } } } }` | 1:75 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when new <D>D() | b -> { } } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when <D>this() | -b -> { } } } }` | 1:70 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when <D>this() | (D) b -> { } } } }` | 1:73 : or -> expected | accepted |
| `class A { void f() { switch (x) { case <D>this() | b -> { } } } }` | 1:60 : or -> expected | accepted |
| `class A { void f() { switch (x) { case <D>this() + b -> { } } } }` | 1:60 : or -> expected | accepted |
| `class A { void f() { switch (x) { case 1, <D>this() | b -> { } } } }` | 1:63 : or -> expected | accepted |
| `class A { Object o = switch (x) { case D d when <D>this() | b -> 1; }; }` | 1:67 : or -> expected | accepted |
| `class A { void f() { switch (x) { case D d when <D>this() | b: } } }` | accepted | the same |
| `class A { void f() { switch (x) { case D d when @X <D>this()::m | b -> { } } } }` | 1:75 : or -> expected | 1:52 did not generate token "@" |
| `class A { void f() { switch (x) { case D d when @X <D>this()::m -> { } } } }` | accepted | the same |

## Done when
- Every row gives the oracle's answer, message and place in both profiles, pinned by small tests, with an oracle fixture
- No generated source and no prefix of a fixture that agrees with the oracle today differs
- No nesting shape takes more stack, and accepted sources are not parsed more slowly
- The dev corpus still matches every file, and every fixture passes
