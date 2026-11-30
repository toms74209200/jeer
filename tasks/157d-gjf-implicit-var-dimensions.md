# Drop an implicit var's dimensions as google-java-format does

Bounded context: `gjf` (`src/gjf/`).

When a local's `var` type has annotated dimensions, javac's type is an ANNOTATED_TYPE, not a TYPEARRAY, so javac makes it an implicit var (`type = null`, JavacParser 3815-3832). GJF's declareOne then emits `var` with no dimensions (`isVar`, and typeWithDims is empty), so its token check fails with `expected token: '@'; generated x instead`: a GJF bug the oracle reproduces. GJF reports it at OpsBuilder's inputPosition, its last `sync` (OpsBuilder.java 205, 212-216, 326). visitVariables, which the statement, for-init and field paths call, does not sync, while visitVariable and visitToDeclare (a for-each variable) do. So the line is that of the token before the statement, of the annotation that starts it, or of the method; for a for-each variable it is the variable's own. Task 155cnd's parser half reports the plain `var[]`. Its fixtures task (#149) added these cases with skip markers, oracle against jeer, which formats them:
- `var @A []`, `final var @A []`, `@A var @B []` as a local, a for-each variable and a try resource, each across a newline and a comment
- `reject-var-annotated-array-after-{brace,final,for}-line`, where the line is not the one before the `var`
- found in task 155cnd's review, with no fixture yet: `final var x @A [] = null;`, `L2 ... expected token: '@'; generated = instead` against jeer formatting it, as variableFragmentDims returns null for an implicit type, so the declarator's dimensions are dropped too

## Done when
- The twenty-one fixtures lose their skip markers and pass, in the gjf message and line tests, and oracle fixtures for the declarator case, added in a fixtures task first, pass
- jeer's declare_one emits no declarator dimensions for an implicit var (its type is already written as `var` alone, as GJF's isVar does, since this task's first PR), and its variable paths sync where GJF's do
