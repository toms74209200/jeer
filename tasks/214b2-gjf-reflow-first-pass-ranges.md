# Format the reflow's first pass on GJF's replacement ranges

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's StringWrapper formats only the replacement ranges of its first pass (`formatter.getFormatReplacements(input, ranges)`, no cleanups) and, when that changes the input, recomputes the replacements on the result. jeer has no range formatting: `reflow_strings` returns `Unformatted::Deferred` when formatting the whole input changes it, and `settle` returns the step's input unchanged. In the dev corpus, `AbstractValidatingLambdaMetafactory.java` of jdk-java-base reaches it: a trailing line comment the step leaves continued at its own column is moved to the member's indentation by a second format, so `--profile gjf-reflow` returns that file unformatted.

This task ports the range formatting the first pass needs, with the reflow as its reader:
- the reflow returns its replacement ranges with the wrapped text
- `JavaInput.characterRangesToTokenRanges`, the token range of each output line (`JavaOutput.makeKToIJ`) and `JavaOutput.getFormatReplacements` with `reindent` false, applied as GJF's `Edit.apply`
- `OpsBuilder.markForPartialFormat` with the marks of `visitCompilationUnit`, `handleModule`, `visitModule`, `dropEmptyDeclarations`, `visitEnumDeclaration`, `addBodyDeclarations` and the one in `build`
- the marks inside method bodies, blocks and switches, and the `inExpression` check that skips marks inside an expression, are task 214b3. Until then a literal in a method body is formatted on its whole member, and the members of an anonymous class or an enum constant body inside an expression are marked where GJF does not mark them

## Done when
- An oracle fixture of our own in `tests/fixtures/gjf-reflow` covers a first pass whose whole-file format changes a region outside the replacement ranges, and jeer gives the oracle's output
- `reflow_strings` returns no `Unformatted::Deferred` when the first pass changes its input
- An oracle fixture of our own in `tests/fixtures/gjf-reflow` covers a long string literal in an annotation of a module declaration, whose first pass changes a directive outside the replacement ranges, and jeer gives the oracle's output
- Small tests cover each arm of the replacement construction and each mark
- Every fixture and the dev corpus pass
