# Report a wrong member in an enum or an anonymous class as javac does

Bounded context: `parser`. Prerequisite: 217z27. Slice this task before the first change if the two bodies need different rules.

A member that is refused in a class body is reported at another place, or with another message, when the body is the one of an anonymous class or of an enum. Such a body is refused as a whole there, so jeer names the token that would have ended what stands in front of it. Both are common while a file is being typed.

Measured with the profile gjf:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { void outer ( ) { new Object ( ) { Object * q = 1 ; } ; } }` | 1:51 <identifier> expected | 1:42 ';' expected |
| `class A { void f() { x = new B() {` | 1:35 reached end of file while parsing | 1:33 ';' expected |
| `class A { Object o = new B() { public void` | 1:43 reached end of file while parsing | 1:29 ';' expected |
| `class A { Object o = new B() { void f() { }` | 1:44 reached end of file while parsing | 1:29 ';' expected |
| `class A { Object o = f(new B() { public` | 1:40 reached end of file while parsing | 1:31 ')' or ',' expected |
| `enum E { X {` | 1:13 reached end of file while parsing | 1:11 ',', '}', or ';' expected |
| `enum E { X { public void f() { }` | 1:33 reached end of file while parsing | 1:11 ',', '}', or ';' expected |

A body that is not finished is refused as a whole as well, so every file that ends inside one is reported at its opening brace. Of every prefix of every fixture input (134,030 sources), 608 differ this way: 286 with "';' expected", 147 with "')' expected", 136 with "',', '}', or ';' expected", 36 with "annotation is missing element value" and 3 with "')' or ',' expected".

In 62,386 generated sources, 148 had a member in an enum body refused by jeer with "',', '}', or ';' expected" where the oracle reports "illegal start of type", "'(' expected", "'{' or ';' expected" or "';' expected". Add rows for them, and measure at the current master, before the first change.

## Done when
- A wrong member in either body, or the end of the file in it, is reported as the oracle does, pinned by small tests with a row for each message
- No generated source that agrees with the oracle today differs
- Accepted sources are not parsed more slowly, and no nesting shape takes more stack
- The dev corpus still matches every file, and every fixture passes
