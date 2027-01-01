# Take a first parameter with a qualified name out of its list

Bounded contexts: `parser`, then `gjf`. Slice this task first: each slice changes one of them. Prerequisite: none.

`formalParameters` of `JavacParser` (JDK 25) also reads the parameters of an explicit lambda and the header of a record. When the first one has a qualified name, it is not in the list. It becomes `receiverParam` of the parser, and only `methodDeclaratorRest` reads that field. It clears the field at the parameter list of a method, puts what the field holds behind the body into the method, and restores the older value. So the last such parameter inside a method, its parameters and its body becomes the receiver of that method, in place of its own. Outside a method it is lost, with the imports that only it uses.

jeer reads the first parameter as javac does, names included, and then refuses the source: `ListedParameters` of `src/parser/lambdas.rs` and `RecordHeaderGrammar` of `src/parser/type_declarations.rs` look at its `DimensionsOrQualifier`. Both refusals come before the parameters behind the first one are read, so the marked rows report the wrong one of two errors. `RecoveredExplicitParameters` leaves the parameter out of the kinds of a lambda already.

google-java-format refuses all of these sources: the lambda or the header is written without the parameter. Inside a method the receiver is written first, and it names another place.

The oracle with unused-imports accepts every source but the marked ones, for which it reports the same as with gjf. jeer reports the same in both profiles:

| source | oracle, gjf | jeer |
| --- | --- | --- |
| `record A(int a.b) { }` | 1:1 expected token: 'int'; generated ) instead | 1:17 ',', ')', or '[' expected |
| `record A(int... a.b) { }` | 1:1 expected token: 'int'; generated ) instead | 1:20 ',', ')', or '[' expected |
| `record A(int a.b, int c) { }` | 1:19 did not generate token "int" | 1:17 ',', ')', or '[' expected |
| `record A(int... a.b, int c) { }` (marked) | 1:17 varargs parameter must be the last parameter | 1:20 ',', ')', or '[' expected |
| `record A(int a.b, int... c, int d) { }` (marked) | 1:26 varargs parameter must be the last parameter | 1:17 ',', ')', or '[' expected |
| `class A { Object o = (int a.b) -> 1; }` | 1:22 expected token: 'int'; generated ) instead | 1:30 ',', ')', or '[' expected |
| `class A { Object o = (final int a.b) -> 1; }` | 1:22 expected token: 'final'; generated ) instead | 1:36 ',', ')', or '[' expected |
| `class A { Object o = (A... b.c) -> 1; }` | 1:22 expected token: 'A'; generated ) instead | 1:31 ',', ')', or '[' expected |
| `class A { Object o = (var[] a.b) -> 1; }` | 1:22 expected token: 'var'; generated ) instead | 1:32 ',', ')', or '[' expected |
| `class A { Object o = (int a.b, int c) -> 1; }` | 1:32 did not generate token "int" | 1:30 ',', ')', or '[' expected |
| `class A { Object o = (var a.b, int c) -> 1; }` | 1:22 expected token: 'a'; generated c instead | 1:30 ',', ')', or '[' expected |
| `class A { Object o = (int a.b, int... c, int d) -> 1; }` (marked) | 1:39 varargs parameter must be the last parameter | 1:30 ',', ')', or '[' expected |
| `class A { { o = (int a.b) -> 1; } }` | 1:17 expected token: 'int'; generated ) instead | 1:25 ',', ')', or '[' expected |
| `class A { @X((B b.c) -> 1) void f(int a) { } }` | 1:14 expected token: 'B'; generated ) instead | 1:20 ',', ')', or '[' expected |
| `class A { void f() { o = (int a.b) -> 1; } }` | 1:27 did not generate token ")" | 1:34 ',', ')', or '[' expected |
| `class A { void f(int x) { o = (int a.b) -> 1; } }` | 1:32 did not generate token "int" | 1:39 ',', ')', or '[' expected |
| `class A { void f(A this) { o = (B b.c) -> 1; } }` | 1:33 did not generate token "A" | 1:38 ',', ')', or '[' expected |
| `class A { void f(@X((B b.c) -> 1) int a) { } }` | 1:22 did not generate token "@" | 1:27 ',', ')', or '[' expected |
| `class A { void f() { record R(int a.b) { } } }` | 1:31 did not generate token ")" | 1:38 ',', ')', or '[' expected |
| `class A { void f() { o = (B b.c) -> 1; o = (C d.e) -> 1; } }` | 1:45 did not generate token ")" | 1:32 ',', ')', or '[' expected |

What the oracle makes of an import in the profile unused-imports, where jeer refuses the source:

| source | oracle |
| --- | --- |
| `import x.B; class A { Object o = (B b.c) -> 1; }` | removes it |
| `import x.B; record A(B b.c) { }` | removes it |
| `import x.B; class A { void f() { o = (B b.c) -> 1; } }` | keeps it |
| `import x.B; class A { void f() { record R(B b.c) { } } }` | keeps it |
| `import x.C; class A { void f() { o = (B @C ... b.c) -> 1; } }` | keeps it |
| `import x.B; record A(int a) { A { o = (B b.c) -> 1; } }` | keeps it |
| `import x.B; class A { void f() { o = (B b.c) -> 1; o = (C d.e) -> 1; } }` | removes it |

## Done when
- Every row is reported or written as the oracle does in both profiles, pinned by small tests, with oracle fixtures
- No source that the oracle refuses is accepted in the profile gjf
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
