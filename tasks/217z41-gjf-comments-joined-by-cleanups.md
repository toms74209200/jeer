# Refuse a source whose `///` comments join when a semicolon is removed

Bounded context: `gjf` (`src/gjf/cleanups.rs`). The oracle leaves these sources as they are with an error; jeer formats them, and in some it makes one documentation comment of two.

`CleanupScanner.verifyCommentsPreserved` (GJF 2.0.0) compares the comments of the text before and after its deletions. javac reads consecutive `///` lines as one comment, so when the redundant `;` between two of them is removed, two comments become one and GJF throws `error: cleanups modified comments`. jeer has no such check.

## Measured

With the Spotless oracle at 9a15728bb, in the profile gjf. The error has no position. Each line of a source is shown between `|`.

| source | oracle | jeer |
| --- | --- | --- |
| `class A {` \| `/// a` \| `;` \| `/// b` \| `int x;` \| `}` | error | one comment `/// a b` |
| the same with `; /// b` on one line | error | one comment `/// a b` |
| the same with `//// a` | error | accepted |
| the same with `int y; /// a` in the first line | error | one comment `/// a b` |
| `class A {` \| `int y;` \| `/// a` \| `;` \| `/// b` \| `}` | error | accepted |
| the same between two methods | error | one comment `/// a b` |
| the same in the body of a method | error | accepted |
| the same between two classes, in front of the first class, behind an import | error | one comment `/// a b` |
| `enum E { X;` \| `/// a` \| `;` \| `/// b` \| `int x; }` | error | one comment `/// a b` |
| `/// a` and `/// b` with an empty line on either side of the `;` | accepted | the same |
| `// a` \| `;` \| `// b`, and `/// a` \| `;` \| `// b` | accepted | the same |
| `/// a` \| `int y;` \| `; /// b` | accepted | the same |

The other deletions of the scanner (empty parentheses of an annotation or an enum constant, parentheses of a lambda parameter, the last `;` of `try`) leave the source as it is with `///` comments around them, in both.

## Done when
- Each row gives the oracle's output or its error, pinned by fixtures and by small tests
- Generated members with `///` comments around redundant semicolons agree with the oracle, and nothing that agrees today differs
- Accepted sources are not formatted more slowly
- The dev corpus still matches every file, and every fixture passes
