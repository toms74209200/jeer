# Accept a primitive type with selects and brackets ending in annotated varargs in a formal parameter and a record component

Bounded context: `parser` (`src/parser/`). Sorted after task 168b8f5c1, which lets a formal parameter's or record component's type rest end before annotations (javac's permitTypeAnnotationsPushBack in term3Rest); found while cutting it.

The oracle (`scripts/oracle.sh gjf`, JDK 25) formats `class A { void m(int.x @B [] @C ... a) {} }` unchanged (`class A {\n  void m(int.x @B [] @C ... a) {}\n}`), and jeer at 773e8e2 with task 168b8f5c1's cut refuses it with `1:30: illegal start of type`, as do the same with a record component (`record R(int.x @B [] @C ... a) {}`). The bracketed arm of `TypeRestGrammar` (src/parser/instanceof.rs) ends with `BracketsTail(Message::IllegalStartOfType)`, which refuses annotations after the brackets, where javac's bracketsOpt (JavacParser 2468-2488, the pushback at 2476-2481) pushes them back when permitTypeAnnotationsPushBack is set. `int @B [] @C ... a` and `A.B @B [] @C ... a` are already formatted.

## Done when
- The parser accepts `class A { void m(int.x @B [] @C ... a) {} }` and `record R(int.x @B [] @C ... a) {}`, with a small test of each in the parser's member or type declaration table, and still refuses `if (o instanceof int.x @B [] @C ... a) {}` and `class A { void m(int.x @B [] @C a) {} }` with the oracle's messages
- `jeer --stdin --profile gjf` is run on each case; any shape gjf formats otherwise than the oracle is recorded as a new `gjf` task file, with the oracle's and jeer's output
- Every fixture and the dev corpus pass
