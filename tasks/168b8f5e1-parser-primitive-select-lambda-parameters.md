# Accept a primitive type with selects in an explicit lambda parameter

Bounded context: `parser` (`src/parser/`). First of the staged tasks 168b8f5e1-168b8f5e3, which make the parser accept a primitive type with selects in an explicit lambda parameter and gjf format it as the oracle does (split from task 168b8f5e). Found while cutting task 168b8f5; sorted after task 168b8f5b, whose `ParameterTypeGrammar` reads the same form. Each stage was cut on a scratch copy of afffd85 and passed `cargo check` and `scripts/lint.sh` on its own (docs/development.md §8.7).

javac reads an explicit lambda parameter's type with formalParameter(lambdaParameter = true) (JavacParser 5406-5434), the same parseType as a formal parameter's, so it reads a primitive type with selects there too. `ExplicitParameter` (src/parser/lambdas.rs:280) reads the type with `UNCHECKED_TYPE_OR_VOID` and stops at the dot.

The oracle (`scripts/oracle.sh gjf`, JDK 25) formats each of these unchanged, each as `class A { void m() { F f = (<parameter>) -> {}; } }`, and jeer refuses each (`1:32: ',', ')', or '[' expected` for `int.x a`):
- `int.x a`, `int.x[] a`, `int.x.y a`, `int.x<T> a`, `int[].x a`, `A[].x a`, `int.x... a`, `int[].x... a`, `int.x a[]`, `@B int.x a`, `int.@B x a`, `final int.x a`, `int.x a, int b`, `int.x @B ... a`

Both refuse `void.x a` (oracle `L1 ... error: ',', ')', or '[' expected`, jeer `1:33:` with the same message), and jeer must keep doing so.

The cut on the scratch copy:
- `Explicit` gains `rest: TypeRest`; the projection (`From<Explicit> for Vec<Piece>`, src/parser/projection.rs) reads it as `rest.on(project(Construct::TypeOrVoid(declared)))`
- `ExplicitParameter` reads a new `SELECTED_UNCHECKED_TYPE_OR_VOID` (`Selects(UNCHECKED_TYPE_OR_VOID)`, src/parser/types.rs) into an `ArgumentType`, taking `Declared::Explicit` for a type with selects and the restriction check as now for one without
- Sites of other contexts the change breaks: none. gjf reads `Explicit` only by field access (`typed_lambda_parameter`, src/gjf/visitor/lambdas.rs:97-125), and `cargo check --all-targets` passed with no gjf change, so no gjf task sorts before this one
- gjf, which ignores the rest, makes jeer refuse each accepted case with its token check (`expected token: '.'; generated a instead`, `'['` after brackets, `'x'; generated . instead` for `int.x... a`) instead of the parser's error; task 168b8f5e2 formats them
- `int.x @B ... a` still fails in this cut, with `1:35: illegal start of type`: `TypeRestGrammar` (src/parser/instanceof.rs:161) refuses annotations that end the rest. Letting it end before annotations followed by `...` everywhere makes jeer format the lambda as the oracle does, but turns `if (o instanceof int.x @B ... a) {}` from `illegal start of type` (oracle and jeer) into `1:44: ')' expected`, so the parameter readers need an ending of their own that the instanceof and pattern readers do not take. The same shape in a formal parameter or record component (`class A { void m(int.x @B ... a) {} }`, `record R(int.x @B ... a) {}`) is formatted unchanged by the oracle and is not in task 168b8f5b's list

## Done when
- The parser accepts each case above, with a small test of each in the parser's expression table, and still refuses `void.x a` and `if (o instanceof int.x @B ... a) {}` with their present messages
- Every fixture and the dev corpus pass
