# Drop the Javadoc above the imports of a module when unused imports are removed

Bounded context: `gjf` (`unit_start` as `Used::read` in `src/gjf/unused_imports.rs` uses it). A formatting difference of accepted sources: jeer keeps an import the oracle removes.

`JavacParser.parseCompilationUnit` gives the first token's documentation comment to the compilation unit only when `consumedToplevelDoc` is still false, and a module declaration sets it. So in a file with a module the comment above the first import belongs to nothing, and the names in it keep no import. jeer reads it as the comment of the unit.

## Measured

With the Spotless oracle at 0ba421b10, in the profiles gjf and unused-imports alike.

| source | oracle | jeer |
| --- | --- | --- |
| `/** {@link B} */`, `import a.B;`, `module m {}` | removes | keeps |
| the same with `open module m {}`, or with `/** c */` in front of the module | removes | keeps |
| `/// {@link B}`, `import a.B;`, `@X module m {}` | removes | keeps |
| `/** {@link B} */`, `import java.io.*;`, `import a.B;`, `module m {}` | removes `a.B` | keeps |
| `/** {@link B} */`, `import a.B;`, `class A {}`, or nothing behind the import | keeps | keeps |
| `import a.B;`, `/** {@link B} */`, `module m {}` | keeps | keeps |

Of 30000 generated sources with comments in front of declarations, 53 differ in this way.

## Done when
- Each row gives the oracle's output, pinned by a fixture in the gjf table, one in the unused-imports table and a small test
- The reflow of a `///` comment above the imports of a module still agrees with the oracle
- The dev corpus still matches every file, and every fixture passes
