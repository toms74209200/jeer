# Report the errors javac's trial parse of a top level member logs first

Bounded context: `parser`. Prerequisite: 217z34.

`JavacParser.parseCompilationUnit` (JDK 25) reads a member at the top level twice. The first time a `VirtualParser` tries whether it is a method or a field. That parser keeps its syntax errors to itself, but what the parser gives to `log.error` directly is reported at once. So such an error of the member is javac's first one, even when a syntax error stands in front of it. jeer reports the error that comes first in the source. In a class body, which is read once, the two agree.

Measured with the profile gjf at the head of 217z34, the rows with `new C()` at the head of 217z28:

| source | oracle | jeer |
| --- | --- | --- |
| `void f(b, static int a) { }` | 1:18 modifier static not allowed here | 1:9 <identifier> expected |
| `void f(b, final final int a) { }` | 1:17 repeated modifier | 1:9 <identifier> expected |
| `void f(b, int... c, int d) { }` | 1:18 varargs parameter must be the last parameter | 1:9 <identifier> expected |
| `void f(var a, static int b) { }` | 1:22 modifier static not allowed here | 1:8 'var' is not allowed here |
| `void f(b, int a) { int 1; }` | 1:20 not a statement | 1:9 <identifier> expected |
| `void f() { g(1 2); x + 1; }` | 1:22 not a statement | 1:15 ')' or ',' expected |
| `void f() { int y = ; x + 1; }` | 1:24 not a statement | 1:20 illegal start of expression |
| `void f() { if (a { } x + 1; }` | 1:24 not a statement | 1:17 ')' expected |
| `void f(static @` | 1:16 modifier static not allowed here | 1:16 reached end of file while parsing |
| `void f() { (B) new C() { int 1; }; }` | 1:12 not a statement | 1:29 <identifier> expected |
| `void f() { a + new C() { int x }; }` | 1:14 not a statement | 1:31 ';' expected |
| `class A { void f(b, static int a) { } }` | 1:19 <identifier> expected | the same |
| `class A { void f() { int y = ; x + 1; } }` | 1:30 illegal start of expression | the same |
| `void f(b, int a, 1) { }` | 1:9 <identifier> expected | the same |

Of 60,000 sources generated for the modifiers of local declarations, 325 differ in a member at the top level with more than one error, most of them this way. The parser stops at its first error, so what javac reads behind it has to be recovered as javac does. Slice this task before the first change if that takes more than one branch. The same errors in front of a bad token are rows of 217z25c.

Measured at the head of 217z63. A member that is refused is read once more with `Attempt::Trial`, in which a parameter in an annotation leaves the permission to push annotations back alone. Whatever error that read meets is reported, a syntax error of it too, since jeer does not tell apart which errors javac logs:

| source | oracle | jeer |
| --- | --- | --- |
| `void f(int @X((int a) -> 1) ... c` | 1:12 illegal start of type | 1:34 reached end of file while parsing |
| `void f(int @X((int a) -> 1) ... c) { return }` | 1:12 illegal start of type | 1:45 illegal start of expression |
| `void f(int @X(new int[] @Y {1}) [] c, int... d, int e) { }` | 1:46 varargs parameter must be the last parameter | 1:25 illegal start of type |
| `void f(int @X((int a) -> 1) ... c, int d) { }` | 1:33 varargs parameter must be the last parameter | the same |

Measured at the head of 217z38. The type of a field at the top level is illegal, and jeer refuses the whole member instead:

| source | oracle | jeer |
| --- | --- | --- |
| `int @A x;` | 1:5 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `B<C> @A x;` | 1:6 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `B<> x;` | 1:3 illegal start of type | 1:1 class, interface, annotation type, enum, record, method or field expected |

Measured at the head of 217z28: of 80,000 sources generated for the bodies of anonymous classes and enum constants, 406 differ by a "not a statement" javac reports before another error, nearly all of them at the top level.

Measured at the head of 217z35, a late error in an annotation argument in front of a refused member and a bad token behind it. `RecoveredArgument` in `src/parser/modifiers.rs` asks for the token behind any name to find the equals sign, where `ArgumentGrammar` does so behind an identifier alone:

| source | oracle | jeer |
| --- | --- | --- |
| `<T> @X(_ = 1) #` | 1:8 underscore not allowed here | 1:15 illegal character: '#' |
| `<T> @X(_ a #` | 1:8 underscore not allowed here | 1:12 illegal character: '#' |
| `<T> @X(yield(1) a #` | 1:8 invalid use of a restricted identifier 'yield' (...) | 1:19 illegal character: '#' |
| `<T> @X(o instanceof final R() #` | 1:31 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X((int a.b) #` | 1:18 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X(() -> { if (x) int y; #` | 1:30 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `<T> @X(() -> { switch (x) { case 1 -> ; #` | 1:41 illegal character: '#' | 1:1 class, interface, annotation type, enum, record, method or field expected |

## Done when
- Every row is reported as the oracle does, pinned by small tests
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
