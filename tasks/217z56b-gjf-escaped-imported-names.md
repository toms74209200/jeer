# Keep the import of a name that is written with an escape

Bounded context: `gjf`. Prerequisite: 217z56, which compares the same names.

google-java-format looks an import up among the names of the trees and of the Javadoc references, which hold no unicode escape any more. jeer compares the names as the source spells them, so it removes an import that the file uses.

Measured with the profile unused-imports:

| source | oracle | jeer |
| --- | --- | --- |
| `import a.B; class A { \u0042 m; }` | kept | removed |
| `import a.B; class A { @\u0042 int m; }` | kept | removed |
| `import a.B; class A { int m = \u0042.x; }` | kept | removed |
| `import a.Bc; class A { \u0042c m; }` | kept | removed |
| `import a.\u0042; class A { B m; }` | kept | removed |
| `import a.\u0042; class A { /** {@link B} */ int x; }` | kept | removed |
| `import static a.A.B; class A { int x = \u0042; }` | kept | removed |
| `import a.\u0042; class A { \u0042 m; }` | kept | the same |
| `import a.\u0042; class A { }` | removed | the same |
| `import a.B; class A { /** {@link \u0042} */ int x; }` | kept | the same |

The profile gjf refuses such a name in the code by the comparison of the tokens.

## Done when
- Every row is written as the oracle does, pinned by small tests and by an oracle fixture
- Names without an escape are not compared more slowly
- No generated source and no prefix of a fixture that agrees with the oracle today differs, compared by message, line and column
- The dev corpus still matches every file, and every fixture passes
