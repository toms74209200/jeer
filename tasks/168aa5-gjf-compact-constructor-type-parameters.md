# Print a compact constructor's type parameters

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After task 168aa4, which keeps a compact constructor's type parameters in `Member::Compact`, and task 168aa1, whose gjf prints a constructor's name as the next input token. Found by task 168aa2's check of the record forms on the oracle.

GJF's visitMethod prints a compact constructor's type parameters as it does any method's, then its name as the next input token (JavaInputAstVisitor.java, visitMethod). The oracle (`scripts/oracle.sh gjf`) on JDK 25 formats `record R() {\n  <T> R {}\n}` and `record R() {\n  <T> B {}\n}` unchanged, and rejects `record R() {\n  <T> @Q B {}\n}` with L2 `expected token: 'Q'; generated { instead`. jeer's `typed_compact` in `src/gjf/visitor/declarations.rs` prints no type parameters, so it rejects the first two with `expected token: '<'; generated R instead` (and `B`).

## Done when
- The three records above match the oracle, through fixtures added by a fixtures task before this one
- Every fixture and the dev corpus pass
