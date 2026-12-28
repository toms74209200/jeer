# Reflow a markdown comment in a file without a declaration

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). Depends on task 213b2c: without it a `///` bullet with a tab, which jeer writes as the oracle does today, would come back unformatted.

For a file that holds only `/// x` and `/// y` on two lines, the oracle writes the one line `/// x y`, while jeer keeps two lines. Without the space after the slashes (`///x`, `///y`) the oracle writes the same line and jeer `/// x`, `/// y`. White space or form feeds around the comment make no difference.

With `class A {}` after the comment both join the lines, and with `class A {}` before it both keep them. So GJF decides by where the comment stands, and jeer misses the file whose only content is the comment. What GJF looks at is taken from its source, together with the files that hold only a package declaration or imports besides the comment.

GJF records the position of a comment that `visitCompilationUnit` finds in front of the start of the unit, the last one that starts with `/**` or `///`. A unit without a package, an import, a module or a declaration starts at the end of the file, so its comments stand in front of the end token. A `////` comment in that place gets no space behind its slashes, and one of the lines joined by javac without three slashes in the source crashes GJF. The text behind a U+001A counts too, once an ordinary comment stands in front of it.

Measured with the profile gjf. `<LF>` stands for a line feed, `^Z` for U+001A:

| source | oracle | jeer |
| --- | --- | --- |
| `// c<LF>/// a  b` | `/// a b` | `/// a  b` |
| `/** c  d */<LF>/// a  b` | `/// a b` | `/// a  b` |
| `/// a  b<LF>// c` | `/// a b` | `/// a  b` |
| `// c<LF>^Z<LF>///a  b` | `/// a b` | `/// a  b` |
| `// c<LF>////a  b` | `////a  b` | `//// a  b` |
| `<LF>/// a<LF>\u002f// b<LF>` | Line does not contain ///: \u002f// b (...) | accepted |
| `// c<LF>/// - a<LF>///  <TAB>- b` | com.google.common.base.VerifyException (...) | accepted |
| `// c<LF>///  a<LF>/** b  c */` | keeps `///  a` | the same |
| `package p;<LF>/// a  b` | keeps `/// a  b` | the same |
| `/// a  b` without a line feed | `// / a  b` | the same |

## Done when
- A `///` comment in a file without a type declaration is reflowed exactly where GJF reflows it
- Oracle fixtures of our own in the gjf table cover the comment alone, in both spellings, after a package declaration and after an import, and small tests check each arm
- Every row of the table is written or refused as the oracle does
