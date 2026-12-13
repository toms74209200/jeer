# Mark GJF's partial format regions inside members

Bounded context: `gjf` (`src/gjf/visitor.rs`, `src/gjf/visitor/`). Depends on task 214b2.

After task 214b2, the reflow's first pass formats a replacement range on the partial format regions of compilation unit and member marks only. GJF's visitor also marks `methodBody`, `visitBlock`, `visitStatements`, `visitCase`, `visitSwitch` and `visitModule`, and skips every mark while inside an expression (`inExpression`), so a first pass on a literal in a method body formats only its statement.

## Done when
- Each of those marks, and the expression check, is ported and covered by an oracle fixture of our own in `tests/fixtures/gjf-reflow` whose first pass changes a region of the same member outside the literal's statement, and jeer gives the oracle's output
- Every fixture and the dev corpus pass
