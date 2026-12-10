# Accept a primitive type with selects in a record component

Bounded context: `parser` (`src/parser/`). Found while cutting tasks 168b8f1-168b8f4; sorted after them, as the same form in another position.

The oracle (`scripts/oracle.sh gjf`, JDK 25) formats `record R(int.x a) {}` unchanged; jeer refuses it with `1:13: <identifier> expected`, also with tasks 168b8f1-168b8f4 applied. The oracle formats these further shapes unchanged too, and jeer refuses each: `record R(int.x[] a) {}`, `record R(int.x.y a) {}` and `record R(int.x<T> a) {}` (jeer `1:13: <identifier> expected`), `record R(int[].x a) {}` (jeer `1:15: <identifier> expected`) and `record R(A[].x a) {}`, a select after the brackets of a class type (jeer `1:13: <identifier> expected`). A record component's type is read by `ParameterTypeGrammar` (src/parser/declarations.rs), which formal parameters share, so the change likely reaches a type gjf reads.

## Done when
- Before any code, the type change is cut on a scratch copy as docs/development.md §8.7 asks: the gjf sites it breaks are listed here, and if there are any, this task is split into staged tasks whose every stage passes `cargo check` and `scripts/lint.sh` (or the cut is recorded as an open question)
- The parser accepts `record R(int.x a) {}` and each further shape above, with a small test of each
- `jeer --stdin --profile gjf` formats each of them unchanged, as the oracle does; a shape it formats otherwise is recorded, before this task is done, in a new gjf task sorted after this one
- Every fixture and the dev corpus pass
