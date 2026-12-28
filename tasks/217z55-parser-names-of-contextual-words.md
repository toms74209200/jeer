# Read a contextual word by its name

Bounded context: `parser`. Prerequisite: none.

javac decides on `var`, `record`, `yield`, `sealed`, `non`, `permits`, `when`, `module` and the words of module directives by the name of the token. The name holds the character of a unicode escape and leaves out every character that `Character.isIdentifierIgnorable` accepts. jeer compares the source text of the token, so it takes such a word for any other name. The same holds for two names that are compared, such as a constructor and its class.

Measured with the profile unused-imports, where the formatter does not refuse the word afterwards. `<AD>` stands for U+00AD:

| source | oracle | jeer |
| --- | --- | --- |
| `class va<AD>r { }` | 1:7 'var' not allowed here (...) | accepted |
| `class v\u0061r { }` | 1:7 'var' not allowed here (...) | accepted |
| `class A { rec<AD>ord x; }` | 1:20 '(' expected | accepted |
| `class A { r\u0065cord x; }` | 1:24 '(' expected | accepted |
| `class A { void f(va<AD>r a) { } }` | 1:18 'var' is not allowed here | accepted |
| `class A { void f() { va<AD>r[] x = 1; } }` | 1:22 'var' is not allowed as an element type of an array | accepted |
| `class A { void f() { va<AD>r x = 1, y = 2; } }` | 1:22 'var' is not allowed in a compound declaration | accepted |
| `class A { void f() { yie<AD>ld(); } }` | 1:22 invalid use of a restricted identifier 'yield' (...) | accepted |
| `seal<AD>ed class A permits B { }` | accepted | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `sealed class A per<AD>mits B { }` | accepted | 1:15 '{' expected |
| `non<AD>-sealed class A { }` | accepted | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `class A { int f() { return switch (1) { default -> { y\u0069eld 1; } }; } }` | accepted | 1:54 not a statement |
| `class A { void f(Object o) { switch (o) { case B b wh<AD>en b.c() -> { } default -> { } } } }` | accepted | 1:51 : or -> expected |
| `mod<AD>ule a { }` | accepted | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `module a { req<AD>uires b; }` | accepted | 1:12 module directive keyword or '}' expected |
| `import mod<AD>ule a.b;` | accepted | 1:15 '.' expected |

In the profile gjf both refuse, and jeer reports the kind that its parser gave to the word. The formatter already leaves the type out of a variable declared with `var`, as javac does, so the rows of `var` follow from the parser alone:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { va<AD>r x = 1; } }` | 1:11 expected token: 'va<AD>r'; generated x instead | 1:22 expected token: 'va<AD>r'; generated var instead |
| `class A { void f() { for (v\u0061r x : y) { } } }` | 1:27 expected token: 'v\u0061r'; generated x instead | 1:27 expected token: 'v\u0061r'; generated var instead |
| `seal<AD>ed class A permits B { }` | 1:1 expected token: 'seal<AD>ed'; generated class instead | 1:1 class, interface, annotation type, enum, record, method or field expected |
| `mod<AD>ule m { }` | Index -1 out of bounds for length 1 (...) | 1:1 class, interface, annotation type, enum, record, method or field expected |

The constructor of an enum is told from a constant by the name of the enum. The constructors of classes and records with such a name are read as the oracle reads them. Measured with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `enum E { B; E<AD>(int x) { } }` | accepted | 1:13 enum constant not expected here |
| `enum E<AD> { B; E(int x) { } }` | 1:1 expected token: 'E<AD>'; generated E instead | 1:14 enum constant not expected here |
| `enum E { B; \u0045(int x) { } }` | 1:13 expected token: 'u'; generated ( instead | 1:13 enum constant not expected here |

The names that the parser prints into a message keep the character as well. javac prints the name of the tree:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void f() { x = a instanceof @A B<T>[]::m<AD>; } }` | Unexpected type tree: B<T>[]::m (...) | Unexpected type tree: B<T>[]::m<AD> (...) |
| `class A { void f() { a.@A(x<AD>) b(); } }` | 1:22 java.lang.AssertionError: a.@A(x) b (...) | 1:22 java.lang.AssertionError: a.@A(x<AD>) b (...) |

## Done when
- Every row is reported as the oracle does, pinned by small tests
- A word without an escape or an ignorable character is not read more slowly
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
