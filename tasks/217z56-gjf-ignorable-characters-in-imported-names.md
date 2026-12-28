# Keep the import of a name that holds an ignorable character

Bounded context: `gjf`. Prerequisite: none.

google-java-format looks an import up among the names of the trees and of the Javadoc references, where javac has left out every character that `Character.isIdentifierIgnorable` accepts. jeer compares the names as the source spells them, so it removes an import that the file uses.

Measured with the profile unused-imports. `<AD>` stands for U+00AD:

| source | oracle | jeer |
| --- | --- | --- |
| `import a.B<AD>; class A { B b; }` | kept | removed |
| `import a.B; class A { B<AD> b; }` | kept | removed |
| `import a.B<AD>; class A { B<AD> b; }` | kept | the same |
| `import a.B<AD>; class A { }` | removed | the same |
| `import a.B; class A { /** {@link B<AD>} */ int x; }` | kept | removed |

In the profile gjf the first two rows are refused by the comparison of the tokens (217z51), and the last one is accepted with the same difference.

## Done when
- Every row is written as the oracle does, pinned by small tests and by an oracle fixture
- Names without such a character are not compared more slowly
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
