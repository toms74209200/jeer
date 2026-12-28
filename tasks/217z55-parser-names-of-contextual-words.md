# Read a contextual word by its name

Bounded context: `parser`. Prerequisite: 217z51, so that no word is accepted anew that google-java-format refuses.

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

## Done when
- Every row is reported as the oracle does, pinned by small tests
- A word without an escape or an ignorable character is not read more slowly
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
