# Accept a primitive type with selects ending in annotated varargs in a formal parameter and a record component

Bounded context: `parser` (`src/parser/`). Sorted after the staged tasks 168b8f5a-168b8f5c, whose task 168b8f5b makes formal parameters and record components read a primitive type with selects and whose task 168b8f5c makes gjf format them. Found in the review of the task files that replace task 168b8f5, as the shape task 168b8f5e1 records for lambdas (its line on `int.x @B ... a`) in a formal parameter and a record component; no task lists it.

The oracle (`scripts/oracle.sh gjf`, JDK 25) formats each of these with the parameter unchanged (`class A {\n  void m(int.x @B ... a) {}\n}`, and the record on its one line), and jeer at 726183c refuses each (`1:21: <identifier> expected` and `1:13: <identifier> expected`, as it refuses every primitive type with selects before task 168b8f5b):
- `class A { void m(int.x @B ... a) {} }`
- `record R(int.x @B ... a) {}`

After task 168b8f5b the parameter reader reads the rest with `TypeRestGrammar` (src/parser/instanceof.rs:161), which refuses annotations that end the rest, so the shape still fails. Letting `TypeRestGrammar` end before annotations followed by `...` everywhere turns `if (o instanceof int.x @B ... a) {}` from `illegal start of type` (oracle and jeer) into `1:44: ')' expected` (task 168b8f5e1), so the parameter readers need an ending of their own that the instanceof and pattern readers do not take; if task 168b8f5e1 has added one for lambda parameters by then, the formal parameter and record component readers take it too.

Sites of other contexts the change breaks, from `cargo check --all-targets` on a scratch copy of 773e8e2: none. The cut gives `TypeRestGrammar` (src/parser/instanceof.rs) the `PushBack` of javac's permitTypeAnnotationsPushBack (JavacParser 1883-1889) and `Selects` (src/parser/types.rs) the one it passes on; only the parameter readers' `UNRESTRICTED_SELECTED_UNCHECKED_TYPE_OR_VOID` permits it. Both are `pub(super)`, and `TypeRest` is unchanged, so gjf reads nothing new. On the scratch copy `jeer --stdin --profile gjf` formats each case as the oracle does, so no gjf task follows. The bracketed form `int.x @B [] @C ... a` still fails there and is task 168b8f5c2.

## Done when
- The parser accepts each case above, with a small test of each in the parser's member or type declaration table, and still refuses `if (o instanceof int.x @B ... a) {}` and `record R(void.x a) {}` with their present messages
- Sites of other contexts the change breaks are listed in this file from `cargo check` on a scratch copy before any code, and when there are any, the change is staged (docs/development.md §8.7) with a task of that context sorted before it
- `jeer --stdin --profile gjf` is run on each case; any shape gjf formats otherwise than the oracle is recorded as a new `gjf` task file, with the oracle's and jeer's output
- Every fixture and the dev corpus pass
