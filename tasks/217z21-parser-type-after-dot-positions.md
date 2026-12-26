# Report a type of a declaration at javac's position after its dot

Bounded context: `parser`.

A type of a declaration with an error after its dot, or after annotations before the dot, is reported at another position than javac's, or with another message. The usual case is a type under edit: the oracle rejects `class A { B. }` at 1:13 and jeer at 1:12.

javac's rule (`JavacParser` of JDK 25). `parseType` reads the type with `term3` in the mode `TYPE`:

- The loop over the names and `term3Rest` take a dot whatever follows it. They then read type arguments, annotations and a name in this order
- The name is read by `ident`. On any other token it calls `accept(IDENTIFIER)`, which reports "<identifier> expected" at `S.prevToken().endPos`: the end of the dot, or of the annotations after it. `class` and `new` are such tokens, since their own cases need the mode `EXPR`
- `ident` reports a `this` at `token.pos`, the `this` itself
- `typeArgumentsOpt(EXPR)` calls `illegal()` on a `<` in the mode `TYPE`, which reports "illegal start of type" at `token.pos`, the `<`
- `term3Rest` reads `typeAnnotationsOpt` before a dot as well, and goes on with the dot. The annotations are lost without an error, so google-java-format fails on the first of them when nothing else is wrong
- A thrown type is no `parseType`: `qualidentList` reads names with dots and annotations only. Type arguments end it, so `throws B<C>` is rejected with "'{' or ';' expected", and `throws B.<C>d` with "<identifier> expected"
- `void` and an array of a type with type arguments end the type at once. A dot after one of them in a type argument is reported with "> or ',' expected" at the dot

jeer (`class_type!` in `src/parser/types.rs`) takes a dot only when a name or the start of one follows. Otherwise the type ends before the dot, and what comes next fails there, at the end of the token before the dot and with the message of its own place. A parameter is reported as javac does today. A thrown type is read with type arguments, so `throws B<C>` is accepted. In a type argument the name after the dot of a `void` or of such an array is read first, and its error is reported.

javac also accepts a dot after a primitive type or after dimensions, as in `int.x y;`. The output of such a type of a declaration needs `gjf` too, so jeer rejects it before and after this task. Only an error inside such a type, or a missing name after it, belongs to this task.

Measured at master eb1310bcb with the profile gjf. A second piece of code in a cell is the next line.

A name missing after the dot, the usual state while a type is typed. The next line follows:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { B. }` | 1:13: <identifier> expected | 1:12: <identifier> expected |
| `class A { B.`, `  int x; }` | 1:13: <identifier> expected | 1:12: <identifier> expected |
| `class A { B.`, `  void f() {} }` | 1:13: <identifier> expected | 1:12: <identifier> expected |
| `class A { B.`, `  @X int x; }` | 2:5: <identifier> expected | 1:12: <identifier> expected |
| `class A { private B.`, `  int x; }` | 1:21: <identifier> expected | 1:20: <identifier> expected |
| `class A { B<C>.`, `  int x; }` | 1:16: <identifier> expected | 1:15: <identifier> expected |
| `class A { void f() { final B.`, `    int x; } }` | 1:30: <identifier> expected | 1:29: <identifier> expected |
| `class A { void f() { @X B.`, `    return; } }` | 1:27: <identifier> expected | 1:26: <identifier> expected |
| `class A { a.@Y int x; }` | 1:15: <identifier> expected | 1:12: <identifier> expected |
| `class A extends B. { }` | 1:19: <identifier> expected | 1:18: '{' expected |
| `class A implements B. { }` | 1:22: <identifier> expected | 1:21: '{' expected |
| `class A { void f() throws B. { } }` | 1:29: <identifier> expected | 1:28: '{' or ';' expected |
| `class A { void f(B.) { } }` | 1:20: <identifier> expected | 1:20: <identifier> expected |
| `class A { void f(B.`, `  int x) { } }` | 1:20: <identifier> expected | 1:20: <identifier> expected |

Something else than a name after the dot, each as a statement of `class A { void f() { ... } }`:

| source | oracle | jeer |
| --- | --- | --- |
| `@X a.class;` | 1:27: <identifier> expected | 1:26: <identifier> expected |
| `@X a.<T>b;` | 1:27: illegal start of type | 1:26: <identifier> expected |
| `@X B<C>.<D>b;` | 1:30: illegal start of type | 1:29: <identifier> expected |
| `@X int[].this;` | 1:31: as of release 8, 'this' is allowed as the parameter name for the receiver type only (...) | 1:30: <identifier> expected |
| `@X int[].class;` | 1:31: <identifier> expected | 1:30: <identifier> expected |
| `@X int.x;` | 1:30: <identifier> expected | 1:28: <identifier> expected |
| `try (final B.class x = y) { }` | 1:35: <identifier> expected | 1:34: <identifier> expected |
| `for (final B.class x : y) { }` | 1:35: <identifier> expected | 1:34: <identifier> expected |

Annotations before the dot, in the same place:

| source | oracle | jeer |
| --- | --- | --- |
| `@X B<C> @X() .b;` | 1:37: <identifier> expected | 1:30: illegal start of type |
| `B<C> @X() .b x;` | 1:24: expected token: '@'; generated . instead | 1:27: illegal start of type |
| `try (B<C> @X() .g()) { }` | 1:39: ')' expected | 1:32: illegal start of type |
| `try (B<C> @X() .g) { }` | 1:29: expected token: '@'; generated . instead | 1:32: illegal start of type |

A thrown type, and a dot in a type argument after a type that has ended:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() throws B<C> { } }` | 1:28: '{' or ';' expected | accepted |
| `class A { void f() throws B<C>.d { } }` | 1:28: '{' or ';' expected | accepted |
| `class A { void f() throws B.<C>d { } }` | 1:29: <identifier> expected | 1:28: '{' or ';' expected |
| `class A { B<void.> x; }` | 1:17: > or ',' expected | 1:18: <identifier> expected |
| `class A { B<a<b>[].> x; }` | 1:19: > or ',' expected | 1:20: <identifier> expected |
| `class A { B<void[]> x; }` | 1:17: > or ',' expected | 1:18: ']' expected |

## Done when
- Every row is rejected at the oracle's line and column with its message, pinned by a small test
- The sources that jeer reads today and the oracle accepts are read as before
- The dev corpus still matches every file, and every fixture passes
