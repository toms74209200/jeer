# Read the first token's comment for a type behind leading semicolons

Bounded context: `gjf` (`Used::read` in `src/gjf/unused_imports.rs`, `CompilationUnit::walk` in `src/gjf/walk.rs`). A rare rejection of an accepted source.

`JavacParser.parseCompilationUnit` gives the first declaration the comment of the first token of the file, whether it is a type or a member. jeer does so for members only: a type gets the comment in front of itself. No `;` may stand in front of an import, so no import is lost by it. It shows only when the comment is one that javac throws on.

## Measured

With the Spotless oracle at 004ad4056, in the profile unused-imports.

| source | oracle | jeer |
| --- | --- | --- |
| `;`, `/// -`, a tab, `a`, `class A {}` | returns the source | refuses with `Range [4, 3) out of bounds for length 3 (...)` |
| `/// -`, a tab, `a`, `;` (no declaration) | returns the source | refuses |

`Used::read` finds the first member by searching the items of the unit again and comparing offsets, for each top level member. The walk knows which declaration is the first: when it says so for types and members alike, the search goes away.

## Done when
- Each row gives the oracle's output, pinned by a fixture in the unused-imports table and by a small test
- The first declaration is not searched again for each top level member
- The dev corpus still matches every file, and every fixture passes
