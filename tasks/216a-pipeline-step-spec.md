# Compose the pipeline from a list of steps

Bounded context: `pipeline` (`src/pipeline.rs`).

A configuration selects Spotless steps and their order. `Profile::pipeline` hard-codes each profile's steps today. This task gives the pipeline a value of its own listing the selected steps with their options in order (the steps of the oracle's profiles: `trimTrailingWhitespace`, `endWithNewline`, `toggleOffOn`, `importOrder`, `removeUnusedImports`, `googleJavaFormat` with or without `reflowLongStrings`), composes the pipeline from it, and makes each named profile such a value, so the value has a production reader in this task. The roundtrip profiles stay as they are.

## Done when
- `pipeline` composes the steps of that value in order, and each Spotless profile is one; no step option without an oracle profile is representable
- Small tests cover each step and option and their order
- Every fixture and the dev corpus pass
