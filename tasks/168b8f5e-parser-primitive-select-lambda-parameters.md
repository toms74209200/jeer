# Accept a primitive type with selects in an explicit lambda parameter

Bounded context: `parser` (`src/parser/`). Found while cutting task 168b8f5; sorted after task 168b8f5b, whose `ParameterTypeGrammar` reads the same form.

javac reads an explicit lambda parameter's type with formalParameter(lambdaParameter = true) (JavacParser 5406-5434), the same parseType as a formal parameter's, so it reads a primitive type with selects there too. The oracle (`scripts/oracle.sh gjf`, JDK 25) formats `class A { void m() { F f = (int.x a) -> {}; } }` unchanged; jeer refuses it with `1:32: ',', ')', or '[' expected`, as src/parser/lambdas.rs:280 reads the type with `UNCHECKED_TYPE_OR_VOID`.

## Done when
- The parser accepts `(int.x a) -> {}` and the further shapes task 168b8f5b lists for a formal parameter, each with a small test, after checking each on the oracle
- `jeer --stdin --profile gjf` formats each of them as the oracle does; a shape it formats otherwise is recorded, before this task is done, in a new gjf task sorted after this one
- Every fixture and the dev corpus pass
