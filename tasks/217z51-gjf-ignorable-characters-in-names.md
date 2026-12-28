# Refuse a word that holds an ignorable character

Bounded context: `gjf`. Prerequisite: none.

javac leaves a character that `Character.isIdentifierIgnorable` accepts out of a name. google-java-format writes the name of the tree and compares it with the text of the token, so it refuses every name that holds such a character. It writes a keyword from the kind of the tree, with the same result. The literals `true`, `false` and `null` are written as the source spells them. jeer accepts and formats the names and the keywords, and refuses a literal that is written with a unicode escape.

jeer refused the keywords as syntax errors, with another message, until its lexer left the characters out of a word. Since then it accepts them.

Measured with the profile gjf. `^Z` stands for U+001A, `<AD>` for U+00AD, `<FEFF>` for U+FEFF:

| source | oracle | jeer |
| --- | --- | --- |
| `class A^ZB { }` | 1:1 expected token: 'A^ZB'; generated AB instead | accepted |
| `class A { int<AD> x; }` | 1:11 expected token: 'int<AD>'; generated int instead | accepted |
| `class A { int x<AD>y; }` | 1:11 expected token: 'x<AD>y'; generated xy instead | accepted |
| `class A { int x<FEFF>; }` | 1:11 expected token: 'x<FEFF>'; generated x instead | accepted |
| `class A { int x = y<AD>; }` | 1:19 expected token: 'y<AD>'; generated y instead | accepted |
| `class A { void f() { x<AD>(); } }` | 1:22 expected token: 'x<AD>'; generated x instead | accepted |
| `import a.B<AD>; class A { B b; }` | 1:1 expected token: 'B<AD>'; generated B instead | accepted |
| `class A { pri<AD>vate int x; }` | 1:20 did not generate token "pri<AD>vate" | accepted |
| `record R(int x, String y) { R { } stati^Zc int z; }` | 1:43 did not generate token "stati^Zc" | accepted |
| `cla<AD>ss A { }` | 1:1 expected token: 'cla<AD>ss'; generated class instead | accepted |
| `class A { void f() { ret<AD>urn; } }` | 1:22 expected token: 'ret<AD>urn'; generated return instead | accepted |
| `class A { void f() { if<AD> (true) g(); } }` | 1:22 expected token: 'if<AD>'; generated if instead | accepted |
| `import java.util.List; pub<AD>lic class A { }` | 1:24 expected token: 'pub<AD>lic'; generated class instead | accepted |
| `imp<AD>ort b.B; import a.A; class C { A a; B b; }` | 1:1 expected token: 'imp<AD>ort'; generated import instead | accepted |
| `import sta<AD>tic a.B.c;` | 1:1 expected token: 'sta<AD>tic'; generated static instead | accepted |
| `import sta<AD>tic a.B.c; class A { int x = c; }` | 1:1 expected token: 'sta<AD>tic'; generated static instead | 1:1 Expected ; after import |
| `import a.B; import sta<AD>tic a.B.c; class A { int x = c; B b; }` | 1:13 expected token: 'sta<AD>tic'; generated static instead | 1:1 Expected ; after import |
| `pack<AD>age p; import b.B; class D { }` | java.lang.ArrayIndexOutOfBoundsException: Index -1 out of bounds for length 1 | accepted |
| `rec<AD>ord R() { }` | 1:1 expected token: 'rec<AD>ord'; generated record instead | accepted |
| `class A { void f() { va<AD>r x = 1; } }` | 1:11 expected token: 'va<AD>r'; generated x instead | accepted |
| `cl\u00adass A { }` | 1:1 expected token: 'cl\u00adass'; generated class instead | 1:1 expected token: 'cl\u00adass'; generated cl<AD>ass instead |
| `class A { boolean b = tr\u00adue; }` | accepted | 1:23 expected token: 'tr\u00adue'; generated tr<AD>ue instead |
| `class A { @X B<AD>() { } }` | accepted | the same |
| `class A { boolean b = true<AD>; }` | accepted | the same |

A name written with a unicode escape is compared in the same way already.

## Done when
- Every row is reported as the oracle does, pinned by small tests and by one oracle fixture in the gjf table
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
