# Reflow the markdown comment of an open module where GJF does

Bounded context: `gjf` (`module_start` in `src/gjf/visitor/declarations.rs`). A formatting difference of accepted sources.

GJF looks for the comment in front of the start of the tree. `TreeInfo.getStartPos` gives a module without annotations the position of the word `module`, so the comment in front of `open` is not found and stays as it is, while one between `open` and `module` is. jeer takes `open` for the start. A comment on the first token of the file is reflowed all the same, as the one of the compilation unit.

## Measured

With the Spotless oracle at 0ba421b10, in the profile gjf.

| source | oracle | jeer |
| --- | --- | --- |
| `import a.*;`, `/// a`, `/// b`, `open module m {}` | keeps two lines | `/// a b` |
| `open /// a`, `/// b`, `module m {}` | `/// a b` | keeps two lines |
| `/// a`, `/// b`, `open module m {}` | `/// a b` | `/// a b` |
| `@X`, `/// a`, `/// b`, `open module m {}` | keeps two lines | keeps two lines |
| `@X open`, `/// a`, `/// b`, `module m {}` | keeps two lines | keeps two lines |

The names in the comment in front of `open` still keep their imports, as javac gives the module that comment. `unused_imports.rs` reads the same `module_start` for it, so the two starts part.

## Done when
- Each row gives the oracle's output, pinned by fixtures in the gjf table and by small tests
- An import named only in the comment in front of `open` is still kept
- The dev corpus still matches every file, and every fixture passes
