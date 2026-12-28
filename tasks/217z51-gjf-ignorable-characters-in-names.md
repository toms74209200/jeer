# Refuse a name that holds an ignorable character

Bounded context: `gjf`. Prerequisite: 217z50.

javac leaves a character that `Character.isIdentifierIgnorable` accepts out of a name. google-java-format writes the name of the tree and compares it with the text of the token, so it refuses every name that holds such a character. jeer accepts and formats them.

Measured at master 04fb96904 with the profile gjf. `^Z` stands for U+001A, `<AD>` for U+00AD, `<FEFF>` for U+FEFF:

| source | oracle | jeer |
| --- | --- | --- |
| `class A^ZB { }` | 1:1 expected token: 'A^ZB'; generated AB instead | accepted |
| `class A { int<AD> x; }` | 1:11 expected token: 'int<AD>'; generated int instead | accepted |
| `class A { int x<AD>y; }` | 1:11 expected token: 'x<AD>y'; generated xy instead | accepted |
| `class A { int x<FEFF>; }` | 1:11 expected token: 'x<FEFF>'; generated x instead | accepted |
| `class A { int x = y<AD>; }` | 1:19 expected token: 'y<AD>'; generated y instead | accepted |
| `class A { void f() { x<AD>(); } }` | 1:22 expected token: 'x<AD>'; generated x instead | accepted |
| `import a.B<AD>; class A { B b; }` | 1:1 expected token: 'B<AD>'; generated B instead | accepted |
| `class A { boolean b = true<AD>; }` | accepted | the same |

A name written with a unicode escape is compared in the same way already.

## Done when
- Every row is reported as the oracle does, pinned by small tests and by one oracle fixture in the gjf table
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
