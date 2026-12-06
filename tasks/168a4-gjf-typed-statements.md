# Format statements from the typed tree

Bounded context: `gjf` (`src/gjf.rs`, `src/gjf/`).

GJF's JavaInputAstVisitor ported over the new parser's types (tasks 161 to 167) instead of the first parser's `Node`: each visit takes the construct's type, so a shape it cannot hold is not representable and no visit checks a shape again or defers (`Unformatted::Deferred`). It replaces the `Node` visitor's procedures for these constructs, hands what it does not visit yet to the `Node` visitor by its token span, and reads an expression through the parser's projection into `Node` until task 168b, so it runs on every fixture and the dev corpus from its first commit. The parser exposes the types it reads since task 167k (docs/design.md §7.1); a type it needs that is not exposed yet is exposed in a parser task first.

Blocks and every statement (visitBlock, the local variables, if, for, enhanced for, while, do, try with its resources and catches, switch statements, labeled, return, break, continue, throw, yield, assert, synchronized and the empty statement). Where an expression the `Node` visitor still formats holds a statement or a declaration (a lambda body, an anonymous class body, a switch expression's cases), the `Node` visitor finds the construct's typed node by its token span and hands it to this visitor; task 168b removes that lookup with the `Node` visitor. The `Node` visitor's procedures for declarations and statements are gone at its end.

The cases the first parser's visitor tasks held, oracle against it, with their fixtures where they have one:
- an implicit var with annotated dimensions: the twenty-one reject-*var-annotated-array-* fixtures, reject-var-annotated-array-after-{brace,final,for}-line among them, GJF's token check at its last sync; `final var x @A [] = null;` (`L2 ... expected token: '@'; generated = instead`, no fixture yet) (157d)
- a try resource's declarator dimensions: `try (A` then `x[] = null) {}` joins to one line (157k, no fixture yet)
- a catch parameter's declarator dimensions (task 165b's parser reads them, as javac's variableDeclaratorId does): `try {} catch (E e[]) {}` breaks its blocks as GJF does, where the visitor, finding a dimension after the name, leaves the statement as written; try-catch-array-parameter

An instance or static initializer is its `static` keyword and a block, so it moves with the block (task 168a3c left it to the `Node` visitor). A local class's methods go through the typed method visit once this task reaches the local class declaration: `class L { <T> @Q int m() ... }` inside a method still defers on the annotations after its type parameters until then (found in the review of task 168a3); an anonymous class's methods are task 168b's.

## Done when
- Oracle fixtures for the cases above with no fixture yet are added in a fixtures task first, and the fixtures above pass with their skip markers deleted, each rejected one (GJF's token check at its last sync) with a row in `when_format_with_oracle_rejected_fixtures_then_returns_the_oracle_message` and in `when_gjf_pipeline_with_oracle_rejected_fixtures_then_returns_the_oracle_line`
- Every block and statement the typed tree reaches is visited from it, with no deferral; the declarations and statements inside an expression (a lambda body, an anonymous class body, a switch expression) stay with the `Node` visitor until task 168b, as the parser holds expressions as `Tree` until task 167m
- Every fixture and the dev corpus pass
