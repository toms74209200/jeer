# Reject `<T> @A( int f() {}` at the top level with GJF's token check

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`). After task 168aa3c, whose parser gives javac's tree for this form with no reported error, and after task 168aa3c2, which gives gjf the `Argued::Unclosed` arm this task extends to visit the unclosed arguments as GJF does. Found by task 168aa3.

javac's only error for `<T> @A( int f() {}` at the top level is InvalidMethDeclRetTypeReq, which GJF's Formatter.errorDiagnostic ignores, so GJF formats the tree, and its token check rejects the output: the oracle (`scripts/oracle.sh gjf`) on JDK 25 gives L1 `expected token: 'A'; generated ( instead`.

## Done when
- `<T> @A( int f() {}` matches the oracle, through a fixture added by a fixtures task before this one
- Every fixture and the dev corpus pass
