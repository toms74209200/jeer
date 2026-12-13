# Reach the Phase 1 milestone

The final goal: Phase 1 is complete (the Spotless steps `trimTrailingWhitespace`, `endWithNewline`, `toggleOffOn`, `importOrder`, `removeUnusedImports` and `googleJavaFormat` with long-string reflow and Javadoc formatting).

Depends on every 168 task (168b4g3, 168b4g4, 168e and 168f are held under the ruling of issue #442), on tasks 180a, 180b and 191, and on tasks 211 to 218.

At 33658f3 the holdout corpus matches 2494/2494 (run with `CORPUS_LOCKED=1`, see task 211) and the dev corpus 5717/5717.

## Done when
- `scripts/corpus-diff.sh holdout` reports every file as `match` (or listed in `corpus/oracle-bugs.tsv` with human approval); a holdout mismatch is first reproduced as a fixture of our own, never fixed by looking at the holdout file alone
- `scripts/corpus-diff.sh dev` still matches every file
- Every fixture passes with no `skip` marker left
- Every requirement the benchmark of task 217 reports holds
- README.md describes installation, the CLI and the configuration
- The `gjf` profile never falls back to the unchanged input
