# Cut the message of a token mismatch at its first line as the oracle does

Bounded context: `gjf`. Prerequisite: none. Both refuse the sources that differ, at the same place; only the message differs.

The oracle shows the first line of a message and puts ` (...)` behind it if there are more. `Builder::real` writes all lines of `expected token: ...; generated ... instead`. The generated text holds a line feed where google-java-format takes a piece of the source as one token: the number behind a minus sign, with the comments between them. javac makes one literal of the sign and a decimal integer, and no other operator or number does so.

Measured with the profile gjf at the head of 217z47c. A backslash with an n stands for a line feed:

| source | oracle | jeer |
| --- | --- | --- |
| `class A { int x = - // c\n1; }` | 1:19 expected token: '1'; generated // c (...) | 1:19 expected token: '1'; generated // c\n1 instead |
| `class A { int x = -\n// c\n1; }` | 1:19 expected token: '1'; generated // c (...) | 1:19 expected token: '1'; generated // c\n1 instead |
| `class A { int x = - // c\n/* d */ 1; }` | 1:19 expected token: '1'; generated // c (...) | 1:19 expected token: '1'; generated // c\n/* d */ 1 instead |
| `class A { int x = - /* c\n d */ 1L; }` | 1:19 expected token: '1L'; generated /* c (...) | 1:19 expected token: '1L'; generated /* c\n d */ 1L instead |
| `class A { int x = - /** c\n */ 1 + 2; }` | 1:19 expected token: '1'; generated /** c (...) | 1:19 expected token: '1'; generated /** c\n */ 1 instead |
| `class A { @X(- // c\n1) int x; }` | 1:14 expected token: '1'; generated // c (...) | 1:14 expected token: '1'; generated // c\n1 instead |
| `class A { void f() { switch (a) { case - // c\n1: } } }` | 1:40 expected token: '1'; generated // c (...) | 1:40 expected token: '1'; generated // c\n1 instead |
| `class A { int x = - /* c */ 1; }` | 1:19 expected token: '1'; generated /* c */ 1 instead | the same |
| `class A { int x = -\n1; }` | accepted | the same |
| `class A { double x = - // c\n1.0; }` | accepted | the same |
| `class A { int x = - // c\n0x1; }` | accepted | the same |
| `class A { int x = + // c\n1; }` | accepted | the same |

The expected text comes from the source as well and may be a text block of several lines. No source is known that reaches this, and the same cut of the whole message covers it.

## Done when
- Every row is reported as the oracle does, pinned by small tests, with an oracle fixture
- A message of one line stays as it is
- No generated source that agrees with the oracle today differs
- The dev corpus still matches every file, and every fixture passes
