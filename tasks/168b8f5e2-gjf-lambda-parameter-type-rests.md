# Visit the type rest of an explicit lambda parameter

Bounded context: `gjf` (`src/gjf/`). Second of the staged tasks 168b8f5e1-168b8f5e3, after task 168b8f5e1, whose parser accepts the cases listed there; until this task jeer refuses them with its token check (`expected token: '.'; generated a instead`).

gjf reads a lambda parameter's type with its rest, as it reads a pattern's: `typed_lambda_parameter` (src/gjf/visitor/lambdas.rs:116) passes `DeclaredType::selected(&parameter.declared, &parameter.rest)` instead of `(&parameter.declared).into()`, and `typed_declared`'s `DeclaredType::Selected(DeclaredHead::Tested { .. })` arm (src/gjf/visitor/declared.rs:185) visits the varargs with `declared_varargs` after its dimensions, as its `DeclaredHead::Type` arm does (no other caller of that arm has varargs). On the scratch copy this cut formatted every case task 168b8f5e1 accepts as the oracle does, except `int.x @B ... a`, which that cut did not accept; the small tests and the fixtures passed.

## Done when
- `jeer --stdin --profile gjf` formats each case task 168b8f5e1 accepts as the oracle does, from an oracle fixture added in a fixtures commit first, skipped; the varargs visit in the `Tested` arm is run by a small test
- Every fixture and the dev corpus pass
