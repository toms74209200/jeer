# Format annotations after a method's type parameters as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

javac adds annotations after a member's type parameters to its modifiers (annosAfterParams). google-java-format formats such a method with them after the type parameters, and rejects such a constructor whose name is not the class's with its token check. Found in task 155cnh, oracle against jeer, in a class body:
- `<T>\n @Q int m() { return 0; }`: the oracle formats it as `<T> @Q int m() {` on its own line against jeer returning the input unchanged
- `<T>\n @Q void m() {}`: the oracle formats it as `<T> @Q void m() {}` against jeer returning the input unchanged (found in task 155cnha; `annotated-generic-void-method-after-newline`, skipped)
- `<T>\n @Q B() {}` in `class Ma`: `L2 ... expected token: 'Q'; generated ( instead` against jeer's `3:7: <identifier> expected`, and the same at the top level of an implicit class

## Done when
- The skipped fixture above loses its skip marker and passes, and oracle fixtures, added in a fixtures task first, cover the other cases above across a newline and a comment, and pass
- jeer's gjf writes annotations after type parameters as google-java-format does
